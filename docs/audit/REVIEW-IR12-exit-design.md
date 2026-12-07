# Review IR12: one exit, on paper (7 December 2026)

**Scope.** `docs/DESIGN-EXIT-ONE.md` at `d634321` (branch `par/exit`), a design nobody has built. Read against the nine
scripts it changes (`KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`, `KpfBiAnswerClose`,
`KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind`, `KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee`,
`KpfStmtVoid`) and the scripts it relies on (`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`, `KpfOfferTakeBehind`,
`KpfOrderCancel`, `KpfOrderCancelBehind`, `KpfBiCloseBoth`, `KpfBiHandOver`, `KpfBiMerge`, `KpfStmtApply`,
`KpfStmtDisputePoint`, `KpfBiAnswerPriceBehind`, `KpfPriceWrite`, `KpfPriceCite`, `committee/KpfEpochTable`). Also
read: the E5 one-sided rule (`thin.rs` 1637-1663), the watch (`bwatch.rs`, `bwatch_either.rs`) and the close's
partial signing (`bilateral_cmds.rs`). I ran one existing test to get the stacks (`either_engine`, `sizes_and_masses`:
1 passed). Nothing was sent to a node. No script, source or test changed. `docs/PRINCIPLES.md` holds over this page.
During the review the founder asked about many positions in one market, then set a preferred direction: one ticket per
position, which every operation simply ends. Section "The founder's direction" checks it, and keeps one note per
market only as a short comparison.

Marks: **(m)** measured, with the test or the page named; **(c)** computed here with node from the design's reference
terms (P183: one leg of 10 units at 10 KAS, margins 10 KAS; P249-1: side A in the position with 10 KAS, side B behind its
reserve; g 50 bp, maintenance 500 bp, liquidation fee 50 bp, grid and max delay 100 DAA, dispute period 600 DAA; 5 % a
day); **(e)** estimated; **(a)** assumed. Ten DAA a second. The words are the design's: the user, the counterparty, an
Executor. Also: R is the rule's bond of a statement (2 KAS on P183, 1 on P249-1); F is the coins the note holds (0.2
by default); x is a price a quorum of members signed; c is the price a cited note says; s is the citation's spread.

**What holds.** The offer script places, cancels and refunds the note as it stands, and no take passes (`to` must
sign: Checked 1). The 183 form's price answers do judge by the side said, so a counterparty stating the user's close
would get g. The defect in 2.4 is real, and judging by the stater's key keeps every band in use today. Dropping the
kind-4 key check from the close answers is safe while only the state scripts write kind 4. The `P_PRICE` count holds
(t0 + 2,500 against t0 + 2,601). No size limit and no stack limit is near on what was measured. The findings concern
what the state scripts admit around the note: the time t0, the stake, the room past the level, and who can end the note.

## What to change in the design

1. **Bound t0 by the present** in the three state scripts: `require(tx.daa >= t0)`, every kind (IR12-1). This also
   closes the case that exists today on the 249 form (anyone's close of a called reserve's side).
2. **Do not write the user's time** when another key states the exit. Keep the check against it. Write the
   counterparty's own time where the counterparty is the stater (IR12-1; founder question 9).
3. **Take the note's coins out of the stake.** Make F a payment of the close to the stater, paid only when the close
   is applied. The bonds and the dispute's bond stay the rule's alone. Otherwise cap F at (R - 0.1)/4 (IR12-2).
4. **Room of half the tolerance, not a quarter.** And the user's loop must judge an exit stated by another key at the
   committee's prices, or within the spread and its margin. The proof in 2.2 does not hold for the note a dispute
   cites (IR12-3; founder question 4).
5. **Shade numbers: about 2s at the script and 28 bp against the loop, not s.** The watch of the 183 form must judge
   by the stater's key in the same build as the two price answers (IR12-4).
6. **249 form:** refuse an exit stated by another key for a side in the position below maintenance plus the
   tolerance, as the 183 form refuses every close there, so that waiting does not earn the fee (IR12-5).
7. **The tool spends every dead note.** It replaces each one, never leaves it, because a dead note is only dormant
   (IR12-9). It re-issues at once after any operation that ends a note, which needs the user's key online. And it
   says that the counterparty can end the user's ticket at will (IR12-6; the founder's direction).
