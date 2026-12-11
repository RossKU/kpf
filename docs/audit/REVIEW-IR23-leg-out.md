# Review IR23: the leg out, adversarially (11 December 2026)

**Scope.** Build OUT, commits `b83b5a5..256cc2f` on `par/legout` (the merge of main, `5edbb43`, touches only the help text
and an unrelated command): a withdrawal (kind 2) whose `said` 16..24 names leg k takes that leg out whole, the position
going on with its other legs. Read: `docs/DESIGN-LEG-OUT.md` (whole, "As built" first), `docs/PRINCIPLES.md`; the five
scripts changed, whole (`KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiStateLegsBehind`, `KpfBiAnswerWithdrawBehind`,
`KpfBiApplyWithdrawLegsBehind`), and those they lean on where a sequence needed it (`KpfStmtAnswerRow`,
`KpfBiAnswerRowHoldingFee`, `KpfBiAnswerClose`, `KpfStmtDisputePoint`, `KpfResTakeLeg`, `KpfResWithdrawBilateral`,
`KpfResApplyLeftBilateral`, `KpfResSettleBilateral`, `KpfBiApplyWithdrawBehind`, `KpfBiNetBehind`); the model
(`crates/kpf-protocol/src/bilateral.rs`, `either_legs.rs`, `either.rs`, `exit.rs`); the tool (`bilateral_cmds.rs`
`state_cmd` and `out_told`, `either_cmds.rs` `legs_out_cmd` and `exit_by_note`, `exit_cmds.rs`, `bwatch.rs` `exits`,
`merge_wholes`, `lib_takes_out` and `made_of`). Nothing was sent to a node.

Attacked as A and B (each side as stater and as the side that stays), the reserve owner R behind a side, a stranger,
and an Executor through a ticket.

Marks: **(r)** read from the file and lines named; **(e)** run at the engine: each finding marked so was confirmed by a
transaction built and verified as the project's engine tests verify them (the run's numbers are quoted), with a probe
kept outside the repository; **(c)** computed here from the reference terms (maintenance 500 bp, tolerance 50 bp, one
unit 10^8 base units). Books as `legout_w3` builds them.

## What to change

1. **A leg out that names no leg** (IR23-1, high; scripts). `KpfBiState` and `KpfBiAnswerWithdraw` take a leg of 7 or
   more in 16..24. No row is that leg, so every leg stays, while the state script and the end compute the piece from
   units and a scale nobody holds to a leg, at a row the stater picks, and lower the count by two or more. Every point
   answers RIGHT. The stater takes its margin out to a floor on a notional of its choosing with all its legs kept, cuts
   the other side's margin and both asks by a fraction of its choosing, and leaves a position whose count is not its
   legs, on which every later statement is WRONG at point 0 for whoever disputes it: the counterparty's margin is then
   held until both sign a close.
2. **A reserve row left with 1 to 77 base units gets a shifted head** (IR23-2, high; script). The apply of every mark of
   several legs behind a reserve picks the empty row's head by `78 / (gross + 1)`, which is 78 at nothing, 0 at 78 or
   more, and between them a slice of the old head and the empty one. Left with 1 to 3 base units where R is short, the
   row's scale reads nothing and `KpfResWithdrawBilateral` refuses every withdrawal of R's owner, for good; any count
   between 1 and 77 makes the row and its leg unusable to every script that holds a leg to its row.
3. **A row a leg out empties keeps its entries' rounding** (IR23-3, medium; script and model). The apply (and the model)
   write the empty head but keep `entered`; a part or a step before the leg out leaves it a sompi above the leg's, and a
   row of entries 1 is not the empty row `KpfResTakeLeg` takes a market in: R loses the row for good.
4. **`KpfBiStateLegsBehind` does not hold the named leg to the rows** (IR23-4, low; script). The 249 end answers it
   WRONG, so it is IR23-1 caught by the counterparty's dispute only.

