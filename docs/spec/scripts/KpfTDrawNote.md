# KpfTDrawNote

## The draw and its dispute

A draw (kind 5 of KpfTChange) is stated on a shard by its owner: 40 bytes, an amount and a price a row. It is
within the rule when the claimer is the shard's owner, the amount is above zero, each row that has a market has a
price above zero and within the market's limit, the shard is not called, the amount is of coins it holds, and
its equity then (what it holds, and what its net units are worth at those prices, less what its legs were
entered at) is at least its requirement at its upper level: the maintenance rate of the worth of every row's net
units, counted the tolerance more, and the rate on the gross at its upper level of the worth of every row's gross
units (half the maintenance rate less three times the tolerance; at its upper level the larger of that and the
tolerance, and half of that and the lower rate on the net together: docs 17.8f). A dispute names one point:
  point 0        the end: the rule above, and the outputs (the shard holding the amount less, the amount to its
                 owner): KpfTShardEnd computes it over the four rows
  point r, 1..4  the price of row r is within the tolerance of the committee's (KpfTShardPrice, one citation; a
                 row with no market, and a point beyond the fourth, are answered right)
And whatever was disputed or not: a note to the shard that landed before the statement and is not applied ends it
(KpfTDrawNote): what the shard holds and what its rows say is not what it will, once the note is applied.

## The legs of a note

(The legs of a note that legs left are shown, one to six, and their chain is the note's: a note whose chain
nobody opens would be applied by nothing, and would end every draw. Review 54, F87.)
