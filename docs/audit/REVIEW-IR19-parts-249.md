# Review IR19: parts on the 249 form (P2), as built (8 December 2026)

**Scope.** `b44f181..a55cdca` (branch `par/parts2`, merged at `293b0cf`): `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`,
`KpfBiApplyWithdrawBehind` and `KpfResSettleBilateral` (their sources, the rebuilt artifacts, manifest and pins); the model
and builders (`either.rs`: `Marked::cut`, `part_refusal`, `mark_next_cut`, `parted_by`, `mark_max_cut`, `mark_line`,
`mark_floor`, `mark_outs`, `mark_end_right`, `part_piece`, `piece_out`, `mark_test_cut`, `mark_settle_cut`,
`mark_applied`, `mark_applied_both`; `either_build.rs`: `part_behind`, `state_behind_note`, `answer_withdraw_behind`);
the tool (`position exit --units`, `position withdraw --cut`, `position mark --cut`, `--settle-script`, `statement
apply`); the loop (its judge, the 249 form's `parts` record in `bwatch.rs`, `part_surplus` in `bwatch_either.rs`) and the
Indexer's reader; the tests `auditP2_part_behind.rs` and `parts_behind_cli.rs`; and `docs/DESIGN-PORTS-LIVE.md` 3.3 to
3.6 and "As built, parts on the 249 form (P2)" with its six decisions. Also read: that page's "As built, parts on the 183
form (P1)" and "As built, the corrections of review IR16"; `docs/DESIGN-MARK-LIVE.md` steps 1 to 3 and the corrections
of reviews IR15 and IR17; reviews IR15, IR16 and IR17; `KpfBiAnswerCloseBehind`, `KpfResApplyLeftBilateral`,
`KpfResWithdrawBilateral` and `KpfBiState`'s time rule. Nothing sent to a node. No script, model, builder, tool code or
existing test changed. `docs/PRINCIPLES.md` holds over this page.

Marks: **(m)** measured by the test named; **(c)** computed here with `node`; **(e)** estimated. The book is the page's:
A long 10 at 10, a scale of 10^8, the maintenance 5 %, the tolerance 0.5 %, the bond rate 10 %, the dispute period 600
DAA and the max delay 100, so a side states again 2,601 DAA after its own statement. R or W is the reserve behind B where
A is in the position; RA and RB the two reserves where both sides are behind; u of n units are cut.

**What holds.** The part's arithmetic is what the page says, in both scripts and in the model. The piece leaves every
reserve behind as a payer takes a leg out: the row's units and gross less exactly u, its entries less the piece's
notional rounded down, `F` less the piece's floor rounded down, the basis less that notional (a short's rounded up) and
the piece's fee bound; so `F`, the entries and the basis read high, never low, and `held - owed >= F` after every part
(the apply's `free`, the companion's `require`). The engine writes each reserve as the model does also where the piece's
notional rounds, which no test before this one ran (IR19-4). The paying reserve's test with the leg at n - u (decision 2)
lets a part apply where a mark is given back, but never where a close of the leg at the same price would not be paid
whole (6,000 random books, none). The companion and the apply never disagree with a cut, whichever reserve is shown,
whatever an applier writes. A lied part takes the lie's move on the cut units and no more, at the engine in cells (b) and
(c) (decision 4). The deepest stacks over 30 paths of a part are the pins, 118, 113, 185 and 153 of 244.

