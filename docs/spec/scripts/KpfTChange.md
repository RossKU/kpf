# KpfTChange

The text of the comments of `contracts/KpfTChange.sil` that were longer than a few lines, as they
stood before the comments were rewritten to `contracts/README.md`.

## The kinds

The kinds a statement can be of: each has scripts that answer its dispute.

- 1: a take on a position (KpfTTake).
- 2: a take on an account of any number of legs, answered a point at a time (KpfTPoint,
  KpfTStepRow, KpfTStepPrice, KpfTStepEnd).
- 3: a step of a liquidation of an account.
- 4: a leg that leaves an account by its party's own statement (the same, and KpfTStepLiq).
- 5: a draw from a shard by its owner (KpfTShardEnd, KpfTShardPrice, KpfTDrawNote).
- 7 to 9: a covered account's own (a take, a leaving, a step of a liquidation: KpfTCRow, KpfTCEnd).
- 11: a call, stated on a shard by anyone.
- 12: a covered account made two (docs 16.2).
- 13: a leg of a covered account marked at a price (docs 16.3).
- 14 and 15: tokens leave a covered account, or are sold in a step (docs 16.12).

Kind 10, a leg that enters a covered account, is stated by KpfTEnterS alone. Kind 6 is no kind any
more.

## Who states, and the least dispute period (step 1)

`docs/DESIGN-STEP1-HARDENING.md`. An object whose dispute period is below `DISPUTE_MIN` (600 DAA) takes
no statement of any kind: a watch of the whole registry has at least that long to dispute a statement that
is not the rule's (review T30, H1). The claimer is the key its kind asks, read from the moving part:

| Kind | Stated by |
|---|---|
| 5 | the shard's first key, its owner |
| 7, 8, 12, 13, 14 | the covered account's first key, its user |
| 9, 15 | the user, or the account's second key: the clearing party, which `KpfTEnterS` holds to be the shard's owner at every entry |
| 11 | anyone |
| 1 to 4 | not held here (their answers hold the side) |

The script is not shown the shard of an account, so "the owner" of a step and a sale is the key the
account names as its second; an account with no leg was opened by both its keys (`KpfTOpenC`). A shard
whose owner a draw wrote anew leaves its accounts' second key as it was.

**The time** (review T31, the stop of step 1 settled). `t0` is a multiple of `GRID`, 100 DAA:
`require(t0 % GRID == 0)` after the lock time's threshold. Members run `member-run --grid` at a divisor of
100 (100, 50, 20 or 10), so every multiple of 100 is signed and published before anyone disputes, and a
disputed price is answered by a citation of the statement's own time: a silence cannot be aimed at a time
chosen off the grid. 9 bytes (2,014 to 2,023). Not a term of the market (35 bytes and the terms' layout in
every script that reads them), not the claimer's loss kept off the grid (it refuses nothing). An entry
(kind 10, `KpfTEnterS`) is not held to it.

## The bond

A call (kind 11) is stated on a shard by anyone: its bond is the shard's, no more than a hundred
times the terms' least fee of a keeper, and no less than a note's least (a shard that holds nothing
is called still). The cap where it is a number: terms of a fee beyond anything cap nothing (review
54, F91). After the cap the bond is raised to a hundredth of what the shard holds where that is more:
the floor wins over the cap, so that a false call stakes a hundredth of what it can take however large
the shard (step 1; review T30, H4; the last reading, Z1). With the testnet's fee of 0.1 KAS the cap is
10 KAS, and the floor is above it from a shard of 1,000 KAS.

A draw's bond is a KAS at the least: what a round of a draw that is not the rule's costs its owner
is half of it, and no age holds a draw (a third party makes a shard's output young at will) (review
56, F101).

Where no age can be asked the bond is the price. A statement that is not the rule's, disputed and
answered wrong by its maker's other key, gives the object back for half a bond, and keeps it from
everybody meanwhile: a draw has a bond of a KAS at the least, a call and a covered account's
statements of a note's least. Reviews 54 and 56: F88, F100, F101. And half of such a bond is an
amount a transaction pays: F102.

The bond of a statement that legs leave (kind 8) or that a leg is marked (kind 13) is 5 KAS more
(`NOTE_BACK`), added after the floors. It is no part of the price of a statement: it is what the one
note such a statement writes holds for its user, so that the note is an output a block takes many of
(docs/ARCHITECTURE-CLEARING.md, 15.21). `KpfTChangeSettle` puts it in the note, and the script that
applies the note pays it to the user's key; `KpfTChangeLate` and `KpfTPoint.lapse` pay it back to the
claimer. A statement of those kinds disputed and answered wrong loses it with the bond.

A sale's bond is no less than a hundredth of what it pays: one that is never applied holds the
account meanwhile (review 63, F111).

## The pot of a covered account

A covered account's own kinds: its second number is what it owes its shard, no coin of its pot. And
of an account that owes, a step and a sale are stated, and nothing else (docs 16.18).

## Lateness

A lateness of the mark of a statement that stands again, or more, is no lateness: a statement with
one would be read as standing again and applied at once (review 50, F79).

## What is shown

What is stated and what the position becomes are shown as they are and hashed here: whoever watches
reads them on the chain (a statement that could not be checked could only be disputed blind). What
is stated has its kind's length, so that the kind's answer can open it: four numbers for a take on a
position (which a covered account is not); three numbers, 92 bytes of the leg that leaves and rows
of 112 bytes on an account. A shard is the object of 171 bytes with no second key: it takes a draw,
and no other kind (a take or a leg's leaving stated on one would have an end and no row anybody
could open).

A draw and a call say a trace: 184 bytes and 56 a price of its list, four at the most (docs 17.8b).
With dated rows after the four, the head's leaf first: one byte, a count, 80 bytes a row,
sixty-four at the most; the list's count as it is written (docs 17.8j, 6).

A row is 112 bytes; of a covered account 256, after a head of 80 (docs 17.8h, 17.8i). A covered
account's own kinds say two numbers and a chain before their rows.

## The flags of `outs`

Their flags are those the settlement knows: the first the object as it goes on (0) or a payment (1),
the others payments (1) or notes to a shard (2: objects under the same id). A flag the settlement
took for a payment and no reader knew was a statement nobody saw.
