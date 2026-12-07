# KpfBackedExpireLeg

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The reasons behind `contracts/KpfBackedExpireLeg.sil`. The old header of the script held two things: the
story of the ledger note that legs left a reserve-backed position, which belongs to other scripts (KpfResApplyLeft,
KpfResApplyLeftOption, KpfResPayIou), and the story of this script. Both are kept here. The layouts that the old
header opened with are in `docs/spec/forms.md`. Section numbers are of
`docs/ARCHITECTURE.md`.

## The ledger note that legs left a reserve-backed position

The ledger note that legs left a reserve-backed position is applied to its reserve (13, 14.2).

A reserve-backed position holds side A's coins and its legs, six at most, and nothing of the reserve
side: the other side is the reserve's ledger (its rows of net and gross units, and what its legs were
entered at, one number where a position has an ask). Where legs close (one, or all a position has),
the statement's settlement writes this note:

```
blake2b(push8(12) + push(sid) + push8(6) + push(the chain of the legs that left) + push(side A's key)
        + push8(what the reserve is asked for them))
```

The chain is as a position's is (g_0 = 32 zero bytes, g_i = blake2b(g_(i-1) + leg_i)). For all a
position's legs it is the position's own. What is asked is below zero where the position paid the
reserve (the legs lost): the note holds those coins.

It is applied whole, by anyone, in one transaction. Each leg is taken out of its row (the row named
for it, which must be its market's) and out of what the legs were entered at (by its units and its
entry: a leg's entry does not move in a reserve-backed position). What is asked is paid to side A's key
as far as the reserve holds, and what the reserve does not hold goes on as an IOU:

```
blake2b(push8(12) + push(sid) + push8(7) + push(side A's key) + push8(the rest))
```

Or, below zero, what the note holds is added to what the reserve holds. (Applied a leg at a time, the
ledger between two legs was neither that before nor that after: review 48, F76.)

What the reserve does not pay it owes: the rest is counted in what the reserve owes (one number, where
a position has side B's margin) when the IOU is written, and uncounted as the IOU is
paid. While the reserve is called nothing is paid by this script: all that is asked is the IOU,
counted, and the call's own script pays every such IOU at one share once no row has a
unit (14.6; counted when written, so that an IOU written before a call has its share whenever it
is shown: review 54, F94).

KpfResApplyLeft is a ledger note of one leg. An IOU is paid by a script of its own, KpfResPayIou: an
operation a script (17.8e).

```
apply(who, ageb, slotLen, terms, rows, gbook, moving, leg, r, key, asked, tag, young)
```

Anyone applies it. `r` is the leg's row. `tag` is 6, or 8 for the ledger note that a leg did not enter
(KpfBackedCancelLeg writes it), or 9.

(The code of KpfBackedExpireLeg writes an IOU with three more numbers after the amount, each
nothing: `push8(12) + push(sid) + push8(7) + push(side A's key) + push8(the rest) + push8(0) +
push8(0) + push8(0)`.)

## What KpfBackedExpireLeg does

An ended option leg closes in its position, at its day's price (17.8j, D3).

One transaction of anyone's, with no statement. It spends the position as it stands and its reserve
(they are under one id), and is shown the leg's dated row and its day's leaf, written, by their
paths in the reserve's tree.

The leg leaves the position's chain and its row. What it gained from its entry to the day's price,
exercised (a written one: lost), less a held option's premium (a written option's is side A's; by
"none" nothing is gained or lost and every premium is side A's):

- Above nothing: set against what the position owes, and the rest paid by the reserve into the
  position's coins as far as the reserve holds. What it does not hold is an IOU to side
  A's key, as KpfResApplyLeftOption writes one (review T19, X2).
- Below nothing: paid by the position's coins to the reserve as far as they go above a note's least,
  what it lost first. What they do not pay of a loss is owed.

A called reserve as well. Under a call an ended leg closes so, at its day's price, and by no call close
(review T19, X1). It is a leg of a day at or before the call's time (one of a later day is liquidated:
X7), once every other leg of its position is one that a call close closes (a token leg, an ended option
leg: the position is liquidated first, and what its other legs lost beyond its coins it owes, which is
set off here: X8). A called reserve pays nothing: what the leg gained is an IOU, a claim
of the first class (X6). Where the reserve is not called, the rest goes to a ledger note only where every
other leg is such a leg (X8).

`expire(who, ageb, slotLen, terms, rows, gbook, moving, aterms, legs, amoving, k, leaf, pl, beside,
leafd, pd, besided)` is anyone's. The reserve is at the first place of `who`, the position at the
second, and `k` is the leg.

## Notes from the reviews

- The time is the call's, or where the position's output landed. A leg that stays: a token leg, or
  an option leg of a day at or before it.
- The other ended option legs whose day is less than a max delay old: T20, Y13.
- What the position owes; or, below nothing, what the reserve owes it of ended legs that gained while
  another ended option leg was left in it. Review T19, X9.
- Of a reserve that is not called it is held in the position, while another ended option leg is left,
  only where each such leg's day is a max delay old: a call that lands later is of a time at or
  after their days, and they are ended under it too. The leg waits a max delay at the most. T20, Y2,
  Y9, Y13.
- Under a call, while another ended option leg is left in the position, no coin is taken: what the
  leg lost is owed, whole, and set off against what the other gains, whichever closes first. Review
  T20, Y3. It is owed whole, its premium as well, called or not, whichever leg is the last (Y8,
  Y12).
- A position left with no leg pays what it holds above a note's least against what it owes: X10.
  And under a call the last ended option leg of a position: what the legs before it lost was owed.
  Y3.
- A position that goes on with other legs keeps a KAS, as a call close leaves it.