The findings are around the part rather than in it: P2 opened, for closes and liquidations, a form of the statement that
writes a note no payer takes; and the loop's withdrawal of what a part freed, which P2 brought to this form, spends the
withdrawing side's own time, so that a counterparty parting in steps keeps the side's own loop locking it out of its
close and its ticket.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR19-1 | medium | engine | P2 replaced `KpfBiStateBehind`'s `require(form.length == 122)` by "the root, or the one leg whose chain it is" for every kind. A close or a liquidation shown the terms and the leg is taken, and its note is written with `form.slice(90, 122)`, the leg's first 32 bytes, for its root. No payer takes that note. Its end is WRONG and the loop's judge disputes it; undisputed, the payee is never paid, and the reserve keeps the leg's row, its floor and its keep for good (B's close at 12: A's 20 KAS never paid; R's keep 9,999,900 KAS, a short at the market's limit, so its owner never withdraws again) |
| IR19-2 | medium | engine, reading | The loop's withdrawal of what a part freed (review IR16-2; on this form by P2, job settle on by default) is a mark of the side's own: it writes the side's own time `t0 + 2,601`, before which neither the side's close nor its exit ticket is taken. The counterparty states again about 700 DAA earlier each time; parting in steps that each free at least 0.1 KAS of the side's margin, it keeps the side's own loop taking the first grid time at which the side could close: up to 300 steps, about 22 hours at 10 DAA a second, for about 11 KAS, while the side's stop cannot fire and the counterparty gains what the stop would have saved. The same job runs on the 183 form |
| IR19-3 | low | engine | A part asks no least gain, so a side behind may now part one base unit at the entry's price, with nothing moved, at will: once per 2,601 DAA, each holding the position about 600 DAA (23 % of the time) and ending the other side's ticket and offers, for 0.0359 KAS a round (11.9 KAS a day). Before P2 a side behind's mark needed a gain of at least the least. The page does not say it |
| IR19-4 | low | engine | The engine tests cut and price in round numbers, where every piece's notional is whole sompi; the page's "every reserve ends with no row, basis or floor" holds of them. With numbers that round, the engine writes what the model writes, but a short's reserve ends with 2 sompi of basis, which its owner then never withdraws (high, never low) |
| IR19-5 | low | reading | The tests: the random books run the model alone and do not ask the move of the other rows; no engine run of a piece that rounds; the loop's dispute of a lied part asserts the verdict, not the dispute sent; no close with the leg for a form; no withdrawer's own time after IR16-2's withdrawal; decision 4's numbers computed, not run. This review adds them |

---

## IR19-1 (medium): a close or a liquidation shown the leg writes a note no payer takes

**Path.**

1. **The statement.** Before P2, `KpfBiStateBehind` asked `require(form.length == 122)` and closed the fixed part with
   `form.slice(90, 122)`, the root (`b44f181`, `KpfBiStateBehind.sil` 157-158). P2 takes the root, or, where the form is
   of another length, the chain of the leg it shows (`KpfBiStateBehind.sil` 169-172), for every kind; `require(fl != 122)`
   is asked only of a part (378). The note of a close or a liquidation is still written with `p33(byte[32](form.slice(90,
   122)))` for its root (404). Of a form of 201 bytes (219 with a fee), bytes 90..122 are the leg's first 32: the push of
   its market and 31 bytes of the market's id.
2. **The end.** `KpfBiAnswerCloseBehind` takes the root as 32 bytes (159, 165) and rebuilds the note with it (338, 370),
   so the statement is answered WRONG and RIGHT is refused (m).
3. **The judge.** The loop's reader takes the outputs from the statement's arguments and not its form
   (`bwatch_either.rs` 111-134), so it knows the statement, and `wrong_point_at` (`either.rs` 1613) finds its point 0 (m).
   A watched position's loop disputes it.
4. **The note.** A payer chains the leg it is shown (`KpfResApplyLeftBilateral.sil` 135-145: `blake2b(32 zero bytes +
   leg)`), or, shown 32 bytes, takes a claim of side 0. Nothing chains to the leg's first 32 bytes, so no payer takes the
   note: the model's `apply_fees` refuses it (`either.rs` 1089) and `KpfResApplyLeftBilateral` refuses it at the engine
   (m). The reserve's row of the leg, its floor and its keep stay for good; the position has ended.

**Who can state it.** Any statement of kind 3 or 4 of a position of one leg: a side's own close, its liquidation of the
other side, an Executor through the side's exit note, a stranger's close of a called reserve's side. The stater gains
nothing; the payee is never paid, and the reserve behind keeps backing a leg no position holds.

