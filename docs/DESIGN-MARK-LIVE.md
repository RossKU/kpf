# Design: marks on the live forms (7 December 2026)

Status: a design by one protocol designer, at branch `par/mark` from `944c2ef`, written a second time after review
IR11 (`docs/audit/REVIEW-IR11-mark-design.md`). The first writing was on paper; steps 1 to 3 of the build order are
built since, and where they and this page differ the code is the fact ("As built, step 1", "As built, step 2: fee
legs" and "As built, step 3: both sides behind", at the end). `docs/PRINCIPLES.md`
holds over this page. It answers the founder's decision of 7 December 2026 (three kinds of position; the 171-byte
family's features ported to the live forms, marks first). The founder accepts the eight recommendations of section 9
and the reviewer's agreement with them, with the reviewer's changes.

**Second writing (IR11).** What changed from the first writing (commit `b73d2a0`), each to close a finding of the review:

- **IR11-1 (high), a stood mark is an option on its `t0` price.** A stood mark that is not applied within one grid
  step (100 DAA) after it could first be applied is given back by anyone, whatever the reserve holds, paid `ENDER_PAY`
  (0.1 KAS, as `KpfStmtVoid`) from the stater's bond, the rest of the bond to the stater (3.5, 4.5). "So nobody chooses
  it" is struck: the stater chose the time; now it has one grid step.
- **IR11-2, the test counts every other row.** In the mark's test `x` sums the `|net|` part of every other row of the
  paying reserve, whichever side it is on; in the marked leg's own row, the part on the leg's side, as the payer does
  (3.5). A mark then takes no more than an immediate call would pay that leg, on every book.
- **IR11-3, a give-back does not cost the side its close.** A give-back writes the stater's cooldown as the first time
  the statement could surely have been applied, made odd: `t0 + maxDelay + disputePeriod + 1` (701 at the reference
  terms), so the side closes at the next grid time (3.5). The tool states a mark only where the paying reserve passes
  the test at the statement's time (7, 6).
- **IR11-4, a companion reads written state.** If cell (c) is ever split, the companion decides by the state the main
  script writes (the paying reserve's output script, or the position's), never by an output's value (3.9).
- **IR11-5, the statement holds what the apply needs.** Kind 2 is refused under the fee flag, of several legs, and of
  both sides behind until their applies exist; `asked` is the last row's gain where the loser is behind, not the
  stater's number; the outputs' sum test does not refuse cell (a), where the position holds more after; the apply
  counts the id's inputs and outputs (3.3, 3.5).
- **IR11-6 to IR11-10, said plainly**: contention (4.4), the short liar's 25 of 30 at 0.806 (4.1, M1), 4.3's R1 numbers
  corrected (10.84 and 6.15), fee legs within a sompi a mark (4.4, 4.6), a mark leaves the stater's cooldown odd for good
  (4.8), and `P_PRICE` keeps inside the cooldown by 101 DAA only (4.9).

Marks on numbers: **(c)** computed here by `node -e` from the reference terms of `docs/ECONOMICS-AS-BUILT.md`
(maintenance 5 %, tolerance g 50 bp, bond rate 1,000 bp, max delay 100 DAA, dispute period 600 DAA); **(m)** measured,
quoted from the page or test named; **(e)** estimated; **(a)** assumed. Byte estimates are given twice: my reading, and
the copied part plus four times the new part, because past estimates came in three to four times low (IR6-11). **Plan on
the second.** Words: side A, side B; **R** the reserve of the side that lost, **W** the reserve of the side that won;
**G** the gain moved; **free coins** what a reserve holds beyond its floors `F` and what it owes.

## 0. The answer first

1. **A mark in the 171 family** let side A take out what one leg had gained without closing it: the leg was entered
   again at a price that left twice the tolerance in it (the band), the reserve paid the gain to A's key as far as it
   held, the rest an IOU, and the reserve's basis moved by the same amount so its equity stayed whole (section 1).
2. **The 183 form already has it**, under another name: a withdrawal of the whole (kind 2, `KpfBiState` and
   `KpfBiAnswerWithdraw`) enters every leg again at its stated price, moves the gain to the winner's margin and pays the
   stater what is above its floor. **No script changes on the 183 form.**
3. **The 249 form gets the same kind 2, with one rule for all three cells**: each side's gain or loss to the statement's
   time is settled where that side keeps its margin (in the position, or in its own reserve); every leg starts again
   from its stated price; a side in the position may take out what is above its floor. The part that touches a reserve
   is applied **in one transaction with the reserve(s)**, not by a note applied later, so the position's legs and the
   reserves' rows never disagree.
4. **A reserve pays a mark only from free coins**, and only where, after it and with every floor kept (the marked leg's
   at its new entry), it still holds free the same move for every other row it keeps, on either side (in the marked
   leg's own row, the part on the leg's side). Otherwise nothing moves: the position is given back as it was, the
   stater's cooldown at `t0 + maxDelay + disputePeriod + 1`, and the side may close at the next grid time (its floor at
   once). A stood mark not applied within one grid step after it could first be applied is given back by anyone, paid
   0.1 KAS from the stater's bond. **A mark never takes a floor, never writes a claim, never calls a reserve, and is
   given back while either reserve is called.**
5. **No band.** A close on the live forms takes none, and E5 holds a stater's own shade to the citation's spread; marks
   telescope, so any number of them followed by a close pay what the close alone pays, to the sompi (c).
6. **Scripts**: `KpfBiStateBehind` takes kind 2 (changed); `KpfBiAnswerWithdrawBehind` answers its end (new);
   `KpfBiApplyWithdrawBehind` applies it with the reserve(s) or gives the position back (new); for both sides behind a
   small companion if the stack asks it, deciding by the state the main script writes (IR11-4). No shared statement
   script, payer, call, withdrawal, take, net or merge changes. About 10,000 bytes more at my reading, 19,000 to 20,000
   at four times (section 3.9).
7. **What it is worth**: a gain banked without the exposure rule's minute, a second spread and a new entry: about
   0.029 KAS a mark against 0.044 and 0.12 of shade for a close and a new entry on 100 KAS (e). A side behind banks
   room for new trades (about 91 % of the gain), not coins it can withdraw while the leg is open (c).
8. **The worst it adds**: a lie by a side in the position is worth its gain less the floor it must leave behind (22.85
   of 30 KAS in the reference book for a long liar, break-even 0.792; 25 of 30 for a short liar, 0.806; rising toward a
   close's 0.833 as the lie grows, never above it, q = 1, c); a lie by a side behind
   leaves the coins in its own reserve, where the victim's next close reaches them. Marks made early on a reserve that is
   called later have banked their part whole (section 4.3): told, as for closes.

## 1. What a mark did in the 171 family

The founder's model: "a gain becomes usable by a mark, which the other side signs or which waits a dispute period"
(`docs/GOAL.md` 29); "the entry is moved to a signed price, so that the gain becomes margin" (45); row 4 of the goal (13).
The 171 family built the second way (`docs/ARCHITECTURE.md` 16.3, 16.9 to 16.11):

| What | Where |
|---|---|
| Side A states (kind 13 of `KpfStmtState`) that leg `skip` is from now entered at a price it says; no unit moves, the leg stays in its market with its size | `contracts/legacy/backed/KpfBackedAnswerMark.sil` 3-26, 154-160 |
| Side A's alone, at or after the position's time, of a leg that gained something up to the new entry; it writes A's next time, `t0` + 2 (max delay + 2 dispute periods) | 254, 259-264 |
| The band: what the leg keeps unrealized beyond its new entry is at least the band a close of it takes (twice g of its notional), so a mark and the close together ask what the close alone asks | 266-268; `crates/kpf-protocol/src/backed.rs` 596-614 (`mark_entry`, the nearest entry, 64 price steps) |
| The position passes a withdrawal's test (coins less a note's least at least the maintenance and tolerance of all legs, and what the others lost) | 270-277 |
| Applied: the position with the leg at its new entry, and a note of kind 13 (the leg as it was, the new entry, A's key, the gain asked) | 279-286; `backed.rs` 1041-1068 (`c_mark_end`) |
| The note: the gain is recomputed from the leg and its two entries, and a note asking anything else is applied by nothing; the basis moves by exactly the gain, so the reserve's equity is the same at every price; no row is read, whatever the rows hold by then (N13) | `KpfResApplyMark.sil` 3-16, 113-147 |
| Paid to A's key as far as the reserve holds; the rest owed and written as an IOU | 155-197; `crates/kpf-protocol/src/reserve.rs` 1178-1190 (`marked`, `marked_class`) |
| Under a call nothing is paid; the ask is counted in the first class, or the second where the leg is young at the call | `KpfResApplyMarkCalled.sil` 156-189 |
| The statement's bond holds 5 KAS for the note (`NOTE_BACK`), at the apply, the lapse and the void | `contracts/KpfStmtApply.sil` 150-160; `KpfStmtDisputePoint.sil` 187-194; `KpfStmtVoid.sil` 171 |
| Builders and tests (behind the feature `legacy`) | `crates/kpf-protocol/src/thin_build.rs` 3281, 3624-3650, 4710; `tests/thin_withdraw.rs` 2755 (`a_gain_is_taken_out_of_a_leg_that_stays_and_the_band_is_taken_once`), 2951, 6050; `Cargo.toml` 274-278 |

What review 59 and 60 left (ARCHITECTURE 16.8, 16.10): marking a leg that lost was built and taken back (N15: it cost the
user the band at every dip that came back); F107 (a mark, a fall of the band, the leaving: the band not taken) was said,
not closed; F108 (a mark's note not yet applied ends a draw) was closed in `KpfTDrawNote`. The band was there because
the 171 close takes a band and states within g on both sides; neither is true of the live forms (section 2).

## 2. What the live forms have, and what they lack

- **183**: kind 2 is a withdrawal of the whole (`KpfBiState.sil` 187-189, 242-256): every leg entered again at the
  last row's price (its second chain, `KpfStmtAnswerRow.sil` 336-346), A's gain moved to A's margin, the amount (0.1 KAS
  at the least) to the stater. Its end (`KpfBiAnswerWithdraw.sil` 222-297): the stater is the side's key, no margin
  below zero, the side keeps its floor (the maintenance and g of its notional, or the counter margin asked of it, at
  most its due), and the other side is not left below its line (the maintenance less g). Applied by `KpfStmtApply` (flag
  0, the position; flag 1, the amount). The tool has it: `position withdraw`, the loop's `--withdraw-surplus`
  (`crates/kpf-cli/src/bilateral_cmds.rs` 123, 161). That is a mark.
- **249**: no withdrawal at all. `KpfBiStateBehind.sil` 126-128 takes kinds 3 and 4 only ("no withdrawal is stated on
  a position of this form"; `docs/DESIGN-RESERVE-EITHER-SIDE.md` 9.7 lists it as a twin still to build). Every end writes
  one note of kind 33 to one reserve (219-231), applied later by a payer (`KpfResApplyLeftBilateral`).
- **The shared machinery takes kind 2 as it is**: the row answer (`KpfStmtAnswerRow.sil` 198-199) and the price answers
  of this form (`KpfBiAnswerPriceBehind.sil` 181-182, `...LegsBehind` 187-188, `...HoldingFeeBehind` 188-189, the fee
  row `KpfBiAnswerRowHoldingFee.sil` 194-195, which moves the fee's clock in the second chain, 276-283) answer kinds 2
  to 4; the dispute takes kinds 2 to 15 (`KpfStmtDisputePoint.sil` 126-128) and lapses kinds 2 to 4 with both bonds back
  (210-221); the void's late refund is of kinds 2 to 4, 282 bytes shown for this form (`KpfStmtVoid.sil` 178, 202).
  Kind 13 would ask the default library's row answer to change and carries the 171 note's `NOTE_BACK`. **So the mark on
  249 is kind 2.**

## 3. The design

### 3.1 The rule, the same in every cell

**A withdrawal of the whole (kind 2): every leg is entered again at its price stated at `t0`; each side's gain or loss to
then is settled where that side keeps its margin; the stater then takes out `amount` of its own margin in the position,
keeping its floor; nobody is left below its line.** Either side states it, of its own side, by its key; a stranger
never. A side behind has no margin in the position, so it states only a gain, with `amount` nothing. A side that lost
states it only to take something out (`amount` at least 0.1 KAS), as on 183. With `amount` nothing ("settle only")
the gain moved is at least the larger of 0.2 KAS and g of the leg's notional at its entry (0.5 KAS on 100 KAS, c).

| Cell | Winner | Loser | G goes | Spent with the statement |
|---|---|---|---|---|
| 183 | in the position | in the position | the loser's margin to the winner's (built) | nothing |
| 249 (a) | in the position | behind R | R to the position, into the winner's margin | R |
| 249 (b) | behind W | in the position | the loser's margin out of the position into W | W |
| 249 (c) | behind W | behind R | R to W | R and W |

In every 249 cell the reserve that pays passes **the mark's test** (3.5) or nothing moves. The gain waits what a close's
gain waits: the grid time, the max delay, a dispute period (about 70 s; ECONOMICS "Times").

### 3.2 The 183 form

No script changes. Its rule is section 3.1's: the amount at least 0.1 KAS, so no "settle only" (it would change only
entries: a gain in a margin and a gain unrealized count the same there), and no least gain. Its gain goes to the
winner's wallet by the stater's withdrawal; to another position by an addition (principle 8's own hand). A mark signed
by both with no wait (the founder's "which the other side signs") would be a small new script on this form alone;
question 7.

### 3.3 The statement: `KpfBiStateBehind`, kind 2 (changed)

- `kind == 2 || kind == 3 || kind == 4`. For kind 2: the stater is the key of the side said (no stranger's branch);
  `said` as a 183 withdrawal (116 bytes, `skip` nothing, the market fields empty, one row of 112); `t0` on the grid; the
  side's cooldown passed and written (278), as every statement.
- **What the apply cannot take is refused here** (IR11-5): an undisputed kind 2 on a position the apply cannot apply
  would stand for good (`KpfStmtApply` refuses its flag 3, no lapse reaches it undisputed and no void once it landed in
  time). So kind 2 is refused under the count's fee flag (`f`), of several legs (already: the fixed part of several
  legs fails the form test, 132-133), and, until cell (c)'s apply exists, where both sides are behind. Each is taken
  once its apply is built.
- `amount` is nothing or at least 0.1 KAS, and nothing for a side behind; no margin of a side in the position falls
  below nothing.
- `outs` is **one entry of 41 bytes with the flag 3**: the new position's state hash (the legs at their stated prices,
  the box margins moved by A's gain where they are in the position, the stater's amount out, the stater's cooldown
  written) and the value it holds, **computed here from the last row**, as `KpfBiState` holds a withdrawal's outputs
  (review T29-6). `KpfStmtApply` takes only the flags 0 and 1 in its first entry (`KpfStmtApply.sil` 134-140), so **it
  can never apply a kind 2 of this form**: only the apply of 3.5 does, with the reserves. The value is `held + g_in -
  g_out - amount`, above `held` in cell (a): the outputs' sum test of the ends (`sum <= held`, 242) is not asked of kind
  2 (IR11-5).
- The bond, E2's rule as it stands (256-270), with **`asked` held to the last row** (IR11-5): `ns` is the side behind,
  and `asked` is the gain of the side in the position where that side won (R pays it), nothing otherwise; a stated
  `asked` of anything else is refused. (Kind 2 writes no note, so nothing else would hold the stater's number: a liar
  would state `asked` nothing and stake the base bond, 1 KAS instead of 6 in the reference book, break-even 0.958.) A
  mark that asks another's reserve stakes twice G at the bond rate (a fifth of G), capped by what that reserve holds
  where shown (and shown where G is above what the position holds).
- Bytes: about +350 mine, +1,400 at four times (3.9).

### 3.4 The end: `KpfBiAnswerWithdrawBehind` (new; point 0 of kind 2)

`KpfBiAnswerWithdraw` read for 249 bytes, with `KpfBiAnswerCloseBehind`'s switches (226-232). Right where all hold:

1. one row, its chain the position's root; the count one leg (`count % 1000 == 1`) and, in the first step, no fee flag;
   `skip` nothing;
2. the stater is the side's key; the position holds its margins and 1 KAS a side behind;
3. the side said is in the position, or behind with `amount` nothing and A's gain on its side above nothing;
4. `amount` nothing or at least 0.1 KAS; nothing only where |G| is at least max(0.2 KAS, g x the leg's notional at
   entry) and the side won;
5. a box margin moves by A's gain (`am' = am + g`, `bm' = bm - g`, each only where that side is in the position), less
   the stater's amount; none below zero;
6. a stater in the position keeps its floor: `due - amount >= max((mmr + g) x notional at the price, the counter
   margin asked of it)` (`KpfBiAnswerWithdraw.sil` 234-269);
7. the other side, where it is in the position, is not below its line at the price (271-288); a side behind is never
   liquidated in the position and is judged by its reserve at the apply;
8. `outs` is exactly the flag-3 entry: the new position's hash and value `held + g_in - g_out - amount`, where `g_in` is
   what R pays in (cell a) and `g_out` what the position pays to W (cell b).

The ends of the dispute are those of every answer (`ends`, half of a bond to whoever answers). Rows and prices are
answered by the shared scripts (section 2). Bytes: about 2,800 mine, 4,600 at four times.

### 3.5 The apply: `KpfBiApplyWithdrawBehind` (new; anyone, nobody signs)

It spends **the statement object, and every reserve behind the position**, after the statement stood
(`landed >= t0`, `landed - t0 <= maxDelay`, a dispute period unless it stands again: `KpfStmtApply.sil` 102-116's tests,
the period read from the transaction's lock time against the statement's landing, so that the reserve need not be as
old as the statement: `KpfObject` asks the age it is given of every object a script names). It counts the id's inputs
(the statement and each reserve) and outputs, as the payer does (the stray guard, `KpfResApplyLeftBilateral.sil`
147-151, 398-400; IR11-5).
It is shown the change's preimage (`position`, `t0`, `said`, `outs`, `bond`, `stater`, `held`), the position's terms,
root and 249 bytes (hashing to `position`), the leg (111 bytes, hashing to the root), and each reserve whole (terms,
rows, ledger, moving part: 750 bytes; its id the position's at 183..216 or 216..249). It computes, from the leg and the
row's price `e'`, the new leg (`leg[0..103] + e'`) and `G = |wof(n, e') - wof(n, e)|` (the row answer's own arithmetic,
`KpfStmtAnswerRow` `quoteAt`), and holds the new position's hash to the one `outs` names.

**The mark's test**, for the reserve that pays (cells a and c), all at the moment of the apply:

```
not called (130 nothing), for every reserve shown (paying or receiving)
F'    = F - floor_down(e) + floor_up(e')            // the leg's floor moved to its new entry (4.1 of RESERVE-SOUND)
free' = held - owed - G - F'                         // nothing of any floor is paid
x     = the sum over EVERY other row, either side, of its |net|'s part of what its legs were entered at, and, in the
        marked leg's own row with the leg out of it, that part where the row is on the leg's side (IR11-2)
whole = free' >= 0  and  G * x / (wof(n, e) + 1) <= free'      // the same move for every other row, from free coins
```

It is the payer's own-move rule with three changes: the floors are not credited (the payer adds `x` at the floor's
rate, 311: a close's floors are paid at once and leave; a mark's stay), the new floor is kept, and every other row
counts whatever its side (IR11-2: a reserve long one market and short another loses on both when they move apart, so
a row on the other side is no hedge across markets; in one market, the row's own opposite legs do gain at its move).
With it a mark never takes more than an immediate call would pay the leg (the review's Checked 1, extended to every
book: 0 of 107,309 random books over, c). The receiving reserve is held to `free' >= 0` alone (its coins rise by G and
its floor by 5 % of it at the most). **Where `whole`**: the position is written as `outs` names it; R's held falls by
G; W's (or the position's) rises by G; the stater is paid its amount and its bond. **Otherwise the position is given
back**: the object is the position the statement binds with the stater's cooldown written again as **the first time
the statement could surely have been applied, made odd: `t0 + maxDelay + disputePeriod + 1`** (701 at the reference
terms; one more where the terms make it even, so the parity rule of `docs/spec/forms.md` holds), holding what it held,
the bond to the stater (no fault of its own), every reserve written again as it was (IR11-3: else the side that tried
to bank its gain would wait 260 s from `t0` for its close, just when R is short).

