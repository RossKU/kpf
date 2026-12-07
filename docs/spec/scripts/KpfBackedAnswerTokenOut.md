# KpfBackedAnswerTokenOut

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The header of `contracts/KpfBackedAnswerTokenOut.sil` as it stood before the comments were rewritten to
`contracts/README.md`. It states the rule of the answer of the point 0 of a token leg that leaves, and of `lapse`.
The trace and the point numbers are those of `docs/spec/scripts/KpfBackedAnswerRow.md`.

## The old header

```text
A token leg leaves a reserve-backed position (docs/ARCHITECTURE.md 16.12). A token leg (direction 7) is a token
held for the position by a vault, counted as coins at its worth less its discount. It leaves by a statement of
its own:
  kind 14, tokens leave: side A's, at or after the position's time (which it writes). The position passes the
    test of a take without the leg: its coins, less a note's least, and what its other token legs count, are at
    least the maintenance and the tolerance of what its legs are worth, and what they lost, each alone.
  kind 15, a sale: anyone's, of a position that owes its reserve (docs 16.18), stated at or after the position's
    time. The claimer says what it pays where a take has its amount: at least the leg's worth at the price
    stated less the liquidation fee's rate. The reserve is paid first, as far as the position owes, by a note that
    holds the coins (KpfBackedPayOwed applies it); the rest is the position's coins. Whoever applies the statement pays
    it in, and the ticket is the claimer's, so the claimer applies it. A sale nobody applies within a lateness
    and a dispute period of its landing is ended by anyone (`lapse`): the position again, half of the bond to
    whoever ends it and half in this script's copy (reviews 62 and 63: F110, F111).
The end is shown the leg the statement names (it hashes to the chain said) and asks that it is a token leg: no
ticket is written for a leg of another kind (review 62, F109).
What is stated is a leaving's: the amount, the leg, the chain of that leg alone, and the trace (a row a leg, six
sums). KpfBackedAnswerRow answers the rows: of these kinds the leg named is a token leg, its worth whole is the fifth sum,
and it counts in the sixth only where it is sold. The prices are answered by KpfStmtAnswerPrice.
Applied, either writes the position without the leg and a ticket, a note under the position's id:
  blake2b(push8(12) + push8(14) + push(the chain of the leg alone) + push(a key))
side A's key (14) or the claimer's (15). The vault the leg names pays the ticket.

KpfBackedAnswerTokenOut: the answer of the point 0 of a statement of kind 14 or 15.
  answer(who, ageb, slotLen, terms, root, moving, kind, t0, said, outs, bond, stater, disputePeriod, maxDelay, held, dkey,
         point, at, rkey, verdict, leg)                                                                      anyone.
  lapse(who, ageb, slotLen, position, t0, arg, outs, bond, stater, disputePeriod, maxDelay, held, ender)             anyone.
```

## Comments with review ids

The comments in the body of the script that named a review, as they stood.

- (Tokens stand for no premium. Review T15, Y1.)