**Numbers** (m, `auditIR19_part_behind.rs`, `ir19_1_a_close_with_its_leg_for_a_form_writes_a_note_no_payer_takes`). A
long 10 at 10 in the position with 10 KAS, B short behind R (100 KAS). At the true 12, B lost 20; B's own close asks R
for A's 20.

| B's close at 12 | `KpfBiStateBehind` | Its end | Undisputed |
|---|---|---|---|
| its note with the root, the form of 122 bytes (as the builder writes it) | taken | RIGHT | R pays A 20 |
| the note with the leg's first 32 bytes, the form of 122 bytes | refused | | |
| the same note, the form of 201 bytes (the terms and the leg) | **taken** | WRONG (the loop's point 0; RIGHT refused) | applied: A is paid its margin, 10 KAS, at once; the note asking R 20 for A holds 1 KAS and is taken by no payer |

After it, R keeps its row of 10 units, its floor of 5 KAS and a keep of 999,990,000,000,000 sompi (9,999,900 KAS: a
short at a market whose limit is the price cap), so R's owner never withdraws from it again. The other way round (read
from the same lines, not run), A's own close at a loss written so keeps A's loss in the dead note: R never receives it
and is locked the same, at no cost to A beyond its loss and the bond at risk.

**Proposed correction.** In `KpfBiStateBehind`, ask the form of 122 bytes of every statement but a part: `require(fl ==
122)` in the branch of kinds 3 and 4 (a few bytes, no item of stack, e), or `require(fl == 122 || kind == 2)` at the form.
The model refuses the same (`state_refusal`); the builders already show the root there. This review's test turns to
"refused".

## IR19-2 (medium): the loop's withdrawal of what a part freed spends the side's own time

**Path.**

1. **The job.** Where the counterparty behind its reserve parts and the side is in the position, the side's own loop
   (job settle, on by default where it holds the key) withdraws what the part freed of its margin once the part is
   applied: `part_surplus` (`bwatch_either.rs` 1603-1660) waits only until the newest reading is at or after the side's
   own time (1625) and then states `position withdraw --amount`, a mark of the side's own key.
2. **The time.** A statement by a side's own key writes its time `t0 + 2 (maxDelay + 2 disputePeriod) + 1`, 2,601 DAA on
   (`KpfBiStateBehind.sil` 301-304), and raises the other side's by 2 (357-362). Every statement for a side, its own close
   and a close through its exit note alike, asks `t0 >=` that side's time (215). The exit note binds the side's time, so
   the ticket the loop places again binds the new one.
3. **The steps.** The counterparty's own time is written at its part, before the side's withdrawal is stated; so it is
   always about 700 DAA ahead (the part's apply, then the withdrawal at the next grid time). Each part that frees at
   least 0.1 KAS of the side's margin (`part_surplus`, 1614: below that nothing is withdrawn) brings another withdrawal,
   stated at the first grid time at which the side's time has come: the very grid time at which the side's close or its
   ticket could first be stated again.

**Numbers** (m, `ir19_2_the_loops_withdrawal_after_a_part_spends_the_sides_own_time`; A long 10 at 10 in the position with
30 KAS, B short behind W of 100 KAS, the market at 10):

| DAA | What | A's time | B's time |
|---|---|---|---|
| 6,500 | B parts one unit (nothing moves) | 6,502 | 9,101 |
| 7,110 | the part applied | | |
| 7,200 | A's loop withdraws what it freed, 3 KAS (a mark) | 9,801 | 9,103 |
| 9,200 | B parts again; A's own close (of the position before this part) at 9,200 is refused, at 9,800 refused, at 9,900 taken | 9,803 | 11,801 |
| 9,900 | A's loop withdraws again, at the first reading at or after A's time | 12,501 | |

At the command line the page's own test shows the same order (`parts_behind_cli.rs`,
`the_loop_applies_disputes_and_withdraws_what_a_part_freed`): A's withdrawal at 31,700 while B may state again from
33,601; A's own time after it is 34,301 (c).

