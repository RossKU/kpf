# Review IR11: marks on the live forms, the design (7 December 2026)

**Scope.** `docs/DESIGN-MARK-LIVE.md` at commit `b73d2a0` (branch `par/mark`), a design on paper. Read against it: the
183 form's withdrawal (`KpfBiState`, `KpfBiAnswerWithdraw`, `KpfStmtApply`); the 249 form's statements, ends and price
answers (`KpfBiStateBehind`, `KpfBiStateLegsBehind`, `KpfBiAnswerCloseBehind`, `KpfBiAnswerPriceBehind`,
`KpfBiAnswerRowHoldingFee`), its payers (`KpfResApplyLeftBilateral` and its twins), `KpfResWithdrawBilateral`,
`KpfResCallPayBilateral`, the takes, `KpfBiNetBehind`, `KpfBiMergeBehind`; the statement machinery (`KpfStmtApply`,
`KpfStmtDisputePoint`, `KpfStmtVoid`, `KpfStmtAnswerRow`); the legacy 171 mark (`contracts/legacy/backed/KpfBackedAnswerMark.sil`,
`KpfResApplyMark*.sil`); `docs/DESIGN-RESERVE-SOUND.md` (with its As built sections), `docs/DESIGN-IR-CORRECTIONS.md` (E4,
section 7), `docs/ECONOMICS-AS-BUILT.md`, `docs/RESEARCH-RESERVE-EXPOSURE.md`, `docs/audit/REVIEW-IR9-exposure.md`; the
engine's stack limit in kaspa-txscript 2.1.0. Nothing compiled, run or sent to a node; no script, source or test changed.
`docs/PRINCIPLES.md` holds over this page.

Marks: **(c)** computed here with `node -e` (the design's reference terms: maintenance 5 %, g 50 bp, bond rate 1,000
bp, max delay 100 DAA, dispute period 600 DAA; fees f = 0.0096 KAS as the design takes them); **(m)** measured, quoted
from the file named; **(e)** estimated. Words as the design's: side A, side B; **R** the reserve that pays, **W** the
reserve that receives; **G** the gain moved; **the test** the design's R2 (its section 3.5); free coins what a reserve
holds beyond its floors `F` and what it owes.

## What to change in the design

1. **A stood mark not applied at once must be ended by anyone, for pay** (IR11-1). After the statement could first be
   applied and one grid step more (an age a script can prove), anyone gives the position back whatever the reserves
   hold, paid `ENDER_PAY` (0.1 KAS, as `KpfStmtVoid`) from the stater's bond. Strike "so nobody chooses it" (3.5): the
   stater chooses the time of a price fixed at `t0`.
2. **The test counts every other row, on either side** (IR11-2): `x` takes each other row's `|net|` part, not only rows
   on the marked leg's side; in the leg's own row, the part on its side as now. It is then exactly "no more than an
   immediate call would pay this leg".
3. **A give-back does not cost the side its close** (IR11-3): write the stater's cooldown as the first time its
   statement could be applied, made odd (`t0 + maxDelay + disputePeriod + 1`), not `t0 + 2,601`; or say "it closes from
   `t0 + 2,601`". The loop states a mark only where R passes the test with room at the statement's time; else it
   closes.
4. **The companion, if built, reads the paying reserve's written state, not its coins** (IR11-4).
5. **The statement holds what the apply needs** (IR11-5): kind 2 refused under the fee flag and of several legs until
   their applies exist; `asked` the last row's gain (not the stater's number); `outs`' value above `held` allowed in
   cell (a); the apply's stray guard said.
6. **Say plainly** (IR11-6 to IR11-10): marks that withdraw need no real move and are the first jam open to others; M1
   is the long liar's case (a short liar 25 of 30, 0.806, rising toward 0.833); 4.3's R1 numbers; fee legs round up a
   sompi a mark; a mark leaves the stater's cooldown odd for good (no merge or net by its key alone); the
   committee-posts work's `P_PRICE` keeps inside the cooldown by 101 DAA only.

