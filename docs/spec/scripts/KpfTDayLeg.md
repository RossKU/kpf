# KpfTDayLeg

The reasons behind `contracts/KpfTDayLeg.sil`. The old header of the script held two things: the
story of the note that legs left a covered account, which belongs to other scripts (KpfTLeft,
KpfTLeftD, KpfTRest), and the story of this script. Both are kept here. The layouts that the old
header opened with are in `docs/spec/forms.md`. Section numbers are of
`docs/ARCHITECTURE-CLEARING.md`.

## The note that legs left a covered account

The note that legs left a covered account is applied to its shard (13, 14.2).

A covered account holds its user's coins and its legs, six at most, and nothing of the clearing
side: the other side is the shard's books (its rows of net and gross units, and what its legs were
entered at, one number where a position has an ask). Where legs leave (one, or all an account has),
the statement's settlement writes this note:

```
blake2b(push8(12) + push(sid) + push8(6) + push(the chain of the legs that left) + push(the user's key)
        + push8(what the shard is asked for them))
```

The chain is as an account's is (g_0 = 32 zero bytes, g_i = blake2b(g_(i-1) + leg_i)). For all an
account's legs it is the account's own. What is asked is below zero where the account paid the
shard (the legs lost): the note holds those coins.

It is applied whole, by anyone, in one transaction. Each leg is taken out of its row (the row named
for it, which must be its market's) and out of what the legs were entered at (by its units and its
entry: a leg's entry does not move in a covered account). What is asked is paid to the user's key
as far as the shard holds, and what the shard does not hold goes on as a note of the rest:

```
blake2b(push8(12) + push(sid) + push8(7) + push(the user's key) + push8(the rest))
```

Or, below zero, what the note holds is added to what the shard holds. (Applied a leg at a time, the
books between two legs were neither those before nor those after: review 48, F76.)

What the shard does not pay it owes: the rest is counted in what the shard owes (one number, where
a position has side B's margin) when the note of the rest is written, and uncounted as the note is
paid. While the shard is called nothing is paid by this script: all that is asked is the note of
the rest, counted, and the call's own script pays every such note at one share once no row has a
unit (14.6; counted when written, so that a note written before a call has its share whenever it
is shown: review 54, F94).

KpfTLeft is a note of one leg. A note of the rest is paid by a script of its own, KpfTRest: an
operation a script (17.8e).

```
apply(who, ageb, slotLen, terms, rows, gbook, moving, leg, r, key, asked, tag, young)
```

Anyone applies it. `r` is the leg's row. `tag` is 6, or 8 for the note that a leg did not enter
(KpfTEnterOff writes it), or 9.

(The code of KpfTDayLeg writes a note of the rest with three more numbers after the amount, each
nothing: `push8(12) + push(sid) + push8(7) + push(the user's key) + push8(the rest) + push8(0) +
push8(0) + push8(0)`.)

## What KpfTDayLeg does

An ended option leg leaves its account, at its day's price (17.8j, D3).

One transaction of anyone's, with no statement. It spends the account as it stands and its shard
(they are under one id), and is shown the leg's dated row and its day's leaf, written, by their
paths in the shard's tree.

The leg leaves the account's chain and its row. What it gained from its entry to the day's price,
exercised (a written one: lost), less a held option's premium (a written option's is its user's; by
"none" nothing is gained or lost and every premium is its user's):

- Above nothing: set against what the account owes, and the rest paid by the shard into the
  account's coins as far as the shard holds. What it does not hold is a note of the rest to the
  user's key, as KpfTLeftD writes one (review T19, X2).
- Below nothing: paid by the account's coins to the shard as far as they go above a note's least,
  what it lost first. What they do not pay of a loss is owed.

A called shard as well. Under a call an ended leg leaves so, at its day's price, and by no step
(review T19, X1). It is a leg of a day at or before the call's time (one of a later day is stepped:
X7), once every other leg of its account is one that a step leaves (a token leg, an ended option
leg: the account is stepped first, and what its other legs lost beyond its coins it owes, which is
set off here: X8). A called shard pays nothing: what the leg gained is a note of the rest, a claim
of the first class (X6). Where the shard is not called, the rest goes to a note only where every
other leg is such a leg (X8).

`end(who, ageb, slotLen, terms, rows, gbook, moving, aterms, legs, amoving, k, leaf, pl, beside,
leafd, pd, besided)` is anyone's. The shard is at the first place of `who`, the account at the
second, and `k` is the leg.

## Notes from the reviews

- The time is the call's, or where the account's output landed. A leg that stays: a token leg, or
  an option leg of a day at or before it.
- The other ended option legs whose day is less than a lateness old: T20, Y13.
- What the account owes; or, below nothing, what the shard owes it of ended legs that gained while
  another ended option leg was left in it. Review T19, X9.
- Of a shard that is not called it is held in the account, while another ended option leg is left,
  only where each such leg's day is a lateness old: a call that lands later is of a time at or
  after their days, and they are ended under it too. The leg waits a lateness at the most. T20, Y2,
  Y9, Y13.
- Under a call, while another ended option leg is left in the account, no coin is taken: what the
  leg lost is owed, whole, and set off against what the other gains, whichever leaves first. Review
  T20, Y3. It is owed whole, its premium as well, called or not, whichever leg is the last (Y8,
  Y12).
- An account left with no leg pays what it holds above a note's least against what it owes: X10.
  And under a call the last ended option leg of an account: what the legs before it lost was owed.
  Y3.
- An account that goes on with other legs keeps a KAS, as a call's step leaves it.
