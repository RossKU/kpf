# Live run 33: the account of two, step 1 (testnet-10, 2 December 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

The release build of `71ea8ad` with the feature `two`. The first run of an account between two users who each
post margin (`DESIGN-BILATERAL-STEP1.md`): a library of its own, two orders, a match by a third key, an
addition, a close by both. Nothing of the default library was used or changed.

| | | accepted in | its transaction |
|---|---|---|---|
| `two-lib` | a library of 80 scripts (the 75 and the five), 8 KAS a copy, and a registry of six anchors | 3.3 s (two transactions) | 7,313 bytes, storage mass 405,007; the registry 788 bytes |
| `two-order` | long 2 units, limit the feed's price and 0.2 %, margin 6 KAS, tip 0.1 | 3.5 s | 2,015 bytes, fee 0.0065 KAS |
| `two-order` | short 2 units, limit the feed's price less 0.2 %, margin 6 KAS, tip 0.1 | 4.6 s | 2,015 bytes |
| `two-match` | by a third key, at the long's limit (it landed first): an account of two, A long 2 units at 16.64 KAS, margins 6 and 6, cushions 1.664 each, prices promised 17.472 and 15.808 | 5.1 s | 4,404 bytes, fee 0.0088 KAS |
| `two-add` | 1 KAS to side A by the third key | 4.0 s | 1,580 bytes |
| `two-close` | both sign: 7 KAS to A, 6 to B (all the account held) | 2.8 s | 1,593 bytes |

The two users hold what the close said (29.26 and 27.52 KAS; they began with 28.37 and 27.63, each less its
order's fee). The library holds 654 KAS of the funder's.

Found on the way: the tool writes no order of less than 5 KAS of margin and tip (the first two orders, of 4
KAS, were refused; `--small` writes them).

## A second round, the same day: a part, an order taken off, an end

| | | accepted in | its transaction |
|---|---|---|---|
| `two-order` | long 4 units, least 1, margin 12 KAS, tip 0.2; short 2 units, margin 6, tip 0.1 | 3.8 s and 3.7 s | 2,015 bytes each |
| `two-match` | a part: 2 of the long's 4 at its limit; an account of two of 12 KAS and what rests of the long order (2 units, 6.1 KAS) | 3.5 s | 4,491 bytes, fee 0.0090 KAS |
| `two-off` | the owner takes what rests of its order off: 6.1 KAS back | 2.8 s | 2,302 bytes |
| `two-close` | both sign: 5.5 KAS to A, 6.5 to B | 3.2 s | 1,593 bytes |
| `two-order` | short 2 units with an end 400 DAA away (about thirty seconds: the chain went thirteen DAA a second), margin 6, tip 0.2 | 4.7 s | 2,019 bytes |
| `two-end` | a third key, after the end: it sent itself a coin that landed after the end (318 bytes), then ended the order: 6.0333 KAS back to the owner, 0.1667 kept (one least fill's share of the tip; the tool's least for an order of 6 KAS is five sixths of it, the smallest part that still holds 5 KAS) | 12.0 s, both transactions | 2,361 bytes |

Not run: an end tried BEFORE the order's end (the end had passed when the command ran; the engine's tests
refuse it); a match the tool refuses; anything of step 2 (no statement is made on an account of two yet: on
this library a counterparty that does not sign a close holds the other's margin, which is why step 1 is of
the testnet and no further).