**What it costs and gains** (c). Each step must free 0.1 KAS: with A's 30 KAS on 10 units, steps of 1/300 of the leg,
300 steps of about 2,700 DAA, 810,000 DAA (22.5 hours at 10 DAA a second). B pays its statement (0.012132 KAS, m), the
apply (0.017728 KAS, m) and three copies' 0.002 each, 0.0359 KAS a step, 10.8 KAS in all, and cuts its leg at the true
price, which costs it nothing. Meanwhile A's stop cannot fire but at a grid time its own loop also takes, and A cannot
close but by racing its own loop; B, A's counterparty, gains what A loses beyond its stop. A delegate's loop (no key)
says the amount as an alarm and withdraws nothing, so its side is not locked out. A side behind has nothing to withdraw.

**The same on the 183 form.** IR16's job there waits for the side's time the same way (`bwatch.rs` 2915) and its
withdrawal writes the stater's time (`KpfBiState.sil` 227, 324). Not measured here.

**Proposed correction.** At the tool, now: the job does not withdraw by itself where the side holds an exit ticket or an
offered side, and says the amount and the risk instead; and it never takes the grid time at which the side's own time
first comes (it states at the next one), so that a close or a ticket of the side's goes first. For the founder to weigh:
(b) a side's own close, and a close through its exit note, need not wait for the side's own time (the time bounds how
often a side ends the other's tickets; a close ends the position and is not repeated), a change of `KpfBiStateBehind` and
`KpfBiState`; or (c) the bond floored by the other side's margin (IR16's question 3), so that nothing need be withdrawn.

## IR19-3 (low): a side behind parts at will, with no gain

`KpfBiAnswerWithdrawBehind` asks the least gain only of a mark that takes nothing out and cuts nothing (311). A side
behind always takes nothing out and is never liquidated, so any part of its own at the true price is RIGHT, whatever has
moved. Before P2, a side behind's mark needed a gain of at least the least (0.2 KAS, or the tolerance of the notional).

**Numbers** (m, `ir19_3_a_side_behind_parts_a_base_unit_with_no_gain_at_will`; A long 10 at 10 in the position with 30
KAS, B short behind W, the market at 10). B's plain mark at 10 is refused by the model; its part of one base unit at 10 is
stated, answered RIGHT, and applied: the leg goes on less a base unit, nothing moves, A's time is raised and the fixed
part changes, so A's exit note and any offer bound to the position fit no more. B may state again from 9,101. Each round
holds the position from the statement's landing to its apply, about 600 DAA of 2,601 (23 %), and costs B 0.0359 KAS (c:
332 rounds a day at 10 DAA a second, 11.9 KAS a day). A's loop places its ticket again each time.