**The time it stands at its price** (IR11-1). The apply cannot bound the present from above, and a mark's price is
fixed at `t0`: a stater whose mark fails the test at the standing could wait, its side unliquidatable while the
statement holds the position, and apply whole when R's coins come back, at a price the market has since taken back (A
long 10 at 10, marked at 13, applied an hour later at 8: A +22.85 KAS instead of -10; c). So: **one grid step (100
DAA) after the statement could first be applied** (its landing and a dispute period where it landed before `t0 +
maxDelay + disputePeriod`, else its landing), **anyone gives the position back whatever the reserves hold, paid
`ENDER_PAY` (0.1 KAS) from the stater's bond**, the rest of the bond to the stater. The whole path stays valid until
then, and after: the stater applies within the step or races. The give-back by anyone shows no reserve (it moves none).
Before the step, a give-back is taken only where `whole` fails, and pays nobody. Said with the mark: "a mark stands at
its `t0` price for one grid step after it could be applied; after that anyone gives it back".

### 3.6 What each reserve's numbers do

For the reserve backing side `s` of the leg (`u` its units, long above nothing):

| Number | Change | Rounding |
|---|---|---|
| held (67) | paying: `- G`; receiving: `+ G` | exact |
| basis (121) | `+ (wof(e') - wof(e))` where it is long, `-` where short: exactly the coins moved, so its equity is the same at every price | exact (c: R long 10 at 10, held 100, marked at 7: equity 50, 70, 120 at 5, 7, 12, before and after) |
| the row's entries (97) | `+ wof(e') - wof(e)`, not below nothing; units and gross unchanged | as a take and a payer round |
| F (ledger 19) | `- floor_down(e) + floor_up(e')`; the fee's bound unchanged (it is the fee rate times the units, `KpfResTakeLegFee.sil` 241) | high by 1 sompi a mark at most, never low |

The later close of the leg leaves at `e'` (the note's root is the position's), so the payer takes off exactly what the
mark wrote: the rows, the basis and `F` end as a close alone would leave them, `F` and a short's basis high by a sompi or
two (c, to be held by a test). The withdrawal's keep (`KpfResWithdrawBilateral.sil` 110-134) moves with the basis: a
paying reserve's keep falls by G as its coins do; a receiving reserve's rises by G as its coins do (the most the leg can
lose from its new entry), so **a side behind cannot withdraw a gain it banked while the leg is open**. Its gate (rows at
5.5 % and 3.13 % of their entries) gains 91.4 % of G and its floor room 95 % (c): it may take on more.

### 3.7 What does not change

The shared scripts (`KpfStmtDisputePoint`, `KpfStmtVoid`, `KpfStmtApply`, `KpfStmtAnswerRow`, `KpfPriceCite`), the
price answers of the form, the three payers, `KpfResCallPayBilateral`, `KpfResWithdrawBilateral`, the takes, the
matches, nets, merges, hand-overs, offers, closes by both and their answers. A marked leg is a leg with another entry.
`KpfBiAnswerCloseBehind` refuses kind 2 (its kinds are 3 and 4) and `KpfBiAnswerWithdraw` refuses 249 bytes ("the form is
the length"). The 249 library's manifest, its registry's ids and the genesis pins follow the new names.

### 3.8 Fee legs, several legs

- **A leg with a holding fee** (129 bytes): the row's gain already holds the fee to `t0` and its second chain moves the
  clock (`KpfBiAnswerRowHoldingFee.sil` 262-283). The apply splits G into the price part (basis, entries) and the fee
  part (coins only); the bound stays. A mark is then also the fee paid to date, so the 30 days a reserve holds are
  never passed where it pays: 1 bp a day on 100 KAS owes 0.9 KAS over 90 days with 0.3 held; a mark every 25 days
  settles 0.25 each time (c). It needs the fee's statement and the apply's fee branch: about +700 / +2,800 bytes.
- **Several legs** (`KpfBiStateLegsBehind`, an answer and an apply of their own, as the closes are): the test of 3.5 leg
  by leg, each on its own market's row, the legs' G summed in `free'`. A later step; until then kind 2 of several legs
  is refused.

### 3.9 Sizes

| Script | Base (m, manifest) | Bytes, mine | Bytes, four times | Stack of 244, mine / four times (e) |
|---|---|---|---|---|
| `KpfBiStateBehind` (changed) | 2,157 | 2,510 | 3,560 | +5 / +20 |
| `KpfBiAnswerWithdrawBehind` (new) | `KpfBiAnswerWithdraw` 2,189 | 2,800 | 4,630 | 115 / 150 |
| `KpfBiApplyWithdrawBehind`, one reserve (new) | about 3,300 copied of `KpfResApplyLeftBilateral` 4,760 and `KpfStmtApply` 1,579 | 4,800 | 9,300 | 150 / 190 |
| the same with both reserves (cell c) | | +1,000 | +4,000 | 175 / **240** |
| `KpfResSettleBilateral`, the receiving reserve beside it, only if cell (c) is split | | 2,200 | 4,800 | 95 / 125 |

**The stack is the first thing to measure** (the four-times rule is a rule for bytes: rebuild D's stacks came in at the
"mine" column, the review's Checked 6). If cell (c) in one script passes about 200, the receiving reserve moves to the
companion, which holds it to the statement shown and **decides by the state the main script writes, never by an
output's value** (IR11-4): R's output's script (R's state as it was: given back; else applied), or the position's (the
position `outs` names: applied; the bound one: given back). A value cannot decide it: the main script asks R's output to
hold at least its input less G, so an applier who leaves R's output at its input value would have the main script
apply and a companion by coins give back, W's gain stranded in R's output beyond its state for good (no script pays a
reserve's value above its `held`). Library: two or three names more, about 10,000 bytes at my
reading and 19,000 to 20,000 at four times; the genesis's storage mass about +3,333 an output (c: 439,960 - 436,627, m), which may
raise the least copy from 12 to 13 KAS (ECONOMICS E, "Four copies").

| Transaction | Bytes, mine / four times | Fee at the relay floor (e) |
|---|---|---|
| A mark stated | about a close's statement (9,025 g, m: LIVE-35) | 0.009 KAS |
| Applied with one reserve | 7,500 / 12,000; transient mass 30,000 / 48,000 of 100,000 | 0.011 / 0.018 KAS |
| Applied with two | 10,000 / 17,000; transient 40,000 / 68,000 | 0.015 / 0.026 KAS |
| Its end answered (a dispute only) | 5,000 / 7,000 | 0.008 / 0.011 KAS |

## 4. Safety

### 4.1 A mark at a lied price

The gain waits the dispute period: nothing moves before the statement stood, as for a close. Its price is the
statement's, answered with the committee's citation where disputed (`docs/RESEARCH-COMMITTEE-ONCHAIN.md`); nothing reads
a feed. What differs from a lied close is that the liar stays in the position.

| Who lies (reference book: A long 10 at 10, margin 10; R 100 free; lie 13, truth 10) | Taken | Left for the victim | Net to the liar | Bond | Break-even q = 1 / q = 0 (c) |
|---|---|---|---|---|---|
| A close by the side in the position (for comparison) | 30 | 0 | 30 | 6 | 0.833 / 0.99968 |
| A mark by the side in the position (cell a): it takes out all above its floor at 13, 7.15 | 32.85 out | its margin 7.15, taken by R's side's liquidation at 10 | **22.85** | 6 | **0.792** / 0.99958 |
| The same by a short in the position (short 10 at 10, lie 7, truth 10): its floor is the counter margin R's order asked, 5 (IR11-7) | 35 out | its margin 5 | **25** | 6 | **0.806** / 0.99962 |
| A mark by a side behind W, the loser in the position (cell b): its lowest price leaves A at its line (9.4241) | 5.76 into W | A's close at 10 asks W 5.76: 4.71 of floor at once, 1.05 from free coins | about 0 where W keeps its free coins | 1 | (row 8: 0.851 / 0.9983 where W gave them away) |
| A mark by a side behind W, the loser behind R (cell c) | 30 into W, locked by W's keep | R's side's close asks W 30: 6.5 of floor at once, 23.5 from free coins | about 0 where W keeps its free coins | 6 | as 0.833 where W gave them away |
| A mark by a side behind of its own loss, in its colluder's favour (cell c, IR17-1: A long 10 at 10 behind RA, B short behind RB, 200 KAS each, B marks at 20 where the market is at 10) | 100 from B's own reserve RB into A's reserve RA, bounded by RB's mark test (its floors kept, the same move free for its other rows) | RB's other counterparties hold IOUs: RB keeps their floors and that move, not the coins its owner could not withdraw | 100 into the colluder's reserve (the same holder's, or its second key) | 1: the position's own bound, the ask of the stater's own reserve is not staked | **0.990** (100 / 101); the other side's own mark of the same move stakes 20 KAS: 0.833 |

M1's 22.85 and 0.792 are the long liar's: a long's floor rises with the lied price (5.5 % of 130), a short's falls with
it to the counter margin. As the lie grows the floor is the counter margin and the break-even tends to a close's,
`1 / (1 + 2r)` = 0.833: 0.816 at a long's lie to 20, 0.825 at a short's lie to 1 (c, IR11-7). "Worth less than a
close's lie" holds at every size; 22.85 is no bound.

So a mark adds no lie a close does not have, and the lie is worth less: the liar in the position must leave its floor
behind, and a liar behind a reserve leaves the coins where its own reserve's keep holds them and its victim's close
reaches them. What can still empty W in between is the owner's gift of free coins through takes others may race (N9
under the exposure rule) and more legs taken on the lied coins (each with a floor of its own): said.

**A mark of a side's own loss (cell c; review IR17-1).** `KpfBiStateBehind` asks the stater to be a side behind and
`asked` to be its gain where it won and nothing otherwise; no line asks that gain to be above nothing (the same holds of
a side behind's mark in cells (a) and (b)). A side behind may therefore state a mark it lost: `asked` is nothing, the
other side's reserve is not asked, the bond is the position's own bound (twice 5 KAS at 10 %: 1 KAS), the end is WRONG
(`KpfBiAnswerWithdrawBehind`: `mine < least`), and, undisputed, the apply is shown the stater's own reserve, which pays
the other side: B's mark at 20 above moves 100 KAS from RB into RA at a bond of 1 KAS, break-even 100 / 101 = 0.990
where A's own mark of the same move stakes 20 KAS (0.833; m, `ir17_1_a_loss_mark_moves_the_staters_own_reserve_at_the_base_bond`).
It is the class of `docs/DESIGN-RESERVE-EITHER-SIDE.md` 5.4 (a false close between two reserves of one holder: B's close
at the same lie stakes the same 1 KAS, m in the same test), **not a larger hole**: the same two reserves, the same bond,
the same victims (the reserve's other counterparties, who see neither), and the mark re-enters the leg at 20, so a true
close of it later takes the 100 back from RA; to keep it the pair closes at a lie too, at another 1 KAS. A mark adds a
path to 5.4's class and no more. **Said, not refused**: a lost mark stays possible at the statement, as a lied close of
the same two reserves is (refusing it, with `require(gain > 0)` beside `asked`, would cost about 20 bytes (e) and leave the
close; a side that lost must be able to close). The loop disputes it where the position is its key's and the other
side's key states it: the statement is read from the position, its end (point 0) is judged WRONG whatever its price
(`wrong_point_at`), an end is not held to `--bond-max`, and the dispute with the answer chained on it are taken by the
engine (m, `a_lost_mark_of_both_behind_is_judged_wrong_and_its_dispute_answered_wrong`, `bwatch_either.rs`); where the
other side is the stater's colluder or its own second key, nobody disputes it, as with a lied close.

### 4.2 A reserve drained below its floor

Not possible by a mark: `free' >= 0` with the marked leg's new floor in `F'`, so `held - owed >= F` after every mark
(the invariant of `docs/DESIGN-RESERVE-SOUND.md` 4.1). A mark takes less than a close in a shortfall: a close is paid
its floor at once and the rest as a claim; a mark takes free coins or nothing. A one-sided reserve at its gate
(86.3 KAS, ten legs of 100, floors 50) pays no mark at a 5 % move: after the first it would hold 31.55 free, less than
the 45 the same move asks for the nine others (c); each side then closes and is paid its 5 from its floor at once.

### 4.3 The reserve's test, and first come

Three tests were weighed on that book, ten sides marking in turn at a 5 % move, then all closing at a second move
(each note bringing its 0.8 KAS), shares by floor weight (c):

| Test | Reserve 86.3, then 10 % | Reserve 120, then 15 % | Its cost |
|---|---|---|---|
| No marks | 9.43 each | 12.8 each | |
| **(R2, recommended)** the same move to every other leg from free coins, floors kept | no mark paid; 9.43 each | five paid; then the five that marked 15, the five that did not 10.6 | the payer's loop less one line |
| (R1) the close's test, floors credited | seven paid; then 10.84 for them, 6.15 for the three (IR11-8; the first writing said 10 and 8.1) | all ten paid; 12.8 each | the same |
| (R3) only coins the owner could withdraw (`held >= keep`) | none | none | a reserve that holds its worst case: almost none |

No test short of marking every side at once keeps a later call's shares equal: a side that marked has banked its part
whole, as a side that closed has. R2 is the one under which, at the moment of each mark, every other row of the
reserve could still be paid the same move from free coins, so no mark takes what another side's same move needs; it
counts a leg marked before at its new entry, so it refuses some marks that could be paid (at 120, five of ten): those
sides close. The table's book is one-sided, where counting every row (IR11-2) changes nothing; on a book with rows on
both sides it refuses more marks, and the sides close. R1 moves more to those who mark than the first writing said.
Told: "a mark banks your gain so far; if this reserve is called later, sides that marked have had that part whole".

### 4.4 Repeated marks: fees, holds, contention

- **Fees**: the stater pays the statement and its bond, the applier the apply. A give-back where the reserve fails the
  test is applied by whoever wants the position back, R's side most often, for one apply's fee (0.016 KAS, e): the first
  writing's "the counterparty pays none" was not so (IR11-1). After one grid step anyone gives it back for 0.1 KAS of
  the stater's bond, so every loop ends stale marks and none pays for it.
- **Shade**: each mark may be stated within the spread in the stater's favour (E5), but the next statement starts from
  that price: a long of 10 from 10 marked at 12.012 and closed at 11.5, 12.012 or 13 is paid 15, 20.12 or 30 KAS, what
  the close alone pays (c). At most one spread over any number of marks: 0.10 to 0.12 KAS on 100 KAS. **Futures legs
  telescope to the sompi** (the row's gain and the payer's entry worth are both `quoteAt`, rounded down each); **a fee
  leg within a sompi a mark** (its fee is rounded up at each statement, `KpfBiAnswerRowHoldingFee.sil` 271: k marks cost
  the fee's payer up to k sompi more than one close; IR11-8).
- **Holds**: a statement holds the position for its life, about 700 of the stater's 2,601 DAA (26.9 %, c), as a close's
  does (rows 4 and 5), and a stood mark at most one grid step more before anyone gives it back (IR11-1): the stater's
  side is not liquidated while it stands. A side can state a right kind 2 only above its floor, at least 1 % of the
  notional above its line (5.5 % against 4.5 %, c).
- **Contention** (IR11-6): each apply spends the paying reserve, so its takes wait 20 DAA and its owner's cancel 40 after
  it (IR9). The least gain binds only "settle only": a side in the position marks with 0.1 KAS out at any move, nothing
  included, and a give-back needs none. And only the owner adds to its reserve (`KpfBackedDeposit`; REVIEW-IR9, Checked
  6), so **marks are the first jam of a reserve open to others**, bounded by the stater's cooldown alone: 10 positions
  facing R keep it quiet 7.7 % of the time, 50 positions 38 %, 130 always, about 1,250 KAS a day of fees (c: 130 x 332
  x 0.029). It stops R's takes and the owner's firm cancel (40 DAA unspent); closes go on (a payer needs no quiet), and
  when it stops every take has 20 DAA first.

### 4.5 Races

- **A liquidation**: the statement holds the position, so the other side cannot state a liquidation for its life and,
  once it stood, for one grid step more at the most (IR11-1); a right kind 2 leaves the other side in the position above
  its line at the stated price (3.4, 7), and a side below its own floor states none. After the apply or the give-back,
  either side states as before (the stater from its cooldown).
- **A call**: a mark is given back while either reserve is called, and never calls one. A mark that stood and finds R
  called at its apply gives the position back; the side then closes (any key may close a called reserve's side) and
  shares.
- **Racing the test** (IR11-3): anyone who lowers R's free coins or raises its rows before the apply makes the mark fail
  (another counterparty's close paid whole, a hedge, a take of the owner's standing order by a friend). The give-back
  then costs the side one apply's fee and, with the cooldown written at `t0 + 701`, no time past the next grid time.
- **The exposure rule**: a mark is no entry (no order, no new leg, its price the statement's, open to dispute), so it
  needs no rest; it is no way round the rule, which is about entries at prices nobody checks.
- **IR9's firm order**: a mark neither places nor cancels; a firm order of R stays takeable while R's output waits.
- **The holding fee**: settled to `t0` as part of G, one signed number agreed at entry, only the net moving (3.8).

### 4.6 Rounding

G and the basis move are the row's arithmetic, exact; equity is kept to the sompi. Entries and `F` are rounded as a take
(up) and a payer (down) round, so `F` reads high by a sompi a mark at most, never low; entries are never below nothing.
The box margins move by G exactly. A fee leg's fee is rounded up at each statement: within a sompi a mark (4.4).

### 4.7 By both

A mark signed by both sides that asks a reserve anything is refused, as a close by both is (`docs/DESIGN-RESERVE-SOUND.md`,
"Choices", 1): the owner and a colluder would move free coins at any price with no race and no wait. Where no reserve
pays (183, and cell b, coins going into W), by both is safe; not proposed now (question 7).

### 4.8 A mark leaves the stater's cooldown odd for good (IR11-9)

A statement writes an odd cooldown, and the parity tells "has stated on this position" from then on. `KpfBiNetBehind`
(224-236) and `KpfBiMergeBehind` (242-256) take a side's time odd only where the other side signs. So after a mark the
position is merged or netted by the other side's key alone or by both; by the stater's key alone, or by nobody, no
longer, and a later hedge of it by the stater stays a second position. The 183 tool says so of a withdrawal (review
T32-8); on 249 a loop that marks every fee position every 25 days would make every such position so. Told with the mark.

### 4.9 The committee-posts work's `P_PRICE` (IR11-10)

Another branch adds members' kept signatures on a dispute and lets a disputed price point wait `P_PRICE` = 1,800 DAA
before it lapses (`docs/RESEARCH-COMMITTEE-ONCHAIN.md`). A mark is answered as a close is, so no script conflicts. The
times do, a little: a disputed mark lives to `t0 + 100 + 600 + 1,800 = t0 + 2,500`, inside the cooldown `t0 + 2,601` by
101 DAA only. That holds while `P_PRICE <= maxDelay + 3 disputePeriod` (1,900 at the reference terms); with a dispute
period of 300 and the same `P_PRICE` a lapsed statement is followed by the next at once (row 4's "one life in two" lost,
for every kind). The cooldown should count `P_PRICE` on that branch. IR11-1's window, and the time the stater's side
cannot be liquidated, grow from about 70 s to about 250 s for a disputed mark; a friend's dispute of one's own right mark
holds the position 2,500 of every 2,601 DAA where no member posts. Said; for that branch's review to settle.

## 5. Economics

**Rows the mark adds to `docs/ECONOMICS-AS-BUILT.md`, "After the corrections", B** (F249 unless said):

| # | Who, and the act | Gains | Stakes | Break-even | Now |
|---|---|---|---|---|---|
| M1 | A side in the position marks at a lie the other side's reserve pays | the lie less the floor it leaves: 22.85 of 30 a long, 25 of 30 a short (c) | 2r x G: 6 KAS (`asked` held to the row, IR11-5) | 0.792 a long, 0.806 a short (q = 1), toward 0.833 as the lie grows; 0.99958 (q = 0) | as row 8, smaller |
| M2 | A side behind marks at a lie; in cell (c) also a loss of its own (IR17-1) | coins into its own reserve, reached by the victim's close; or its own reserve's coins into its colluder's, up to what the reserve's mark test lets leave | 1 KAS (b), 2r x G (c); 1 KAS for a mark of its own loss, whatever it moves (c) | about 0 where that reserve keeps its free coins; **0.990** for a mark of its own loss, where the other side's own mark of the same move is 0.833 | bounded by N9; the lost mark is 5.4's class (a false close between two reserves of one holder), said, and the loop disputes it |
| M3 | A mark's hold | the position held 26.9 % of a side's time, one grid step more once it stood | fees | | as rows 4 and 5 |
| M4 | Marks as a jam of R | 20 DAA of quiet an apply; open to others, bounded by the cooldown alone (130 positions: always, about 1,250 KAS a day) | fees | | the first jam open to others (IR11-6) |
| M5 | Marks banked before a call | the marked part whole (120 KAS book: 15 against 10.6 and 12.8) | nothing | | told, as for closes |
| M6 | A stood mark held as an option on its `t0` price (IR11-1) | closed: one grid step after it could be applied anyone gives it back for 0.1 KAS of the bond | | | closed |

Rows that change: **3** (the shade) stays bounded to one spread whatever the marks; **N2** (racing a call) gains no new
path: a mark never races a call (refused under it, R2 before it); **N5** (the fee beyond thirty days) shrinks where the
payer reserve has free coins: a mark within 30 days settles the fee, so the bound is never passed (c, 3.8); **8** is
M1's row for marks. The break-even of M1 at another bond rate r is about `(G - floor) / (G - floor + 2 r G)`.

**What it costs honest users** (e): a mark about 0.029 KAS (the statement 0.009, the apply 0.016, two copies 0.004),
its bond (a fifth of G where a reserve pays) for about 70 s; a close and a new entry about 0.044 KAS, plus the new
entry's shade (0.12 KAS on 100) and the exposure rule's minute for a side behind. A side in the position banks coins it
can withdraw; a side behind banks room for trades, not withdrawable coins (3.6).

## 6. Tests to write

Model (`crates/kpf-protocol/tests/either_model.rs` or a new `either_mark.rs`):

- `a_mark_keeps_every_reserves_equity`: random positions of each cell, three price sets, every reserve's
  held + value - basis unchanged to the sompi.
- `a_mark_and_the_close_ask_what_the_close_asks`: random legs, marks at random prices then a close, to the sompi; with
  and later without a fee.
- `the_floor_reads_high_never_low_after_marks` and `the_rows_entries_follow_the_leg`: after k marks and the leave, `F`
  and the entries as a close alone leaves them, high by at most k sompi.
- `a_mark_never_takes_a_floor`: 4,000 random books, `held - owed >= F` after every apply.
- `a_mark_is_given_back_when`: a reserve called (each side), `free'` below nothing, R2 failing; the book at its gate.
- `ten_sides_mark_and_a_later_call`: section 4.3's table.
- The review's attacks, each now failing: the free option of IR11-1 (a mark stood and not applied, the price taken back,
  given back by anyone after the grid step and paid; the whole path refused before it where the test fails); IR11-2's
  long/short book (the mark of 25 given back, the largest that passes 15.38); IR11-3's cooldown (a give-back lets the
  side close at the next grid time); a give-back where the reserve fails the test.

At the engine (`either_engine.rs` or a new `mark_engine.rs`):

- each cell applied, and given back for each reason; the reserves written as they were when given back;
- the end at its edges: the floor kept and a sompi less, the other side's line and a sompi beyond, the least gain and a
  sompi less, an amount of 0.1 KAS less a sompi, a side behind with an amount, a loser behind, a stranger, two legs;
- the shared scripts on kind 2 of 249: a row and a price disputed and answered (a lie at the price answered WRONG, half
  its bond to the answerer), a lapse with both bonds back, a late statement voided with 282 bytes shown, and
  `KpfStmtApply` refusing the statement (flag 3);
- E2's bond on a mark that asks another's reserve (R shown where G is above what the position holds);
- M1 at the engine (22.85) and M2 (the victim's close recovers 30);
- a mark stood, R called by another note, then the apply gives back; a mark applied, then a call: shares by floor weight;
- sizes and stacks printed and pinned (`sizes_and_masses`), the 249 manifest, the genesis mass.

Command line and loop (`either_cli.rs`, `either_watch_cli.rs`): `position withdraw` of each cell, `--amount 0`; the loop
applies a stood mark or gives it back, disputes a wrong one, judges its price one-sided; the told lines.

## 7. Build order

The founder's order (question 8, with the reviewer's note): one side behind and one leg without a fee first; measure
the one-reserve apply's stack before cell (c); fee legs may come before cell (c), since a fee mark is what shrinks N5.

1. **Step 1, the one cell a reserve pays or is paid alone** (cells a and b): the model (`either.rs`: the end, the test
   of 3.5, the apply and the give-backs), `KpfBiStateBehind` kind 2 (one leg, no fee, one side behind),
   `KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawBehind` (the apply with the reserve in one transaction, the
   give-back where the test fails, and the give-back by anyone after the grid step); bytes and stack measured against
   3.9; the library rebuilt (artifacts, manifest, `SHA256SUMS`, the pins); the tool (`position mark`, a side behind,
   withdrawing nothing; `position withdraw` of a side in the position, `--amount 0` settling only) and the loop's
   handling (watch, answer, apply, give back). Then several legs, if it fits.
2. Fee legs (3.8), the loop's 25-day settle.
3. Cell (c) in the same script where it measures under about 200, else `KpfResSettleBilateral` (IR11-4).
4. Papers: `docs/spec/forms.md`, `docs/spec/scripts/`, `contracts/README.md`, the gap line of `docs/PRINCIPLES.md`,
   `GLOSSARY.md`. Each step its own review.

## 8. The later ports

- **The step 4 re-price** (`docs/DESIGN-RESERVE-SOUND.md` 5.5) is this apply with another trigger: a leg's entry moved in
  the position and in every reserve behind it, together. **Helps.**
- **Token legs**: tokens are margin, not exposure; a mark moves none. The end's floor test counts their worth at a
  discount, as the 171 end did (`KpfBackedAnswerMark.sil` 218-221, 270-276). Not blocked.
- **Options**: an option leg's worth bends at its strike; the row answer already prices options, the apply's row path is
  futures only. A twin later, or options never marked (the 171 family's rule). Not blocked.
- **Bids, offers and parts**: an offered side's note binds the position's legs (`docs/spec/forms.md`, "The note of an
  offered side", `h`), so a mark makes a standing offer or bid on that position untakeable; the tool places it again, or
  the port binds the legs without their entries. **A small conflict, said.**
- **Several legs and fee legs**: the same rule, steps of their own (3.8).

## 9. Questions for the founder

Answered: the founder accepts the eight recommendations below and the reviewer's agreement with them, with the
reviewer's changes (written into this page: the top note).

1. **Is the mark the 183 form's withdrawal of the whole, on every form?** Your gain or loss to now is settled where each
   side keeps its margin, every leg starts again from the stated price, and you may take out what is above your floor:
   one command, `position withdraw` (`--amount 0` to settle only), one rule. *Recommended: yes; "mark" in the papers.*
   Answered yes, with the command `position mark` for a side behind, which withdraws nothing.
2. **When the other side's reserve cannot pay the whole gain from its free coins**, does nothing happen (you may close
   and are paid as a close is), or is part paid and the reserve called? *Recommended: nothing happens. A mark never
   takes a floor and never calls.* Answered so, with IR11-1 (a stood mark not applied at once is given back by anyone,
   paid) and IR11-3 (the give-back does not cost the side its close).
3. **How strict is the reserve's test** (4.3)? *Recommended: R2, the same move kept free for every other leg on that
   side. R1 lets more marks through and lets the first ones bank more before a call; R3 is almost never usable.*
   Answered R2, counting every other row on either side (IR11-2).
4. **No band** (the 171 family kept twice the tolerance in the leg)? *Recommended: no band; the one-sided price check
   does that work, and marks do not add up a shade.* Answered: no band; futures telescope to the sompi, fee legs within
   a sompi a mark (IR11-8).
5. **The least for "settle only"**: 0.2 KAS and the tolerance of the leg's notional (0.5 KAS on 100)? *Recommended: yes.*
   Answered yes; it bounds "settle only", not marks that withdraw (IR11-6, 4.4).
6. **A side behind a reserve banks room for new trades, not coins it can withdraw**, while its leg is open (its reserve
   keeps the most the leg can lose from the new entry). Accept and tell? *Recommended: yes; withdrawing it would need a
   price at the withdrawal, which review T39 took out.* Answered: accept and tell (consistent with principle 8: the
   review's Checked 5).
7. **Marks signed by both, with no wait**: never where a reserve pays; on both-margins positions, later if wanted?
   *Recommended: not now.* Answered: not now.
8. **Order**: one leg without a fee and one side behind first, then both behind, then fee legs, then several legs?
   *Recommended: yes.* Answered yes, measuring the one-reserve apply's stack before cell (c); fee legs may come before
   cell (c) (section 7).

## 10. Not known

- The stacks and bytes of 3.9 (nothing compiled); cell (c) in one script is the first doubt.
- Whether a node relays a mark's apply of two reserves (17,000 bytes at four times) at the floor fee as it relays the
  heaviest match (15,514 bytes, m).
- How often a mark is given back on real books: it depends on how much reserves keep free, which no run has shown.
- The catch probability p and the answering probability q (ECONOMICS C): every break-even above rests on them as the
  closes' do.

## As built, step 1

Branch `par/mark`, after the second writing. Step 1 of section 7: a mark on the 249 form with one side in the position
and the other behind its own reserve (cells a and b), one leg, no holding fee. Not built in it, refused at the statement
and at the command line: several legs, a leg with a holding fee, both sides behind (cell c). Where this section and the
design above differ, this section is the fact.

**Scripts** (compiled bytes, version 1; the deepest stack each asked at the engine, of the engine's 244 and the
project's budget of 230; m, `auditM1_mark.rs` and `either_engine.rs`):

| Script | Bytes | Design's "mine" / four times | Stack |
|---|---|---|---|
| `KpfBiStateBehind` (changed: kind 2) | 2,472 (was 2,157: +315) | 2,510 / 3,560 | 112 |
| `KpfBiAnswerWithdrawBehind` (new) | 2,504 | 2,800 / 4,630 | 108 |
| `KpfBiApplyWithdrawBehind` (new; `apply` and `back`) | 4,937 | 4,800 / 9,300 | 185 applied, 182 given back |

The sizes landed at the "mine" column, as rebuild D's did. The apply's stack (185) leaves 45 of the project's 230 for a
second reserve: cell (c) in one script is unlikely to fit, so step 3 measures it first and, if it does not, builds the
companion that decides by written state (IR11-4).

**The statement** (`KpfBiStateBehind`, kind 2). As 3.3: the stater the side's own key; `said` one row (228 bytes), no
leg named; the count one leg, marked or not, under no fee flag (`count % 10000` is 1 or 1,001); the side behind `ns` and
the other in the position (so not both behind); the amount nothing or 0.1 KAS and up, nothing for a side behind; the
margin of the side in the position after its gain (and the amount where it states) not below nothing; `asked` exactly
the gain of the side in the position where it won, else nothing (IR11-5); `outs` exactly `0x03`, the position after
(computed here from the last row: its second chain, the margin moved, the stater's time written) and `held` with that
gain and less the amount. The ends' outputs and sum test are not asked of kind 2. The bond is E2's, unchanged.

**The end** (`KpfBiAnswerWithdrawBehind`, point 0). As 3.4, with one difference: **the least gain of a settle is counted
at the notional at the price stated** (the row's `wa`, `wb`), not at entry, because the end is shown no leg; the two
differ by g of G (0.5 % of the gain: 0.505 against 0.5 KAS on 100 KAS at 10.1). The other side's line is asked only
where the side behind states (a side in the position's other side is behind, judged by its reserve).

**The apply** (`KpfBiApplyWithdrawBehind`). Two entries:

- `apply` spends the mark and the reserve behind (the stray guard: two inputs and two outputs of the id). **The standing
  is read from the lock time** (`tx.daa >= landed + disputePeriod` where the mark landed before `t0 + maxDelay +
  disputePeriod`), not from an age: `KpfObject` asks the age a script names of every object it names, so an age would
  hold the reserve to the statement's age too, which a reserve spent every few DAA never has. It computes the leg's move
  from the leg itself (`quoteAt` at the entry and at the row's price) and is **whole** only where the row states that
  move and the leg at its new entry in its second chain (else an undisputed row out of step with its leg would put the
  position and the reserve out of step), the reserve is not called, holds `free' >= 0` with the leg's floor at its new
  entry, and, where it pays, passes the test of 3.5 with IR11-2's `x`. Whole: the position as `outs` names it, the
  reserve's held and basis by its side's gain, its row's entries by the leg's (not below nothing), `F` to the new entry
  (out rounded down, in up), the stater paid its amount and its bond at the last output. Otherwise given back: the
  position as the statement bound it with the stater's time `t0 + maxDelay + disputePeriod + 1`, made odd (IR11-3), the
  reserve written again as it was, the bond to the stater.
- `back` spends the mark alone, one grid step after it could first be applied (`tx.daa >= first + 100`, IR11-1): the
  position given back as above, `ENDER_PAY` (0.1 KAS) to the key the ender names at the output before the last, the
  bond less it to the stater at the last; the bond is at least 0.2 KAS (the least bond), so both are payments.

**The model** (`either.rs`): `Either::marked_by`, `mark_next`, `mark_outs`, `mark_end_right`, `mark_max`, `mark_shows`;
`mark_test`, `mark_applied`, `mark_given_back`, `mark_first`; `MARK_STANDS_DAA`, `MARK_ENDER_PAY`, `SETTLE_LEAST`,
`NO_NOTE` (a mark's file keeps no note). `Outs` carries the flag 3 (`Outs::mark_of`, `is_mark`), read by `Outs::read_249`
where a statement of the 249 form is read; `Outs::read` refuses it still (no other statement writes it), and a 183
statement's file holding it is refused. `state_refusal` and
`end_right` take kind 2. **Builders** (`either_build.rs`): `mark_behind`, `answer_withdraw_behind`, `apply_mark_behind`
(and `_as`), `give_back_mark` (and `_at`).

**The tool.** `position withdraw` of a position of this form, by the side in the position (`--amount KAS`; left out,
all above its floor at the price; `--amount 0` settles only); `position mark`, by the side behind, which takes nothing
out (`position mark` of any other file stays the 171 family's refusal). Both read the reserve behind (`--reserve FILE`,
or its file beside the position's) and **state the mark only where that reserve passes the test now** (IR11-3); they
show the reserve where the gain asked of it is beyond what the position holds (IR5-3), and print the mark's told lines
(the grid step, the give-back, room not coins for a side behind, the odd cooldown, the jam). `statement apply` of a
mark applies it with the reserve (`--reserve`, or found beside) or gives it back; `--give-back` is `back`, the funder
paid. `statement answer` of a mark's point 0 is `KpfBiAnswerWithdrawBehind`. The loop: a mark is judged and disputed as
any statement (its end by `mark_end_right`, its price one-sided); once it stood, its stater's loop applies it at once
with the folder's reserve (whole or given back), another's loop at its drawn time, and past the grid step another's loop
gives it back for pay (`back`), as does any loop past the step where the folder does not hold the reserve. The Indexer
rebuilds a mark's statement (no note), the position after it or given back, and the reserve after its apply.

**Not as the design said, or said here first:**

1. "Room for the notes it sees pending" (IR11-3): the tool and the loop test the reserve as its file stands; pending
   notes are not counted. A note applied before the mark makes it fail, and it is given back.
2. The give-back's shorter cooldown lets a mark that fails be stated again every 800 DAA (not 2,601), each spending the
   reserve once at its apply. A jam's cost is per spend (a statement and an apply), unchanged; the positions needed to
   keep a reserve spent every 20 DAA fall from about 130 to about 40.
3. Several legs: not built in this step. The one-leg apply already asks 185 of the stack; a twin of several legs (the
   test leg by leg over up to six rows, the legs' moves summed) is its own step.
4. `lib_has_either` still asks every name of the thirty; the library's line at the command line counts the names its
   genesis wrote, so a library of the 122 names (before the marks) is counted as such where its scripts' bytes are
   today's: a library is read only by the tool of its own scripts' bytes (IR17-2, at the end of this page).

**The library and its pins.** The 249 list is thirty (`MARK_BEHIND`, the two new ones, after `CALL_BEHIND`); the library
of the live forms is 124 names, 133 copies at one copy each. A library of the 122 names, before the marks, is counted by
`bilateral_lib_check` where its scripts' bytes are today's (IR17-2). Moved, in `either_engine.rs`: the 249 manifest `dbd7d9d7…b574` to `1f82e856…6c38`; all 124
`dd97a574…ba2c` (all 122 was `c067902c…05ba`); the genesis of one copy each at 11 KAS `71293c39…8e13` (11,663 bytes,
storage mass 476,328) to `529640bd…dd66` (11,837 bytes, 483,601); the registry of four anchors `481e2747…d966` to
`55189e4f…8cde`. Unchanged: the first 94 (`f85c4f86…a7ea`), the 183 manifest, the default library's and the 171
family's. The tool's least copy stays 12 KAS (11 KAS is still taken: 483,601 of 500,000). The counts 122 and 131 in the
tests of the library and of the tool move to 124 and 133.

**Tests.** `crates/kpf-protocol/tests/auditM1_mark.rs` (engine): each cell applied, and a later close telescoping with
the mark to the sompi (R pays 20 at the mark and 10 at the close: 30, a close at 13 alone; W is paid 30 at 8 then 7);
every line of the apply a sompi off refused (the three outputs, R's held, basis, floors and row's entries, the position
written the other way); the end at its edges (the floor and a sompi beyond, the least gain and a sompi below, an amount
of 0.1 KAS less a sompi, `asked` nothing or a sompi below the gain); a lied mark (13 against 10, all above the floor out,
bond 6 KAS) answered WRONG with the committee's citation; IR11-1 (R of 25 KAS: the whole path forged and refused, the
apply gives back; stated again, given back by a stranger at the grid step, refused a DAA before it); IR11-2 (the
long/short book: 25 given back, the largest passing 15.38, 15 applied); IR11-3 (A's close at `t0 + 800` after a
give-back, refused at `t0 + 700`); a mark given back while R is called; 4,000 random books (`held - owed >= F` and the
equity kept after every mark applied); sizes. `crates/kpf-cli/tests/auditM1_mark_cli.rs` (command line): `position
withdraw` and `position mark` with their refusals, `statement apply` and `--give-back`, the tool refusing a mark the
reserve would not pay; the loop applying its own mark, giving back another's past the step, and disputing a lie. Run
with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditM1_mark` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditM1_mark_cli`; a reader test in the loop
(`a_mark_its_apply_and_its_give_back_are_read`). The default run: 1,019 passed, 0 failed (128 binaries; 1,003 at
`944c2ef`); the artifacts match a fresh compile.

## As built, merged with P_PRICE

Branch `par/mark` merged into the line that carries the committee's posts and `par/lib` (`P_PRICE`: a disputed price
point, an even point above 0 of kinds 2 to 4, lapses at `max(disputePeriod, P_PRICE)`, 1,800 DAA, in
`KpfStmtDisputePoint`; the roll one epoch back; docs/RESEARCH-COMMITTEE-ONCHAIN.md, sections 9 and 10). No script of
one side is a script of the other: the artifacts the generator writes at the merge are both sides' byte for byte, and
the pinned artifacts match a fresh compile. **Pins** (`either_engine.rs`): the 249 manifest is the mark's,
`1f82e856…6c38`; the default manifest `P_PRICE`'s, `11a84c86…bf50`; the first 94 `P_PRICE`'s, `91f939ef…1aa5`; and,
moved by the two together, all 124 `85fd0bef…aa9e` (the mark alone `dd97a574…ba2c`, `P_PRICE` alone all 122
`f50d5215…580c`), the genesis of one copy each at 11 KAS `dc3cfbbb…9b44`, 11,837 bytes, storage mass 483,601 (the mark
alone `529640bd…dd66`, `P_PRICE` alone `b9b2c3f7…41c0`), and the registry of four anchors `f10313d5…4952` (the mark
alone `55189e4f…8cde`, `P_PRICE` alone `26e367d2…ddf2`). The 183 manifest, the 171 family's and the committee's are as
`P_PRICE` left them.

**The mark's times with `P_PRICE`** (m, `auditM1_mark.rs`, `p_price_*`). A mark is kind 2, so its price (point 2 of
its one leg) waits `P_PRICE`; its row (point 1) and its end (point 0) the period, as before.

1. **Lapsed.** Disputed at the last time to dispute (`t0 + 700`), the price lapses no sooner than `t0 + 2,500` (refused
   at the period and a DAA before 1,800; told 1,800 and spent younger, refused), and the position comes back as the
   mark bound it, the stater's time `t0 + 2,601` written, both bonds back, the reserve untouched. That is 4.9's 101 DAA,
   and it holds: the stater's mark of `t0 + 2,600` is refused by the model and by `KpfBiStateBehind`, the same of
   `t0 + 2,700` taken. At every period a match writes (600 and up) the latest lapse comes before the stater's time (by
   one DAA at a period of 600 and a max delay of 0: `auditPP_price_lapse.rs`, `pp4`), so the cooldown needs no
   `P_PRICE` term; a period below 600 is written by no match. The next mark, stood and applied by nobody, is given back
   by a stranger one grid step after it could first be applied (a DAA sooner refused), paid 0.1 KAS of the bond.
2. **Answered after the period.** New with `P_PRICE`: a price may be answered up to 1,800 DAA after its dispute, where
   before anyone lapsed it at 600. Answered RIGHT past the last time to dispute (1,700 DAA after the dispute,
   `t0 + 1,720`, in the test), the mark stands again late, so `stood` takes it from that landing (`mark_first`; a DAA
   sooner refused): a reserve that pays applies it whole, the position written with the stater's time `t0 + 2,601` as
   the mark stated it (its next mark of `t0 + 2,600` refused, of `t0 + 2,700` taken); a reserve that does not pay gives
   it back at once, the stater's time `t0 + 701`, already past, so the side closes at the next grid time (IR11-3). Not
   applied, a stranger gives it back one grid step after that landing (a DAA sooner refused), paid 0.1 KAS. So where
   the side that wants the position lapses an unanswered price at `P_PRICE` (an answer comes later only where nobody
   does), a disputed mark holds the position, and its stater's side cannot be liquidated, until about `t0 + 2,600` at
   the latest (an answer just before the lapse, and a grid step): 4.9's "about 250 s" (260 s), not 70.
3. **Fixed in the loop.** The loop applied a statement that stood a dispute period after its object landed, its own
   at once. A mark that stands again late may be applied at its landing and is given back by anyone 100 DAA later, so
   its stater's loop, waiting 600, would have let a stranger give its mark back for 0.1 KAS of its bond. The loop now
   applies a mark from `mark_first` (`bwatch_either.rs`, `apply_from`: its own at once, another's within a period
   after; any other statement as before; the unit test `a_mark_standing_again_late_is_applied_before_its_grid_step`).
   The loop lapses a mark's points at `Pointed::lapse_age()` and bounds the answer of its end by it (both lines kept
   at the merge: the end's answer by `KpfBiAnswerWithdrawBehind`, sent before `lapse_age()`); the line said when a
   price the loop disputes lapses, and the alarm on a row it cannot answer, now say the DAA `lapse_age()` gives.
   `position mark` and `position withdraw` tell it: a disputed price holds the mark until the committee's note
   answers it, or 1,800 DAA unanswered, when it lapses and the stater states again from the time the mark wrote.

Not changed: what 4.9 said of a friend's dispute of one's own right mark (it holds the position until members answer
or `P_PRICE` passes), and IR11-1's window, which counts from the answer's landing. The default run with these
changes: 1,051 passed, 0 failed (131 binaries; 1,032 at `cf29c71`, 1,019 at `d360ebb`); the pinned artifacts match a
fresh compile.

## As built, merged with the corrections of review IR10

Branch `par/ir10` (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR10": a match and each take
spend only a copy that stood 20 DAA unspent; the firm cancel and the refund at the expiry of an order behind a reserve
run in a copy of its book's match, entry `end`, beside a copy of its take and the reserve, each 40 DAA unspent; the
genesis writes two copies of each match and each take) merged on top of marks, `P_PRICE` and the live t0 fix
(docs/DESIGN-RESERVE-SOUND.md, "As built, the live t0 fix"). No script of one side is the other's: the generator
writes both sides' artifacts byte for byte, and the pinned artifacts match a fresh compile. **Pins** (`either_engine.rs`):
the 249 manifest `aa9adc72…bf3e` (`1a22aab8…01b3` before), all 124 `c36641d4…a760` (`6258dd5b…eeec`), the genesis of one
copy each at 11 KAS `4f125ac3…f9ad` (`bea8e588…d32b`), the registry `b18c73d8…516d` (`bc5eac33…7475`); the first 94, the
default manifest and the 183 manifest do not move.

**The genesis** (m, `either_engine.rs`, `bilateral_fee.rs`, `auditT39_either.rs`). Both sides added two outputs, so
merged it has 136 with its change: 12,011 bytes, storage mass 490,874 of a block's 500,000 at the fixtures' 11 KAS a
copy (9,126 to spare), 449,959 at 12 KAS, 415,265 at 13 KAS; with a committee's fee pool, which no command writes for
this library, 494,499 at 11 KAS. One transaction still serves, and nothing was changed for it. The tool's least
(`bilateral_lib_copy_least`, 4 x 10^12 / 450,000 an output, 136 outputs) is 12.09 KAS, so 13 KAS a copy where it was 12
(3.9 foresaw it): the library's copies hold 136 KAS more. Should the least stay at 12 KAS, the rule's margin under
450,000 is what would move, not the genesis.

**Marks and the copies** (m, `auditM1_mark.rs`, `ir10_*`, three tests). A mark binds no coin of its reserve until its
apply; its statement spends the reserve only where it shows it (written again as it was), and its apply spends it
always. So:

1. **A match while a mark waits.** B's order behind R is matched at its rest's end on R as the mark's statement wrote
   it (built on R before the statement, a double spend). The apply at the mark's first time reads R as the take wrote
   it: with R of 100 KAS whole, R paying 20 from free coins with the new leg in its row beside the marked one, its
   floors kept. R's output is then young: a take of B's next order lands 20 DAA after the apply, B's firm cancel 40
   (a DAA sooner refused each).
2. **A take while a mark stands.** With R of 39 KAS the mark alone is paid; a take of B's order behind R after the mark
   stood and before its apply is taken (the mark asks nothing of R's gate), and the apply then reads the new leg: its
   same move from free coins is more than R holds, so the position is given back, the stater's time `t0 + 701`, R as
   the take left it, the bond back. That is 4.5's race of the test (IR11-3), now with a take for the race. Whichever of
   the two lands first, the other built on R before it is a double spend; a take built again after the apply waits 20
   DAA.
3. **The firm end while the price waits `P_PRICE`.** The dispute and the price's wait touch no reserve: B's firm cancel
   lands at its firm time on R as the statement wrote it. Answered RIGHT 1,700 DAA after the dispute and applied at
   that landing, the apply spends R: the cancel, and the refund of an order that expired 10 DAA after the apply, wait
   40 DAA from it (a DAA sooner refused), and a take 20, so in a ledger the take lands and the cancel is a double
   spend. Given back by a stranger a grid step later instead, the give-back spends no reserve and the cancel on R as
   the statement wrote it lands after it.

No script, builder or loop changed for these. The library's counts in the tool's tests move to 124 scripts and 135
copies (`either_cli`, `indexer_cli`), and the least copy to 13 KAS (`bilateral_fee`, `bilateral_offer`,
`bilateral4_cli`, `auditIR10_cli`). The default run at the merge: 1,067 tests in 134 binaries, 1,066 passed and one
failed, `auditIR10_cli`'s copy value of 12 KAS; moved to 13 KAS, that binary run again passes. The pinned artifacts
match a fresh compile.

## As built, step 2: fee legs

Branch `par/mark2`, over `c58e041` (the corrections of review IR14). Step 2 of section 7: a mark of a leg with a holding
fee (3.8), one side in the position and the other behind its own reserve, one leg; both signs of the fee (the side behind
pays it, or is paid it), stated by the side in the position or by the side behind. Not built in it, refused at the
statement and at the command line as before: several legs, both sides behind (cell c). Where this section and the
design above differ, this section is the fact. No node was used.

**Scripts** (compiled bytes, version 1; the deepest stack each asked at the engine, of the engine's 244 and the project's
budget of 230; m, `auditM2_fee_mark.rs` and `auditM1_mark.rs`):

| Script | Bytes before → after | 3.8's estimate, mine / four times | Stack before → after |
|---|---|---|---|
| `KpfBiStateBehind` | 3,531 → 3,523 (-8) | | 116 → 116 |
| `KpfBiAnswerWithdrawBehind` | 2,589 → 2,538 (-51) | | 108 → 107 |
| `KpfBiApplyWithdrawBehind` | 4,937 → 5,221 (+284) | +700 / +2,800 for the fee's statement and the apply's fee branch | 185 → 182 |

In all +225 bytes, a third of the "mine" column. The apply's deepest stack fell by three though the script grew (the
fee's arithmetic and the split of the move are in a block whose items leave the stack at its end; measured, not
reasoned). The "before" stacks are those step 1 and review IR14 measured. **No split was needed** (3.9): the
one-reserve apply with the fee branch asks 182 of the budget of 230.

**The statement and the end.** Neither reads the fee: the row's gain holds the fee to `t0` and its second chain the
leg at its new entry with its clock moved (`KpfBiAnswerRowHoldingFee`, 262-283), and both write the position after from
that chain. Each now takes a position of one leg as its count says, with the flag of a holding fee or without
(`count % 1000 == 1`, as `KpfBiAnswerCloseBehind` asks of a close), where it took the counts 1 and 1,001 alone. That
test is shorter than the one it replaces: both scripts lost bytes.

**The apply** (`KpfBiApplyWithdrawBehind.apply`). Its leg is shown whole, 111 bytes or 129 with its fee and its clock,
and hashes to the position's root as before. It computes A's gain in two parts, as the row answer does: by the price
(`quoteAt` at the entry and at the row's price) and by the fee (whole ticks of 864 DAA from the leg's clock to `t0`,
1,000,000 at the most, the day's fee times the ticks over 1,000 rounded up, paid by A where A is long and the fee above
nothing or short and the fee below). It is **whole** only where the row states their sum and its chain holds the leg at
its new entry with its clock moved by the ticks counted. Then the reserve's side has its whole gain `gq` (the price's
and the fee's) and its gain by the price `gp`:

| Number of the reserve | Moves by | So |
|---|---|---|
| held, and its output's value | `gq` | the fee is coins alone |
| basis | `gp` | the bound of thirty days stays in it; the equity (held less basis) moves by the fee alone |
| the row's entries, `F` | the leg's new entry, as step 1 | the fee's bound stays in `F` |
| free coins after (`free'`) | `held + gq - owed - F'` | the fee is counted |

**The test of the other rows asks the price's move, not the fee** (said here first). Where the reserve pays coins
(`gq` below nothing), it still holds free, after the mark, what every other row it keeps would ask at the same move of
the price (`x × G / n` of 3.5, with `G` the reserve's loss by the price, nothing where it gains by the price). A fee
is no move of the other rows: each leg of the reserve that pays a fee holds its own thirty days in `F`, and a fee to
date under thirty days is what an immediate call would pay that leg from its floor at once. So a mark of the fee
alone (the price as it entered) is paid wherever the reserve keeps its floors after it (`free' >= 0`); counting the
fee as a move would refuse the settles of 3.8 on a reserve with other rows, the reserves that most need them.

**The model** (`either.rs`): `mark_test_fee` (the test and the reserve after it of a leg with a fee; `mark_test` is it
with none), `markable` and the statement's and the end's refusals of one leg whatever the flag, `mark_next` writing the
leg's new clock (`HoldingFee::paid_to` at the time the stater's time written tells), `mark_applied` with the leg's fee
and `t0`. The builder sends the leg's 129 bytes; the loop's reader of an apply rebuilds the reserve after it with the
fee.

**The tool.** `position withdraw` (the side in the position) and `position mark` (the side behind) of a fee leg: the
reserve's test with the fee counted before anything is signed, the told line of a fee leg, and a line that says the
fee to `t0`, who pays it, the whole ticks counted, the clock it moves to and, where the reserve pays it, that the
thirty days it holds stay held. `statement apply` and `--give-back` as step 1's.

**The loop's settle** (job `settle`, on by default in the participant's own loop, refused for a delegate, which holds no
participant's key). On a watched position of one leg where a watched key holds the side in the position and the
reserve behind the other side pays the leg's fee, once the fee's clock is 25 days old (`SETTLE_DAYS`; 864,000 DAA a
day), the loop states that side's mark (`position withdraw`) at its feed's newest grid reading, moved against the stater
by the spread a stater is held to (E5), from its own time on. Settle only (`--amount 0`) where the gain, the fee among
it, is at least the least a settle takes; else it takes the gain out, 0.1 KAS at the least, where the end lets it
(`settle_amount`). Its own loop applies the mark once it stood, as any of its marks. Where it cannot (no reading, a
reading older than the max delay, the reserve not in the folder or not paying it now, no room above the floor), an
alarm each round says so and names the DAA at which the fee owed passes the thirty days that reserve holds: close
before then, where a close is paid its floor, those thirty days among it, at once. Nobody else's loop marks for it: a
fee the side in the position pays is held by that side's margin and liquidation, not by a reserve.

**Not as the design said, or said here first:**

1. **The least of a settle and 3.8's 0.25 KAS.** 3.8's example, a settle of 0.25 KAS every 25 days of 1 bp a day on 100
   KAS, is below the least a settle-only mark takes (question 5: the larger of 0.2 KAS and the tolerance of the
   notional, 0.5 KAS there): `KpfBiAnswerWithdrawBehind` answers it WRONG. Built: the loop's settle takes such a gain
   out to the side's key (a mark that takes something out has no least, 4.4); where the gain is below 0.1 KAS it takes
   0.1 KAS out of the margin above the floor. No script changed for it (question 1 below). The loop states its price
   moved against itself by the spread a stater is held to (E5), as its other statements: at a reading of 10 a long's
   settle is at 9.988, its gain 0.25 of fee less 0.12, and it takes out 0.13 (the command-line test). That shade comes
   back at the next mark or close, which starts from the price stated (4.4: at most one spread over any number of
   marks).
2. **The other rows' test** asks the price's move alone (above).
3. **Bytes and stack** came in at a third of the "mine" column and below step 1's stack (above).
4. **The give-back's shorter time** (step 1's note 2) serves the settle too: a settle the reserve gives back is stated
   again from `t0 + 701` only where the tool's test then passes; otherwise the alarm.
5. **Within a sompi a mark, measured**: three marks and a close of a fee leg at 1.37168 KAS a day paid 1 sompi of fee
   more than a close alone (35,665,053 against 35,665,052), the price's part to the sompi.

**Cell (c), measured for the next step.** A probe, not committed: the step-2 apply with the receiving reserve W shown
beside R as cell (c) needs it (its terms, rows, ledger and moving part and its row; its object at the third place of
`who`, its state checked, of a bilateral registry), held not called and to `free' >= 0` with the leg's floor at its
new entry, and written again with its side's gain (its held, basis, row's entries and floors, its output built). Its
deepest stack was counted by the compiler's own analysis, which walks every path: the entry padded with unused
arguments until the compiler refuses it, the deepest being 245 less the padding. That count is the engine's: 185 for
step 1's apply and 182 for step 2's, as the tests measure them.

| The apply | Deepest stack (of 244; budget 230) | Over step 2's |
|---|---|---|
| step 2, one reserve | 182 | |
| W shown and its state checked | 206 | +24 |
| and W held not called and to `free' >= 0` | 224 | +42 |
| and W written again (cell c whole) | refused by the compiler: 245 of 244 | +63 at the least |

So **cell (c) does not fit one script**, even beyond the budget. The probe is a plain copy (W's parts copied into
locals, its floor's numbers at the function's scope); blocks and fewer copies would save some items, but a one-script
cell (c) would have to save fifteen at the least to come within the budget, with nothing left for the fee's branch.
Step 3 builds the companion of 3.9 instead (`KpfResSettleBilateral`, the receiving reserve beside the apply, deciding
by the state the main script writes: IR11-4), which leaves the apply near its 182.

**The library and its pins** (`either_engine.rs`, from the fresh compile): the 249 manifest `910d967a…5055` to
`7dcc212f…1c35`; all 124 `bf492e5c…ca22` to `5a39b195…c7f5`; the genesis of one copy each at 11 KAS `7d801bcf…c94f` to
`f316101a…4f19`; the registry of four anchors `1b613621…b7f0` to `189f5931…7e30`. Unchanged: the first 94
(`08bb50a4…cac1`: no script of it changed), the 183 manifest (`19ca2d98`), the default manifest (`a240b3ef`). The size
pins of the three scripts move in `either_engine.rs` and `auditM1_mark.rs`. `kpf-artifacts check`: the pinned
artifacts match a fresh compile.

**The genesis** is 12,011 bytes and 490,874 grams of storage mass at 11 KAS a copy, as before (9,126 to spare): its
outputs hold each script's hash, not its bytes, and no script was added. The tool's least copy stays 13 KAS
(`bilateral_lib_copy_least`, 136 outputs). Nothing of the legacy scripts was touched.

**Tests.** `crates/kpf-protocol/tests/auditM2_fee_mark.rs` (engine, 9): each direction of the fee applied (the reserve
paying it or paid it, the side in the position or the side behind stating: the reserve's held by the whole gain, its
basis by the price's, its floors by the entry with the bound kept, its equity by the fee alone, the leg's clock moved);
fee marks telescoping within a sompi a mark and futures marks to the sompi, three marks and a close against a close
alone; every line of the apply a sompi off refused (the three outputs, held, basis, floors, entries; the fee in the
basis; the bound off the floors), and a row with the clock not moved or the fee left out given back, its whole path
refused; a lied price answered WRONG with the committee's citation (`KpfBiAnswerPriceHoldingFeeBehind`), a row without
its fee answered WRONG (`KpfBiAnswerRowHoldingFee`), a right end RIGHT; the reserve's free coins with the fee counted,
exactly and a sompi short, and the other rows' test of the fee alone and of the same coins as a price's move; the
settle every 25 days on 1 bp a day (each mark 0.25 KAS owed of the 0.3 held, 0.9 paid at 90 days, what a close alone
owes, three times the bound without the settles); 4,000 random books of fee legs; sizes.
`crates/kpf-cli/tests/auditM2_fee_mark_cli.rs` (command line, 4): `position withdraw` and `position mark` of a fee leg and `statement apply`;
a fee mark given back after its grid step; the loop's settle (nothing at 24 days or without the job, an alarm without
the reserve, the mark at 25 days taking the fee out, applied by its own loop); a delegate refused the job. Run with
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditM2_fee_mark` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditM2_fee_mark_cli`. The default run: 1,129 passed, 0
failed (142 binaries; 1,116 in 140 at `c58e041`); the pinned artifacts match a fresh compile.

**What the founder decides** (each built as recommended; the others are alternatives):

1. **The loop's settle of a small fee takes the gain out** where it is below the least a settle-only mark takes (0.25
   KAS a 25 days at 1 bp a day on 100 KAS, against a least of 0.5). Recommended: yes, as built: no script changes, the
   coins go to the side's own key, and a mark that takes something out was never bound by the least. The alternative
   waives the least for a leg whose fee's clock is 25 days old: the end would be shown the leg (about +60 bytes, a few
   items of stack), and the side's coins would stay in its margin.
2. **A fee is paid from free coins alone, and asks no "same move" of the reserve's other rows.** Recommended: yes, as
   built: each other leg holds its own fee's thirty days in the floors. Counting the fee as a move would refuse the
   settles on any reserve with other rows.
3. **Job settle on by default** in the participant's own loop, at 25 of the thirty days. Recommended: yes; five days
   to spare for a give-back, a dispute or a loop that was down.
4. **Where the reserve cannot pay the settle, the side closes.** The loop alarms each round with the DAA the thirty days
   run out; a close is paid its floor, those thirty days among it, at once. Recommended: yes; a mark never takes a floor.
5. **Cell (c) next, with the companion of 3.9** (`KpfResSettleBilateral`). Recommended: yes; by the measure above one
   script does not compile, and the companion leaves the apply's stack where it is.

## As built, the corrections of review IR15

Branch `par/ir15fix`, over `dcbf920` (the live library without the 171 family, review IR15 merged). The review
(docs/audit/REVIEW-IR15-fee-mark.md) found two medium and three low; each is closed below. One script changed
(`KpfBiApplyWithdrawBehind`), the model (`either.rs`), the loop's job settle (`bwatch_either.rs`), the mark's told lines
(`either_cmds.rs`) and the tests. No node was used. Where this section and the sections above differ, this section is
the fact. Marks on numbers as at the top of this page.

### IR15-1 (medium): a fee mark pays no more, and no sooner, than a close

**The rule.** Where the reserve behind pays (`gq` below nothing), the move its other rows are asked (`pg` of 3.5) is its
loss by the price, as before; and, where its whole loss `L = -gq` passes the leg's floor in it (`el`: the floor's rate
of the entry rounded down, `c5`, and thirty days of the fee, `bd`; what a close of the leg is paid at once, called or
not), the larger of that and `L - min(bd, c5)` (`either::mark_move`; the apply, `pg` after the other rows' loop). Within
the floor nothing more is asked: a close is paid `L` at once whatever the reserve holds, so a mark that pays it from
free coins pays no more and no sooner (the review's Checked 5).

**Why this and not the review's `pg = max(0, -gp) + max(0, fee - bd)`.** The standard is the close of the same leg at
the same time and price: beyond its floor a close is paid whole only where the payer's own-move test passes, the whole
ask counted as the move and the floor's part of the rows on the leg's sides credited (`own_move_calls_legs`):
`L x_s / n <= fr + c x_s`, with `x_s` those rows, `n` the leg's notional and `c` the floor's rate. Here
`fr = free' + up + bd` (the close takes the leg's whole floor off; the mark keeps `bd` and moves `c5` to `up`, the
floor at the new entry), and `x >= x_s`. So the mark's test, `x pg / n <= free'` with `pg >= L - b` and `b <= c5`,
implies the close's: `L x_s / n <= x_s (L - b) / n + x_s b / n <= free' + c x_s`. Wherever a mark pays beyond the
floor, a close would pay the same loss whole at once. The review's rule counts the fee beyond `bd`; where `bd` is
more than `c5` (a fee above 16.7 bp a day) it asks less than the close does: on the review's own book a mark would be
paid from 270 KAS of R where the close is paid whole only from 300 (c, below). Where `bd` is less than `c5` the rule
above asks what the review's asks (`L - bd`), and where the reserve gains by the price it nets that gain, as the close
does.

**Numbers.** The review's book (R short 10 at 10 against A, 50 bp a day R pays, `bd` 15, `el` 20; short 10 at 50 against
D, 500 KAS, floor 25), at 100 days (50 KAS owed), m (`auditIR15_fee_mark.rs`):

| R holds | The mark of the fee alone | The close of the same leg, same time |
|---|---|---|
| 95 KAS | given back: `pg` 45 asks 225 of the row of 500, R holds 0 free after the fee | 20 at once, a claim of 30, R called |
| 319.99999961 KAS less a sompi | given back | the 50 whole |
| 319.99999961 KAS (the least: 45 x 2,941,176,470 / 588,235,295 free after it) | applied, R pays 50 | the 50 whole (from 299.99999957 KAS) |

The review's table, at its other books (c; flat price, `we` 100, `el` 20):

| Other short rows `x` | Fee owed | Least R, as built | Least R, the review's rule | Least R, as corrected | The close whole from | The floor-level share of A at the corrected least |
|---|---|---|---|---|---|---|
| 100 KAS | 50 | 75 | 110 | 120 | 100 | 96.00 |
| 500 KAS | 30 | 75 | 150 | 200 | 180 | 88.89 |
| 400 KAS | 50 | 90 | 230 | 270 | 250 | 135.00 |
| 500 KAS | 50 | 95 | 270 | 320 | 300 | 142.22 |
| 1,000 KAS | 50 | 120 | 470 | 570 | 550 | 162.86 |
| 500 KAS | 100 | 145 | 570 | 620 | 600 | 275.56 |

At random (m, `ir15_1_at_random_a_mark_pays_no_more_than_a_close`, 6,000 books, the fee run to 200 days, the other rows
of either side, with a fee or without): 5,090 applied, 702 given back; of the applied where the reserve pays, 437 within
the leg's floor and 1,753 beyond it (1,306 with the fee past its bound). Each time, the close of the same leg at the
same time and price, its note bringing no coin, is paid the same loss whole and at once; and on the 1,177 books whose
other rows carry no fee, the loss beyond the floor is within the floor-level share of an immediate call (`el x H / F`,
IR11's measure).

**Bytes and stack.** `KpfBiApplyWithdrawBehind` 5,221 → 5,354 bytes (+133: `bd` carried out of the fee's block, `c5` in
a block of its own after the loop; the review estimated +40, and the first writing, `max(0, -gp)` plus the fee beyond
`min(bd, c5)` without the netting, was 5,435). Its deepest stack 182 → 183 of the engine's 244 (budget 230), now pinned
(`APPLY_STACK`, measured on the deepest paths: beyond the floor applied and given back, within it, a leg with no fee,
and `back`). `KpfBiStateBehind` (3,523, stack 116) and `KpfBiAnswerWithdrawBehind` (2,538, 107) did not change.

### IR15-2 (medium): the settle runs on what is at risk and takes no margin out

**The trigger** (`Either::settle_at`, which the job runs at its reading moved against itself, E5). A close of the leg is
paid the side's gain, the fee among it, up to the leg's floor in the reserve at once, called or not; and a statement
counts a fee for 1,000 days at the most, so a close after them is not paid the rest. The settle is due where the gain is
within five days of the fee of the floor or past it (`SETTLE_SPARE_DAYS`), or the fee's clock is within five days of the
1,000. Nothing else is at risk, so nothing else is stated and nothing is said. The 1,000 days are new here: under the 25
days nothing reached them, under a trigger on the floor a fee below 0.53 bp a day would (c: at a flat price the floor
comes at `(5 % + 30 r + 0.12 %) / r - 5` days, the 0.12 % the shade).

| Fee | Due, at a flat price (the shade counted) | Marks a year: as built / now | Their fees a year, the mark alone / with the two renewals (0.029 / 0.070 KAS a mark, e) |
|---|---|---|---|
| 0.01 to 0.5 bp | day 995 (the 1,000 days first) | 14.6 / 0.37 | 0.42 / 0.011; 1.03 / 0.026 |
| 1 bp | day 537 | 14.6 / 0.68 | 0.42 / 0.020; 1.03 / 0.048 |
| 10 bp | day 77 | 14.6 / 4.74 | 0.42 / 0.14; 1.03 / 0.33 |
| 50 bp | day 36 | 14.6 / 10.14 | 0.42 / 0.29; 1.03 / 0.71 |

Where the price moves for the side in the position, the gain reaches the floor sooner and the settle comes with it;
where it moves against it, the fee is netted in the loss and nothing is due. m
(`ir15_2_the_loop_rule_run_over_600_days`): 1 bp a day on 100 KAS, the price up 0.02 % a day for 600 days, read daily:
three marks (days 180, 361 and 548, settling 5.27568, 5.425656 and 5.605512 KAS), the gain never past the floor (0.02432
KAS below it at the nearest), where the 25 days made 24.

**Never margin out.** The job settles only (`--amount 0`). Where the gain is below the least a settle-only mark takes
(0.2 KAS, or the tolerance of the notional), it states nothing, takes nothing out, and its alarm says by when to close.
At the trigger the gain is at least 5 % of the notional and 25 days of the fee, so the least binds only below 3.81 KAS
of notional at 1 bp a day (2.67 at 10 bp, 1.14 at 50 bp; c), legs whose floor in the reserve is about 0.2 KAS or less.
**Chosen: no script change; the alternative of +60 bytes is not built.** It waived the least where the fee's clock is 25
days old: that is not the trigger any more (a price can bring the gain to the floor on any day), so it would have to
read the leg's floor in `KpfBiAnswerWithdrawBehind` (more than 60 bytes, e), to serve only legs under 3.81 KAS, which
close instead and are paid their floor at once.

**The alarm** (correction 3) says what is at risk and when: the gain past the floor now (close before it grows), or the
DAA at which, the price unchanged, the gain passes the floor (`SettleAt::passes_at`, the first whole tick), or the DAA
the clock reaches the 1,000 days, whichever comes first. With nothing at risk there is no alarm, whatever the reading:
without a reading, or with one older than the max delay, the loop reads the risk at that reading, or at the leg's entry
with no reading, and alarms only where it is due.

m (`auditIR15_cli.rs`, 1 bp a day, R paying, 25 days): one unit at a reading of 10 (the gain 0.013, the floor 0.53) and
ten units fallen to 9.5 (the gain -4.864): nothing stated, nothing said (as built: marked, 0.1 KAS taken out of the
margin each); ten units at 10.6: marked at 10.58728, A's gain 6.1228 past the floor of 5.3, settling only, R paying
6.1228; 0.3 units at 10.6: the gain 0.183684 past the floor of 0.159 and below the least of 0.2: nothing stated, nothing
taken out, the alarm.

### IR15-3 (low): the settle is held to `--bond-max`

The job builds its mark first (`Either::marked_by`, the reserve shown where IR5-3 asks it) and, where `--bond-max` is
given and the mark's bond is above it, states nothing and alarms, with the close job's words (review IR4-3). The bond is
said in the settle's line. m (`ir15_3_the_settle_is_held_to_bond_max`): ten units at 10.6, a bond of 1.22456 KAS (a
fifth of the 6.1228 it asks of R); under `--bond-max 0.3` nothing stated, under 100 stated. Like the close job, the
settle has no budget across a round beyond `--bond-max`.

### IR15-4 (low): told

Every applied mark ends both sides' exit tickets and any offer or bid bound to the legs (docs/DESIGN-EXIT-ONE.md 2.2:
the ticket binds the legs with their entries and the side's time, which a mark moves and (D) raises). Now said:

- in every mark's told lines (`mark_told`, so in the settle's too): once applied it ends both sides' tickets; each side
  renews its own with its own key; a side whose loop runs a delegate alone keeps no stop until its key is back;
- in the settle's own line;
- in the counterparty's loop, once a mark (its process), where it reads another side's mark on a watched position and
  judges it right: "a mark by side A of DAA ... ends the exit ticket of side B ...; a delegate never renews".

The trigger of IR15-2 cuts how often it happens: at 1 bp a day and a flat price, from 14.6 settles a year to 0.68.

**A cheap way to keep a delegate-only side's stop: none in the scripts as they are.** The ticket's binding is the fixed
part (terms, legs with their entries) and the side's time (2.2); a counterparty's mark moves the first and raises the
second by design (rules (b) and (c): a dead ticket never fires again). A binding a counterparty's mark does not move
would drop the entries and (D) from `hu`, reopen IR12-9's dead-ticket path, and touch the scripts of 2.2's binding: not
cheap, and not built. What there is: the delegate's loop now says it, and the settles are rare.

### IR15-5 (low): the tests

| Asked | Done |
|---|---|
| a random test with the fee past its bound, against IR11's bound | `ir15_1_at_random_a_mark_pays_no_more_than_a_close`: to 200 days; against the close of the same leg (every book) and the floor-level share (books whose other rows carry no fee) |
| the loop's own rule run | `ir15_2_the_loop_rule_run_over_600_days` (the rule read daily, each mark applied at the engine); `ir15_2_the_settle_is_due_where_something_is_at_risk` (each branch: nothing at risk at 25 days, the first tick due and the tick before, past the floor at once, a net loss, below the least, the 1,000 days at 0.1 and 0.01 bp, a fee the side in the position pays) |
| `settle_amount` tested | it is gone: the rule is `Either::settle_at` in the model, tested above, and the loop takes no amount out |
| the stack pinned | `ir15_5_the_apply_stack_is_pinned`: 183, `assert_eq` |
| a reserve paid more fee than it loses by the price | the review's Checked 6, kept |

`auditM2_fee_mark.rs`'s marks every 25 days at the entry are kept as an engine test of marks by hand
(`marks_every_25_days_never_pass_the_thirty_days_held`); `auditM2_fee_mark_cli.rs`'s loop test is now
`the_loop_settles_a_fee_where_something_is_at_risk` (nothing at a reading of 10, a settle only at 10.6, applied by its
own loop, the alarm without the reserve).

### The pins (`either_engine.rs`, from the fresh compile)

The 249 manifest `7dcc212f…1c35` → `e8e6fec5…1b39`; the library of 59: all 59 `0e58c3a6…9b9f` → `68dffd93…bb4e`, the
genesis of one copy each at 11 KAS `234b143e…951d` → `c0a494ae…ce88`, the registry of four anchors `d1696894…88ea` →
`de5f11e8…d0ae`; the library of 124 written before: all 124 `5a39b195…c7f5` → `227bc9d7…ac5f`, its genesis
`f316101a…4f19` → `0f1f4fd8…f927`, its registry `189f5931…7e30` → `388db481…a8d5`. Unchanged: the first 29
(`cf3c5d8e…799a`), the first 94 (`08bb50a4…cac1`), the 183 manifest (`19ca2d98`), the default manifest (`a240b3ef`), the
171 family's (`c13cce4d`). The size pins of the apply (5,221 → 5,354) move in `either_engine.rs`, `auditM1_mark.rs` and
`auditM2_fee_mark.rs`. The genesis is 6,356 bytes and 254,523 grams of storage mass at 11 KAS a copy, 399,981 at the
tool's least copy, which stays 7 KAS (its outputs hold each script's hash, not its bytes). `kpf-artifacts check`: the
pinned artifacts match a fresh compile.

### Tests

`crates/kpf-protocol/tests/auditIR15_fee_mark.rs` (engine and model, 7; it had 3, one AS BUILT and two Checked):
`ir15_1_beyond_the_floor_a_fee_mark_pays_no_more_than_a_close`, `ir15_1_at_random_a_mark_pays_no_more_than_a_close`, the
two Checked, `ir15_2_the_settle_is_due_where_something_is_at_risk`, `ir15_2_the_loop_rule_run_over_600_days`,
`ir15_5_the_apply_stack_is_pinned`. `crates/kpf-cli/tests/auditIR15_cli.rs` (command line, 3; it had 2 AS BUILT):
`ir15_2_the_settle_where_something_is_at_risk`, `ir15_3_the_settle_is_held_to_bond_max`,
`ir15_4_the_settle_tells_the_tickets_it_ends` (B's loop reading A's settle). Run with
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR15_fee_mark`,
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR15_cli` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditM2_fee_mark_cli`. The default run: 1,147 passed, 0
failed (145 binaries); the pinned artifacts match a fresh compile.

### What the founder decides (each built as recommended; the others are alternatives)

1. **The loop's settle of a small fee.** Now: it never takes margin out; it settles only, where something is at risk,
   and where the gain is then below the least (legs under 3.81 KAS at 1 bp) it alarms and the side closes, paid its
   floor at once. Recommended: as built. The alternative waives the least in `KpfBiAnswerWithdrawBehind` for such a leg:
   more than the +60 bytes first said (e: it would read the leg's floor), for legs under 4 KAS.
2. **A fee is paid from free coins and asks no same move of the other rows.** Now: within the leg's floor (the reserve's
   whole loss up to 5 % of the entry and thirty days of the fee), yes; beyond it, the whole loss less the lesser of the
   thirty days and the 5 % is asked as a move, so a mark pays no more and no sooner than a close (IR15-1). Recommended:
   as built. The review's rule (the fee beyond thirty days) asks less than a close above 16.7 bp a day.
3. **Job settle on by default.** Now: on by default in the participant's own loop, due where the gain comes within five
   days of the fee of the floor or the clock within five days of the 1,000, held to `--bond-max`, its tickets told.
   Recommended: as built. The alternative keeps a fixed rhythm for those who want the fee banked often (a flag, not
   built): 14.6 marks a year and as many renewals of both tickets.
4. **Where the reserve cannot pay the settle, the side closes.** Now: the alarm says what is at risk and by when (the
   gain past the floor now, the DAA it passes it at the price, or the 1,000 days), and nothing when nothing is.
   Recommended: as built; a close is paid the floor at once, called or not.
5. **Cell (c) next, with the companion of 3.9** (`KpfResSettleBilateral`). Unchanged: the apply's stack is 183 with this
   correction, and the one-script cell (c) measured 245 of 244 before it. Recommended: yes, the companion; the paying
   reserve's test in the main script is this section's.
6. **A delegate-only side's stop across a counterparty's mark** (IR15-4). Recommended: told, as built; a binding that
   survives a counterparty's mark is a change to 2.2 and its scripts, not taken now.

## As built, step 3: both sides behind

Branch `par/mark3`, over `b564d75` (parts on the 183 form merged after the corrections of review IR15). Step 3 of
section 7: a mark (kind 2) of one leg, with a holding fee or without, on a position of the 249 form whose both sides are
behind their own reserves (cell c). The paying reserve pays from its free coins under the test of cells (a) and (b),
IR15-1's move among it; the receiving reserve is credited in the same transaction; the give-back where the test fails
and the give-back by anyone after the grid step are step 1's. No node was used. Where this section and the sections
above differ, this section is the fact. Marks on numbers as at the top of this page.

### What was built

- **`KpfBiStateBehind`, kind 2 with both sides behind.** The stater is a side behind (its own key), takes nothing out
  (the amount nothing), and `ns` is its other side, whose reserve pays where the stater won; `asked` is the stater's
  gain where it won, nothing otherwise (IR11-5's rule, unchanged in form). Nothing moves in the position: the flag-3
  entry is the position with the leg at the row's price (its second chain, a fee's clock moved), the stater's time
  written and the other side's raised, holding `held` as it was. The bond is E2's: twice what the mark asks of the other
  side's reserve at the bond rate, that reserve shown (and its ask capped by what it holds) where the gain is beyond what
  the position holds (2 KAS, a least for each side) and the position's own bound (the counter margin asked of the stater;
  review IR5-3).
- **`KpfBiAnswerWithdrawBehind`** takes the cell: the side said is behind (`q`), the other is `p`; the position holds its
  margins and 1 KAS for each side behind; the amount is nothing; the stater's gain is at least the least a settle takes
  (0.2 KAS, or the tolerance of the notional at the price); no line is asked of anyone in the position (nobody is in it);
  `outs` is the position after with no margin moved and `held` as it was. The end of a side that lost is WRONG.
- **`KpfBiApplyWithdrawBehind.apply`** (one more argument, `t`) reads the cell from the position. With both behind it is
  shown **the paying reserve**: the side of the reserve shown is read from its id, and where the row states the leg's
  move, that side's whole gain is nothing or below (else the transaction is refused: an applier cannot show the
  receiving reserve as the payer to dodge the test). The paying reserve's test, its write, the give-back where the test
  fails and `back` are step 2's and IR15's, unchanged. The id has three inputs and three outputs; input `t` pays to
  `KpfResSettleBilateral`'s address, which the apply holds (`SETTLE_SPK`, compiled before it, as the match holds the
  take's), its signature script begins with a push of 24 bytes (the `who` of `settle`: `release` begins with a number)
  whose first place is the id's third input, not the statement and not the paying reserve.
- **`KpfResSettleBilateral` (new; entries `settle` and `release`).** It names the receiving reserve alone (its three
  places), reads the statement at input `j` from its signature script and holds it to the mark's state (the position
  its terms, leg and moving part hash to, kind 2, one row, `outs` of 41 bytes), asks both sides behind, the reserve one
  of the position's two (its side `s` read from its id), of a bilateral registry, and the id three inputs and three
  outputs. It decides by the position's output (below). Applied: it computes the move from the leg as the apply does (the
  notional at the entry and at the row's price rounded down, the fee in whole ticks from the leg's clock rounded up),
  asks its side's whole gain nothing or above, the reserve not called and holding what it owes and its floors after it
  (the leg's floor out rounded down, in rounded up; the fee's bound kept), and writes it: held by the whole gain, basis
  by the gain by the price, the row's entries by the leg's (not below nothing), `F`, its output holding the gain more.
  Given back: the reserve written again as it was, its output holding no less.
- **The price/fee split and IR15 in cell (c).** The paying reserve's test is IR15-1's as built (the move asked of its
  other rows is its loss by the price, or, where its whole loss passes the leg's floor, that loss less the lesser of the
  fee's bound and the floor's part of the entry), in the apply, unchanged. The companion splits the move the same way:
  held by the whole gain, basis by the price's part, so each reserve's equity (held less basis) moves by the fee alone,
  the one's by what the other's moves the other way (m, `each_direction_applied`, `both_reserves_keep_their_floors_at_random`).

### The companion's rule, and why it cannot disagree with the apply

**The rule** (IR11-4, 3.9): the companion reads the state the apply writes, never an output's value. Where the id's
first output (the position) pays to the state the mark names (`outs`, flag 3), the mark was applied and the receiving
reserve is written with its gain; any other position output, and the reserve is written again as it was. The position
was chosen over the paying reserve's output (3.9 allowed either) because its two states are told apart in every case,
where a reserve's state applied can equal its state as it was (a mark at the entry's price with no fee and a floor that
rounds to the sompi).

1. **Only the apply spends the statement beside the companion.** Every other script that spends a statement of this form
   (the dispute, the lapse and the dismiss, every answer, `KpfStmtApply`, `KpfStmtVoid`, and the apply's own `back`) asks
   the statement's id to have one input and one output; the companion asks three of each, and the apply two, or three
   where both sides are behind. In a transaction where the companion runs, the statement is spent by
   `KpfBiApplyWithdrawBehind.apply` with both sides behind, and that entry asks the companion at input `t` naming the
   id's third input. So neither script runs without the other, and the three objects of the id are the statement, the
   paying reserve and the receiving reserve.
2. **The apply writes the position as one of two states, and they always differ.** Applied, the position the mark names;
   given back, the position as the statement binds it with the stater's time written again as `t0 + max delay + dispute
   period + 1`, made odd. The state the mark names has the other side's time raised to at least its old time and 2 more
   (`KpfBiStateBehind` holds `outs` to it; docs/DESIGN-EXIT-ONE.md 2.2 (D)), where the given-back state keeps the old
   time: the two hash different preimages. The apply refuses any third position output.
3. **So the two branches match.** The apply applies ⟹ the position is the state the mark names ⟹ the companion applies.
   The apply gives back ⟹ the position is the given-back state ⟹ the companion writes the reserve as it was. The reverse
   holds by the same two lines. An applier who writes the position applied and the receiving reserve as it was is
   refused by the companion; the position given back and the receiving reserve paid, by the companion again; the position
   applied and the paying reserve as it was, by the apply; the position given back where the paying reserve passes the
   test, by the apply (before the grid step a give-back is taken only where the test fails).
4. **No gain is stranded beyond a state.** Applied, the apply holds the paying reserve's output to its input less what
   it pays, and the companion holds the receiving reserve's output to its input and what it is paid; both compute the one
   move from the same leg, price, fee and time, so what the one's state pays is what the other's state is paid, and the
   receiving output must hold it. An applier who leaves the paying reserve's output at its input's value must still pay
   the receiving reserve's output its gain, from its own coins: what is left beyond the paying reserve's `held` is the
   applier's gift, nobody's gain (3.9's attack was a companion deciding by value, which let the receiving reserve be
   written as it was while the paying one's state paid: refused here, since the companion reads the position).
5. **The receiving reserve cannot force a give-back, nor the paying one a credit.** Where the receiving reserve is called
   or would not hold its floors after the mark, the companion refuses the applied branch, and the apply refuses the
   given-back branch while the paying reserve passes: no apply is valid, and the mark waits for `back`, which anyone
   sends one grid step after it could first be applied (no reserve shown, 0.1 KAS of the bond to the sender: the
   stater's own loop sends it to its own key). The paying reserve that fails the test gives back both.

Measured (m, `the_companion_and_the_apply_never_disagree`; 36 chosen combinations, not every one, and in one book: A marking
on a leg with no fee, the paying reserve always shown to the apply; IR17-5 below extends it): for a mark the paying
reserve pays (RB of 200 KAS, A's gain 20 at 12) and one it does not (RB of 25 KAS), these output scripts an applier could write were built: the
position as the mark names it, given back, as the statement bound it (a lapse's) and as it was before the statement;
each reserve applied, as it was, and a sompi more. Of the 36 in each case, exactly one passes: the position the mark
names with both reserves applied (200 KAS), the position given back with both as they were (25 KAS). The gain left in
the paying reserve's output with the receiving output at its value: refused; the receiving output short of its gain:
refused; the paying output at its value with the applier's change paying the gain: taken.

**Why the receiving reserve is not read by the apply.** Step 2's probe measured the apply with the receiving reserve
shown and held not called and to its floors at 224 of 244 (one more since IR15), and written at 245; reading it in the
apply only to give back at once would leave six items of the budget of 230 and two copies of 750 bytes of the reserve in
every apply of the cell. Where the receiving reserve does not take the mark, its owner is the stater's own wherever the mark's end is right
(IR17-4: a side behind's key is its reserve's owner, no hand-over leaves another's reserve behind a side, and a mark's
end is right only where the stater won, its gain going into its own side's reserve; it is another's only for a mark of
its own loss, 4.1), and the cost is one grid step (100 DAA) and the apply's fee: `back` pays the 0.1 KAS to whoever
sends it.

### Bytes and stacks (m: `auditM3_both_behind.rs`, `auditIR15_fee_mark.rs`, `either_engine.rs`)

| Script | Bytes before → after | 3.9's estimate, mine / four times | Deepest stack before → after (of 244; budget 230) |
|---|---|---|---|
| `KpfBiStateBehind` | 3,523 → 3,542 (+19) | | 116 → 116 |
| `KpfBiAnswerWithdrawBehind` | 2,538 → 2,617 (+79) | | 107 → 109 |
| `KpfBiApplyWithdrawBehind` | 5,354 → 5,554 (+200, the companion's address of 37 bytes among it) | +1,000 / +4,000 for cell (c) in one script | 183 → 185, with one side behind and with both |
| `KpfResSettleBilateral` (new) | 2,149 | 2,200 / 4,800 | 151 (95 / 125 estimated) |

The apply's stack is measured on its deepest paths of both kinds and pinned in both files (`APPLY_STACK` 185 in
`auditIR15_fee_mark.rs`; `APPLY_STACK_C` 185 and `SETTLE_STACK` 151 in `auditM3_both_behind.rs`: a fee beyond the leg's
floor with another row of the paying reserve's market counted, a fee within the floor, no fee, given back, the grid
step's give-back). Every script stays within the budget of 230; the companion leaves 79 items, the apply 45.

**An apply of both reserves** (m, `sizes_and_stacks`): 12,567 bytes, compute mass 17,137, transient mass 50,268,
storage mass 27,849 (3.9's estimate was 10,000 / 17,000 bytes and a transient mass of 40,000 / 68,000 of 100,000); at
3.9's rate a fee of about 0.019 KAS (e). Whether a node relays it at the floor fee is not measured (section 10).

### The live library, its genesis and its pins (`either_engine.rs`, from the fresh compile)

The library of the live forms is 60 scripts: the ten shared, the nineteen of both margins in the position and the
thirty-one of a switch a side, `KpfResSettleBilateral` written just before `KpfBiApplyWithdrawBehind` (whose bytes hold
its address). Its genesis of one copy each writes 72 outputs with its change (one more): **6,443 bytes, storage mass
258,159 grams at 11 KAS a copy** (6,356 and 254,523 before) and **405,695 at the tool's least copy of 7 KAS** (399,981
before) of a block's 500,000. **The least copy stays 7 KAS**: (60 + 12) outputs x 4 x 10^12 / 450,000 is 6.4 KAS
(`bilateral_lib_copy_least`).

| Pin | Before | After |
|---|---|---|
| the 249 manifest | `e8e6fec5…1b39` | `9bcdae96…bd98` |
| all 59 / all 60 | `f64dab83…dde3` | `68f74e5a…a9c8` |
| the genesis of one copy each at 11 KAS | `0ae77c5f…04b1` (6,356 bytes, 254,523) | `8818e1f8…2e46` (6,443 bytes, 258,159) |
| the same at 7 KAS (size, storage mass) | 6,356, 399,981 | 6,443, 405,695 |
| the registry of four anchors | `69bd4b49…5718` | `413e46d9…841d` |
| of the 124 written before: all 124 | `fc4e643e…a579` | `73e71ca4…584d` |
| its genesis (12,011 bytes, 490,874 grams: unchanged) | `7f9088bc…9f48` | `1ac7f016…609d` |
| its registry | `40d6f3d3…c4c4` | `4ae9d7a4…8fd2` |

**Merged with the corrections of review IR16** (`docs/DESIGN-PORTS-LIVE.md`, "As built, the corrections of review IR16":
`KpfBiAnswerWithdraw`, which moved the 183 manifest to `d159e22c`, the first 29 to `3bc45c9c` and the first 94 to
`a73f26a5`), the pins both moved are the merged compile's: all 60 `fc326812`, the genesis `0aba21b9` (6,443 bytes,
258,159 grams), the registry `1d1559c8`; of the 124 written before, all 124 `ca5b1cd5`, its genesis `3751e40b`, its
registry `e5ef43cf`.

Unchanged: the first 29 (`6cc2d2f4…30fe`), the first 94 (`345d8b6e…3cb7`), the 183 manifest (`89f8928b`), the default
manifest (`a240b3ef`), the 171 family's (`c13cce4d`). **A library is read only by the tool of its own scripts' bytes**
(`bilateral_lib_check` names a copy by today's address alone, one code a name; corrected in IR17-2, which replaces the
first writing's "libraries written before are read"). The library counts of 59 (no companion: `lib_has_settle` false,
`lib_has_either` true), 124 and 122 names are read by the tests as today's bytes under fewer names: no genesis wrote
one, and this tool's `library create` writes the 60; `bilateral_lib_names_before` stays the 124 (the companion was never
in it). The real 59 written on 8 December 2026 holds the older bytes of the three scripts this step changed
(`KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawBehind`), so this tool refuses that genesis and builds
no statement, close or apply a copy of it takes: a position there is closed with the tool of that version, and a new
one is entered in a library this tool wrote. Testnet only; no user has such a position. The size pins of the three changed scripts moved in
`either_engine.rs`, `auditM1_mark.rs` and `auditM2_fee_mark.rs`; the counts of the library's scripts (59 to 60, 70 to 71
copies in the Indexer's folder) in the tests of the library and the tool. `kpf-artifacts check`: the pinned artifacts
match a fresh compile.

### The model, the builders, the tool, the loop and the Indexer

- **Model** (`either.rs`): `Either::mark_both`, `mark_parties` (the stater and its other side where both are behind),
  `markable` taking the cell, `mark_next` (nothing moved in the position, the value as it was, `behind` the stater's
  other side), `mark_refusal` and `mark_end_right` of the cell, `mark_shows`, `settle_at` (the side paid the fee and the
  side that pays it); `mark_gain` (A's gain by the price and whole, as the scripts count it from the leg),
  `mark_settle_fee` (the companion's arithmetic), `mark_payer` (the side whose reserve the apply is shown),
  `mark_applied_both` and `MarkBoth` (applied, everything given back, or refused where the receiving reserve does not
  take it). **Builders** (`either_build.rs`): `apply_mark_both` and `apply_mark_both_as` (inputs 0 the statement, 1 the
  apply's copy, 2 the paying reserve, 3 the companion's copy, 4 the receiving reserve; outputs in the same places, the
  stater last); `apply_mark_behind_as` passes `t` nothing.
- **The tool.** `position mark --side a|b` of a position with both sides behind: the side's own key, nothing taken out
  (`--amount` refused), `position withdraw` refused; both reserves read (`--reserve` twice, either order, or their files
  beside the position's); before anything is signed, the side must have a gain at the price, the other side's reserve
  must pass the mark's test now and its own reserve take it (`mark_settle_fee`), and a copy of the companion of the
  position's library must be at hand (`--settle-script FILE`, or at a node); told the mark's lines and two of the cell
  (nothing moves in the position; what is given back and what is refused). `statement apply` of such a mark: both
  reserves, the apply beside the companion (`--settle-script`); where the receiving reserve does not take it, refused
  with the DAA from which `--give-back` is taken (no reserve shown, as step 1's).
- **The loop.** A stood mark with both sides behind: its stater's loop applies it at once with both reserves of its
  folder, another's at its drawn time; past the grid step another's loop gives it back for pay, and so does the
  stater's own where the apply is refused (the receiving reserve called or short of its floors) or a reserve is not in
  its folder (it says so before the step, with the DAA). Judged and disputed as any statement (its end by
  `mark_end_right`, its price one-sided). **Job settle** with both sides behind: the side paid the fee (its key watched)
  marks it by `position mark` from the other side's reserve on step 2's trigger as corrected after IR15 (its gain within
  five days of the fee of the leg's floor in that reserve, or past it, or the clock near the 1,000 days), its own reserve
  read too (an alarm where it is not in the folder or would not take it).
- **The Indexer and the loop's reader.** The apply of both reserves is read from any of the three objects it spent: the
  reader of the statement, of the paying reserve and of the receiving reserve each finds both copies in the transaction
  (`args_of_script`) and rebuilds every output under the id, the position marked or given back, both reserves after or
  as they were (`mark_both_of`, `mark_settled_of`); a statement that shows the paying reserve writes it again, as any.

### Tests

`crates/kpf-protocol/tests/auditM3_both_behind.rs` (engine, 8): `each_direction_applied` (each side's gain, with and
without a fee, either side paying the fee: both reserves' held, basis, floors and entries, each equity by the fee
alone, the position's leg and clock); `marks_telescope_with_a_close` (three marks by the side that won since the last,
then a close, against a close alone: futures to the sompi, a fee leg within a sompi a mark, the fee's payer never paying
less; every row empty and no floor or basis left after); `every_line_a_sompi_off_is_refused` (the four outputs a sompi
less; each reserve's held, basis, floors and entries a sompi each way; the fee in either basis; the bound off the paying
reserve's floors); `the_companion_and_the_apply_never_disagree` (above); `a_lied_mark_is_answered_wrong` (a right end
RIGHT; B's lie at 7 with the committee's citation of 10 WRONG, its bond 6 KAS, RA shown; the end of a side that lost
WRONG, and forced RIGHT refused); `the_give_back_paths` (the paying reserve short: given back by the apply, both reserves
as they were, the stater's time `t0 + 701`, the whole path refused; the receiving reserve called by another position's
close: the model refuses, the apply forged either way refused, `back` a DAA before the step refused and at it taken; the
receiving reserve short of its floors by a fee that nets its gain (396 days of 50 bp against a price trebled: a gain of 2
KAS, its floor 10 KAS higher): the model refuses, the applied path forged refused, `back` taken; a mark nobody applies given back by a stranger for 0.1 KAS);
`both_reserves_keep_their_floors_at_random` (6,000 books, 4,293 applied, 1,338 given back, none refused by the receiving
reserve: the fee-netting refusal is a corner random books did not hit, `the_give_back_paths` builds it; both reserves
keep `held - owed >= F`, what the one pays the other is paid, each equity by its fee alone); `sizes_and_stacks`.
`crates/kpf-cli/tests/auditM3_both_behind_cli.rs` (command line, 3): `a_mark_of_both_behind_at_the_command_line`,
`the_loop_applies_gives_back_and_disputes_marks_of_both_behind`, `the_loop_settles_a_fee_from_the_other_sides_reserve`.
A unit test of the reader (`bwatch_either.rs`, `a_mark_of_both_behind_and_its_apply_are_read`). Run with
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditM3_both_behind` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditM3_both_behind_cli`. Every default test binary of the
two crates, run one at a time: kpf-protocol 767 passed in 84 binaries, kpf-cli 244 passed in 41 binaries, 0 failed (the
library's unit tests among them; the binaries that need the feature `legacy` are not of the default run); the pinned
artifacts match a fresh compile.

### Not as the design said, or said here first

1. **The companion reads the position, not the paying reserve** (3.9 allowed either; the reason is above).
2. **A receiving reserve that does not take the mark gives nothing back at once.** 3.5 asked every reserve shown to be
   not called; the receiving one is held to it by the companion, which refuses the apply rather than give it back (the
   apply cannot read it within the budget). The mark is given back by `back` one grid step after it could first be
   applied; the stater's loop sends it to its own key. The design's "given back while either reserve is called" holds,
   one grid step later where the called one is the receiving one.
3. **The receiving reserve's floors are asked** (3.5 held it to `free' >= 0` too): its gain can be less than its floor's
   rise where a fee it pays nets most of a price gain (the leg's floor moves with the new entry, the fee's bound does
   not); measured in `the_give_back_paths`, a corner random books did not reach.
4. **The apply refuses a receiving reserve shown as the payer** where the row states the leg's move (its side's gain
   above nothing), so the paying reserve's test cannot be dodged by showing the other.