**What holds.** The core is sound. A mark applied with the reserve in one transaction writes no note, so the legs and
the rows cannot disagree; `free' >= 0` with the new floor in `F'` keeps `held - owed >= F` (DESIGN-RESERVE-SOUND 4.1);
`KpfStmtApply` refuses a first entry of flag 3 (`KpfStmtApply.sil` 134-143), so no other script applies a kind 2 of 249
bytes; the shared scripts take kind 2 as the page says. And the test is better than the page claims: on a book whose
rows are all on the marked leg's side, it is exactly the bound "a mark takes no more than an immediate call would pay
that leg" (Checked 1). A lie by mark is never worth more than a lie by close (break-even below 0.833 at every size). The
findings are about time (a price fixed at `t0`, applied whenever), about rows on the other side, and about text.

## Summary

| | Severity | One line |
|---|---|---|
| IR11-1 | high | A stood mark is an option on the `t0` price. The apply has no deadline (no script can bound the present from above); where R fails the test at the standing, only R's side gives it back, unpaid; otherwise the stater waits, its side unliquidatable, and applies whole when R's coins come back. A long 10 at 10, mark at 13, price at 8 an hour later: A +22.85 KAS net instead of -10; R's side -22.85 instead of +10 |
| IR11-2 | medium | The test counts only rows on the marked leg's side. A reserve long one market and short another, both 25 % against it: the mark of 25 passes with nothing asked for the other leg; its counterparty is then paid 15 of 25 where an immediate call pays each 20. In random books, 12.9 % of marks the test passes take more than that share, up to 65 % of G above it; counting every row: none |
| IR11-3 | medium | A give-back writes the stater's cooldown, `t0 + 2,601`: the side that tried to bank its gain may not close for 190 s after it, at the moment R is short. Any transaction that lowers R's free coins before the apply makes it fail, a take of the owner's standing order by a friend among them |
| IR11-4 | medium | The companion of cell (c) decides by coins: "applied where that output holds G less than its input, given back where it holds no less". An applier leaves R's output at its input value: the main script applies, the companion gives back, W's gain is stranded in R's output beyond its state, burned. High if built as written |
| IR11-5 | low | The statement must refuse what the apply cannot take: an undisputed kind 2 on a fee position stands for good (no apply, lapse or void reaches it); `asked` is the stater's number unless held to the row (bond 1 KAS instead of 6: break-even 0.958); `sum <= held` refuses cell (a) |
| IR11-6 | low | Contention: the least gain binds only "settle only"; a side in the position marks at any move with 0.1 KAS out. The additions' jam is the owner's alone (IR9), so marks are the first jam open to others: 130 positions, about 1,250 KAS a day |
| IR11-7 | low | M1's 22.85 of 30 and 0.792 are the long liar's. A short liar leaves the counter margin (5): 25 of 30, 0.806; the break-even rises toward a close's 0.833 as the lie grows |
| IR11-8 | low | 4.3's R1 column: 10.84 to those who marked and 6.15 to the three, not 10 and 8.1. Fee legs do not telescope to the sompi (the fee rounds up at each statement) |
| IR11-9 | low | A mark leaves the stater's cooldown odd for good: the position is then merged or netted by the other side's key or by both, never by the stater's alone or by nobody |
| IR11-10 | low | The committee-posts work: a disputed price waiting `P_PRICE` = 1,800 makes a mark live to `t0 + 2,500`, inside the 2,601 cooldown by 101 DAA; the stale window of IR11-1 grows to about 250 s |

---

## IR11-1 (high): a stood mark is an option on the `t0` price

**Path.** The apply is "anyone, nobody signs", after the statement stood, with `KpfStmtApply`'s tests (design 3.5;
`KpfStmtApply.sil` 100-116): `landed >= t0`, `landed - t0 <= maxDelay`, a dispute period. Nothing bounds it from above,
and nothing can: a script reads lock times and landings, never the present's upper bound (REVIEW-IR9, Checked 5). Its
outcome is the reserves' state at the apply: whole where R passes, given back where it fails. The price, G and the new
entry are those of `t0`.

