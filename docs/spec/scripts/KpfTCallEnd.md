# KpfTCallEnd

## The call and its dispute

A call (kind 11 of KpfTChange) is stated on a shard by anyone: 40 bytes, nothing where a draw says its amount
and a price a row. It is within the rule when each row that has a market has a price above zero and within the
market's limit, the shard is not called, and at those prices, each moved the tolerance in the shard's favour (up
where its side is long in the row, down where it is short or has no net unit), its equity (what it holds, and
what its net units are worth, less what its legs were entered at) is below its requirement at its lower level:
the maintenance rate less the tolerance of the worth of every row's net units, and the rate on the gross (half
the maintenance rate less three times the tolerance) of the worth of every row's gross units. Its bond is the
shard's, no more than a hundred times the terms' least fee of a keeper and no less than a note's least
(KpfTChange). A dispute names one point:
  point 0        the end: the rule above, and the outputs: KpfTCallEnd computes it over the four rows
  point r, 1..4  the price of row r is within the tolerance of the committee's (KpfTShardPrice, one citation; a
                 row with no market, and a point beyond the fourth, are answered right)
A point nobody answers ends the call at the caller's cost (KpfTPoint.lapse): its prices are the caller's to show.
Applied (KpfTChangeSettle), it writes: the shard called (the call's time where a position has what B asks of A),
holding the terms' least fee of a keeper less, which the caller has (where the shard holds that much: a fee that
is paid in part is no payable amount); and the call, an object of its own under the shard's id, which holds
half of what the shard's output holds beside what the shard holds (0.5 KAS: it returns when the call ends; an
output under a covenant weighs four times a plain one, and a step writes the call again beside a note):
  the hash of (the notes' tag, the shard's id, 11, the call's time, the hash of (the four rows' names, 84 bytes
  each, and the four prices stated, 8 bytes each)).
No note that is not applied ends a call (as one ends a draw): whoever owns the shard writes notes at will, and
keeps its shard's notes applied.