Two notes (IR23-5, IR23-6) record limits the paper accepts or leaves open.

## Summary

| | Severity | One line |
|---|---|---|
| IR23-1 | high | `lo = 16..24` is held only to `>= 0` and the count above `(lo + 5) / 6` (`KpfBiState.sil` 201-203); `kc = 100..108 x (1 - (lo + 5) / 6) + lo` (411) and the count less `(lo + 5) / 6` (440) take any row and any drop for lo of 7 or more; the end mirrors it with no bound on `skip` (`KpfBiAnswerWithdraw.sil` 235, 279, 413); the rows pass every leg (`KpfStmtAnswerRow.sil` 266, 347-356). (e): P of three legs, 230 KAS, A and B 30 KAS each, A states "leg 7": RIGHT at point 0 and at each row, WRONG refused, applied: three legs, count 1, A's margin 5 KAS (its line 10.35), B paid 27 KAS and left 3 KAS |
| IR23-2 | high | `e8 = 78 / (iAt(row, 88) - u + 1)` (`KpfBiApplyWithdrawLegsBehind.sil` 384-385). (e): a leg of 50 base units alone in its row: the model's apply refused, the head shifted one byte taken; 1, 2 or 3 base units (R short): the row's scale reads 0 and the owner's withdrawal of 10 KAS is refused at `KpfResWithdrawBilateral` (116-125); 50 and 78 base units: taken |
| IR23-3 | medium | `ent` kept where the row empties (`KpfBiApplyWithdrawLegsBehind.sil` 379-385; `either_legs.rs` 889-891), where a payer writes it nothing (`KpfResApplyLeftBilateral.sil` 202); `KpfResTakeLeg.sil` 226-227 takes only the whole empty row. (e): leg 2 parted at 20.00000001 then taken out: R's row `{head empty, net 0, gross 0, entered 1}`, not the empty row |
| IR23-4 | low | `KpfBiStateLegsBehind.sil` 185-186 holds `lo` to `>= 0` and `kc` to `n` (403-405), not `lo`; the end catches it (`KpfBiAnswerWithdrawBehind.sil` 230-231) |
| IR23-5 | note | Two legs of one market behind a reserve: a ticket's leg out is taken by the state script and RIGHT at the end, and the apply aborts at `require((seen / d) % 10 == 0)` (267), not given back by it; the ticket's close is refused (`KpfBiStateLegsBehind.sil` 265). As the paper's decision 1 |
| IR23-6 | note | An option leg out: the model refuses it (`leg_out_refusal`), the scripts take the holder's, and the end's floor takes the option's underlying off a notional that never counted it (`KpfBiAnswerWithdraw.sil` 293, 305). No option leg is live on these forms |

---

## IR23-1 (high): a leg out that names no leg

**Path (r).** `KpfBiState` reads `lo = iAt(said, 16) * ((4 - kind) / 2)`, requires `lo >= 0` and
`iAt(mv, 157) % 1000 > (lo + 5) / 6` (201-203), and nothing else of it on the side's own statement (the ticket branch
holds `lo == kx`, and `kx` to a row, 236-238 and 259-260). The design wants `(lo + 5) / 6` to be 0 or 1. For lo of 7 to
12 it is 2, for 13 to 18 it is 3, and so on, wherever the count is above it (a position of three legs or more takes 7 to
12). Then:

- `kc = iAt(said, 100) * (1 - (lo + 5) / 6) + lo` (411) is `lo - 100..108` (for 7 to 12): the stater picks the row by
  the "limit" bytes it writes at 100..108, held to `kc >= 1` and to a row said (412-413);
- `u` is `|108..116|` and `sc` is 91..99 (381-382, 414), both the stater's: the piece `w` (416) is any amount from
  nothing up, and no piece least is asked where `lo > 0` (418-419);
- the position after has the count less `(lo + 5) / 6` (440): two less, or more.

