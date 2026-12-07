# KpfResAnswerWithdraw

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

## The withdrawal and its dispute

A withdrawal (kind 5 of KpfStmtState) is stated on a reserve by its owner: 40 bytes, an amount and a price a row. It is
within the rule when the stater is the reserve's owner, the amount is above zero, each row that has a market has a
price above zero and within the market's limit, the reserve is not called, the amount is of coins it holds, and
its equity then (what it holds, and what its net units are worth at those prices, less what its legs were
entered at) is at least its requirement at its upper level: the maintenance rate of the worth of every row's net
units, counted the tolerance more, and the rate on the gross at its upper level of the worth of every row's gross
units. The rate on the gross is half the maintenance rate less three times the tolerance; its upper level is the
larger of that and the tolerance, and half of that and the lower rate on the net (the maintenance rate less the
tolerance) together: a book set off whole then holds what one of its sides alone is asked at the lower level
(docs 17.8f). A dispute names one point:
  point 0        the end: the rule above, and the outputs (the reserve holding the amount less, the amount to its
                 owner): KpfResAnswerWithdraw computes it over the four rows
  point r, 1..4  the price of row r is within the tolerance of the committee's (KpfResAnswerPrice, one citation; a
                 row with no market, and a point beyond the fourth, are answered right)
And whatever was disputed or not: a ledger note to the reserve that landed before the statement and is not applied ends it
(KpfResVoidWithdrawByNote): what the reserve holds and what its rows say is not what it will, once the note is applied.

## The pause between withdrawals

A reserve is not held under withdrawals (docs 14.5): where a position has its expiry a reserve says a time before
which no withdrawal is stated again, and a withdrawal writes its own time and twice the longest a statement lives
(the max delay and two dispute periods). Between two withdrawals the reserve is free for at least as long as it
was held: ledger notes are applied, a call is stated.

## The answer of a point

The answer of a point. The point is right (1), by anyone's answer: the statement stands again (its dispute
period begins again; another point of it may be disputed until the last time to dispute; it is not held to
its time again), and the disputer's bond is lost: a quarter to the stater (the last output), a quarter to
whoever answered (the one before), half to this script's copy (a stater that answers its own other key's
dispute loses half a bond a round: docs 14.1).
The point is wrong (0): the position again, the disputer's bond back (the output before the last) and half of
the stater's to whoever answered (the last). The other half of the bond lost stays in this script's copy.
