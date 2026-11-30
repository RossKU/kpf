# KpfTShardPrice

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

## What the answer is of

KpfTShardPrice: the answer of a point 1 to 4 of a draw: the price stated for the row is within the shard's
tolerance of the committee's price for the row's market at the statement's time, read in a citation (at place 1
of `who` stands a copy of KpfTCite spent by `cite`). A row with no market, and a point beyond the fourth, are of
nothing: answered right, with no citation (place 1 names the object again).
A list's entry holds its market plain: the citation is of that market and of the shard's committee, which the
answer shows with the seed of the shard's opening (the shard's id is their hash with its terms and periods).
  answer(who, ageb, slotLen, terms, rows, gbook, moving, t0, said, outs, bond, claimer, window, late, held, dkey,
         point, at, rkey, verdict, seed, cmt, kind)                                                 anyone.
