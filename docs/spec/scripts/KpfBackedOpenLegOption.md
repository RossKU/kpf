# KpfBackedOpenLegOption

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The reasons behind `contracts/KpfBackedOpenLegOption.sil`. The story of an entry as a whole is in
`docs/spec/scripts/KpfBackedOpenLeg.md`. Section numbers are of `docs/ARCHITECTURE.md`.

## The twin of KpfBackedOpenLeg

KpfBackedOpenLegOption is the twin of KpfBackedOpenLeg for a leg with a day, an option leg (17.8j: 5, 7, 8).

The leg says, where a futures leg says three numbers of nothing, its day, its strike and its
premium a unit. Its way is 3 (a call side A holds), 4 (a call it wrote), 5 (a put it holds) or 6
(a put it wrote).

Its row is no row of the four. It is the leaf of its key (its market, its day, calls or puts, its
strike) in the reserve's tree of dated rows, shown by its path. No entry puts a row in.

The row takes side B's units (the size where side A wrote the option, the size below
nothing where it holds it), the size, and what the leg is worth exercised at its entry signed the
same way. So does the reserve's one number of what its legs were entered at.

The row's gate: what the reserve holds, less what it owes, is at least what the row alone is asked
with the leg, at the leg's entry, at the upper rate, with the rate on its gross. Or the row is
asked no more with the leg.

## What a row is asked alone

Docs 17.8j, 7. What the reserve holds, less what it owes, is at least what this row alone is asked
with the leg, at the leg's own entry, at the upper rate. Or the row is asked no more with the leg
than without it.

What a row is asked alone:

- Where the reserve side wrote, what its net is worth exercised at the worse end less the same
  now.
- Where it holds, what it is worth now less the same at the worse end, and all of it where the
  strike is between the ends.
- The rate on its gross at the price.

It is computed twice: with the leg, then without it.

## The entry's stack

The entry's stack has 244 places and none to spare, and a call of a function takes one for good. A
number is named once and written over, what is read once is not named, and a number is read and a
push written in place.

## The reserve's time

The same as in KpfBackedOpenLeg: see `docs/spec/scripts/KpfBackedOpenLeg.md`.

## Notes of the reviews

- The entry's time is not ahead of the chain: review 58, F105.
- A max delay of the mark of a statement that stands again, or more, is no max delay: review 50, F79.
- A leg of another committee in the ledger would be a row nobody but its maker prices: review 51,
  F80.
- The day is more than T after the statement's time, where T is twice a max delay and a dispute
  period. The row holds the same. Held here, no option of a nearer day is in the reserve's ledger at
  all. Review T18, U3.
- An option side A writes: what its entry adds is its premium, exactly: the premium a unit by the
  units. It returns to side B where the entry is undone (KpfBackedCancelLeg). Docs 17.8j, B2;
  review T16, Z9.
- The reserve's time and the entries of times ahead of the chain: reviews 56 and 57, F100, F103.
- A note's least at the least, as a reserve-backed position's other statements: review 56, F100, F102.
- The reserve's dispute period is not nothing: a reserve of a bilateral registry is refused, as in
  KpfBackedOpenLeg. Its ledger's 36..69 is no tree of option rows either. Review IR8-3.
