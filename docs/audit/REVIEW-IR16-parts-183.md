# Review IR16: parts on the 183 form (P1), as built (8 December 2026)

**Scope.** `dcbf920..9886885` (branch `par/parts1`, merged at `b564d75`): `KpfBiState` and `KpfBiAnswerWithdraw` (their
sources, the rebuilt artifacts, manifest and pins); the model and builders (`bilateral.rs`: `PosWithdraw::cut`,
`cut_scaled`, `cut_refusal`, `cut_asks`, `cut_chain`, `floor_cut`, `take_max_cut_at`, `take_cut`, `took_cut_at`,
`after_of`, `take_end_right`; `bilateral_build.rs`: `bilateral_part`, `form_for`, `root_shown`); the tool (`position
withdraw --cut`, `position exit --units`, `statement apply`), the loop's judgment, its job `exits` and the Indexer's
rebuild (`bwatch.rs`); the tests `auditP1_part.rs` and `parts_cli.rs`; and `docs/DESIGN-PORTS-LIVE.md` section 3 and
"As built, parts on the 183 form (P1)" with its six decisions. Also read: `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`,
`KpfBiAnswerPrice`, `KpfBiAnswerClose`, `KpfStmtApply`, `KpfStmtVoid`, `KpfOfferTakeBilateral`, `KpfOrderMatch`'s bounds,
the job `close-both`, and reviews T29 and T32 (`docs/DESIGN-BILATERAL-STEP2.md` 14-16, `docs/DESIGN-STEP2-LEGS.md`).
Nothing sent to a node. No script, model, builder, tool code or existing test changed. `docs/PRINCIPLES.md` holds over
this page.

Marks: **(m)** measured by the test named; **(c)** computed here with `node` (BigInt); **(e)** estimated. The book is
section 3.4's: A long 10 at 10 against B, 10 KAS each, a scale of 10^8, the maintenance 5 %, the tolerance 0.5 %, the
liquidation fee 0.5 %, the bond rate 10 %, the dispute period 600 DAA and the max delay 100, so a side states again
2,601 DAA after its own statement.

**What holds.** A part is what the page says: the cut units leave at the new entry and move no coin of their own, so a
part and a close after it pay what a close alone pays, to the sompi (m, P1's telescoping test). Every number the
statement writes is held by `KpfBiState` to what `KpfBiAnswerWithdraw` computes, and the model agrees with both at the
floor, for side A (P1) and side B (m, this review). The cut in `said`'s 108..116 is read by no other answer: a row answer
reads those bytes only for a leg the statement names, which a withdrawal never does (Checked 3). The scaling of the
asks is never below the exact share and never above the margin, high by at most a part in 2^29 of the margin (Checked
4). The lie bound of decision 1 holds per statement (IR16-3 corrects the most). The findings are two holes around the
part rather than in its arithmetic: a part that takes nothing out needs no margin at all, and a part lowers the
stater's next bond while the other side's margin stays.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR16-1 | medium | engine | A part that takes nothing out is right whatever the stater's margin (`KpfBiAnswerWithdraw` holds the floor to the due). A side below its line, which the other side liquidates for the fee and which may not close alone, cuts itself out of the liquidation. At 9.05: liquidated, A is paid 0 and B 20 KAS (0.4525 of it the fee); after A's part of 9 units with nothing out, B's liquidation is refused and A closes alone for its 0.5 KAS. The same right statement holds the position from the liquidation for its life, and lets a losing side end the other side's tickets |
| IR16-2 | medium | engine | A part scales the counter margin the other side asked of the stater, the floor of the stater's bond (T29-7, T29-12), and lets the stater take its margin down to its floor on what stays, while the other side's margin stays whole. After an honest part of 9 units at the truth, A's next statement stakes 0.2 KAS (2 before; 1.1 after a plain withdrawal), and A's false close at 20 takes B's whole 10 KAS where nobody disputes it: break-even 0.980 against 0.833. Review T32-5's hazard, which a net reaches and the tool tells; here by the stater's own hand, told nowhere |
| IR16-3 | low | model, engine | The page's "4.68 KAS at the most" of a lied part (decision 1; the 3.4 table's last row) is not the most: a part that leaves one base unit nets 5.26315779 KAS, the gain at B's line less a sompi (break-even 0.725, not 0.701). "Never past a lied close" holds |
| IR16-4 | low | reading | The page's ticket table: "an offered side of either ends when the part is applied". The stater's own offered side ends when the part is stated, whatever becomes of it, as its ticket does: the note binds the offering side's own time |
| IR16-5 | low | model | With no `--amount`, the tool asks all above the floor on what stays; between nothing and 0.1 KAS the model refuses it ("below the least payment"), where a part may take nothing out |
| IR16-6 | low | reading | The tests: no part of side B, of a side below its line, or of the bond after a part; the loop test asserts the loop's verdict, not that it disputes; the lied-part table is the model's and stops at one unit; the fee leg is refused by the model alone; the stacks are bounded by 230, not pinned |

