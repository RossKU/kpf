# KpfBackedMerge

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The comments of `contracts/KpfBackedMerge.sil` that gave reasons, as they stood before the comments
were rewritten to `contracts/README.md`.

## The reserve is not called

The reserve is shown, and written again as it is: it is not called. (Under a call a gain is
paid at a share and a loss in full: a position that lost, merged after the call with one that
gained, would set the one off against the other at par, out of what the sides A of other positions are owed.
Review 55, N3. A reserve that carries a statement, a withdrawal or a call, is another object:
nothing is merged while one stands.) Its ledger is as it was.

## The owner

Positions whose side B is this reserve's owner: two keys that are not the owner's open positions that say its
id, and would spend the reserve by merging them. Review 56, F101.