5. **The least copy did not move** (3.9 foresaw a rise of a KAS at 12 copies): one script more is 3,636 grams more at
   11 KAS and 5,714 at 7 KAS, and the rule's least is 6.4 KAS.

### Not built

- Several legs with both sides behind (3.8), the companion's twin among it. With one side behind, two to four legs, one a
  market, are built since (`KpfBiStateLegsBehind`, `KpfBiApplyWithdrawLegsBehind`: docs/DESIGN-LAYOUT-W3.md, build LEGS).
- A mark signed by both sides (question 7 of section 9: not now).
- Parts with a side behind (P2): built since, on these scripts (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form
  (P2)": the four scripts changed, the apply's stack unchanged at 185).
- A mark with both sides behind in a library written before the companion: not by this tool, which refuses such a
  library where its scripts' bytes are older (IR17-2); its positions close with the tool of that version.
- Not run on testnet-10; the relay of a 12,567-byte apply at the floor fee is not measured (section 10).

### What the founder decides (each built as recommended; the others are alternatives)

1. **Where the receiving reserve cannot take a mark** (called, or short of its floors after it), the apply is refused
   and the mark is given back one grid step after it could first be applied (`back`, by anyone, 0.1 KAS of the bond to
   whoever sends it; the stater's loop sends it to itself). Recommended: as built; the side waits 100 DAA more and pays
   one apply's fee, and it is the stater's own reserve wherever the end is right (IR17-4). The alternative reads the receiving reserve in the apply to give back at once: 224 or more of the
   budget of 230 (step 2's probe) and the reserve's 750 bytes twice in every apply of the cell.
2. **The companion decides by the position's output** (the state the mark names: applied; else given back).
   Recommended: as built; its two states always differ (the other side's time raised), where the paying reserve's
   output can read the same applied and given back. The alternative is 3.9's paying reserve's output.
3. **The bond of a mark with both sides behind** is E2's, as in cell (a): twice what it asks of the other side's reserve
   at the bond rate (4 KAS for a gain of 20), that reserve shown where the gain is above what the position holds (2
   KAS) and its own bound. Recommended: as built; section 4.1's row of a lie by a side behind (it lands in its own reserve, where its keep
   holds it and the victim's close reaches it) is unchanged, and a mark of the stater's own loss stakes the position's
   own bound only: 4.1's last row and M2 say it (IR17-1).
4. **Job settle with both sides behind**: the side paid the fee settles it from the other side's reserve on step 2's
   trigger as corrected after IR15, on by default in the participant's own loop, its own reserve read too. Recommended:
   yes, as built.
5. **Cell (c) needs a library of the 60 written by this tool** (7 KAS a copy, as before). A library an older tool wrote
   (the real 59 of 8 December 2026, and any of 124 or 122 names an older tool wrote) is read only by that tool, by the bytes
   of its own scripts (IR17-2): its positions are closed there, and a new position is entered in the 60; a position moves to it only
   by its two sides' signatures (a close and a new entry). Recommended: as built; no script of an old library changes.

## As built, the corrections of review IR17

Branch `par/ir17`, over `80ab544` (review IR17 committed; `docs/audit/REVIEW-IR17-marks-both-behind.md`). The review found
five low findings and no script to change; each is closed below. **No `.sil` script, artifact or pin changed**, so
`kpf-artifacts check` still prints "pinned artifacts match a fresh compile". Changed: this page, one line of the loop
(`bwatch_either.rs`), two refusal messages (`bilateral_build.rs`, `bilateral_cmds.rs`) and the tests. No node was used.
Where this section and the sections above differ, this section is the fact.

- **IR17-1: a lost mark by a side behind is said, not refused.** A side behind may state a mark it lost; its own
  reserve then pays its colluder's at the position's own bound (B at 20 where the market is at 10: RB pays RA 100 KAS at
  a bond of 1 KAS, break-even 100 / 101 = 0.990, where A's own mark of the same move stakes 20 KAS, 0.833). It is added
  to 4.1's table and to row M2 (5), with a paragraph after 4.1's table, and decision 3 of step 3 says it. It is the class
  of `docs/DESIGN-RESERVE-EITHER-SIDE.md` 5.4 (a false close between two reserves of one holder; B's close at the same
  lie stakes the same 1 KAS), not a larger hole. The loop's watch does dispute it, so nothing was made at the tool:
  the position is its key's, the statement is read, its end (point 0) is judged WRONG whatever its price, an end is not
  held to `--bond-max`, and the dispute and the answer chained on it are taken by the engine. Test (m):
  `a_lost_mark_of_both_behind_is_judged_wrong_and_its_dispute_answered_wrong` (`bwatch_either.rs`, a unit test: B's mark
  of its own loss stated by hand and taken by `KpfBiStateBehind`; A's loop judges it, point 0; the dispute and
  `KpfBiAnswerWithdrawBehind` answer it WRONG, the position again). The engine test of the review
  (`ir17_1_a_loss_mark_moves_the_staters_own_reserve_at_the_base_bond`) stays AS BUILT: the statement and the apply are
  as before.
- **IR17-2: a library is read only by the tool of its own scripts' bytes.** The sentences "libraries written before are
  read" are replaced in the step 3 section (the library paragraph, "Not built", decision 5) and in step 1's two lines
  about the 122: the real 59 of 8 December 2026 holds older bytes of `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind` and
  `KpfBiApplyWithdrawBehind`, so this tool refuses it and its positions are closed with the tool of that version (testnet
  only; no user has such a position); the 59 and 124 the tests read are today's bytes under fewer names. The tool's
  refusal now says so: `bilateral_lib_check` ("not one of the family's scripts as this tool compiles them. Either whoever
  can spend it ... or the library was written by another version of this tool ... its positions are operated and closed
  with that version of the tool, and new ones are entered in a library this tool wrote (`library create`)"; the prefix the
  other tests read is kept), and `script_in_as` says a copy of another version's bytes is not taken. Test (m):
  `ir17_2_a_library_of_older_bytes_is_refused_and_the_refusal_says_why` (each of the three scripts at another address:
  refused at that output, the message as above; today's library read).
- **IR17-3: the settle's alarm names the command of the cell.** Where the settle's bond is above `--bond-max` and both
  sides are behind, the loop now says "settle it by hand (`position mark --side a`)" (the side that marks), as the
  job's own mark is made; with one side behind it still says `position withdraw --amount 0`. Test (m):
  `ir17_3_the_settles_bond_max_line_names_the_command_of_cell_c` (`auditIR17_cli.rs`, it had asserted the old text AS
  BUILT): the alarm names `position mark --side a`, not `position withdraw --amount 0`; `position withdraw` is still
  refused there; and the command the alarm names is run and states the mark.
- **IR17-4: the receiving reserve's owner is the stater's own wherever the end is right.** Said so in "Why the receiving
  reserve is not read by the apply" and in decision 1 of step 3 in place of "most often": a side behind's key is its
  reserve's owner, no hand-over leaves another's reserve behind a side, and a mark's end is right only where the stater
  won, its gain going into its own side's reserve; the receiving reserve is another's only for a mark of the stater's
  own loss (IR17-1). So a refused apply costs the stater alone (one apply's fee and 0.1 KAS its own loop pays itself),
  and the other side waits no longer than the grid step IR11-1 allows. No test: a statement of the page.
- **IR17-5: the disagreement test is extended, and the page says what the 36 are.** The page said "every combination of
  output scripts an applier could write"; it is 36 chosen ones, in one book, with the paying reserve always shown to the
  apply (the sentence is corrected in "The companion's rule"). Test (m):
  `ir17_5_the_companion_and_the_apply_never_disagree_for_either_stater_each_fee_and_either_way_round`
  (`auditIR17_both_behind.rs`): the same 36 (4 positions times 3 states of each reserve) in six books, no fee with A
  marking up and B marking down, a fee the short pays and one the long pays with each stater (the fee netting against
  the price where the stater pays it: A's 20 less 5, B's 20 and 5), each where the paying reserve pays (200 KAS) and where
  it does not (given back), each shown as the builder shows them and with the receiving reserve shown to the apply as the
  payer: 24 runs of 36. As built, in every one of the 12 runs the builder's way exactly one of the 36 is taken (the
  position the mark names with both reserves applied, or the position given back with both as they were); in all 12 the
  other way round none is. No script changed.

**Tests and counts.** `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR17_both_behind`: 8 passed (it
had 6; `ir17_5_...` and `ir17_2_...` are new). `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR17_cli`: 1
passed (renamed and turned from AS BUILT to the corrected text). The library's unit tests of the tool (`bwatch_either.rs`
among them, one more: the lost mark): 77 passed (76 before). Run again, unchanged: `CARGO_BUILD_JOBS=2 cargo test --jobs 2
-p kpf-protocol --test auditM3_both_behind`: 8 passed; `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test
auditM3_both_behind_cli`: 3 passed. The pinned artifacts match a fresh compile.
