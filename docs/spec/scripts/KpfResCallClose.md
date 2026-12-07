# KpfResCallClose

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The comments of `contracts/KpfResCallClose.sil` that gave reasons or named reviews, as they stood
before the comments were rewritten to `contracts/README.md`.

## The old header

A call close (docs/ARCHITECTURE.md 14.6). A called reserve's positions are
liquidated by anyone, each in one transaction and by no statement: the transaction is shown the
call (the object under the reserve's id that a call writes: it is spent and written again as
it is) and spends the position as it stands, or under a statement of its own kinds (7 to 9),
standing or disputed, that landed at or after the call's time (by the time of the output in
the chain): that statement is ended, and its bonds go back. A statement that landed before
the call's time is answered and applied as any, and the position is liquidated after.

Every leg closes at the call's price for its row (no band: one price for every position). In
this order: what the position lost, to the reserve, out of its coins as far as they go, a
note's least staying; the terms' least fee of a keeper (no more than a note's least) to
whoever liquidates, out of what is left; the rest to side A. The ledger note that the legs left is
written as a statement's end writes it (what it asks is what the legs gained, which a called
reserve counts as a claim; or, below zero, what the position paid, which the note holds).
Whoever liquidates adds the note's least, and has it back where the note is applied.

## What a block takes

What a block takes decides the payments (an output weighs as the inverse of what it holds,
and one under a covenant four times a plain one: the ledger note and the call are over half a
block): the fee is no output (what the transaction leaves is the liquidator's, who funds it);
the note's least is the position's own (the one that stays in it while it has a leg), and
whoever applies the note has it; the bond of a statement side A stated is paid with side
A's coins, in one output; and a payment of less than a note's least is not asked (it is
the liquidator's).

## Comments with review ids

- Option legs that have ended (`stays`): "A token leg stays. So does an option leg whose day
  is at or before the call's time: it has ended, and leaves at its day's price,
  `KpfBackedExpireLeg`, once its position is liquidated. Review T19."
- The time of a statement: "(One that stands again, or is disputed, is an object no older
  than the answer or the dispute: it is held to its own time. Review 54, F90.)"
- Token legs and the KAS kept back: "(A position that holds token legs goes on: it keeps a
  KAS of its coins back, and owes that much more, so that its output is one a block takes
  beside the call and the note. Review 64, F113.)"
- A short output: "(An output that holds less than its position says pays what it holds:
  review 54, F89.)"
- The note's least: "The note's least is the position's own, the one that stays in it while
  it has a leg: whoever steps adds nothing (review 54, F93), but where the output holds less
  than that."
- The owed: "(What the position owes its reserve is set against what its legs ask of it: review
  64, F112.)"

## The fee of a futures leg

Each futures leg's gain at the call's price is less by what it owes for being held to the call's
time, by the rule of KpfBackedAnswerRow (docs 15.19). A young leg's is counted with the young.
