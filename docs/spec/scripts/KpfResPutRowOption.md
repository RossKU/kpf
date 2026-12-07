# KpfResPutRowOption

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

## The tree and its leaves

A reserve's dated rows (calls or puts of a market, a day and a strike) and its days' leaves are the leaves of a tree
of sixty-four places, beside its four futures rows. A leaf is the hash of a row under a tag: the row's key (60
bytes: push(market), and a day, a kind and a strike, each 8 bytes after 0x08), its market's scale and price's
limit, the reserve owner's net units, the gross units, what its legs were entered at, and push(the hash of the
key of the leaf after it in the keys' order): 138 bytes as a script is shown it. The head's leaf, of the key of
nothing, names the first; the last names the key of nothing. A reserve's state holds the root in its ledger's hash:
  fixed = blake2b(terms(90) + push(blake2b(push8(sum of the gross) + push(blake2b(rows)) + push(root)
                                           + push(blake2b(claims' 27 bytes)))))
A market's futures row among the four is its head: its scale and limit are every row's of the market, and its
ninth field counts the market's leaves in the tree. A day's leaf (kind 3, strike nothing: the last key of its
market and day) says the day's price once it is written; it is put in "not written" with the first row of its
market and day.
