# KpfTShardEnd

## The draw and its dispute

A draw (kind 5 of KpfTChange) is stated on a shard by its owner: 40 bytes, an amount and a price a row. It is
within the rule when the claimer is the shard's owner, the amount is above zero, each row that has a market has a
price above zero and within the market's limit, the shard is not called, the amount is of coins it holds, and
its equity then (what it holds, and what its net units are worth at those prices, less what its legs were
entered at) is at least its requirement at its upper level: the maintenance rate of the worth of every row's net
units, counted the tolerance more, and the rate on the gross at its upper level of the worth of every row's gross
units. The rate on the gross is half the maintenance rate less three times the tolerance; its upper level is the
larger of that and the tolerance, and half of that and the lower rate on the net (the maintenance rate less the
tolerance) together: a book set off whole then holds what one of its sides alone is asked at the lower level
(docs 17.8f). A dispute names one point:
  point 0        the end: the rule above, and the outputs (the shard holding the amount less, the amount to its
                 owner): KpfTShardEnd computes it over the four rows
  point r, 1..4  the price of row r is within the tolerance of the committee's (KpfTShardPrice, one citation; a
                 row with no market, and a point beyond the fourth, are answered right)
And whatever was disputed or not: a note to the shard that landed before the statement and is not applied ends it
(KpfTDrawNote): what the shard holds and what its rows say is not what it will, once the note is applied.

## The pause between draws

A shard is not held under draws (docs 14.5): where a position has its expiry a shard says a time before
which no draw is stated again, and a draw writes its own time and twice the longest a statement lives
(the lateness and two dispute periods). Between two draws the shard is free for at least as long as it
was held: notes are applied, a call is stated.

## The answer of a point

The answer of a point. The point is right (1), by anyone's answer: the statement stands again (its dispute
period begins again; another point of it may be disputed until the last time to dispute; it is not held to
its time again), and the disputer's bond is lost: a quarter to the claimer (the last output), a quarter to
whoever answered (the one before), half to this script's copy (a claimer that answers its own other key's
dispute loses half a bond a round: docs 14.1).
The point is wrong (0): the position again, the disputer's bond back (the output before the last) and half of
the claimer's to whoever answered (the last). The other half of the bond lost stays in this script's copy.
