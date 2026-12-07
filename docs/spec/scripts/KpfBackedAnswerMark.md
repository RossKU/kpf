# KpfBackedAnswerMark

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The header of `contracts/KpfBackedAnswerMark.sil` as it stood before the comments were rewritten to
`contracts/README.md`. It states the rule of the answer of the point 0 of a mark.
The trace and the point numbers are those of `docs/spec/scripts/KpfBackedAnswerRow.md`.

## The old header

```text
A gain taken out of a leg that stays (docs/ARCHITECTURE.md 16.3): side A of a reserve-backed position states
(kind 13 of KpfStmtState) that leg `skip` is from now entered at a price it says, between the leg's entry and the
price stated for its row. What the leg gained up to that new entry is asked of the reserve. What it has beyond,
unrealized at the price of its row, is at the least the tolerance twice of what the leg is worth there: the band
a leaving takes, which is so taken once over the mark and the leaving, and not at all by the mark. No unit
moves: the leg stays, in the same market, with the same size.
What is stated is a leaving's: the new entry where a take has its amount, the leg, the chain of that leg alone
as it was, and the trace, a row a leg. KpfBackedAnswerRow answers the rows, and of a mark their sums are: W, what all legs
are worth; WS, what the others are worth (so that W less WS is the marked leg's worth); LS, what the others have
lost, each counted alone; GL, what the marked leg gained up to its new entry; and, in the first sum, what the
marked leg has unrealized beyond it. The prices are answered by KpfStmtAnswerPrice.
The end is right where the statement is side A's, at or after the position's time; the new entry is something
and GL is; the first sum is at least the tolerance twice of the marked leg's worth; and the position passes the
test of a take: its coins, less a note's least, are at least the maintenance and the tolerance of W, and LS.
Applied, it writes the position with the leg at its new entry (the coins as they were, the time a statement of
side A's writes), and a note to the reserve that a leg was marked:
  blake2b(push8(12) + push(sid) + push8(13) + push(the chain of the leg as it was) + push8(its new entry)
          + push(side A's key) + push8(what the reserve is asked))
which holds a note's least (KpfResApplyMark applies it).

KpfBackedAnswerMark: the answer of the point 0 of a mark.
  answer(who, ageb, slotLen, terms, root, moving, t0, said, outs, bond, stater, disputePeriod, maxDelay, held, dkey,
         point, at, rkey, verdict)                                                                           anyone.
```

## Comments with review ids

The comments in the body of the script that named a review, as they stood.

- (Tokens stand for no premium. Review T15, Y1.)
