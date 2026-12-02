# KpfBackedMerge

The comments of `contracts/KpfBackedMerge.sil` that gave reasons, as they stood before the comments
were rewritten to `contracts/README.md`.

## The reserve is not called

The reserve is shown, and written again as it is: it is not called. (Under a call a gain is
paid at a share and a loss in full: a position that lost, merged after the call with one that
gained, would set the one off against the other at par, out of what the other users are owed.
Review 55, N3. A reserve that carries a statement, a withdrawal or a call, is another object:
nothing is merged while one stands.) Its ledger is as it was.

## The owner

Positions of this reserve's holder: two keys that are not the owner's open positions that say its
id, and would spend the reserve by merging them. Review 56, F101.
