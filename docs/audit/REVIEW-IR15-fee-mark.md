# Review IR15: marks of fee legs, as built (8 December 2026)

**Scope.** `c58e041..0c78648` (branch `par/mark2`, merged at `68c3850`): `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`
and `KpfBiApplyWithdrawBehind` (their sources and the rebuilt artifacts, manifest and pins); the model and builders
(`either.rs`: `mark_test_fee`, `markable`, `mark_next`, `mark_applied`; `either_build.rs`: `apply_mark_behind_as`); the
tool (`position mark`, `position withdraw`) and the loop's job `settle` (`bwatch_either.rs`, `bwatch.rs`); the tests
`auditM2_fee_mark.rs` and `auditM2_fee_mark_cli.rs`; and `docs/DESIGN-MARK-LIVE.md` whole, with its section "As built,
step 2: fee legs" and its five decisions. Also read: review IR11 and step 1's sections, `KpfResApplyLeftFeeBilateral`
(the payer of a fee leg's close), `KpfBiAnswerRowHoldingFee`, `KpfResWithdrawBilateral`, `KpfResTakeLegFee`'s model
(`take_adding`), the call's level (`either.rs`, `level_of`), and `docs/DESIGN-EXIT-ONE.md` with review IR14. Nothing
sent to a node. No script, model, builder, tool code or existing test changed. `docs/PRINCIPLES.md` holds over this
page.

Marks: **(m)** measured by the test named; **(c)** computed here with `node -e`; **(e)** estimated. Words as the
design's: R the reserve behind the side behind; A the side in the position; G a mark's whole move, `gp` its part by the
price and `gf` its part by the fee; `bd` a leg's bound (thirty days of its fee, where the reserve pays it); `el` the
leg's floor (5 % of its entry's notional and `bd`); free coins what R holds beyond its floors and what it owes. Ten DAA
a second.

**What holds.** The split is right in every cell and sign: R's held moves by the whole move, its basis, row entries and
floors by the price's part, so its equity moves by the fee alone and its withdrawal's keep keeps the next thirty days
(Checked 1). The apply derives the fee and the clock from the leg and `t0` itself, so a row that states either wrongly
is given back and its whole path refused (Checked 3). No line an applier controls chooses the outcome (Checked 7). The
stack is 182, as the page says (m). Decision 2 holds within the thirty days: a close of the leg pays that fee at once
from the leg's own floor, so a mark that pays it from free coins takes nothing a call would not pay (Checked 5). The
findings concern a fee beyond the thirty days, and the loop's job, which settles where little or nothing is at risk.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR15-1 | medium | engine | Beyond its bound a fee is paid by a mark from free coins with no test of the other rows, where a close of the same leg is paid its floor at once and the rest as a claim. At 100 days of 50 bp a day (50 KAS owed, `bd` 15) on R of 95 KAS with a second short row of 500 KAS: the mark pays 50 whole and leaves R at its floors; on a twin, the close of the leg is paid 20 and a claim of 30, the reserve called. With D's leg then 10 % in the money: A 50 and D 45 after the mark, A 45 and D 50 in the immediate call |
| IR15-2 | medium | CLI | The settle marks every leg whose fee R pays once its clock is 25 days old, whatever is at risk. A close is paid `min(ask, el)` at once whatever R holds, so at a flat price none of a 1 bp fee is at risk for 530 days; at 25 days some of the ask is at risk only past a price gain of 5.05 % (1 bp) to 7.5 % (50 bp). Below the least it takes 0.1 KAS out of the margin: on one unit at 10 it settles 0.025 KAS of fee for about 0.029 KAS of fees and 0.087 KAS of margin; with the price fallen it marks though the fee is netted in the loss |
| IR15-3 | low | CLI | The settle states with no regard to `--bond-max`: a bond of 1 KAS under `--bond-max 0.3`, where the loop's close and liquidation are held to it (review IR4-3) |
| IR15-4 | low | reading | Every settle applied ends both sides' exit tickets and any offer bound to the legs; a side behind that runs only a delegate keeps no stop after the first; its loop also spends its ticket while the settle stands (IR14-3). The settle makes a once-in-a-while act a 25-day rhythm on every such position |
| IR15-5 | low | reading | The tests: the random books never owe a fee past the bound, their other rows carry no fee, and they check the model against itself; the 25-day test marks at the entry with the amount owed, not by the loop's rule; `settle_amount` has no test of its branches; the stacks are bounded by 230, not pinned at 182 |

