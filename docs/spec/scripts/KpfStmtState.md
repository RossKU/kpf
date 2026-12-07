# KpfStmtState

> Live, of the statement machinery every form shares; the objects it takes statements on are the 171-byte family's, which moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision (the live forms state with `KpfBiState` and `KpfBiStateBehind`).
> Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The text of the comments of `contracts/KpfStmtState.sil` that were longer than a few lines, as they
stood before the comments were rewritten to `contracts/README.md`.

## The kinds

The kinds a statement can be of: each has scripts that answer its dispute.

- 1: a withdrawal on a position (KpfStmtAnswerWithdrawTwoLegs).
- 2: a withdrawal on a position of any number of legs, answered a point at a time (KpfStmtDisputePoint,
  KpfStmtAnswerRow, KpfStmtAnswerPrice, KpfStmtAnswerWithdraw).
- 3: a liquidation of a position.
- 4: a leg that closes in a position by its party's own statement (the same, and KpfStmtAnswerClose).
- 5: a withdrawal from a reserve by its owner (KpfResAnswerWithdraw, KpfResAnswerPrice, KpfResVoidWithdrawByNote).
- 7 to 9: a reserve-backed position's own (a withdrawal, a close, a liquidation: KpfBackedAnswerRow, KpfBackedAnswerWithdrawClose).
- 11: a call, stated on a reserve by anyone.
- 12: a reserve-backed position made two (docs 16.2).
- 13: a leg of a reserve-backed position marked at a price (docs 16.3).
- 14 and 15: tokens leave a reserve-backed position, or are sold in a liquidation (docs 16.12).

Kind 10, a leg that enters a reserve-backed position, is stated by KpfBackedOpenLeg alone. Kind 6 is no kind any
more.

## Who states, and the least dispute period (step 1)

`docs/DESIGN-STEP1-HARDENING.md`. An object whose dispute period is below `DISPUTE_MIN` (600 DAA) takes
no statement of any kind: a watch of the whole registry has at least that long to dispute a statement that
is not the rule's (review T30, H1). The stater is the key its kind asks, read from the moving part:

| Kind | Stated by |
|---|---|
| 5 | the reserve's first key, its owner |
| 7, 8, 12, 13, 14 | the reserve-backed position's first key, side A |
| 9, 15 | side A, or side B, the position's second key: the reserve's owner, as `KpfBackedOpenLeg` holds it at every entry |
| 11 | anyone |
| 1 to 4 | not held here (their answers hold the side) |

The script is not shown the reserve of a position, so "the owner" of a liquidation and a sale is the key the
position names as its second; a position with no leg was opened by both its keys (`KpfBackedOpen`). A reserve
whose owner a withdrawal wrote anew leaves its positions' second key as it was.

**The time** (review T31, the stop of step 1 settled). `t0` is a multiple of `GRID`, 100 DAA:
`require(t0 % GRID == 0)` after the lock time's threshold. Members run `member run --grid` at a divisor of
100 (100, 50, 20 or 10), so every multiple of 100 is signed and published before anyone disputes, and a
disputed price is answered by a citation of the statement's own time: a silence cannot be aimed at a time
chosen off the grid. 9 bytes (2,014 to 2,023). It is not ahead of the present either: `require(tx.daa >= t0)`, the
transaction's lock time is `t0` or later, so no statement lands before its time (review IR12-1; 2,023 to 2,037 bytes). Not a term of the market (35 bytes and the terms' layout in
every script that reads them), not the stater's loss kept off the grid (it refuses nothing). An entry
(kind 10, `KpfBackedOpenLeg`) is not held to it.

## The bond

A call (kind 11) is stated on a reserve by anyone: its bond is the reserve's, no more than a hundred
times the terms' least fee of a keeper, and no less than a note's least (a reserve that holds nothing
is called still). The cap where it is a number: terms of a fee beyond anything cap nothing (review
54, F91). After the cap the bond is raised to a hundredth of what the reserve holds where that is more:
the floor wins over the cap, so that a false call stakes a hundredth of what it can take however large
the reserve (step 1; review T30, H4; the last reading, Z1). With the testnet's fee of 0.1 KAS the cap is
10 KAS, and the floor is above it from a reserve of 1,000 KAS.

A withdrawal's bond is a KAS at the least: what a round of a withdrawal that is not the rule's costs its owner
is half of it, and no age holds a withdrawal (a third party makes a reserve's output young at will) (review
56, F101).

Where no age can be asked the bond is the price. A statement that is not the rule's, disputed and
answered wrong by its maker's other key, gives the object back for half a bond, and keeps it from
everybody meanwhile: a withdrawal has a bond of a KAS at the least, a call and a reserve-backed position's
statements of a note's least. Reviews 54 and 56: F88, F100, F101. And half of such a bond is an
amount a transaction pays: F102.

The bond of a statement that legs close (kind 8) or that a leg is marked (kind 13) is 5 KAS more
(`NOTE_BACK`), added after the floors. It is no part of the price of a statement: it is what the one
ledger note such a statement writes holds for side A, so that the note is an output a block takes many of
(docs/ARCHITECTURE.md, 15.21). `KpfStmtApply` puts it in the note, and the script that
applies the note pays it to side A's key; `KpfStmtVoid` and `KpfStmtDisputePoint.lapse` pay it back to the
stater. A statement of those kinds disputed and answered wrong loses it with the bond.

A sale's bond is no less than a hundredth of what it pays: one that is never applied holds the
position meanwhile (review 63, F111).

## The pot of a reserve-backed position

A reserve-backed position's own kinds: its second number is what it owes its reserve, no coin of its pot. And
of a position that owes, a liquidation and a sale are stated, and nothing else (docs 16.18).

## Max delay

A max delay of the mark of a statement that stands again, or more, is no max delay: a statement with
one would be read as standing again and applied at once (review 50, F79).

## What is shown

What is stated and what the position becomes are shown as they are and hashed here: whoever watches
reads them on the chain (a statement that could not be checked could only be disputed blind). What
is stated has its kind's length, so that the kind's answer can open it: four numbers for a withdrawal on a
position (which a reserve-backed position is not); three numbers, 92 bytes of the leg that closes and rows
of 112 bytes on a position. A reserve is the object of 171 bytes with no second key: it takes a withdrawal,
and no other kind (a withdrawal or a leg's close stated on one would have an end and no row anybody
could open).

A withdrawal and a call say a trace: 184 bytes and 56 a price of its list, four at the most (docs 17.8b).
With dated rows after the four, the head's leaf first: one byte, a count, 80 bytes a row,
sixty-four at the most; the list's count as it is written (docs 17.8j, 6).

A row is 112 bytes; of a reserve-backed position 256, after a head of 80 (docs 17.8h, 17.8i). A reserve-backed
position's own kinds say two numbers and a chain before their rows.

## The flags of `outs`

Their flags are those the settlement knows: the first the object as it goes on (0) or a payment (1),
the others payments (1) or ledger notes to a reserve (2: objects under the same id). A flag the settlement
took for a payment and no reader knew was a statement nobody saw.