---

## IR16-1 (medium): a part that takes nothing out needs no margin

**Path.**

1. **The floor.** `KpfBiAnswerWithdraw` computes the side's floor on what stays and then holds it to the side's due:
   `if (ask > floor) { floor = ask; }` `if (floor > due) { floor = due; }` (`KpfBiAnswerWithdraw.sil` 312-313). The
   test is `due - amount < floor` (324). Of a plain withdrawal the amount is a payment (319-321), so a side below its
   floor is refused. Of a part the amount may be nothing, and `due - 0 < due` is never true: the floor is no test.
   The model is the same (`bilateral.rs` 1541-1542, `take_end_right`). `KpfBiState` reads no floor.
2. **The close's rule.** A side closes alone only where it stands at its maintenance and the tolerance, or the other
   side is below its line (`KpfBiAnswerClose.sil` 331-336). Below its line (the maintenance less the tolerance) it is
   the other side's to liquidate, for the liquidation fee (313-327). The design says the same of parts: "a default in
   steps is a liquidation (kind 3, by the other side's key) with the same cut" (`docs/DESIGN-PORTS-LIVE.md` 3.3).
3. **The hole.** A side below its line, with its due above nothing at the price, states a part with nothing out. Its
   end is right. B's dispute loses B's bond, and B's loop calls nothing wrong (the model takes it).

**Numbers** (m, `auditIR16_part.rs`, `ir16_1_a_side_below_its_line_cuts_itself_out_of_its_liquidation`; c, the same
by `node`). At 9.05 A's due is 0.5 KAS. Its line is 4.5 % of 90.5 KAS, 4.0725.

| At 9.05 | A paid | B paid |
|---|---|---|
| B liquidates A (the model; A's own close refused there) | 0 | 19.5475 + the fee 0.4525 = 20 KAS |
| A's part of 9 units, nothing out: answered RIGHT at the engine, WRONG refused; applied | | |
| then B's liquidation at 9.05 | refused: A's 0.5 KAS is above its line on one unit (0.40725) | |
| then A's own close at 9.05, at its next time (engine, applied) | 0.5 KAS | 19.5 KAS |

A takes back the 0.5 KAS the liquidation paid B. In general a side below its line with a due `d > 0` at the price cuts
until its line on what stays is below `d`, and keeps `d` where the liquidation would have paid the other side `min(fee,
d)` and the remainder below the least payment.

**What else the same right statement does.**

- **It holds the liquidation off.** While a statement stands the position is another object: B states nothing on it
  for the statement's life (the dispute period, up to the max delay more). Before parts, a side below its floor held
  the position only with a wrong statement, at its bond. Now it does so with a right one, at about 0.02 KAS of fees
  (P1's costs). A part of one base unit keeps the exposure whole meanwhile, so the price can go on past A's due on all
  but the cut units at B's cost; then B liquidates. Once per 2,601 DAA of A's time.
- **It ends the other side's tickets at will, for a losing side too.** A part applied raises the other side's time and
  changes the fixed part. Before parts, a withdrawal needed 0.1 KAS above the stater's floor, which a winning side has
  and a losing side may not. Now the losing side ends the winner's take-profit (and any offer of it) at the cost of a
  part, once per 2,601 DAA. The winner's loop places it again (a placement, since the fixed part is new: `bwatch.rs`,
  `renewal_id`), after the part's life and a round.

**Proposed correction.** Answer a part wrong where the stater is below its own line on the whole leg at the price, as
the other side's is checked (decision 1's mirror): `KpfBiAnswerWithdraw` has the stater's notional and what it keeps
whole from the row (`worth`, `extra`, 219-224) and the rate `lo` (341). About +40 bytes, one item of stack (e). The
model's `take_end_right` the same (`leaves_liquidated` of the stater). A side the other side may liquidate is then
liquidated (with the default in steps to come as its own paper). Where the founder wants parts held as closes are,
ask the close's own rule instead (the maintenance and the tolerance, 331-336); a part in the dead band between the two
asks no fee of anyone, so the line is enough.

## IR16-2 (medium): after a part, a false close stakes the least bond against the other side's margin

**Path.**

1. **The bond.** Twice the greater of the lesser margin and the counter margin the other side asked of the stater, at
   the rate (`KpfBiState.sil` 302-314; `bilateral.rs`, `bond_of`). The floor of the counter margin is review T29-7's
   correction, which rested on "the cushions are written at the match and nothing moves them"
   (`docs/DESIGN-BILATERAL-STEP2.md` 14), with T29-12's choice of the cushion asked of the stater.
2. **The part.** It scales both asks to `(n - u) / n` (`KpfBiState.sil` 386-392) and lets the stater take out all above
   its floor on what stays (the maintenance and the tolerance of what stays, or its ask scaled). The other side's
   margin is not touched; its floor falls with the leg.
3. **Review T32-5.** The same hazard after a net, rated medium and left open ("step 4's bond"): "after a set-off a
   loser's false close stakes 0.20 KAS against the pot" (`docs/DESIGN-STEP2-LEGS.md` 675, 702). After a net the tool
   says it (`bilateral_cmds.rs` 2849: "a false close stakes as little as ... against the whole pot") and withdraws the
   funder's own surplus with `--withdraw-surplus`. After a part nothing says it: not the part's text (`part_told`), not
   `statement apply`, not the other side's loop.

**Numbers** (m, `ir16_2_after_a_part_a_false_close_stakes_the_least_bond_against_the_other_sides_margin`; c).

| A's next false close, taking B's 10 KAS | A's margin | B's ask of A | Bond | Break-even catch probability |
|---|---|---|---|---|
| on the position as matched | 10 | 5 | 2 KAS | 0.833 |
| after a plain withdrawal of all above A's floor at 10 | 5.5 | 5 | 1.1 KAS | 0.901 |
| after an honest part of 9 units at 10, all above A's floor taken out | 0.55 | 0.5 | **0.2 KAS** (the least) | **0.980** |

At the engine: the part stated and applied (A is paid 9.45 KAS); A's close of what stays at 20 at its next time stakes
0.2 KAS; B's loop at the committee's 10 calls its price wrong (point 2); undisputed, it is applied and A is paid the
whole pot, 10.55 KAS, B nothing. The lie needs a price twice the truth on one unit, well within the market's limit
(`PRICE_CAP`, 10^6 KAS a unit, the testnet market's). The same follows a lied part: after section 3.4's lied part to one
unit, B's 4.74 KAS stay at a bond of 0.2.

**Proposed correction.**

1. **Say it**, as the net does: `part_told` and `statement apply` print the bond each side's false close then stakes
   against the pot; the other side's loop alarms on a counterparty's part applied.
2. **Withdraw the other side's surplus.** The other side's own loop (`--keys`) withdraws what is above its floor on what
   stays once a part of the counterparty's is applied. Its time is raised only to the part's `t0` and 2, while the
   stater states again 2,601 DAA after its part: about 2,000 DAA to land it (c). A delegate cannot (as T32-5).
3. **The lasting answer** is T32-5's: step 4's bond, a share of what a statement pays its stater beyond its margin.
   Holding the bond's floor at the ask before the cut instead would keep the stater's floor at its whole ask and take
   the use out of a part.

## IR16-3 (low): the most a lied part nets is with one base unit left

The page says a lied part is held "to the gain at that line (4.68 KAS at the most here, against a lied close's 10)"
(decision 1) and ends the 3.4 table at one unit left. The table's own rule ("the most it nets is the gain at the other
side's line less the liar's floor on what stays") goes further: the floor on one base unit is a sompi.

| Units left | A takes out | Net to the liar | Break-even |
|---|---|---|---|
| 1 unit (the table's last row) | 14.68421043 | 4.68421043 | 0.701 |
| 1 base unit | 15.26315779 | **5.26315779** | **0.725** |
| a lied close | | 10 | 0.833 |

(m, `ir16_3_the_most_a_lied_part_nets_is_with_one_base_unit_left`, the part of one base unit stated and applied at the
engine; c, the whole table.) "A cut moves a lied withdrawal toward a lied close, never past it" holds per statement.
Over two (IR16-2's last line) the liar reaches the lied close's 10 KAS at bonds of 2 and 0.2.

**Proposed correction.** Write the most (5.26, 0.725) in the table and in decision 1.

## IR16-4 (low): the stater's own offered side ends when the part is stated

The page's table (`docs/DESIGN-PORTS-LIVE.md` 709): "an offered side of either | ends when the part is applied | its note
binds the fixed part". The note's `h` is the position with both margins, the position cooldown and the OTHER side's
time written as zeros (`KpfOfferTakeBilateral.sil` 125-129; `docs/spec/forms.md`, "The note of an offered side"): the
offering side's own time is in it. The stater's time is written into the position its statement binds, and every end
gives that position back, so the stater's own offer ends when the part is stated, whatever becomes of it, as its ticket
does. As for every statement since step 3; only the table is wrong.

**Proposed correction.** Two rows: the stater's own offer as its ticket, the other side's when the part is applied.

## IR16-5 (low): the tool's default amount below the least payment is refused

`state_cmd`'s part arm asks `max - leave` where no `--amount` is said (`bilateral_cmds.rs` 1913). Where the most above
the floor on what stays is between nothing and 0.1 KAS, the model refuses it: "a withdrawal below the least payment (a
part may withdraw nothing)". Numbers (m, `ir16_5_the_tools_default_amount_below_the_least_is_refused_where_nothing_is_taken`;
c): A cuts 4 of 10 at 9.31, its due 3.1 KAS, its floor on 6 units 3.0723: the most is 0.0277 KAS, refused; the same part
with `--amount 0` is made.

**Proposed correction.** Below the least payment the default takes nothing out and says so.

## IR16-6 (low): what the tests do not show

- No part of side B (P1's tests are all side A's). This review adds one at the floor: RIGHT, and WRONG a sompi past it
  (Checked 1).
- No part of a side below its line (IR16-1), and nothing of the bond after a part (IR16-2).
- `the_loop_applies_a_part_and_disputes_a_lied_one` asserts the loop's printed verdict ("WRONG: ... (point 2)"), which
  the loop prints before it weighs `--bond-max`, a stop and the last time (`bwatch.rs` 1945-1962); that it disputes is
  not asserted.
- `a_lied_part_nets_toward_a_lied_close_never_past_it` is the model's and stops at one unit (IR16-3).
- `a_part_of_no_one_leg_is_refused`: the fee leg is refused by the model alone; that `KpfBiState` refuses it (no form of
  201 bytes has the root of a leg of 129) is by reading, though the test's comment says both.
- `sizes_and_stacks_p1` bounds the stacks by 230; the 122 and 120 the page gives are printed, not pinned.
- The Indexer's test rebuilds a part that takes something out; a part of one entry is rebuilt by the same `after_of`
  (Checked 6), not run through `registry sync`.

---

## Checked, no finding

1. **The floor on what stays, both sides** (m: P1's `every_line_of_the_end_a_sompi_off_is_refused` for A;
   `ir16_checked_a_part_by_side_b_at_its_floor` for B). B short, at 9.80: its due 12 KAS, its floor on 6 units 3.234
   (above A's ask scaled, 3): 8.766 KAS answered RIGHT, a sompi more WRONG, the model agreeing, the other verdict
   refused each time. The script's `w` is `quoteAt`'s formula of the row answer, and the price is held to the leg's
   limit in both script and model.
2. **What a part writes.** Every line is held by `KpfBiState` (P1's twenty forgeries). The cut chain
   `blake2b(32 zero bytes + leg[0..85] + (n - u) + leg[93..103] + price)` is the row answer's second chain with the
   units cut (`KpfStmtAnswerRow` 343-346). The leg shown in the form (201 bytes) is the position's one leg by the root's
   hash, and the row's leg by the row's first chain, so both are the same. `0 < u < n` and the form of 201 bytes are
   `require`d where `u != 0` (`KpfBiState.sil` 379-382), so the answer's `require`s (268-271) never keep a wrong
   statement from being answered.
3. **The layout and every other answer.** `KpfBiState` holds `said[16..24]` to nothing for a withdrawal (352); the row
   answers read 24..116 only at `i == skip` (`KpfStmtAnswerRow` 265-288; `KpfBiAnswerRowHoldingFee` 251), and `i >= 1`.
   `KpfBiAnswerPrice` reads rows from 116 and is given the 32-byte root (the builder computes it from the leg).
   `KpfStmtVoid` and `KpfStmtApply` read no `said`; `KpfStmtApply` applies one entry or two. `KpfBiAnswerClose` asks
   kind 3 or 4. The form of 201 bytes is taken for every kind, as one more proof of the fixed part, and nothing reads
   `form` past the terms but the part (the exit reads `G_AT`, 19). The Indexer reads no `form`. The bytes 24..108 of a
   part are free beyond their push bytes; `PosWithdraw::read` returns them and `said()` writes them back unchanged.
4. **The scaling.** `ceil(c (n - u) / n)` exactly below 2^31 units. Above, with `k = n / 2^31 + 1`, `nk = n / k >= 2^30`
   and `mk <= nk`, the products stay below 2^62, the result is at or above the exact ceiling and at most `c`, and its
   excess is below `c (k / n) 2 <= c / 2^29` (c) even where `n - u < k` (then `mk = 1`): the bound P1's random test
   asserts. In the asker's favour; a leg passes 2^31 only through `KpfBiNet`, whose bound `n / sc <= MARGIN_MAX / pm - 1`
   holds for what stays. Six parts in a row of both sides keep the pot, each ask within a sompi a part of the exact share
   (m, `ir16_checked_many_parts_keep_the_pot_and_the_asks_near_the_exact_share`). Units stay whole.
5. **The other side's line on the whole leg** (decision 1) is checked exactly as a withdrawal's (331-343): RIGHT at 10.52,
   WRONG at 10.53 (m, P1). It keeps a lied part below a lied close per statement (IR16-3).
6. **The position after, one reader.** `after_of` is `took_at` with the cut, used by `statement apply`, the loop and the
   Indexer (`bwatch.rs` 3649). Of a part that takes nothing out, the outputs are the one entry (P1's edges at the engine).
7. **Tickets and the loop.** A ticket binds the fixed part and its side's time (`KpfBiState.sil` 243). The stater's dies
   at the statement (its time written); the other side's lives through a part answered wrong, voided or lapsed (the
   position given back as bound) and dies at the apply (its time raised, the fixed part changed): as the page says. The
   loop keeps the other side's ticket while the part stands (review IR14-3: it fits the position the statement binds),
   spends it when the part is applied, and places a new one, a placement rather than a renewal because `renewal_id` is
   of the fixed part. Each part costs the stater about 0.02 KAS and is once per 2,601 DAA of its time; the victim's
   placement is one transaction: no amplification. Review IR12-6's concern stays at a statement's cost, once per 2,601
   DAA of the stater's time; what is new is that the stater needs no margin (IR16-1).
8. **The job close-both** matches partials to the position's hash (`bwatch.rs` 3189-3240): a part makes every partial
   of the position before it dead. Nothing more.
9. **Merges, nets, hand-overs after a part.** A part writes the stater's time odd and raises the other side's by 2,
   parity kept: a merge or net by nobody, or by the stater's key alone, is refused after it, by the other side's key
   alone taken, as after any withdrawal. A hand-over of the stater's side waits for its time. Merges and nets read the
   asks as written; no script reads the prices promised.
10. **A liquidation or a close after a part** reads the cut leg by the root as any position's (m: P1's close after a
    part; IR16-1's close of what stays; the liquidation refused there by the line on one unit).
11. **Rounding and conservation.** Margins move only by the row's gain and the amount; the pot less the amount is held
    by the position (P1's "nothing left over"; Checked 4's pot kept). The gain of the cut units is each floor's
    difference, telescoping exactly (P1).
12. **Races.** A part is a statement: while it stands nothing else is stated on the position; a liquidation and a part
    of one grid time race and the first to land stands. IR16-1 is the case where this matters.
13. **The +9 bytes of the answer** (`if (skip != 0) { u = 0; }`, `KpfBiAnswerWithdraw.sil` 262). Without it, a statement
    naming a leg (B's units there are the leg's, `-n` for A long) would meet `require(u > 0)` and could not be answered
    WRONG at point 0. `KpfBiState` already refuses a withdrawal that names a leg (352) and is the only script that
    writes a kind-2 statement on a position of 183 bytes, so it guards nothing reachable now. Right to keep: the model's
    `cut()` does the same.
14. **Principles.** A part is one rule for either side, the side's own act, paying no role: the apply is anyone's, the
    bond the stater's own and returned.

## The founder's six decisions

1. **The other side's line on the whole leg.** Agree: it is what keeps a lied part below a lied close, though the most is
   5.26 KAS here, not 4.68 (IR16-3). Add its mirror: the stater not below its own line on the whole leg (IR16-1).
2. **The counter margins above 2^31 units through `k`.** Agree. The excess is below a part in 2^29 of the margin in every
   case, in the asker's favour, and reachable only through a net (Checked 4).
3. **A side's own part ends its own ticket even where it does not stand.** Agree: it is every statement's rule, and while
   the part stands the ticket could not fire anyway. The table should say the same of the stater's own offer (IR16-4).
4. **The prices promised kept.** Agree while no script reads them. The tool still shows them to a newcomer of an offered
   side without "read by no script" (`bilateral_cmds.rs`, `show_offered`, 3389-3393); after a withdrawal or a part they
   are of the entry the match wrote. Say so there, as `kpf show` does.
5. **Fee legs with P2's fee step; several legs on evidence.** Agree.
6. **The bond of a part is a withdrawal's, on the margins before the cut.** Agree for the part's own statement: its lie
   is bounded by the whole leg. The bond after the part is IR16-2.

## Usability, said plainly

- A side whose counterparty cuts its position keeps its whole margin in a smaller position, and nothing tells it that a
  false close of the counterparty's now stakes 0.2 KAS against it until it withdraws (IR16-2).
- A side near its line can cut itself out of its liquidation by hand (IR16-1); its counterparty's loop sees a right
  statement and does nothing.
- `position exit --units N` with no amount refuses where less than 0.1 KAS is above the floor: give `--amount 0`
  (IR16-5).

## Tests added

- `crates/kpf-protocol/tests/auditIR16_part.rs` (6 tests, engine and model; the world and helpers of `auditP1_part.rs`
  copied):
  - `ir16_1_a_side_below_its_line_cuts_itself_out_of_its_liquidation` (IR16-1, AS BUILT)
  - `ir16_2_after_a_part_a_false_close_stakes_the_least_bond_against_the_other_sides_margin` (IR16-2, AS BUILT)
  - `ir16_3_the_most_a_lied_part_nets_is_with_one_base_unit_left` (IR16-3, AS BUILT)
  - `ir16_5_the_tools_default_amount_below_the_least_is_refused_where_nothing_is_taken` (IR16-5, AS BUILT)
  - `ir16_checked_a_part_by_side_b_at_its_floor` (Checked 1)
  - `ir16_checked_many_parts_keep_the_pot_and_the_asks_near_the_exact_share` (Checked 4)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR16_part`: 6 passed.
- Run again: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditP1_part`: 9 passed;
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_cli`: 4 passed.
- A test that shows a defect passes by asserting the behaviour as built, and says "AS BUILT" where it does. A `[[test]]`
  entry added to `crates/kpf-protocol/Cargo.toml`. No script, model, builder, tool code or existing test changed.