`KpfBiAnswerWithdraw` computes the same: `skip` is WRONG only of one row (235) or with no units (271), `kc` the same
formula (279), the count less `(skip + 5) / 6` (413). Nothing holds `skip` to the rows (its 249 twin does:
`KpfBiAnswerWithdrawBehind.sil` 231). The row answers find no row `i == skip` (`KpfStmtAnswerRow.sil` 266;
`KpfBiAnswerRowHoldingFee.sil` 248), so none holds 24..116 to a leg, and since `skip != 0` none reads a cut either
(`KpfStmtAnswerRow.sil` 347-356; `KpfBiAnswerRowHoldingFee.sil` 285-290): every leg stays at its new entry. The price
points are honest. So the statement is RIGHT at every point.

**Sequence (e).** P: legs 10 long of M0 at 10, 5 short of M1 at 20, 3 long of M0 at 10; A 30 KAS, B 30 KAS; prices
unchanged; N 230 KAS. A states kind 2 with 16..24 = 7, a head whose 100..108 is 6 (so `kc` = 1), 91..99 = 10^8 and
108..116 = 2,070,000,000 (a piece of 207 KAS at row 1, nine tenths of N), amount 25 KAS, the outputs as the script
computes them. At the engine:

| Step | Result |
|---|---|
| `KpfBiState` | taken |
| point 0, `KpfBiAnswerWithdraw` | RIGHT taken, WRONG refused |
| points 1, 3, 5, `KpfStmtAnswerRow` | RIGHT taken, WRONG refused, each |
| `KpfStmtApply` | the position after: three legs, 230 KAS of notional, count 1 |
| A | took out 25 KAS; margin 5 KAS against its line on the whole of 10.35 (a plain withdrawal takes at most 17.35) |
| B | paid `f` 26.99999998 KAS; margin 3.00000002 KAS on 230 KAS of notional |
| both asks | scaled to a tenth |

**What it does.**

1. The stater takes its margin out to a floor on a notional it chooses (`w` = its notional less the fake piece), with
   all its legs kept: here A stands at half its line on the whole the moment it is applied.
2. The other side's margin and both asks are scaled by `(N - w) / N` for a `w` the stater chooses; the rest is paid to
   the other side. Nothing of the other side's is taken, but its stake against the stater's legs is cut.
3. The count is no longer the legs. Every end holds the count to the rows (`KpfBiAnswerWithdraw.sil` 239,
   `KpfBiAnswerClose.sil` 242), and a trace of fewer rows cannot reach the root, so every later statement on the
   position (a step of A, a close of B, a part, a leg out) is WRONG at point 0 when disputed, and anyone may dispute,
   with a bond as large as the stater's (`KpfStmtDisputePoint.sil` 12), for half the stater's bond. The margins leave
   only by `KpfBiCloseBoth`, both signatures. The cheapest form (amount nothing, `u` 1 at a scale of 10^18, so `w` is
   nothing) is a plain statement that freezes any position of three legs or more where the stater stands at its floor
   and the other side at its line (a larger fake piece needs the stater at its line alone): the stater then holds the counterparty's margin and its gains for a close of both on its terms, and the
   counterparty cannot step or liquidate it however far it falls.
4. The model answers it WRONG (`take_end_right`, `bilateral.rs` 2129-2134: the piece's row is beyond the rows), so the
   honest loop disputes point 0 and loses its bond; and the Indexer (`made_of`, `bwatch.rs` 4644, through
   `after_of_kind` and `took_out_at`, which refuses leg 7) writes no position after it: the counterparty's tool loses
   the position.

It needs the side's own key (a ticket's leg out is held to `kx`, a row) and both sides at their lines (the end's
lines, 372-374, are on the whole and honest). A merge across markets, which the loop now makes by default for this
library (`merge_wholes`, `bwatch.rs` 3376-3385), makes positions of three legs common.