**What it is.** The class `docs/DESIGN-EXIT-ONE.md` 2.2 (D) accepts ("at the cost of a statement and its bond, once per
2,601 DAA"), which a side in the position could already reach by a withdrawal of 0.1 KAS above its floor; P2 extends it to
a side behind, with no gain needed. With IR19-2 it is the step that sets the other side's loop withdrawing.

**Proposed correction.** Say it: in "Which tickets end, and why" and in 3.4. Nothing else is needed once IR19-2 is
corrected.

## IR19-4 (low): numbers that round leave a sompi of basis

The telescoping tests (`auditP2_part_behind.rs`, `cell_*`) cut 4 or 5 units at 12, 8 or 7, and `the_cuts_edges` one base
unit at 12: every piece's notional there is whole sompi, so the short's rounding up (`KpfBiApplyWithdrawBehind.sil`
325, `KpfResSettleBilateral.sil` 232) never ran at the engine. The page says of them that "every reserve ends with no row,
basis or floor".

**Numbers** (m, `ir19_4_numbers_that_round_leave_a_sompi_of_basis`): 10 units and 7 base units entered at 10.00000003,
4 units and 3 base units cut at 12.00000007, closed at 13.00000011; in cell (a) either way round and in cell (c) with a
fee the short pays (49.97 basis points a day, ten days and five ticks on). The engine takes each reserve as the model
writes it (the short's piece rounded up into its basis). After the close every row is empty and every floor nothing; the
long reserves end with no basis, the short ones with 2 sompi (one for the piece, one for the rest's close), which their
owners never withdraw (`KpfResWithdrawBilateral` keeps the basis). High, never low, as the payers are built.

**Proposed correction.** Say "with no row or floor, and a basis high by a sompi a piece of a short, never low". Clearing
the basis where the ledger's gross is nothing, as the payers clear `F`, is a change of the payers, not needed.

## IR19-5 (low): what the tests do not show

- `random_books_keep_their_floors` runs the model against itself (6,000 books); the engine is not in it, and it does not
  ask the paying reserve's test of the other rows or compare the part with a close.
- No engine test cuts or prices so that the piece's notional rounds (IR19-4).
- `the_loop_applies_disputes_and_withdraws_what_a_part_freed` asserts that B's loop judges a lied part WRONG at point 2,
  not that the dispute is written (IR16-6 asked it of the 183 form, where it is).
- No test states a close or a liquidation with the leg for a form (IR19-1), the withdrawer's own time after IR16-2's
  withdrawal (IR19-2), or a side behind's part with no gain (IR19-3).
- Decision 4's numbers for cells (b) and (c) are computed, not run.

**Proposed correction.** Keep this review's tests beside the page's: the companion's 64 outputs with a cut, the stacks
over 30 paths, decision 4 at the engine, and decision 2 against a close on random books (Checked 1 to 4).

---

## Checked, no finding

1. **The piece in each reserve.** The apply (`KpfBiApplyWithdrawBehind.sil` 296-330) and the companion
   (`KpfResSettleBilateral.sil` 204-237) take the same piece by the same lines, each with its own side: the row's net by
   u (a long's down, a short's up), its gross by u, its entries by the piece's notional at the new entry rounded down
   (then the mark's move, not below nothing), the ledger's gross by u, the basis by that notional (a long's down, a
   short's rounded up) and the piece's fee bound where that reserve pays the fee, and `F` by the piece's floor rounded
   down and the bound, not below nothing, before the free coins are counted. The remaining leg's floor, bound and entries
   read high by the roundings (a sompi, or 30 sompi of bound, at the most), never low. `held - owed >= F` after it: the
   apply's `free >= 0` (331-332) and the companion's `require` (238). The engine writes what the model writes in round
   numbers (`every_line_a_sompi_off_is_refused`) and in numbers that round (IR19-4). No coin is stranded in a row: the
   units are exact.
2. **Decision 2 against a close** (m, `ir19_checked_a_part_is_paid_only_where_a_close_of_the_leg_is_paid_whole`). On
   6,000 random books (a leg of random size and entry, a fee or none either side paying it up to 200 days, up to three
   other rows of other markets on either side): where the reserve pays, 2,249 parts and 2,201 marks applied, 48 parts
   where the mark is given back; in none of them is the close's note of the same leg asking the same whole gain, applied
   to the same reserve by the payers' arithmetic, paid less than whole. From the code: the part's free coins are a
   close's less the floor of what stays, its other rows are both sides' where a close counts the leg's side and credits
   their floors, and its move is the close's ask, less the leg's floor only beyond it (IR15-1). So repeated parts drain no
   more than closes of the same pieces would, and each leaves the reserve its floors and the same move free for its
   other rows.
3. **Decision 4 at the engine** (m, `ir19_checked_a_lied_part_takes_the_lie_on_the_cut_units_and_no_more`). Cell (c): A
   lies at 13 where the truth is 10, its part applied undisputed (its bond 6 KAS), RA's owner withdrawing at once all RA
   lets go, B closing what stays at 10; against the same at the truth:

   | Cut | Withdrawn at once, more than at the truth | Kept in the end | Break-even |
   |---|---|---|---|
   | 5 of 10 | 15 | 15 | 0.714 |
   | 9 of 10 | 27 | 27 | 0.818 |
   | all but a base unit | 29.99999997 | 29.99999997 | 0.833 less a hair |
   | A's lied close at 13 | | 30 | 0.833 |

   Cell (b): B's part of 9 at the lowest price its end allows (A at its line on the whole leg, 9.42408377), its bond 1
   KAS: W ends 5.18324607 KAS more than at the truth, exactly the lie on the 9 cut units, where B's lied close at 9 takes
   A's whole 10 at the same bond. The page's numbers hold to the sompi. Each flow also brings the side's least back into
   its reserve less a note's least (0.8 KAS), the same at the truth.
4. **The companion with a cut** (m, `ir19_checked_the_companion_and_the_apply_never_disagree_with_a_cut`). Review IR17's
   attacks again with a cut, in four books (A parts up and RB pays; B parts down and RA pays; a fee the long pays; A, which
   lost, parts and its own RA pays), each where the paying reserve pays and where it does not, each shown as the builder
   shows them and the other way round: of 64 outputs an applier could write (the part's position, a plain mark's
   position, given back, as bound; each reserve with the piece out, applied as a plain mark with the piece left in, as it
   was, a sompi more), exactly the one the paying reserve's test says is taken the builder's way and none the other way.
   On a fee leg: the reserves' inputs swapped taken with the same outputs, the outputs reordered refused, the apply's `t`
   elsewhere refused at the apply, the companion's `j` at the paying reserve refused at the companion alone. A part with a
   whole gain of nothing (A at the entry, no fee), which the model now states because a part asks no least gain: either
   reserve may be shown as the payer, each is written the same state either way, no coin moves.
5. **The stater's line on a plain mark (decision 3).** It refuses only the corner the page names: a side in the position
   whose fee nets a large gain by the price, and which stands below its line. That side is the other side's to liquidate
   (duty 6), may close itself (its own close is taken below its maintenance and the tolerance, paying the liquidation fee:
   `KpfBiAnswerCloseBehind.sil` 262-293), or may add to its margin and then mark. Where the reserve behind pays a fee to a
   side below its line, the settle job's mark is refused by the model and said as an alarm with when to close
   (`bwatch_either.rs` 1551); the fee is settled at the close or the liquidation. A fee goes uncounted only beyond 1,000
   days with nobody acting. Nothing is stranded.
6. **Stacks and bytes** (m, `ir19_checked_stacks_on_every_path_of_a_part`). Thirty paths: cell (a) either way round (no
   fee, each side paying a fee, a payment out, a part at a loss, given back), cell (b) (a gain and a loss, each side
   paying a fee, given back), cell (c) (each stater, each fee, given back, a side that lost, IR15's fee beyond the floor
   with another row counted, so the companion of side 2 with a fee), the grid step's give-back, and ends answered: 23
   applied, 7 given back; the deepest stacks 118, 113, 185 and 153 of 244, the pins, 45 and 77 left of the budget of
   230. Bytes 3,994, 3,139, 6,115 and 2,672, as pinned; a part's statement 0.012132 KAS and its apply of one reserve
   0.017728 KAS at the relay floor (m).
7. **Exit tickets and offered sides.** A part is a mark: the stater's own time is written at the statement (its ticket
   and offered side end then, whatever becomes of the part), the other side's is raised and the fixed part changes at the
   apply (its ticket and offered side end then); given back, only the stater's time is written again, so the other
   side's survive. P1's table holds on this form.
8. **Liquidations and races.** A part's statement holds the position as a mark's does; a liquidation is only of a side in
   the position by the other's key (`KpfBiStateBehind.sil` 211-214). The stater in the position is held to its own line on
   the whole leg (IR16-1), the other side in the position to its line on the whole leg where the side behind parts. After a
   part that takes out all above the floor on what stays, the side is 1 % of the notional above its line, as after a
   plain withdrawal.
9. **`P_PRICE`.** A part's disputed price lapses, or is answered late and stands from its landing, as a mark's.
10. **Close by both, nets, merges.** The position after a part is a position of one leg of this form with a chain of its
    own and its count unchanged; every later end reads it as any one-leg position.
11. **Libraries written before.** P2 changed the bytes of four scripts; by IR17-2's rule a library of `b44f181`'s bytes is
    operated by the tool of those bytes. No such library was written on a node (no node was used). The page's "library
    written before: all 124" pin is today's bytes under fewer names, as IR17-2 said of such pins.
12. **The loop and the Indexer.** The reader rebuilds a part's position after and each reserve after from any object spent
    (`mark_next_cut`, `mark_test_cut`, `mark_settle_cut`); the 249 `parts` record (`bwatch.rs` 1933-1950) is kept only
    where the stater is behind and the other side is a watched key in the position, and dropped when given back (its
    `until`).
13. **Principles.** One rule in every cell; the piece leaves each reserve as a payer takes a leg; nobody is paid for a
    role.

## The founder's six decisions

1. **A side behind that lost may part.** Agree. A side behind must reduce its leg at a loss as it closes at one; at the
   true price the part is RIGHT. A lie of a loss into a colluder's reserve stakes the position's own bound, review IR17-1's
   class, and with a cut the colluder's reserve may withdraw u/n of it at once (Checked 3): still never past the same
   pair's lied close at the same bond.
2. **The paying reserve's test with the leg at n - u.** Agree. A part lies between a mark and a close: paid where a mark
   is given back, never where a close of the leg would not be paid whole (Checked 2).
3. **The stater's own line for a plain mark too.** Agree. It refuses only a side the other may liquidate, which can close
   or add; the settle job alarms (Checked 5).
4. **A side behind's lied part frees the lie's move on the cut units.** Agree, now at the engine (Checked 3): 15, 27 and
   29.99999997 KAS in cell (c), 5.18324607 in cell (b), each never past the same stater's lied close.
5. **The other side's withdrawal of what a part freed is a mark of its own, job settle on by default.** Agree that it
   brings the break-even back; not as built. The withdrawal spends the side's own time, and a counterparty parting in
   steps keeps the side's own loop locking it out of its close and its ticket (IR19-2). Take the tool's correction now,
   and weigh (b) or (c).
6. **Bytes.** Agree: +2,058 over the four scripts, no note of kind 33, the stacks at the pins over every path (Checked 6).

## Usability, said plainly

- If you hold an exit ticket on a position with a counterparty behind its reserve, the loop's job settle may withdraw,
  after each of the counterparty's parts, what the part freed of your margin; until 2,601 DAA after that withdrawal you
  cannot close and your ticket cannot fire (IR19-2). Run the loop without job settle on such a position until this is
  corrected, and withdraw by hand when you choose.
- A counterparty behind its reserve may part a base unit at any time it may state, which ends your ticket and holds the
  position about a minute each time (IR19-3); your loop places the ticket again.

## Tests added

- `crates/kpf-protocol/tests/auditIR19_part_behind.rs` (8 tests at the engine and in the model; the world and steps of
  `auditP2_part_behind.rs` copied):
  - `ir19_1_a_close_with_its_leg_for_a_form_writes_a_note_no_payer_takes` (IR19-1, AS BUILT)
  - `ir19_2_the_loops_withdrawal_after_a_part_spends_the_sides_own_time` (IR19-2, AS BUILT)
  - `ir19_3_a_side_behind_parts_a_base_unit_with_no_gain_at_will` (IR19-3, AS BUILT)
  - `ir19_4_numbers_that_round_leave_a_sompi_of_basis` (IR19-4, AS BUILT)
  - `ir19_checked_the_companion_and_the_apply_never_disagree_with_a_cut` (Checked 4)
  - `ir19_checked_stacks_on_every_path_of_a_part` (Checked 6)
  - `ir19_checked_a_lied_part_takes_the_lie_on_the_cut_units_and_no_more` (Checked 3)
  - `ir19_checked_a_part_is_paid_only_where_a_close_of_the_leg_is_paid_whole` (Checked 2)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR19_part_behind`: 8 passed.
- Run again, unchanged: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditP2_part_behind`: 12 passed.
- A test that shows a defect passes by asserting the behaviour as built, and says "AS BUILT" where it does. A `[[test]]`
  entry added to the crate's `Cargo.toml`. No command-line test was needed: IR19-2's loop order is the page's own
  `parts_behind_cli.rs` numbers with the script's time rule. No script, model, builder, tool code or existing test
  changed.
