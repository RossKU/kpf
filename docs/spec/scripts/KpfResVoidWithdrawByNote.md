# KpfResVoidWithdrawByNote

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

## The withdrawal and its dispute

A withdrawal (kind 5 of KpfStmtState) is stated on a reserve by its owner: 40 bytes, an amount and a price a row. It is
within the rule when the stater is the reserve's owner, the amount is above zero, each row that has a market has a
price above zero and within the market's limit, the reserve is not called, the amount is of coins it holds, and
its equity then (what it holds, and what its net units are worth at those prices, less what its legs were
entered at) is at least its requirement at its upper level: the maintenance rate of the worth of every row's net
units, counted the tolerance more, and the rate on the gross at its upper level of the worth of every row's gross
units (half the maintenance rate less three times the tolerance; at its upper level the larger of that and the
tolerance, and half of that and the lower rate on the net together: docs 17.8f). A dispute names one point:
  point 0        the end: the rule above, and the outputs (the reserve holding the amount less, the amount to its
                 owner): KpfResAnswerWithdraw computes it over the four rows
  point r, 1..4  the price of row r is within the tolerance of the committee's (KpfResAnswerPrice, one citation; a
                 row with no market, and a point beyond the fourth, are answered right)
And whatever was disputed or not: a ledger note to the reserve that landed before the statement and is not applied ends it
(KpfResVoidWithdrawByNote): what the reserve holds and what its rows say is not what it will, once the note is applied.

## The legs of a ledger note

(The legs of a ledger note that legs left are shown, one to six, and their chain is the note's: a note whose chain
nobody opens would be applied by nothing, and would end every withdrawal. Review 54, F87.)