- Where R passes at the standing, the stater's loop applies at once: fine.
- Where R fails at the standing, the design's answer is "whoever wants the position back applies it". That is R's side
  alone: the stater wants it whole, nobody else is paid to give it back (a give-back is no lie; no bond goes to anyone).
  Where R's owner runs no loop, or its loop is down, the statement stays. It holds the position: R's side states no
  liquidation of the stater while it stands (design 4.5). When R passes again (the owner adds coins to trade, a
  counterparty's loss is paid in, a leg leaves), the stater applies whole at the `t0` price: where the market has since
  gone against it, it is paid a gain the market took back; where the market went its way, it loses nothing (its leg goes
  on from the new entry). A one-sided option, its strike the `t0` price.
- A reserve near its gate fails the test at every 5 % move (design 4.2: the 86.3 KAS book pays no mark), so stood,
  unapplied marks are the ordinary case for a reserve that keeps little free.

The design's "the outcome is the reserves' state at the apply, so nobody chooses it" is wrong: the stater chooses the
time, and the price does not move with it.

**Numbers** (c). The reference book: A long 10 at 10, margin 10, in the position; B short behind R. At `t0` the price is
13 (true); A states kind 2 with all above its floor out (32.85). At the standing R fails the test; nobody gives it back.
An hour later the price is 8, and R's owner adds coins for a new trade: R passes, A applies.

| | A takes out | A's leg after | R's side recovers | A net | R's side net |
|---|---|---|---|---|---|
| Applied an hour late | 32.85 | long 10 at 13, margin 7.15, owing 50 at 8 | 7.15 (A bankrupt) | **+22.85** | **-22.85** |
| Given back at the standing | nothing | long 10 at 10, margin 10, owing 20 at 8 | 10 (its margin) | -10 | +10 |

A swing of 32.85 KAS on 100 KAS of notional, paid from coins R's other counterparties would otherwise be paid from. The
same holds with fees: R's owner pays every give-back's apply (0.016 KAS, e) for each mark a counterparty states against
a reserve that fails, one a position every 2,601 DAA; the design's "the counterparty pays none" (4.4) is not so.

**Proposed correction.**

1. After the statement could first be applied and one grid step more (the statement object's age, `ageb >=
   disputePeriod + 100`; for one that stands again, its own age 100), anyone may give the position back whatever the
   reserves hold, paid `ENDER_PAY` (0.1 KAS, as `KpfStmtVoid`'s late refund pays whoever ends it) from the stater's
   bond, the rest of the bond back. The whole path stays valid; the stater applies within the step or races. Every
   loop, not only the owner's, then ends stale marks for pay. About +60 bytes in the apply (e).
2. Say it: "a mark stands at its `t0` price for one grid step after it could be applied; after that anyone gives it
   back". The stater's side is not liquidated while it stands: said with the hold (M3).
3. The test at the apply is unchanged; nothing reads a price there.

## IR11-2 (medium): the test counts only rows on the marked leg's side

**Path.** The design's `x` is the payer's: "every row the reserve keeps on the leg's side, of any market"
(`KpfResApplyLeftBilateral.sil` 284-311; a row's net counts only where its sign is the leaving leg's, 302). A row where
R is on the other side is taken to gain at the same move. Across markets that need not be so: R long one market and
short another loses on both when the first falls and the second rises. The test then asks nothing for the second leg,
and a mark takes free coins the second leg's counterparty would share in a call. The design says (0.4, 4.3) "no mark
takes what another side's same move needs"; that is true only of legs on the same side.

**Numbers** (c). R long 100 KAS in market 1 (A1's counterparty position) and short 100 in market 2 (A2's); floors 10;
R holds 40 (30 free). Both markets move 25 % against R: A1 gains 25, A2 gains 25; R owes 50 and holds 40.

| | A1 | A2 | R's rows after |
|---|---|---|---|
| A1 marks (the test: `free' = 40 - 25 - 8.75 = 6.25 >= 0`, `x` on the long side nothing): paid 25; then A2 closes: floor 5 at once, claim 20, R called; 10 left for the claim | **25** | **15** | A1's leg at 75 |
| An immediate call (both claim, by floor) | 20 | 20 | |
| The test counting every row (`25 x 100 / 100 = 25 > 6.25`): given back; the largest mark it lets through on this book is 15.38 | as a close | as a close | |

Random books (c; 2 to 5 rows of one market each, either side, moves 0 to 50 % against R, R holding its floors and up to
1.2 times what it owes): of 188,737 marks the test as designed passes, 24,434 (12.9 %) take more than the marker's
share in an immediate call, the worst 65 % of G above it. Counting every other row: 0 of 107,309. With every row on the
marker's side: 0 of 114,089 for the test as designed (Checked 1).

The as-built close has the same gap (DESIGN-IR-CORRECTIONS, E4, "Leaves open": "a reserve hedged across markets is judged
a row at a time"); a close by A1 at that moment takes the same 25. What the mark adds is that the side stays in the
position and may do it again every 2,601 DAA.

**Proposed correction.** In the mark's test, `x` sums every other row's `|net|` part of its entries, whatever its side;
in the marked leg's own row, the part on the leg's side as now (one market's own opposite legs do gain at its move).
Cost: a reserve hedged across markets pays fewer marks; those sides close. The payer is not changed by this (a stricter
call there calls set-off books early, the founder's E4 choice); a mark that fails a stricter test is only given back.

## IR11-3 (medium): a give-back costs the side its close

**Path.** "Otherwise the position is given back: the object is the position the statement binds (the stater's cooldown
written, as a lapse writes it)" (3.5), and "the side may close as today (its floor at once)" (0.4). The bound position
carries the stater's cooldown `t0 + 2(maxDelay + 2 disputePeriod) + 1 = t0 + 2,601` (`KpfBiStateBehind.sil` 276-278),
and a close is stated only at or after it (176). A give-back lands at `t0 + 700` at the earliest: the side then waits
190 s more, 260 s from `t0`, for its close.

A give-back happens exactly when R is short of free coins, when closing early matters (other sides' closes come first;
the price runs). And anyone who lowers R's free coins or raises its rows before the apply makes the mark fail: another
counterparty's close paid whole, a hedge, or a take of the owner's standing firm order by the owner's friend just before
the stater's apply (the order rested its minute long before; a take needs R's output 20 DAA quiet, an apply nothing). So
an owner that wants no mark paid makes each one fail, and the side that tried loses 260 s of exit each time. The tool's
loop is to mark where asked (`--withdraw-surplus`) and for the fee's 25-day settle (design 7.6).

**Proposed correction.** The give-back writes the stater's cooldown as the first time its statement could have been
applied, made odd: `t0 + maxDelay + disputePeriod + 1` (701 at the reference terms; odd, so the parity rule of
`docs/spec/forms.md` holds). The side closes at the next grid time. It opens no hold-off: a right kind 2 is stated only
above the floor, 1 % above the line (4.4), and a wrong one is answered at point 0 in seconds. Or, failing that, say "it
closes from `t0 + 2,601`". In both cases the loop states a mark only where R passes the test at the statement's time with
room for the notes it sees pending, and closes otherwise.

## IR11-4 (medium): the companion decides by coins

**Path.** 3.9: if cell (c) in one script passes a stack of about 200, the receiving reserve moves to
`KpfResSettleBilateral`, "which holds it to the statement shown and to the paying reserve's output (applied where that
output holds G less than its input, given back where it holds no less)". The main script, applying whole, writes R's
state with `held - G` and asks R's output to hold **at least** its input less G, as every script asks a value. An
applier (anyone) leaves R's output at its input value: the main script's test passes (whole: the position's leg at its
new entry, R's state paid); the companion sees R's output no less than its input and gives W back as it was. W's gain is
in neither W nor any key: it sits in R's output beyond R's state. No script pays a reserve's value above its state's
`held` (the withdrawal and the payers ask outputs at least the input less what they pay), so it stays there for good.

**Numbers** (c). Cell (c), W's owner's side long 10 at 10 marked at 13: G = 30 leaves R's state and reaches nobody; the
leg is at 13, so W's side has lost 30 KAS, for one apply's fee (0.026 KAS at four times, e). Anyone can do it to any
mark of cell (c) that passes the test.

**Proposed correction.** The companion reads the decision from a state the main script writes, not from a value: R's
output's script (its state as it was: given back; else applied), or the position's output (the position `outs` names:
applied; the bound position: given back). And the design's plan-on-four-times stack (240) is no reason to split before
measuring: rebuild D's measured stacks came in at the "mine" column (Checked 6).

## IR11-5 (low): what the statement must hold

- **What the apply cannot take.** The end refuses a fee leg in the first step (3.4, 1), but only where disputed. An
  undisputed kind 2 on a position under the fee flag stands; `KpfStmtApply` refuses its flag 3; the new apply refuses a
  leg of 129 bytes; no lapse reaches it (no dispute) and no void (it landed in time). The position, and R's leg, its
  floor and its keep, are locked for good. The same for anything else the apply cannot apply. The statement reads the
  count's `f` (`docs/spec/forms.md`, the 249 count) and must refuse kind 2 under it until the fee branch, and of several
  legs (already: the fixed part of several legs fails `KpfBiStateBehind`'s form test, 132-133).
- **`asked`.** 3.3 takes E2's rule "as it stands", in which `asked` is the stater's number, held by the end through the
  note's hash. Kind 2 writes no note. Unless the statement sets `asked` to the last row's gain where the loser is behind,
  a liar states `asked` 0 and stakes the base bond: 1 KAS in the reference book instead of 6, break-even 0.958 instead
  of 0.792 (c).
- **`sum <= held`** (`KpfBiStateBehind.sil` 242) refuses cell (a), where the new position holds `held + G - amount`.
- **The stray guard.** The apply counts the id's inputs (the statement and each reserve) and outputs, as the payer does
  (`KpfResApplyLeftBilateral.sil` 147-151, 398-400).

## IR11-6 (low): contention

The design bounds marks as a jam by "each mark needing a real move (0.5 % of the notional)" and calls "the additions'
jam (0.2 KAS every 2 s, IR9) cheaper and already open" (4.4, M4). Neither holds. The least gain binds only "settle only"
(3.4, 4): a side in the position marks with `amount` 0.1 KAS at any G, nothing included; a give-back needs none. And only
the owner adds to R (`KpfBackedDeposit`: side A's key, the reserve's owner; REVIEW-IR9, Checked 6: "nobody but the owner
can jam R for long"). Marks are the first jam open to others, bounded by the cooldown alone: 130 positions facing R keep
it spent every 20 DAA, about 1,250 KAS a day of fees (c: 130 x 332 x 0.029). It stops R's takes and the owner's firm
cancel (40 DAA unspent); closes go on (a payer needs no quiet), and when it stops every take has 20 DAA first. Say it so.

## IR11-7 (low): M1's numbers are the long liar's

M1 (22.85 of 30, 0.792) takes A long, whose floor rises with the lied price (5.5 % of 130 = 7.15). A short liar's floor
falls with it, to the counter margin the reserve's order asked (the maintenance at entry, 5 KAS: IR9's rule). A short 10
at 10, lie 7, truth 10: out 35, left 5, net **25 of 30**, break-even **0.806** (q = 1), 0.99962 (q = 0) (c). As the lie
grows the floor is the counter margin and the break-even tends to a close's, `1 / (1 + 2r)` = 0.833: 0.816 at a long's
lie to 20, 0.825 at a short's lie to 1 (c). "Worth less than a close's lie" holds at every size; "22.85" is not a bound.

## IR11-8 (low): numbers and rounding

- **4.3, R1.** By the test the page states (the close's, floors credited, the new floor kept) on the 86.3 KAS book: 7
  marks paid (as the page says), then **10.84** each to those that marked and **6.15** to the three that did not (c), not
  10 and 8.1 (both sum to 94.3). R1 is worse for those that did not mark than the page says. The R2 column reproduces:
  none at 86.3; five at 120, then 15.04 and 10.56 (c).
- **Telescoping.** Futures marks telescope to the sompi: the row's gain and the payer's `we` are both `quoteAt`, rounded
  down each (`KpfStmtAnswerRow.sil` 77-81, 295-297; `KpfResApplyLeftBilateral.sil` 197-198). A fee leg's fee is rounded
  up at each statement (`KpfBiAnswerRowHoldingFee.sil` 271): k marks cost the fee's payer up to k sompi more than one
  close. "To the sompi" for futures; "within a sompi a mark" for fees.

## IR11-9 (low): a mark leaves the stater's cooldown odd for good

A statement writes an odd cooldown, and the parity tells "has stated on this position" from then on. `KpfBiNetBehind`
(224-236) and `KpfBiMergeBehind` (242-256) take a side's time odd only where the other side signs. After a mark, the
position is merged or netted by the other side's key alone or by both; by the stater's key alone, or by nobody, no
longer, so a later hedge of it by the stater stays a second position. The 183 tool says so of a withdrawal (review
T32-8, in the loop's help); on 249 a loop that marks every fee position every 25 days makes every such position so.
Say it with the mark.

## IR11-10 (low): the committee-posts work

The branch adding members' kept signatures on a dispute lets a disputed price wait up to `P_PRICE` = 1,800 DAA before
it lapses. A mark is answered as a close is (the price answers take kinds 2 to 4: `KpfBiAnswerPriceBehind.sil`
181-182), so no script conflicts. The times do, a little:

- A disputed mark lives to `t0 + 100 + 600 + 1,800 = t0 + 2,500`, inside the cooldown `t0 + 2,601` by 101 DAA. That holds
  while `P_PRICE <= maxDelay + 3 disputePeriod` (1,900 at the reference terms); a dispute period of 300 with the same
  `P_PRICE` gives a cooldown of 1,401 and a life of 2,200, so a lapsed statement is followed by the next at once (row 4's
  "one life in two" lost, for every kind). The cooldown should count `P_PRICE` on that branch.
- IR11-1's stale window and the time the stater's side cannot be liquidated grow from about 70 s to about 250 s for a
  disputed mark; a friend's dispute of one's own right mark (ECONOMICS row 4) holds the position 2,500 of every 2,601
  DAA where no member posts.

---

## Checked, no finding

1. **The test is the floor share, on one-sided books.** Let `L` be the call's level at the mark's moment (what R holds
   beyond every floor over the floors, every open leg counted, `KpfResCallPayBilateral.sil` 204), `n` the marked leg's
   entry notional, `f` its floor, `x` the other legs' entries. For a long leg `F' = F - 0.05 G`, so the test
   `held - G - F' >= G x / n` gives `L f >= G - 0.05 G n / (n + x) >= G - f`: G is at most the leg's floor and its
   floor's share, what an immediate call would pay it, whatever the other legs' moves (a short leg: more so). Random
   one-sided books: 0 of 114,089 over (c). This is what makes IR11-2's correction enough.
2. **The design's numbers.** 4.1: the line price of cell (b) 9.4241, G 5.759, W's floor at it 4.712; cell (c)'s 6.5 and
   23.5; break-evens 0.833 / 0.99968 (close), 0.792 / 0.99958 (M1), 0.851 / 0.9983 (cell b, W gave its coins away)
   (c). 4.2: 31.55 free against 45 (c). 4.4: the shade, 15, 20.12 and 30 (c); holds 26.9 % (c). 3.6: the gate's 91.4 %
   and the floor's 95 % (c).
3. **Shared scripts.** `KpfStmtDisputePoint` takes kinds 2 to 15 and lapses kinds below 5 with both bonds back
   (126-128, 209-222); `KpfStmtVoid` shows 282 bytes for kinds 2 to 4 (178-180); `KpfStmtAnswerRow` and the price
   answers take kind 2 (`KpfStmtAnswerRow.sil` 198-199; `KpfBiAnswerPriceBehind.sil` 181-182); the price answer holds
   the stater's own side to the spread by its key, so a kind 2 of either side is held as its close would be
   (`KpfBiAnswerPriceBehind.sil` 245-263). `KpfBiAnswerCloseBehind` refuses kind 2 and `KpfBiAnswerWithdraw` 249
   bytes. The 171 mark wrote a note and an IOU and read no row (`KpfBackedAnswerMark.sil` 279-286); the live design
   is stricter on every count.
4. **Races.** A liquidation: the statement holds the position (IR11-1 for how long). A call: given back, never caused.
   The exposure rule and IR9's firm order: a mark places and cancels nothing; its apply spends R, so takes wait 20 DAA
   and the owner's cancel 40, the order the IR9 correction chose. A hand-over, a merge, a net: the position is held;
   R's other positions race only for R's output. A lie that stood undisputed and then fails the test is given back with
   its bond: it cost fees and moved nothing.
5. **"A side behind banks room, not coins" and principle 8.** Consistent. W's held and its withdrawal's keep both rise
   by G (the basis moves with the entry, `KpfResWithdrawBilateral.sil` 104-127): what its owner may withdraw is
   unchanged, its gate gains 91.4 % of G. A reserve's margin is pooled and moves between its owner's positions by
   itself; principle 8 asks that either way be open, not that both give the same liquidity. Coins out of a banked gain
   come by closing the leg, as the T39 rule (no price at a withdrawal) requires.
6. **The stack.** 244 is the engine's limit: kaspa-txscript 2.1.0, `MAX_STACK_SIZE`, the data and alt stacks together,
   checked after every opcode; the script size limit is 1,000,000 bytes, not binding. The project's own budget is 230
   (DESIGN-RESERVE-SOUND, P4), so 240 at four times means a split by the design's own rule. But rebuild D's stacks
   landed at the "mine" column, not at four times: `KpfResTakeLeg` 163-166 (mine 161, four times 173),
   `KpfResApplyLeftBilateral` 138 (135 / 165), `KpfResApplyLeftManyBilateral` 151 (137 / 167),
   `KpfResCallPayBilateral` 159 (146 / 182) (m: DESIGN-RESERVE-SOUND, "As built, rebuild D"). Cell (c) in one script
   is likelier near 175 to 190: measure step 3 first. The four-times rule is a rule for bytes.
7. **Principles.** Three parties, no role paid (the apply and the proposed give-back are anyone's acts, as a void's and
   an answer's are); one signed fee settled net with the price (3.8); two switches; the rule the same in every cell in
   kind: on 183 a loser's margin is marked to its line, on 249 a reserve pays from free coins with every floor kept,
   because a reserve's margin backs many legs.

## The founder's eight questions

1. **One rule, `position withdraw`.** Agree; give it the name `position mark` for a side behind, which withdraws nothing.
2. **Nothing happens where the reserve cannot pay whole.** Agree, with IR11-1 (a stood mark not applied at once is given
   back by anyone, paid) and IR11-3 (the give-back does not cost the side its close).
3. **R2.** Agree, counting every other row on either side (IR11-2): then a mark never takes more than an immediate call
   would pay it (Checked 1). R1 moves more to those who mark than the page says (IR11-8).
4. **No band.** Agree: futures telescope to the sompi and E5 holds the shade to one spread; fee legs within a sompi a mark.
5. **The least for "settle only".** Agree; it does not bound marks that withdraw (IR11-6), so say that.
6. **Room, not coins, for a side behind.** Agree and tell: consistent with principle 8 (Checked 5).
7. **Marks by both.** Agree: not now.
8. **The order.** Agree; measure the one-reserve apply's stack before cell (c), and fee legs may come before cell (c),
   since a fee mark is what shrinks N5.