8. **Close by both written partly signed:** spend the previous partial's coin at every rebuild (IR12-7).
9. **Add `replace` (up to three notes) and `placeMany` (up to nine at 0.2 KAS) to `KpfOfferPlaceBilateral`,** and
   write four copies of it in the genesis. Today one transaction places, cancels or refunds one note, and the whole
   library has one copy to do it with (the founder's direction; IR12-8).

## Summary

| | Severity | One line |
|---|---|---|
| IR12-1 | high | The state scripts do not hold t0 to the present. Anyone spends the user's note in a kind 4 dated 499,999,999,900; it is voided; the position comes back with the user's time past `LOCK_TIME_THRESHOLD`. From then on the user cannot close, sell, hand over, withdraw, or liquidate the counterparty on that position. Cost: 0.90 KAS on P183 and 0.40 on P249-1 (c). The same exists today on the 249 form for a called reserve's side |
| IR12-2 | high | F joins the stake. A statement made late on purpose, at any price and at any time, gets three quarters of the stake back. It kills the stop and locks the user for 4.0 min. It pays from F = 0.63 KAS (P183) or 0.30 (P249-1), and 0.225 for the counterparty on 249, which gets F back whole. The dispute's bond grows by F |
| IR12-3 | high | A quarter of the tolerance does not prove the crossing. The cited c may lie the spread beyond what a quorum signed, and either side's answer may land first. A stop at 9.60 stands with the quorum at 9.6072 (s = 10) or 9.6120 (s = 12.5). The user's own loop, with no committee's prices, leaves it undisputed with its feed at 9.6149 |
| IR12-4 | medium | The counterparty's shade is up to 2s at the script (0.20 to 0.25 KAS on P183), 28 bp against the loop (0.28), and 66 bp unless the watch of the 183 form judges by the key (0.66). The design says 0.10 to 0.125 |
| IR12-5 | medium | On the 249 form, a close of a side in the position below maintenance plus g pays the liquidation fee into the counterparty's reserve. A counterparty that waits after the crossing reaches that line within an hour one time in two: 0.24 KAS expected, against the 0.2 for executing at once (c). The design counts only the liquidation line of the 183 form (0.033 to 0.043 KAS an hour) |
| IR12-6 | medium | The founder wants operations to end the ticket, and the counterparty's operations end it too: a hand-over to a key of its own, which needs no signature of the user and can repeat every 10 s at no cost; a merge or a net. The stop is gone until the user's own key signs again. A delegate cannot, and a user whose loop is off loses the stop at the first such act |
| IR12-7 | medium | A close by both written partly signed stays valid until the position, the copy or the user's coin is spent. Each rebuild adds another valid transaction, and the counterparty sends the stalest one in its favour: 13 bp at one standard deviation after a minute (c) |
| IR12-8 | low | An overwrite takes two transactions; the stop ends after ninety idle days; `a` has no bound in the state script; levels are taken on a position of several markets; a stranger's late cut is burned; one copy of each end script; "Close by anyone" for a user who leaves; the 183 band |
| IR12-9 | medium | An operation does not destroy a note. It only stops matching it. When the position's bytes come back, the note fires again: the counterparty hands its side away and back, alone, in about 20 s; a withdrawal or a mark lands again at the old entry; the same two participants open an identical position after the old one ended. A stop the user has since moved (9.60 to 9.30) then closes the position at 9.60 |

---

## IR12-1 (high): a statement dated ahead locks the user's side for good

**Path.** The three state scripts hold t0 to `0 <= t0 < LOCK_TIME_THRESHOLD` on the grid (`KpfBiState.sil` 144-146;
`KpfBiStateBehind.sil` 137-139) and to the side's time (`KpfBiState.sil` 184; `KpfBiStateBehind.sil` 176). They do not
hold it to the present: no `tx.daa >= t0`. A statement that lands before its t0 is never applied or disputed
(`KpfStmtApply.sil` 100-104; `KpfStmtDisputePoint.sil` 133-135). Anyone voids it (`KpfStmtVoid.sil` 159), and the void
gives the position back exactly as the statement bound it (`again = position`, 196), with the side's time written as
t0 + 2,601 (`KpfBiState.sil` 233; `KpfBiStateBehind.sil` 278).

Today a statement writes only its stater's own time: a side's own close or withdrawal, a liquidator's. The one
exception is anyone's close of a side behind a called reserve on the 249 form (`KpfBiStateBehind.sil` 191, 278). The
design adds a stater who is not the side's key and writes the side's time (2.2 point 5). Nothing checks a statement
that nobody can dispute, so the trigger binds nothing here: for a stop any `a` at or below lo(1 - g/4) passes, and for
`after` any t0 at or after it.

Steps. (1) The counterparty, or anyone, states kind 4 of the user's side. It spends the user's note and its bond R,
with t0 = 499,999,999,900, a = 1 sompi and `outs` in the right form. (2) The statement lands before t0. Anyone voids it,
and the attacker as ender gets half the stake back. (3) The position comes back with the user's time at 500,000,002,501,
past `LOCK_TIME_THRESHOLD`, so no t0 ever reaches it (c).

On that position the user can then no longer, at any time:

- state its close or a withdrawal (`KpfBiState.sil` 184);
- liquidate the counterparty, because kind 3 reads the liquidator's time (175-184);
- have any later note executed (design 2.2 point 5);
- hand its side over or have its offer taken (`KpfBiHandOver.sil` 120; `KpfOfferTakeBilateral.sil` 160;
  `KpfOfferTakeBehind.sil` 231);
- merge or net by its own key alone, because its time is odd (`docs/spec/forms.md`, the parity).

What remains: the counterparty's close or liquidation of the user, a close by both, an addition. The counterparty
holds the user's margin and gain. It closes when the user loses and never when the user wins. Below its own
maintenance, nobody liquidates it.

A second path: the exit does not read the counterparty's own time. A counterparty whose own failed statement wrote its
time can still state through the user's note, and so writes the user's time. That is the hold-off point 5 means to
stop, the other way round: a losing counterparty keeps the user from liquidating it.

**Numbers** (c). The stake is R + F, half to the ender and half burned. The attacker as its own ender pays (R - F)/2:
0.90 KAS on P183 and 0.40 on P249-1 at F = 0.2. Where F is above R, the attack pays the attacker. On the 249 form
today, the same steps through anyone's close of a called reserve's side lock that side. Its claimants' loops can no
longer close it, and the facing side closes only when that suits it, which is not where it owes the reserve.

**Proposed correction.**

1. Add `require(tx.daa >= t0)` in the three state scripts, for every kind. This is a lock time (review IR9, Checked 1):
   no statement lands before its t0, and an honest statement never needs to, since no price of the future is signed
   (`KpfEpochTable.sil` 18). It costs about +12 bytes each (e), +36 in all, 150 at four times. It also closes the case
   that exists today on the 249 form, and can go in before the exit.
2. For an exit stated by a key other than the side's, write none of the user's time, but keep the check: the user's
   own failed close still binds its Executors. Where the stater is the counterparty, write the counterparty's own time.
   A hold-off through strangers costs a note the user signs and R for each statement answered wrong (2 KAS on P183 for
   about 70 to 110 s, e). A late one is voided within a block or two and holds nothing.
3. The tool and the Indexer should report a side's time more than 2,601 DAA past the present as a lock.

## IR12-2 (high): the fee is in the stake, so a late statement takes it at any price, at any time

**Path.** The design adds F to the statement's `bond` (2.2 point 4: "plus all the note holds"), and every end treats
`bond` as the stater's stake.

- **The late statement.** A statement that lands more than the max delay after its t0 is never disputed and is voided
  (`KpfStmtVoid.sil` 159). If it lands within 2 (max delay + 2 periods) of t0, the stater gets three quarters of the
  stake back (202-255: ENDER_PAY of 0.1, then a quarter of the rest, which goes to the other side's margin or is
  burned). The design's change keeps a stranger on that path with the whole stake counted. Being late is a choice:
  date t0 two grid times back. Nobody checks what such a statement says, so any `a` past the level passes the trigger.
- **The 249 form.** A key's stake there is the rule's bond alone, and "what its bond holds above it ... comes back"
  (191-195, 220-231). So the counterparty, which is a key, gets F back whole.
- **The other ends.** A dispute posts a bond as large as the stater's (`KpfStmtDisputePoint.sil` 148), which is R + F:
  a large F makes disputing dearer. A liar answered WRONG loses the user's F along with its own, half to whoever
  answered and half to the copy. A lapse gives the liar R + F back.

**Numbers** (c). What the stater nets acting as its own ender, and what the user nets. Each late statement writes the
user's time at landing + 2,401 (t0 two grid times back): 4.0 min without a close or a liquidation of the counterparty,
and with the note gone.

| | F = 0.2 | F = 1 | F = 5 | Pays the stater from |
|---|---|---|---|---|
| P183, a stranger | -0.325; the user -0.2 | +0.275; -1.0 | +3.275; -5.0 | F = 0.633 |
| P183, the counterparty (the cut is credited to the user's margin) | -0.325; the user +0.325 | +0.275; -0.275 | +3.275; -3.275 | F = 0.633 |
| P249-1, a stranger | -0.075; -0.2 | +0.525; -1.0 | +3.525; -5.0 | F = 0.300 |
| P249-1, the counterparty (F back whole) | -0.025; +0.025 | +0.775; -0.775 | +4.775; -4.775 | F = 0.225 |

The design's tool signs a new note as soon as one is spent by a statement that did not stand (4.2). So one attacker can
keep the user locked about 2,400 of every 2,500 DAA (c): for 0.325 KAS a round on P183, and for 0.025 on P249-1 as the
counterparty. The time it writes is odd, and stays odd after the lock ends (`docs/spec/forms.md`, the parity). From the
first such statement, neither a merge or net by nobody's signature (the loop's job) nor one by the user's key alone
takes that position again: only both keys do (`KpfBiMerge.sil` 6-11). A user who raises F to draw Executors, as the design invites (`--fee KAS`; 2.6), pays the first late
statement.

**Proposed correction.** F is not stake. The state script writes F as a payment of `outs` to the stater. The close
answers, which change anyway, accept that entry for a kind 4 stated by another key (about +40 bytes each, e). F is then
paid when the close is applied, and never at a void, a lapse or a wrong answer. In those cases F stays in the position
and a later end pays it on; for more bytes, the void, the lapse and the wrong answers could credit it to the user's
margin instead. The statement's bond and the dispute's bond stay the rule's. Without any end script changed, the
alternative is to cap F at (R - 0.1)/4 (0.475 KAS on P183, 0.225 on P249-1, which the default 0.2 passes): a late
statement then never pays, but the lock still costs 0.3 KAS or less (IR12-1, point 2 is the cure for that).

## IR12-3 (high): a quarter of the tolerance does not prove the crossing

**Path.** The proof in 2.2 treats c as "the committee's price". It is not one number:

- A note's price is any p that lies within the spread of each price in a quorum the writer chooses
  (`KpfEpochTable.sil` 18-30, 94-98; `DESIGN-COMMITTEE.md` 49-57: "Whoever builds a claim chooses `p` ... it may move
  `p` by the spread").
- Once the members' signatures are posted, anyone can write a note from them. Many notes of one time can stand, since
  `KpfPriceCite` reads a note without spending it.
- Anyone sends an answer, and it cites the note its sender chooses (`KpfBiAnswerPriceBehind.sil` 210-242).

So for a quorum that signed x, an answer may cite any c from x/(1+s) to x/(1-s). A stranger's stop at a >= c (1 - s)
is answered RIGHT while x <= a (1+s)/(1-s). A WRONG answer is valid at the same time, so the verdict goes to whichever
answer lands first.

A second path: without the members' signed prices, the user's own loop disputes a price in the stater's favour only
when it lies beyond the most spread plus its margin from the loop's feed: 12 + 16 = 28 bp (`bwatch.rs` 79, 1002-1006).
For a stranger, both directions count as its favour.

**Numbers** (c), a stop at 9.60 that fills at 9.588 on 10 units:

| How it stands | The true price | Above the level | The user's close below it |
|---|---|---|---|
| answered with the lowest note, s = 10 (testnet) | 9.6072 | 7.5 bp | 20.0 bp, 0.19 KAS |
| the same, s = 12.5 (the most, g/4) | 9.6120 | 12.5 bp | 25.0 bp, 0.24 KAS |
| not disputed by the user's loop, which has no committee's prices (its feed) | 9.6149 | 15.5 bp | 28 bp, 0.27 KAS |

Members holding a third of the weight who sign low add the spread of the honest prices (e: a few bp), because the
writer then includes the lowest prices that a quorum of 11 of 15 allows (c, 6,700 bp of 15 equal weights). For the
quorum's price to be at or below the level, q must be at least 2s/(1+s): 20 bp at s = 10, and 25 bp = g/2 at s = g/4
(c). The founder's condition, "a trigger not met is wrong", does not hold at g/4.

**Proposed correction.** Use q = g/2. A stop then fills at lo (1 - g/2): 0.24 KAS past 9.60 on 10 units, and a market
that wants less room lowers g. The user's loop should judge an exit stated by another key at the committee's prices
(the members' signed prices given to it), or dispute in the stater's favour beyond the committee's spread plus its
margin. At the testnet's spread that is 26 bp, inside q = 25 by about 1 bp, where the most spread plus its margin
(28 bp) is not. The sentence in 2.2 then reads: a stop close that stands proves that a note of a quorum's prices puts
the price past the level.

## IR12-4 (medium): the counterparty's shade is twice the spread, and 28 to 66 bp against the user's loop

**Path.** The counterparty's statement of the user's close is right where a >= c (1 - s), and the cited c can be as
low as x/(1+s): about 2s below x at the script, for whoever's answer lands first (IR12-3). Against the user's loop, the
limit is its band of 28 bp.

The watch of the 183 form judges whose favour by the side said (`bwatch.rs` 968, 1759: `thin::favours_up(kind,
side)`). After the script change it would read the counterparty's statement of the user's side as the user's own.
A price below the feed would then count as "against the stater", disputed only beyond g + 16 = 66 bp (`bwatch.rs`
3883). The design's 4.2 changes the model's band, not the watch's.

**Numbers** (c, P183, 100 KAS of notional): s = 10: 0.10 KAS; s = 12.5: 0.125; 2s: 0.20 to 0.25; the loop's band:
0.28; the 183 watch unchanged: 0.66. The design gives 0.10 to 0.125. "The same as its own close today" is true of the
script and the band (`ECONOMICS-AS-BUILT.md` row 3: 0.10 to 0.12 at the script, 0.18 more in the band). The 0.66 is new.

**Proposed correction.** State 2s and the band in 0.5, 2.4 and the table of section 3. Make the watch of the 183 form
judge by the stater's key (`thin::stater_favours_up`, as `bwatch_either.rs` 500, 794), in the same build as
`KpfBiAnswerPrice` and `KpfBiAnswerPriceHoldingFee`.

## IR12-5 (medium): on the 249 form, waiting earns the fee long before the liquidation line

**Path.** On the 249 form, a side in the position may close "for the liquidation fee below its maintenance and the
tolerance more" (`KpfBiAnswerCloseBehind.sil` 5-8, 282-283). The fee goes into the note to the reserve of the side
behind (321), which here is the counterparty's. Today that is the user's own close near its line. With the key check
dropped (design 2.2), it applies to any exit of that side. A counterparty acting as the only Executor of the user's stop
waits until the price is below the maintenance-plus-g line, then executes, and the user pays the fee into the
counterparty's reserve. The design's 2.5 counts only the 183 form's liquidation line.

**Numbers** (c, 5 % a day, from the fill at 9.588):

| | The line | Reached within 10 min | Within 1 h | The fee | Expected in the first hour |
|---|---|---|---|---|---|
| P183, liquidation | 9.4241 | 0.0 % | 9.1 % | 0.471 | 0.043 (the design's 0.033 counts from 9.60) |
| P249-1, the close band | 9.5238 | 10.7 % | 51.0 % | 0.476 | 0.243 |

On P249-1, then, waiting pays more than the 0.2 for executing at once. In a fall through the line, the user is paid
4.76 KAS against 5.88 at its stop: 1.12 KAS more lost, 0.48 of it the fee. The martingale argument holds on average.
But a stop is a cap, and the cap fails exactly in a fast fall. With no other Executor, the counterparty decides when.

**Proposed correction.** On the 249 form, answer WRONG an exit stated by another key of a side in the position below
maintenance plus the tolerance, as the 183 form does with every close there (`KpfBiAnswerClose.sil` 332-334). The other
choice, the fee to nobody for such a close, leaves the user free to avoid it through its own Executors. The tool keeps
stops g/2 and two grid moves above that line on both forms. The user's own loop is the default Executor of its own
notes, as the design says it must be.

## IR12-6 (medium): the note ends through acts of others

**Path.** `hx` binds both keys and the legs (design 2.1).

- The counterparty hands its side over with the newcomer alone; the side that stays does not sign
  (`KpfBiHandOver.sil` 9-13). It can do so again one max delay later (120-123), to a key of its own.
- Anyone merges two positions of the same two keys where every side's time is even or nothing (`KpfBiMerge.sil` 6-11).
- Anyone nets.

Each of these writes another `hx`, and the user's note then executes on nothing. The design lists them as ends (2.1)
and leaves the new note to "the user's tool". That needs the user's key, which a delegate's loop does not have (4.2:
"needing none of the participant's").

A counterparty that sees the price near the user's stop hands its side to itself. The stop is dead until the user's
loop sees this and signs again, and the counterparty can repeat it every 10 s.

Under the founder's direction ("merges and other operations take priority and simply invalidate the ticket"), ending
the ticket is intended. What remains is who may end it, and what that costs.

**Numbers** (e). A hand-over is one transaction, about 0.01 KAS. The user's renewal is one `replace`, or a cancel and a
place as designed, and moves F. Between the operation and the renewal there is no stop: 3 to 5 s an operation (m: the
design's 2.7, from LIVE-34 to -36), plus the queue on the library's one copy of `KpfOfferPlaceBilateral`. If the
counterparty repeats the hand-over every max delay, the stop is down about half of each 10 s cycle (e). Executors act in
the other half, so with the user's loop on, the cost is a delay of about a grid. With the loop off, or only a
delegate's (4.2: "needing none of the participant's"), the stop is gone after the first hand-over.

**Proposed correction**, within the founder's direction:

- The user's own loop re-issues at once after any act that ends a note (the founder's direction, (e) below).
- The panel says that the counterparty can end the ticket and that a delegate cannot renew it.
- If the founder wants the counterparty's hand-over not to end the ticket, write the other side's key as zeros in `hx`.
  The other ends stay as listed. The cost is that a note then fits another position of the user with the same terms
  and legs (Low: the legs are equal).

## IR12-7 (medium): a close by both written partly signed is a standing option of the counterparty

**Path.** The user signs the whole transaction (`KpfBiCloseBoth.sil` 78-79: each key signs over the whole). It stays
valid until the position, the copy of `KpfBiCloseBoth` or the user's coin is spent, and no script can bound the present
from above. The design rebuilds the partial "each grid time" (2.7). Each rebuild is one more valid transaction on the
same position, and the counterparty sends whichever pays it most. Today's tool writes no partial close at all
(`bilateral_cmds.rs` 292-301).

**Numbers** (c). At 5.38 bp a grid, a partial one minute old is off by 13.2 bp at one standard deviation: 0.13 KAS on
P183. The proposed 5 bp of pay is less than one grid's move.

**Proposed correction.** Each rebuild first spends the previous partial's funding coin, by a payment to the user (one
transaction a grid, about 0.01 KAS, e). The Close button's own statement ends every partial, since it spends the
position. The tool says how long a partial stays open.

## IR12-8 (low): smaller items

- **An overwrite takes two transactions.** `cancel` writes nothing under the id (`KpfOfferPlaceBilateral.sil` 112-118),
  and `place` spends the anchor alone (156-158). Cancel first, and there is no stop for 3 to 5 s. Place first, and two
  notes stand, so the tighter one fires. A `replace` entry (the key signs; the note is spent and written again in the
  same transaction) makes it one: about +500 bytes (e), 2,000 at four times, which changes the offer script and the 183
  manifest. For N positions, see the founder's direction, (c).
- **The stop ends after ninety days.** A note with no expiry is refunded by anyone after ninety days unchanged
  (`KpfOfferPlaceBilateral.sil` 199-207), so the stop on a long-held position ends without notice. The tool should renew
  it before then.
- **`a` has no bound in the state script.** A product past 64 bits fails the script, which is a refusal, so nothing
  passes that way. "Prices are at most the limit" is true of the answer (`KpfBiAnswerPriceBehind.sil` 253-254), not of
  the state script.
- **Several markets.** The trigger reads row 1 whatever the legs' markets, and the script accepts levels on a position
  of several markets. Only the tool refrains.
- **A stranger's late cut is burned.** For a stranger's late exit, the void burns the cut (`KpfStmtVoid.sil` 249-253),
  although the user is the side it held up: credit the cut to the user's margin.
- **One copy of each end script.** There is one copy of `KpfStmtApply`, of each answer, of `KpfStmtVoid`, and today of
  `KpfBiStateBehind` and `KpfBiStateLegsBehind` (`bilateral_build.rs` 87, 125-138). When many stops cross one level at
  one grid time, their statements and applications go through one a block, registry-wide. The design asks for four
  copies of the two state scripts only.
- **"Close by anyone" for a user who leaves** (0.4, 2.7). With `after` set, no level binds the stater's price: only a
  dispute does. A lie in the counterparty's favour stands unless someone disputes it with R + F within 600 DAA. That is
  the same as today for a user who leaves a position open. The panel should say that the user watches for one dispute
  period, and the "Needs" column should say R + F.
- **The 183 band.** A gap from the fill at 9.588 through the close line at 9.5238 is 12.5 grid standard deviations
  (c): rare outside a crash. In a crash, though, the stop is dead and the user is liquidated at 9.4241. The design says
  so.

## IR12-9 (medium): a dead note is only dormant

**Path.** A note is a separate UTXO, and no operation on the position spends it. `hx` stops matching it while the
position's bytes differ, and matches again once they come back. Three ways back, none needing the user:

1. **The counterparty hands its side away and back.** It hands its side to a key of its own and back, alone: two
   hand-overs a max delay apart (`KpfBiHandOver.sil` 112-123: "a side is handed on twice in a row at the most"), about
   20 s. The old note matches again, and a note the tool placed for the middle state dies.
2. **A withdrawal or a mark lands at the old entry.** A withdrawal on the 183 form, or a mark on the 249 form, moves
   the entries to a price. A later one at the old entry price writes the old legs, and so the old `hx`, again.
3. **An identical position follows an ended one.** After a position ends, the same two participants open another from
   orders of the same terms, size and price. A bilateral leg carries no time (`KpfOrderMatch.sil` 277), so its `hx` is
   the old one's.

**Numbers** (c). The user had a stop at 9.60. A hand-over by the counterparty ended that note, and the tool placed a new
one. The user then moved its stop to 9.30, and the tool replaced only the live note. The counterparty hands back: the
note at 9.60 matches again and closes the position at 9.588, 2.88 KAS above the 9.30 the user now wants, on 10 units.

**Proposed correction.** The tool spends every dead note at once: a `replace` into the new note, or a cancel. It never
leaves one standing. For a script-level guarantee instead, bind the note to the position's outpoint (see the founder's
direction, (a)).

---

## The founder's direction: a ticket per position, which every operation ends

The founder asked: "Is it fine to hold many positions in that market? Is updating a price only by overwriting?" Then:
"The cleanest form may be that merges and other operations take priority and simply invalidate the TP/SL ticket."

Yes, many positions in one market is the model. Every position is between two participants, so a user facing N
counterparties holds N positions, and legs become one only between the same two participants (principle 2; the gaps of
`PRINCIPLES.md`). A reserve's holder may face dozens (principle 4). The direction is the design's note with `hx`: a
ticket per position, bound to its fixed part and both keys. Below I check whether it really holds that way, and what N
positions cost.

### (a) Does every operation end the ticket, with no stale ticket firing?

Three bindings are possible. The design's `hx` zeroes both margins, the position cooldown and both sides' times. "The
fixed part and the user's key" binds only the terms, the legs and the user's key. "The outpoint" binds the position's
input, read by `OpOutpointTxId` and `OpOutpointIndex`, as `KpfResOpenBilateral.sil` 144 reads one.

| Operation on the position | `hx` (the design) | The fixed part and the user's key | The outpoint |
|---|---|---|---|
| The user's hand-over, or its offer taken | ends it | ends it | ends it |
| The counterparty's hand-over (no signature of the user) | ends it | leaves it | ends it |
| A merge or a net | ends it | ends it | ends it |
| A withdrawal (183), a mark (249) | ends it | ends it | ends it |
| An addition, by anyone (`KpfBiDeposit.sil` 3-6: nobody signs) | leaves it | leaves it | ends it |
| A statement that comes back (wrong, lapsed, void) | leaves it | leaves it | ends it |
| The position ends | it stays, dead | it stays, dead | it stays, dead |
| Can a later state make it fire again? | Yes, the same bytes again (IR12-9) | Yes, and also on any other position of the user with the same terms and legs, with any counterparty | No: an outpoint never comes again |
| A new owner of the user's side | never fires (another key) | never fires | never fires |

So with `hx`, every operation the founder lists makes the old note unusable on the changed position, and a new owner
never inherits it. It is not guaranteed dead: IR12-9's three ways bring it back, unless the tool spends it.

The outpoint is the literal form of "operations take priority": no later state can reach an old note, and the state
script needs no `hx` (fewer bytes, e). Its price is that additions and returned statements also end the ticket. That
includes the user's own addition made to keep away from liquidation in a fall, which is exactly when the stop matters,
and the counterparty's free addition to its own margin.

I recommend `hx`, with the tool spending every dead note.

### (b) Is any operation blocked or delayed by a ticket?

1. **A standing ticket blocks nothing.** No script reads an object it does not spend. The counts of objects under the
   id (`OpCovInputCount`, `OpCovOutputCount`) are counts in the transaction, not on the chain. A merge, a hand-over, a
   net, a withdrawal or an addition goes through beside any number of notes.
2. **An execution in flight races the operation.** Both spend the position, and the first to land stands. If the
   execution lands first, the operation waits for the statement's end, as under every statement today: about 70 s, and
   up to t0 + 2,500 under a silent dispute (`P_PRICE`). No script can give an operation priority over an execution.
   Before its own operation, the user's loop can cancel or replace the ticket first, giving up the stop for those
   seconds.
3. **A failed execution blocks the user's own operations, as designed.** It writes the user's time.
   - Until that time, the user's hand-over and its offer's take wait (`KpfBiHandOver.sil` 120;
     `KpfOfferTakeBilateral.sil` 160): up to 2,500 DAA after landing, or for good under IR12-1.
   - The time is odd from then on. A merge or net by nobody's signature, or by the user's key alone, never takes that
     position again (IR12-2).

   With IR12-1's correction 2 (the user's time is not written by another key's exit), point 3 is gone and only point 2
   remains.

### (c) N positions: N tickets in one transaction?

**Today, one note a transaction.**

- `place` takes one anchor as the only input of the registry's id and writes exactly two outputs under it
  (`KpfOfferPlaceBilateral.sil` 156-158). `cancel` and `refund` take one note and write nothing under the id (112-118).
- Each of these spends the library's copy of `KpfOfferPlaceBilateral`, and the genesis writes one
  (`bilateral_build.rs` 87: four copies only of `KpfStmtDisputePoint` and `KpfBiState`). So every place, cancel and
  refund of every note and offer of every user of the library goes through it one a block. A block checks its
  transactions only against outputs accepted before it (review IR9, Checked 2).
- A placement also spends one of the registry's anchors: four by default (`--anchors`, `bilateral_cmds.rs` 670), which
  order placements and reserve openings spend too.

**The size of a placement.** One note's placement is about 2.8 kB signed (e). That is the 1,892 bytes of an order
placement through an anchor (m: `DESIGN-BILATERAL-STEP2.md` 5.2), with `KpfOrderPlace`'s 842 bytes of script swapped for
`KpfOfferPlaceBilateral`'s 1,789. Its storage mass is 60,000 grams (c: KIP-9, 50,000 for a note of 0.2 KAS and 10,000
for the anchor of 1 KAS): 0.0006 KAS at 1 sompi a gram.

**Batched, with two new entries:**

- **`placeMany`** (e: +300 bytes, 1,200 at four times): one anchor in, the anchor and k notes out, one signature.
  Outputs take no place of `who`, so storage mass alone bounds k: 50,000 grams a note of 0.2 KAS, so 9 a transaction
  (24 at 0.5 KAS, 49 at 1 KAS) (c). The size is about 2.8 kB plus 150 bytes a further note (e): 3.4 kB for 3 and 4.3 kB
  for 9, whose storage mass is 460,000 of 500,000 grams, 0.0046 KAS.
- **`replace`** (e: +500 bytes, 2,000 at four times): dead or live notes in, new notes out, the key signing once. Every
  note spent is an object that names one of the three places of one library script input (`KpfObject.sil` 33-40), and
  the library holds one copy, so three notes a transaction.

**What moving a stop costs** (c). For N = 10:

| How | Transactions | Through the one copy, at 3 to 5 s each |
|---|---|---|
| As designed (cancel and place) | 20 | |
| With `replace` | 10 | 30 to 50 s |
| With `replace` of three | 4 | 12 to 20 s |

Placing 10 new tickets takes 10 transactions today and 2 with `placeMany`. N = 30 takes 10 rounds of `replace`.
With four copies of `KpfOfferPlaceBilateral` in the genesis, as `KpfBiState` has, four users' tickets move in each
block (e: each further copy raises the genesis's least, as the design's 4.4 says of the state scripts).

### (d) The stale tickets' coins

- **`cancel`.** Only the key cancels, and it gets everything back (`KpfOfferPlaceBilateral.sil` 170-186). It handles
  one note a transaction today, three with a batch entry, for about 0.0004 KAS each (c: about 43,000 grams of storage at
  1 sompi a gram).
- **Better: `replace`.** It moves a dead ticket's coins into the new ticket: no refund and no new coins. Every dead
  ticket must be spent this way or cancelled anyway (IR12-9).
- **`refund`.** Anyone may send it, but only after the expiry or ninety idle days, and the sender keeps 0.1 KAS
  (`PAY_MIN`, 43, 215). So an expiry costs half of a 0.2 KAS ticket when a stranger refunds it, and it also ends a live
  stop at that time. Recommended: expiry 0. The tool renews a live ticket before ninety days, and its own loop refunds
  its own expired tickets, keeping the 0.1.
- **Ended positions.** Their tickets stay, N times 0.2 KAS held and dormant, until the tool spends them.

### (e) The tool re-issues, and the panel shows one TP/SL per market

- **What the panel and the loop keep.** The panel holds one stop, one take-profit and one time per market and
  direction. The loop keeps one ticket per position at those levels.
- **When the loop acts.**
  - After each act that ends a ticket (the user's own, the counterparty's or anyone's), it replaces the dead ticket at
    once: one transaction, the dead coins moved.
  - When the market's levels change, it replaces every ticket: N transactions, or N/3 rounded up with a batch.
  - When a new position appears, it places a ticket (`placeMany` where several appear).
  - The loop's own merge job folds positions with one counterparty into one, so there is one ticket per counterparty.
- **It needs the user's key online.** A delegate cannot sign a ticket, so a user whose loop is off keeps a ticket only
  until the first operation on that position (IR12-6).
- **The gap.** From the operation's landing to the replacement's landing there is no stop: 3 to 5 s (m), plus the
  queue on the one copy. The counterparty's hand-over to itself every 10 s takes about half of each cycle (e).
- **It never leaves a dead ticket standing** (IR12-9).

### (f) One note a market, in short

The alternative binds one note to the user's key, the market and its committee, and the direction. Every execution
spends the note and writes it again less a unit.

- **Bytes.** About +2,250, 9,000 at four times (e). The three state scripts must also open row 1's leg (111 bytes) and
  write the note again.
- **Speed.** One close a block per note at a crossing: N = 10 takes 30 to 50 s, the last fill about 9 to 12 bp (one
  standard deviation) from the first (c).
- **Operations leave it standing.** That runs against the founder's direction.
- **It covers positions opened later**, at once. A resting buy at 9.50 matched by anyone under a stop at 9.60 is closed
  at the next grid time.
- **One overwrite updates every position**, but it races every execution on every covered position.

Not recommended under the founder's direction.

### (g) Recommendation

- **The binding.** A ticket per position, bound by `hx` as designed.
- **The tool.** It replaces every dead ticket at once and renews live ones before ninety days. The panel shows one
  TP/SL per market and direction.
- **The script.** `KpfOfferPlaceBilateral` gains `replace` (up to three notes) and `placeMany` (up to nine at 0.2 KAS):
  about +800 bytes, 3,200 at four times (e). The genesis writes four copies of it. Tickets have expiry 0.
- **The prerequisite.** IR12-1's correction 2: another key's exit writes none of the user's time, so no failed
  execution blocks the user's operations (b, point 3).

With these, the direction holds. A standing ticket never blocks or delays an operation. Every hand-over, merge, net,
withdrawal or mark leaves the old ticket unusable, and the tool spends it before any later state can bring it back.

## Sizes and stacks

**Sizes** (m: `contracts/artifacts`, the manifests). The nine are as the design says: `KpfBiState` 1,919,
`KpfBiStateBehind` 2,157, `KpfBiStateLegsBehind` 2,169, `KpfBiAnswerClose` 3,298, `KpfBiAnswerCloseBehind` 2,871,
`KpfBiAnswerCloseLegsBehind` 2,961, `KpfBiAnswerPrice` 1,686, `KpfBiAnswerPriceHoldingFee` 1,687, `KpfStmtVoid` 1,643.
At four times the design's estimate (c), the largest become `KpfBiStateBehind` 3,437 (3,790 on `par/mark`'s 2,510),
`KpfBiStateLegsBehind` 3,449 and `KpfBiState` 3,119. The largest live script is `KpfResApplyLeftFeeBilateral` at 8,227,
and the engine allows 1,000,000 bytes a script (`RESEARCH-KASPA-PLATFORM.md` 1.2). No size limit is near. The exit
statement's transaction gains the note's input (about 300 bytes, e) and the larger revealed script: within a block's
masses.

**Stacks.** `KpfBiStateBehind` asked 126 of 244 at an end (m: `either_engine`, `sizes_and_masses`, this review's run).
`KpfBiState` asked 106 (m: `DESIGN-BILATERAL-STEP2.md` 5.2). The note adds one argument (`xn`) and about six locals
(e); the market note adds one more argument (the leg). The compiler refuses a script that could pass 244 on any path,
so the build will say. On what was measured, no limit is near. The deeper path of a stranger's close with a reserve
shown was not run here.

## Checked, no finding

1. **No take of an exit note.** `KpfOfferTakeBilateral` and `KpfOfferTakeBehind` ask the newcomer to sign as `to`
   where `to` is not zeros (135, 166; 192, 239). With `EXIT_MARK` as its first 24 bytes, `to` is a key whose secret
   would take about 2^192 tries to find. Only the three offer scripts open a note of tag 31. `hx` equals a take's `h`
   where the user's own time is zero, which does not matter because `to` stops the take.
2. **Cancel and refund.** Only the key cancels, and gets everything back (`KpfOfferPlaceBilateral.sil` 170-186). Anyone
   refunds, but only after the expiry or ninety idle days, and the user is paid all but 0.1 KAS (188-219).
3. **The 183 favour.** `KpfBiAnswerPrice.sil` 251-261 decides by the side said and the kind. Judging by the stater's
   key gives every statement in use today the same band: kind 3 by the other key, kinds 2 and 4 by the side's own.
4. **The kind-4 key check.** The close answers rebuild the position from 183 or 249 bytes; `KpfStmtState` writes other
   lengths. So with the state scripts gating, dropping the check opens no other writer.
5. **The present lands for an honest stater.** `KpfStmtApply.sil` 100-104 and `KpfStmtDisputePoint.sil` 133-135 hold:
   a stater chooses when to state, never an earlier price. IR12-1 covers what the state scripts accept beyond that.
6. **The fee through the existing ends.** On apply, the stater is paid `bond` (`KpfStmtApply.sil` 191-192), and with
   it F. Answered right, a quarter of the disputer's bond; answered wrong, half to whoever answered. Both as the design
   says.
7. **`P_PRICE`.** A dispute lands by t0 + 700 and lapses 1,800 later, at t0 + 2,500. That is within the side's time
   t0 + 2,601.
8. **Waiting on P183.** 7.0 % within an hour from 9.60, and 71 % within a day (c), as the design says. From the fill at
   9.588 the figures are 9.1 % and 73 %.
9. **A side behind cannot be sold.** `KpfOfferTakeBehind.sil` 198-202 asks for a newcomer in the position facing a side
   behind, and an order opens a second position. The design's panel holds.

## The founder's ten questions

1. **The note beside the position: agree.** Inside the position, 33 scripts change and setting a stop races every use
   of the position. One ticket per position, which operations end, is the founder's direction and holds (the
   founder's direction, (g)). The tool must spend every dead ticket (IR12-9), and the panel must say that the
   counterparty can end the ticket (IR12-6).
2. **The offer note reused: agree.** No new script is needed to place, cancel or refund it. For N positions,
   `KpfOfferPlaceBilateral` needs `replace` (three a transaction) and `placeMany` (nine at 0.2 KAS), and four copies
   in the genesis. Without them, one ticket a transaction goes through one copy for the whole library (the founder's
   direction, (c)). `offer place` must refuse `EXIT_MARK`.
3. **The fee paid with the bond: disagree as written.** In the stake, a late statement takes three quarters of it at
   any price (IR12-2). Pay F only at the application, and back on every other end, or cap it at (R - 0.1)/4.
4. **A quarter of the tolerance: disagree.** It does not prove the crossing, because the cited note moves by the spread
   and the user's loop disputes only past 28 bp. Half the tolerance does, with the loop judging at the committee's
   prices (IR12-3).
5. **The first crossing not a rule: agree,** if waiting earns nothing on the 249 form (IR12-5) and the user's own loop
   executes its notes by default.
6. **Anyone executes, the counterparty included, and the 183 form judges by the key: agree to both.** Correct the shade
   to about 2s, and switch the 183 watch to the key in the same build (IR12-4).
7. **The Close button is the user's own close: agree.** Ask the counterparty only with the previous partial's coin
   spent at each rebuild (IR12-7).
8. **A side behind gets Close, Stop and Take profit, and no sale: agree** (Checked 9).
9. **A 4.3-minute wait after a failed exit: disagree.** As written it can last forever (IR12-1), and any stranger
   imposes it at will for 0.3 KAS or less (IR12-2). Write the user's time only on its own statements, and bound t0 by
   the present.
10. **The build order: agree,** with IR12-1's lock time and IR12-2's fee routing in the same rebuild. The lock time can
    go in first, since it also closes today's case on the 249 form.