---

## IR15-1 (medium): beyond its bound, a fee mark takes more than an immediate call pays

**Path.**

1. **The apply.** Where R pays (`gq < 0`), the test of the other rows asks `x × pg / we` of free coins with
   `pg = -gp`, the price's part alone (`KpfBiApplyWithdrawBehind.sil` 271-307, `pg` at 299;
   `either.rs` 2214). The fee's part is held only by `free' >= 0` (252-259; `either.rs` 2210). Nothing bounds the fee
   to the leg's thirty days: `ticks` runs to 1,000 days (227-229).
2. **The decision's reason.** "A fee to date under thirty days is what an immediate call would pay that leg from its
   floor at once" (`docs/DESIGN-MARK-LIVE.md`, "As built, step 2", 819-825). True as far as it goes. The fee payer pays
   `min(asked, el)` at once, called or not (`KpfResApplyLeftFeeBilateral.sil` 317-319, `el` with `bd` at 182-189), so
   a fee within `bd` is paid whole by a close whatever R holds (Checked 5).
3. **Beyond `bd`.** A close's ask above `el` passes the payer's own-move test with the whole ask counted as the move
   (281-316), or it is a claim and R is called (320-335). A mark pays it whole from free coins with no such test. The
   side facing R decides when to mark. If it lets the fee run past thirty days (it only has to leave the job `settle`
   off), it can mark at a moment when R's free coins still cover the fee but R's other rows have moved against R,
   which the mark's test does not see. The excess is then paid ahead of those rows' sides. This is the class of
   IR11-2: "a mark takes no more than an immediate call would pay that leg" no longer holds.

**Numbers** (m, `auditIR15_fee_mark.rs`, `ir15_1_a_fee_beyond_its_bound_is_paid_whole_where_a_close_calls`). R of 95
KAS, short 10 at 10 against A on a fee of 50 bp a day that R pays (`bd` 15, `el` 20), and short 10 at 50 in a second
market against D (500 KAS, floor 25). F = 45, 50 free. At 100 days, 50 KAS of fee is owed, 35 of it beyond `bd`.

| | A | D (its market then 10 % up: D asks 50) | R |
|---|---|---|---|
| A marks the fee alone (the price as entered) | 50, whole | 25 at once, a claim of 25 not counted whole; 20 left for it (A's floor, freed when A's leg ends): **45** | left at its floors by the mark; called by D's close |
| The twin: A's side closes instead | 20 at once, a claim of 30 not counted whole; 25 of it paid: **45** | 25 at once, a claim of 25 counted whole: **50** | called by A's close |

The engine shows each step of both rows: the mark applied whole (R pays 50, left holding exactly its floors); D's close
paid 25 with a claim of 25, R called, 20 left; on the twin, the close of the fee leg paid 20 with a claim of 30, R called.
The shares that follow are the call's level, `(W' - Cr) x e / (Eu + F)` (`either.rs`, `level_of`), computed (c).

The floor-level share of an immediate call, IR11's Checked 1 measure (every leg claiming at once, each paid `el x H /
F`), against the least R the mark needs (`H = fee + F`), c:

| Other short rows `x` | Fee owed (days at 50 bp) | Least R for the mark | Immediate call pays A | The mark takes beyond it |
|---|---|---|---|---|
| 100 KAS | 50 (100) | 75 | 50 | 0 |
| 500 KAS | 30 (60) | 75 | 30 | 0 |
| 400 KAS | 50 (100) | 90 | 45 | 5.00 |
| 500 KAS | 50 (100) | 95 | 42.22 | 7.78 |
| 1,000 KAS | 50 (100) | 120 | 34.29 | 15.71 |
| 500 KAS | 100 (200) | 145 | 64.44 | 35.56 |

At 1 bp a day the same excess needs years of fee and is small. The case is a high fee left unsettled past its bound,
which the side chooses.

**Proposed correction.** In the apply, where R pays the fee, count the fee beyond the leg's own bound as a move:
`pg = max(0, -gp) + max(0, -gf_R - 30 × day)`. `day` is already computed in the fee block (232) and has to leave it,
one item of stack. Then a mark takes no more than an immediate call would pay the leg, fee or not. The model's
`mark_test_fee` the same. The settle at 25 days never meets it. Simpler, at the cost of a side whose loop was down a
month: give the mark back where the fee R pays to `t0` passes `bd`; the side closes and is paid `el` at once. About
+40 bytes either way (e); the stack from 182 to about 184.

## IR15-2 (medium): the settle runs where little or nothing is at risk, and takes margin out

**Path.**

1. **What is at risk.** A close of the leg is paid `min(ask, el)` at once, called or not, and R always holds its
   floors (`held - owed >= F`). Only the ask beyond `el` (5 % of the entry's notional and `bd`) waits for R's free
   coins. At a flat price the fee is covered in full for `30 + 5 % / fee rate` days. Where the side lost more by the
   price than the fee, R owes it nothing at all: the fee is netted in the leg.
2. **What the job does.** On every watched position of one leg whose fee R pays, once the clock is 25 days old, it
   marks (`bwatch_either.rs` 1403-1446, trigger at 1411). It is on by default where the loop holds the keys
   (`bwatch.rs` 378). The trigger reads neither the price nor what is at risk.
3. **Below the least.** Where the side's gain at its shaded price is below the least of a settle-only mark (0.2 KAS,
   or g of the notional), the job takes `max(gain, 0.1 KAS)` out of the margin to the side's key (`settle_amount`,
   1386-1394, `out` at 1392). Where the gain is small or below nothing, that 0.1 comes out of the margin the side
   left in the position. Each settle also costs a statement, an apply and two copies' fees, and it ends both sides'
   tickets (IR15-4).

**Numbers** (c). When some of the ask is at risk:

| Fee | A flat-price close pays the fee in full at once for | At 25 days, some of the ask is at risk only past a price gain of |
|---|---|---|
| 0.01 bp a day | 50,030 days | 5.00 % of the entry's notional |
| 1 bp | 530 days | 5.05 % |
| 10 bp | 80 days | 5.50 % |
| 50 bp | 40 days | 7.50 % |

What a settle costs, at about 0.029 KAS (the design's 5: statement 0.009, apply 0.016, two copies 0.004; e) and, where
both sides keep tickets, two renewals at about 0.0206 each (IR14's measure of a placement):

| Leg | Fee a settle | Fees as a share of it, mark alone / with renewals | Margin out beyond the fee, a settle / a year |
|---|---|---|---|
| 10 KAS at 1 bp | 0.025 | 116 % / 281 % | 0.075 / 1.095 KAS |
| 20 KAS at 1 bp | 0.05 | 58 % / 140 % | 0.05 / 0.73 KAS |
| 40 KAS at 1 bp | 0.10 | 29 % / 70 % | 0 |
| 100 KAS at 1 bp | 0.25 | 12 % / 28 % | 0 |
| 100 KAS at 0.01 bp | 0.0025 | 1,160 % / 2,808 % | 0.0975 / 1.42 KAS |

At 1 bp the mark alone costs more than the fee it settles below 11.6 KAS of notional, and below 28.1 KAS with the
renewals. A year is 14.6 settles: about 0.42 KAS of fees, 1.03 with renewals, on every such position (c).

At the command line (m, `auditIR15_cli.rs`, `ir15_2_the_settle_where_little_or_nothing_is_at_risk`), on the market's
book of 1 bp a day:

- **One unit at 10.** At 25 days and a reading of 10, the loop marks at 9.988: the fee is 0.025 KAS and A's gain 0.013,
  so it takes 0.1 KAS out. R pays 0.013; A's margin falls by 0.087.
- **Ten units, the price at 9.5.** A's gain is -4.864, the fee of 0.25 netted in the loss, so R owes A nothing. The loop
  marks all the same: R is paid 4.864 and 0.1 KAS is taken out.

The margin taken out goes to the side's own key and is no loss. But the job moves it without being asked, a step
nearer the side's line at each settle, until its alarm says to close ("its margin above its floor below 0.1 KAS; …
close before then"). On a small leg, then, a default job ends the position it was meant to keep open.

**Proposed correction** (the loop alone; no script).

1. Trigger on what is at risk. Mark where the side's gain at the reading, the fee among it, is within five days of
   the fee of the leg's `el`, or past it. Below that, a close is paid it all at once, and nothing needs settling. At a
   flat price and a fee of 50 bp, that is day 35 rather than 25; at 1 bp, day 525 (c).
2. Never take margin out to meet the least. Where the gain is below it, wait. If the founder wants small fees settled
   anyway, take the alternative of decision 1: waive the least for a leg whose clock is 25 days old, about +60 bytes in
   the end; the coins stay in the margin.
3. The alarm says when nothing is at risk (a net loss, or an ask within `el`), and its "close before then" only where
   the ask passes `el`.

## IR15-3 (low): the settle stakes beyond `--bond-max`

The close job holds its bond to `--bond-max` (`bwatch_either.rs` 1261-1263), and so does the liquidation (1354-1356);
review IR4-3 asked it of the loop's closes. The settle routes `position withdraw` with neither the flag
nor a test (1432), and `position withdraw` reads none. A mark that asks R stakes a fifth of what it asks (E2). A settle
whose leg is in the money banks the price's gain too, so its bond grows with the move.

**Numbers** (m, `ir15_3_the_settle_stakes_beyond_bond_max`). Ten units at 10, 1 bp, `--bond-max 0.3`: the settle
states a mark with a bond of 1 KAS, twice the counter margin of 5 KAS at the bond rate.

**Proposed correction.** The settle builds the mark first (`Either::marked_by`), reads its bond, and holds it to
`--bond-max` where the flag is given, with the close job's words. It also counts the bond among the job's bonds of the
round.

## IR15-4 (low): every settle ends both sides' tickets and offers

A mark moves the leg's entry, so the fixed part a ticket binds changes, and (D) raises the other side's time
(`docs/DESIGN-EXIT-ONE.md` 2.10). Every applied settle therefore ends both sides' exit tickets, and any offer or bid on
the position, whose note binds its legs (`docs/DESIGN-MARK-LIVE.md` 8). That was said of marks, which a side makes at
will. The settle makes it a rhythm: every 25 days, on every position whose fee R pays, by default.

- **The side behind.** A ticket is renewed only by its side's own key: "a delegate executes and disputes but never
  renews" (EXIT-ONE 2.9). A side behind that runs its reserve with a delegate alone loses its stop at the first
  settle, until its key is back.
- **The renewals.** Two transactions each settle, about 0.041 KAS (IR15-2).
- **While the settle stands.** About 70 s, up to about 260 s with `P_PRICE` disputed, the counterparty's loop treats
  its ticket as dead and spends it (IR14-3), and no exit of either side executes: the position is the statement.

**Proposed correction.** Tell it, in the settle's told lines and in the counterparty's loop, which reads the settle.
IR15-2's trigger cuts the count to positions where something is at risk.

## IR15-5 (low): what the tests test

- `the_floor_is_never_touched_at_random_with_fees` (`auditM2_fee_mark.rs` 839-897):
  - `t0` is at most 19.5 days after the clock (871), so no book owes a fee past its bound (IR15-1's case).
  - The other rows are taken with no fee (868).
  - The property asserted, `held - owed >= F`, is the apply's own `free' >= 0` test. Every assertion compares
    `mark_test_fee` with itself, never with the engine or with a call's share.
  - Of the 4,000 draws, the run measured 3,047 applied and 629 given back. The other 324 had a take that failed.
- `the_settle_every_25_days_never_passes_the_thirty_days_held` (789-835) marks at the entry price, taking out exactly
  the fee owed (810). The loop's rule (the shade, `settle_amount`) is not what it runs. The command line covers one
  point (1 bp, ten units, a flat price). `settle_amount`'s branches are not tested anywhere: a gain below 0.1 KAS,
  below nothing, `mark_max` short.
- "The other rows' test of the fee alone and of the same coins as a price's move": the second half is the model alone
  (770).
- `stack_of` bounds each script's stack by 230 (120-122) but pins nothing. The page's 182 is a printed number: a
  change to 229 passes.
- No engine test had a reserve that loses by the price and is paid more by the fee (`gq >= 0 > gp`), the path where
  the other rows' test is skipped. Added here (Checked 6).

**Proposed correction.**

- A random test that lets the fee run past `bd` and asserts IR11's floor-level bound.
- A unit test of `settle_amount`.
- The stacks pinned, as the bytes are.

---

## Checked, no finding

1. **The split, every case.** `KpfBiApplyWithdrawBehind.sil` 237-242 and 331:
   - R's held moves by `gq = gp + gf` and its output by the same (333). Its basis moves by `gp`, its row's entries by
     `wp - we` and `F` to the new entry (255-257).
   - `bd` stays in the basis and in `F` (the take puts it there; `KpfResApplyLeftFeeBilateral.sil` 182-189 takes
     it off at the leg's end). The keep (`KpfResWithdrawBilateral.sil` 110-127, basis-based) therefore keeps the next
     thirty days: a fee R pays lowers what its owner may withdraw by the fee, and a fee R is paid raises it by the fee.
     That is right, for the fee is final and depends on no later price.
   - The price's part stays unwithdrawable for a side behind (IR11 Checked 5). Equity (held less basis) moves by the
     fee alone (m: `each_fee_direction_applied`, the four directions).
   - At the leg's end the payer takes `we' + bd` off the basis and `el` off `F`. The marks telescope (m:
     `fee_marks_telescope_within_a_sompi_a_mark`, 1 sompi over three marks).
2. **Sign and payer.** A pays where A is long and the fee above nothing, or short and below, in the apply (234), the
   row answer (`KpfBiAnswerRowHoldingFee.sil` 272) and `HoldingFee::a_pays`. `q == 2` turns both parts. A side
   behind states only a whole gain above nothing, settle-only at least the least, so it never makes its own reserve
   pay.
3. **The clock.**
   - The apply counts whole ticks to `t0` and asks the row's second chain to hold the leg at its new entry with `from +
     864 × ticks` (235, 250), as the row answer writes it (`KpfBiAnswerRowHoldingFee.sil` 281).
   - A row with the clock unmoved or the fee left out is given back and its whole path refused (m:
     `every_line_a_sompi_off_is_refused`); any other clock fails the same hash (250).
   - A give-back, `back`, a lapse and a void bring back the bound position, so the clock is unmoved and the fee still
     owed.
   - The other side's time is raised to `t0 + 2` (D), and the stater's is written at `t0 + 2,601`. No later statement
     counts from before `t0`, so no tick is paid twice.
   - At 1,000 days the clock moves by 1,000 days, not to `t0`, and the rest stays owed.
4. **Rounding.** Each statement rounds the fee up, against the payer: at most a sompi a mark (m, 1 over three marks).
   The partial tick stays owed. A receiver marking often to gain sompi pays 0.029 KAS a mark (e) for each.
5. **Decision 2 within the bound** (m, `ir15_checked_within_the_bound_the_mark_and_the_close_agree`). The same book at
   25 days, R of 60 (12.5 owed, `bd` 15). The mark pays 12.5 whole and leaves 2.5 free. On the twin, the close fails
   the payer's own-move test (62.5 against 47.5) and is paid its 12.5 at once all the same, with no claim and no call.
   Within `bd` the mark takes from free coins what the close takes from the leg's floor, and the floor then stays for
   the next thirty days. That is a close and a new entry at the same price with no gate, as step 1's marks are. "Counting
   the fee as a move would refuse the settles on any reserve with other rows" is too strong, though: it asks
   `fee × x / n`, 2.5 KAS for a settle of 0.25 against 1,000 KAS of other rows. The decision is right for the other
   reason: a fee does not move with the other rows' prices.
6. **A reserve paid more fee than it loses by the price** (m, `ir15_checked_a_reserve_paid_more_fee_than_its_price_loss`).
   R of 100 is short 10 at 10 against A (A pays 50 bp) and 20 at 50 against D. At 20 days and 10.9, R's whole gain is
   +1 and its gain by the price -9. The test of the other rows is skipped (`gq >= 0`), and R's free coins rise from 45
   to 45.55. The same price move asked of the other row, 90, would have given it back. Skipping it is right: R's coins
   rise, and the leg's floor rises by 5 % of the price's part alone.
7. **Every line an applier controls.** `apply`:
   - `who`: two inputs, the third place repeating the second, `k != j`, neither the active input. Each redeem script
     is P2SH-checked.
   - `terms`, `leg`, `moving`: hashed to the statement's position; the leg is 111 or 129 bytes, bound by the root.
   - `t0` to `held`: the change's hash, in `stood`.
   - The reserve's four parts: R's state.
   - `r`: required to be the leg's market, scale and limit; never a choice of verdict.
   - `ageb`: read for nothing.
   - The lock time enters `stood` alone, never an amount.
   - `whole` is a function of hashed data, so no applier gives back a mark that pays, or applies one that does not.
   - The stray guard holds two inputs and two outputs of the id. The stater's output is P2PK at the last place less
     `4j`, past the inputs.

   `back`: the root is bound by the position's hash, and the side comes from `said`, which is bound. `ender` is the
   applier's choice and is paid 0.1 KAS. `bond >= 0.2 KAS` holds, the least bond.
8. **Bytes and stack.** 3,523, 2,538 and 5,221 bytes, as pinned (m: `sizes_and_stacks`). The apply's deepest stack is
   182 of 244 (budget 230) in every M2 test and in this review's applies, on paths with the fee, the other rows' loop
   and the give-back (m). Cell (c)'s probe (245 of 244) is not in the tree and was not reproduced.
9. **Races and timing.**
   - A settle lives to `t0 + 2,500` at the latest with `P_PRICE`, given back a grid step after it could be applied, and
     stated again from `t0 + 701`. Against the 4,320,000 DAA of five days, that is over a thousand tries.
   - A close, a liquidation, an exit and a settle all spend the position; the first to land stands.
   - While a settle stands, its side is not liquidated (M3): a default 70 s every 25 days, which needs the side above
     its floor (`mmr + g`) at the settle's price.
   - A lapse returns the position with both bonds and the clock unmoved.
   - Called R: given back (`either.rs` 2204).
   - The tool tests R as its file stands (step 1's note 1).
   - A disputed settle that nobody answers lapses with both bonds back. The same dispute holds a close: design 4.9,
     said.
10. **What the statement takes.** `count % 1000 == 1` admits one leg under any flag. The 249 count's flags are `K_A`,
    `K_B` and `MARK x (FEE_FLAG + m)`, so that is one leg with or without a fee. A leg the apply cannot read (not
    111 or 129 bytes, not futures) is never written by a match, and `back` gives back any stood mark without reading
    the leg. No kind 2 stands for good (IR11-5 holds).
11. **The shade of decision 1.** The loop's price is its reading moved 12 bp against the stater (E5). The next mark or
    close starts from the price stated, so the shade is taken once, at the first settle (0.13 of 0.25 at a reading of
    10, then 0.25 a settle at a flat price). One spread over any number of settles: the leg's end pays what a close
    alone pays at its own price (m: the telescoping tests).
    - Who gains: R holds the 0.12 KAS until the leg's end, nothing more.
    - Abuse: none found. The counterparty does not choose the loop's price. A right loop of the other side does not
      dispute it: 12 bp against the stater is within the tolerance, and a reading 15.54 bp above another reader's,
      moved 12 against the stater, is 3.5 bp in its favour at most, within the spread.
12. **A lied price.** Answered WRONG with the committee's citation by `KpfBiAnswerPriceHoldingFeeBehind`; a row without
    its fee WRONG by `KpfBiAnswerRowHoldingFee`; a right end RIGHT (m: `a_lied_fee_mark_is_answered_wrong`). An
    undisputed wrong row is given back by the apply, which recomputes the fee (Checked 3).
13. **Principles.** The fee is one signed number agreed at entry. The mark settles the net, price and fee in one gain,
    by one rule in both cells and both signs. No role is paid: the apply and the give-back are anyone's. The settle is
    the participant's own loop, never a delegate's.

## The founder's five decisions

1. **The settle of a small fee takes the gain out.** Not as built. The shade is harmless (Checked 11), but the job
   settles where nothing is at risk and takes margin out for it (IR15-2). Settle on what is at risk (IR15-2's
   correction 1). There, the gain is the price's move and the fee together and is seldom below the least. Where it
   is, wait. If small fees must be settled regardless, the alternative (the least waived for a clock 25 days old, +60
   bytes) is better than taking margin out.
2. **A fee is paid from free coins and asks no same move of the other rows.** Agree within the thirty days (Checked 5).
   Beyond them, count the excess as a move (IR15-1).
3. **Job settle on by default, at 25 days.** Agree with 25 days as the latest moment for a high fee: five days
   outlast any statement's life many times over (Checked 9). Disagree with "every leg, every 25 days": trigger on what
   is at risk (IR15-2), hold the bond to `--bond-max` (IR15-3), and tell the tickets' cost (IR15-4).
4. **Where R cannot pay the settle, the side closes.** Agree: a close is paid `el` at once, the thirty days among it
   (verified: `pay = min(asked, el)` whether R is called or not). The alarm should say when nothing is at risk, which
   as built it does not (IR15-2's correction 3).
5. **Cell (c) next, with the companion.** Agree, and decide by written state (IR11-4). The companion writes W's held by
   W's whole move and its basis, entries and floors by the price's part, as the apply writes R's. It holds W to
   `free' >= 0` with the fee counted, and W's bound stays in its basis and floors where W's side pays.

## Usability, said plainly

- A side that keeps the default jobs sees a mark every 25 days on each leg whose fee the reserve pays, its tickets
  renewed each time, and on a small leg its margin moved to its key until the loop tells it to close (IR15-2, IR15-4).
- A side that turns the settle off may later mark a long-unsettled high fee ahead of the reserve's other sides
  (IR15-1).

## Tests added

- `crates/kpf-protocol/tests/auditIR15_fee_mark.rs` (3 tests, engine; the helpers of `auditM2_fee_mark.rs` copied):
  - `ir15_1_a_fee_beyond_its_bound_is_paid_whole_where_a_close_calls` (IR15-1, AS BUILT)
  - `ir15_checked_within_the_bound_the_mark_and_the_close_agree` (Checked 5)
  - `ir15_checked_a_reserve_paid_more_fee_than_its_price_loss` (Checked 6)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR15_fee_mark`: 3 passed.
- `crates/kpf-cli/tests/auditIR15_cli.rs` (2 tests, command line, no node; the harness of `auditM2_fee_mark_cli.rs`
  copied):
  - `ir15_2_the_settle_where_little_or_nothing_is_at_risk` (IR15-2, AS BUILT)
  - `ir15_3_the_settle_stakes_beyond_bond_max` (IR15-3, AS BUILT)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR15_cli`: 2 passed.
- A test that shows a defect passes by asserting the behaviour as built, and says "AS BUILT" where it does. `[[test]]`
  entries added to both crates' `Cargo.toml`. No script, model, builder, tool code or existing test changed.