**Correction (recommended; scripts).** `KpfBiState`: `require(lo <= 6)` beside 202, so that `(lo + 5) / 6` is 0 or 1
and `kc = lo`, which 413 already holds to a row said. `KpfBiAnswerWithdraw`: `if (skip < 0 || skip > n) { ok = 0; }`
beside 235, and `kc` read from a skip so bounded (as the 249 end sets `ko` to nothing when it is WRONG, so that the
end can always be answered). Tests: 16..24 of 7, 12 and 13 on positions of three and four legs refused by
`KpfBiState`; forged with outputs as written, WRONG at the end and taken WRONG. The pins move.

**Fixed** (11 December 2026, `docs/DESIGN-LEG-OUT.md`, "As built", the corrections of review IR23). `KpfBiState` holds
the named leg to the count's legs, the exact bound rather than 6: its one count check is now
`require(count % 1000 >= lo + 3 / (lo + 2))` (`3 / (lo + 2)` is 1 where lo is 0 or 1, so the count is one leg at the
least, two where lo names leg 1, and lo where it names a later leg), which also refuses a leg 1 to 6 beyond the count at
the state script; 4,049 to 4,052 bytes, the deepest stack 138 as before (a second `require` beside the first measured
4,073 bytes and 141). `KpfBiAnswerWithdraw` answers WRONG where `skip < 0 || skip > n` (beside a leg of a trace of one
row), and a trace found wrong before the piece reads no piece (`u` is 108..116 times `ok`), so that `kc` is read only of
a skip so bounded; 3,948 to 3,964 bytes, 125 deep as before. This departs from the recommendation in one point: setting
the skip to nothing where it is WRONG, as the 249 end sets `ko`, would read `kc` from 100..108, which a forged statement
makes any number, and the slice of a row not said would fail the answer (the point would lapse); with the piece unread
the end of a trace found wrong before the piece is always answered (review IR24-1 narrowed it: a scale or a cut said
past 64 bits failed the end's piece at `u - 1`, now refused by the state scripts, and a forged row past 64 bits fails
the end, which is answered at that row; `docs/audit/REVIEW-IR24-legout-fixes.md`). The model holds the same: `change_refusal_with` refuses a leg beyond the count's,
`take_outs_of` writes no outputs of it, `take_end_right` answers a leg beyond the rows WRONG before its piece. Test:
`auditIR23_legout::ir23_1_a_leg_beyond_the_legs_183` (legs 7 to 13 on three and four legs, the outputs as `KpfBiState`
computed them before the fix: refused by `KpfBiState` and by the model, the end forged and answered WRONG at the engine,
its RIGHT refused; before the fix the first such statement was taken).

## IR23-2 (high): a reserve row left with 1 to 77 base units gets a shifted head

**Path (r).** The apply writes each leg's row as

```
int e8 = 78 / (iAt(row, 88) - u + 1);
rw2 = ... + (row.slice(0, 78) + byte[](0x20) + z32 + z9 + z9 + z9 + z9 + z9).slice(e8, e8 + 78) + ...
```

(`KpfBiApplyWithdrawLegsBehind.sil` 384-385). The intent (correction 3 of the paper) is the empty head where the row
is left with no unit and the row's own head otherwise: a selector of 0 or 78. `78 / (g + 1)` is 78 at `g` = 0 and 0 at
78 or more only; at 1 to 77 base units left it is 39 down to 1, and the head written is the last bytes of the row's
own head followed by the first of the empty one. The code runs for every leg of every mark of several legs, with
`u` nothing for a leg not cut: a part, a step, a plain mark or a leg out of any leg, wherever a row of one of the
position's legs holds 1 to 77 base units after it. Before OUT the head was always kept.

What reads a row's head:

- every script that holds a leg to its row: this apply (270-271), `KpfBiApplyWithdrawBehind.sil` 229-230,
  `KpfResSettleBilateral.sil` 156-157, `KpfResApplyLeftBilateral.sil` 192-193: none takes the leg in that row again,
  so its position is never marked, stepped or settled against R again;
- `KpfResTakeLeg.sil` 226-227: a row of another head is taken only where it is the whole empty row: never again;
- `KpfResWithdrawBilateral.sil` 116-125: each row's scale and limit at 61..69 and 70..78, and `require(sc > 0)` where R
  is short in the row.

With 1, 2 or 3 base units left the shift is 39, 26 or 19 bytes, and 61..69 falls in the empty head's zeros: the scale
reads nothing. Where R is short there, every withdrawal of R's owner is refused. No script rewrites the row (each
holds it to a leg's head first), so it is for good.

**Sequence (e).** R (B behind, 300 KAS) backs A in a position of two legs: 10 units of M0 and a leg of M1 alone in R's
M1 row; A takes leg 1 out (A's own, nothing out); the apply is sent.

| M1 leg (base units) | The model's apply | The apply with the M1 head shifted as the script writes it | R's M1 scale as read after | R's owner withdraws 10 KAS |
|---|---|---|---|---|
| 1, 2, 3 | refused (input 1) | taken | 0 | refused (`KpfResWithdrawBilateral`) |
| 50 | refused (input 1) | taken (shift of 1 byte) | 576,460,752,303,814,113 | taken |
| 78 | taken | taken (no shift) | 100,000,000 | taken |

**Who.** Anyone sends the apply (no signature; the stater is paid at the last output), so once a mark of such a
position stood, its counterparty or a stranger writes the shifted head; the honest tool cannot apply it at all (its
model keeps the head, `either_legs.rs` 885-891, and the script refuses that output), so such marks are only ever given
back by `back`. A counterparty of R makes the row itself: two positions against R merged (by nobody's signature, two
max delays after both landed), one leg in a market where R backs nobody else, parted to 1 to 3 base units long (the
piece least is of the cut, not of what stays; the row answer asks only `u < size`): that part's own apply writes the
shifted row. Its cost is its own small position, left unable to settle (it can take its margin out by a leg out of its
other leg first). R's owner loses every withdrawal, its row and the tool: the model cannot represent a row whose head
is no market's, so the Indexer and every builder lose R.

**Correction (recommended; script).** `int e8 = 78 * (1 / (iAt(row, 88) - u + 1));` (0 or 78). Tests: rows left with 1,
2, 3, 77 and 78 base units after a part and after a leg out of another leg: the head kept, the model's apply taken,
the owner's withdrawal taken. The pins move.

**Fixed.** `int e1 = 1 / (iAt(row, 88) - u + 1);`, 1 where the row is left with no unit and 0 otherwise, the head sliced
at `78 x e1` (with IR23-3's entries, `KpfBiApplyWithdrawLegsBehind` 14,048 to 14,088 bytes, 195 deep as before). The
other selectors build OUT added were checked and hold: `(lo + 5) / 6`, `(skip + 5) / 6` and `(ko + 5) / 6` are 0 or 1
now that the leg is held to the legs (six at the most); `9 x ((na + 4) / 6)` is 0 at one leg left and 9 at two to four;
`u / size` is 1 only at the whole leg; `1 / (cut + 2)` is 1 only of a leg out's cut, -1; `(f + f) / (f + 1)` and
`(fp + fp) / (fp + 1)` are 0 or 1 of nothing or a payment. The model kept the head where a unit is left
(`mark_test_legs_piece`). Test: `auditIR23_legout::ir23_2_rows_left_with_a_few_units` (R short 1, 2, 3, 77 and 78 base
units in its M1 row after a part, then after a leg out of the position's other leg: the head kept, the model's apply
taken, the owner's withdrawal of 10 KAS taken after each; before the fix the part's apply leaving 1 base unit was
refused at the apply).

## IR23-3 (medium): a row a leg out empties keeps its entries' rounding

**Path (r).** Where the leg out takes a row's last units the apply writes the empty head with `i9(ent)`,
`ent = iAt(row, 97) + wp - we - wu` floored at nothing (`KpfBiApplyWithdrawLegsBehind.sil` 379-385), and the model the
same (`either_legs.rs` 889-891: `entered` kept). A payer that empties a row writes its entries nothing
(`KpfResApplyLeftBilateral.sil` 202 and 214). The row's entries are the sum of its legs' notionals at their entries
rounded down one by one; a cut (a part or a step) at a price that does not divide leaves `worth(n) - worth(u)`, a
sompi above `worth(n - u)` (c). A leg out of that leg later leaves `entered` 1 with no unit. `KpfResTakeLeg` takes a
market only in the row of its head or in the whole empty row, entries nothing included (226-227): the row is taken by
no market again, and nothing else writes it.

**Sequence (e).** R backs A: 10 units of M0, and 5.99999998 units of M1 alone in R's M1 row. A parts M1 by
1.99999999 units at 20.00000001 (applied; R's row: net -3.99999999, gross 3.99999999, entered 79.99999984, one sompi
above the leg's 79.99999983), then takes M1 out at 20 (applied). R's M1 row: head empty, net 0, gross 0, **entered
1**: not `ReserveRow::EMPTY`.

This needs no attacker: a part or a step, then the leg out of the same leg, where R backs no other leg of that market.
Each time R loses one of its four rows for good; the coins are not touched.

**Correction (recommended; script and model).** In the apply, `ent` nothing where the row is left with no unit (for
example `ent * (1 - 1 / (iAt(row, 88) - u + 1))`); in `mark_test_legs_piece`, `entered: 0` there. Test: the sequence
above ends with `ReserveRow::EMPTY` and a leg of another market taken in that row. The pins move.

**Fixed.** The apply writes the row's entries times `1 - e1` (IR23-2's selector): nothing where the row is left with no
unit, as a payer writes it; `mark_test_legs_piece` writes `entered: 0` there. Test:
`auditIR23_legout::ir23_3_a_part_at_a_rounding_price_then_the_leg_out` (the sequence above: after the part R's M1 row is
entered at 79.99999984 against the leg's 79.99999983; after the leg out it is `ReserveRow::EMPTY`, and a leg of M2 is
taken in it; before the fix the leg out's apply, the model writing the empty row, was refused).

## IR23-4 (low): the 249 state script does not hold the named leg to the rows

**Path (r).** `KpfBiStateLegsBehind` holds `lo` to `>= 0` (185-186), `kc` to `1..n` (403-405), and writes the count
less `(lo + 5) / 6` and the fixed part of one leg where that leaves one (428-429). A mark naming leg 7 on two to four
legs is taken. `KpfBiAnswerWithdrawBehind` answers it WRONG (`ko > n`, 231; or, where its `kc` then names no row said,
the end cannot be read and the point lapses), so it stands only undisputed, like any wrong statement; the model refuses
it (`legs_mark_end_right`, `either_legs.rs` 299-303), so the counterparty's loop disputes it. Undisputed, the apply
(`kc` from 16..24 directly, 156-162) cuts no leg and writes the count two less.

**Correction (recommended; script, with IR23-1).** `require(lo <= n)` in the mark path, beside 345.

**Fixed.** `KpfBiStateLegsBehind` `require(lo <= n)` after `require(n <= 4)` (4,767 to 4,773 bytes, 129 deep as before);
the model already refused it (`legs_mark_refusal`). Test: `auditIR23_legout::ir23_1_a_leg_beyond_the_legs_249` (legs 7
to 13 on three and four legs behind a reserve, the outputs as the script computed them before the fix: refused by the
script and by the model; before the fix the first was taken). The 249 end is unchanged.

## IR23-5 (note): two legs of one market behind a reserve

A position of two to four legs, one side behind, two of one market (opposite directions; a merge by nobody's signature
may make one): `KpfBiStateLegsBehind` refuses a close through a ticket (265) and takes a leg out through it; the end
answers it RIGHT; the apply aborts at `require((seen / d) % 10 == 0)` (267) rather than giving it back, so only `back`,
a grid step after it could be applied, ends it (the stater's bond less 0.1 KAS back). The model and the tool refuse it
(`legs_mark_why`, `either_legs.rs` 76-79; `Pos::takes_out`, `exit_cmds.rs` 130), so the stop of such a position is the
side's own loop's (its close by its own key) until anyone nets the two legs (`KpfBiNetBehind`, two max delays after the
position). As the paper's decision 1, accepted; an Executor with another tool loses its fees and 0.1 KAS on it.

**Fixed:** nothing to change, as decided (`docs/DESIGN-LEG-OUT.md`, "As built", decision 1).

## IR23-6 (note): an option leg taken out

The scripts take an option leg out by its holder (the row answer holds the side to the holder,
`KpfStmtAnswerRow.sil` 278-285); the model refuses any leg out of an option (`leg_out_refusal`, `bilateral.rs`
1985-1995). The 183 end's floor on what stays is `worth - wu` (`KpfBiAnswerWithdraw.sil` 293, 305): for the holder
`worth` never counted the option's underlying (its `ub` or `ua` is nothing, `KpfStmtAnswerRow.sil` 320-329), so its
floor falls by a notional it was never asked for, and `extra` still holds the leaving option's value. No option leg is
live on these forms; settle it (refuse an option leg out at the state script, or count it) before one is.

**Fixed:** not in the scripts; recorded as a known gap in the paper's "As built" with what guards it now. No cheap guard
was found: `KpfBiState` sees no leg's direction (said's 25..57 is the hash of the row's kind and the market's name,
which it is not shown, and an option's units are its size, as a futures leg's where A is short), and the row answers,
which see the leg, serve every statement of the form and are left to the option leg's own row answer (LAYOUT-W3 6.1).
What guards it: no script writes an option leg on these forms (a match writes futures legs; merges, nets and hand-overs
keep them); the model and the tool refuse any leg out of one (`leg_out_refusal`); behind a reserve the apply asks every
leg to be futures, so such a leg out is given back by `back`. Settle it with the option row answer, before an option leg
is live.

## Checked, no finding

- **The leg index (183).** 0 is a part or a plain withdrawal (no change); a leg 1 to 6 beyond the rows said is refused
  by `KpfBiState` (413); the only leg is refused (203) and WRONG at the end (235); a leg of a market not in the
  position cannot be named (a leg is named by its place, and row k's answer holds the head and units at 24..116 to the
  leg shown there: a lied head or units WRONG at row k, `legout_w3::wrong_or_refused_183`); two legs of one market on
  the 183 form leave one at a time. Beyond 6: IR23-1.
- **A leg out and a cut at once.** Where 16..24 names a row the rows read no cut (`KpfStmtAnswerRow.sil` 350), the state
  script and the end read `kc` from 16..24 alone (100..108 is the head's limit, checked by row k), and the piece is the
  leg's size and scale held by row k. No double dip, bar IR23-1.
- **The stater's take and the floor on what stays.** The end holds the stater to its line on the whole before (374)
  and to the maintenance and tolerance of its notional less the leg, or the scaled ask, after the amount (305, 325-326,
  373); the 249 end the same for the side in the position (398-407), and a side behind takes nothing out but its
  ticket's fee (state 352-355, end 336-339). The model's most (`take_max_out_at`, `legs_mark_max_out`) is that floor.
- **The other side.** Its line on the whole holds before (374; 249: 408-411, the side in the position where the side
  behind states); its margin and both asks scale by `(N - w) / N` rounded up, the rest `f` paid where a payment and the
  position keeps a note's least, as a part's (183: state 427-432, end 291-297; 249: state 416-419, end 292-327). The
  model pays the same (`part_paid_within`, correction 6 included). Neither under- nor over-paid on a true leg.
- **WRONG denied, honest answered WRONG.** Every `require` of the ends on the leg out path is one the state script
  asks first with the same numbers (`kc >= 1`, the row said, the scale's division, `nk`), so a statement the state
  script takes can always be answered at point 0; the 249 end sets `ko` to nothing where it is WRONG before reading
  `kc`. A true leg out is RIGHT at every point (the paper's tests, and the probe's runs here).
- **Time and price.** A leg out is a kind 2 statement: a grid time, `tx.daa >= t0`, the stater's time, the max delay at
  the apply; row k's price judged at point 2k by its own market's note and band; a ticket's trigger at row k with half
  the tolerance. As a part's.
- **The ticket's time.** `kp` is nothing only of a close (kind 4: on the 183 form through a ticket only of one leg,
  `KpfBiState.sil` 267; behind a reserve only with both sides behind or five or six legs, `KpfBiStateLegsBehind.sil`
  265) and of a leg out; a part asks `kp > 0`, a step is no ticket's (`require(kind != 3)`). The model's `fires` reads
  `kp` alone, as the scripts. No other firing.
- **Older libraries.** `lib_takes_out` (`bwatch.rs` 3414-3434) is true only where a copy of this tool's `KpfBiState`
  bytes is found under the position's library (`--scripts DIR`, or at the node by its address and covenant id); not
  found, or no way to look, keeps the guard. It fails closed.
- **Stacks and masses.** Measured over the probe's paths (the phantom statement, the shifted rows, a part then a leg out):
  `KpfBiState` 138, `KpfBiStateLegsBehind` 129, `KpfBiApplyWithdrawLegsBehind` 195, as the paper's table.
  `legout_w3::sizes_stacks_and_masses`, run alone, passes: the five scripts' bytes as pinned (4,049, 3,948, 4,767, 4,512,
  14,048); the apply of a leg out of four legs, two with a fee, through the side behind's ticket, 17,601 bytes, compute
  mass 22,091, transient 70,404, storage 5,539; the deepest of its paths `KpfBiMergeHoldingFeeBehind` 202 and the apply
  195, of the budget of 230. As stated. The fixes of IR23-1 to IR23-3 add a few bytes to three scripts and must be
  measured again.

## Fixes recommended

**Script changes** (the pins move once for all three; stacks measured again):

- IR23-1: `KpfBiState` `require(lo <= 6)`; `KpfBiAnswerWithdraw` WRONG where `skip < 0 || skip > n`, `kc` read from the
  bounded skip.
- IR23-4: `KpfBiStateLegsBehind` `require(lo <= n)` in the mark path.
- IR23-2: `KpfBiApplyWithdrawLegsBehind` `e8 = 78 * (1 / (gross - u + 1))`.
- IR23-3: `KpfBiApplyWithdrawLegsBehind` `ent` nothing where the row is left with no unit; `either_legs::
  mark_test_legs_piece` the same.

**Tests** (each to fail before its fix): the phantom leg out of IR23-1 on three and four legs, refused by the state
script and WRONG at the end; on the 249 form refused by the state script; rows left with 1, 2, 3, 77 and 78 base units
(IR23-2) with the owner's withdrawal after; a part at a rounding price then the leg out, the row empty and taken again
(IR23-3). Run each alone, as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test legout_w3`.

**Notes**: IR23-5 as decided; IR23-6 before an option leg is live on these forms.

## Tests

No test of the repository was changed. The engine runs quoted above were made with a probe outside the repository,
built on the test helpers of `legout_w3`, verifying each transaction as `legout_w3`'s `ok` and `refused` do; the
withdrawal of IR23-2 was checked against its controls (50 and 78 base units taken with the same construction).
Run of the repository's own: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test legout_w3` filtered to
`sizes_stacks_and_masses`, one test, passing.
