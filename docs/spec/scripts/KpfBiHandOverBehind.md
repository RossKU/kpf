# KpfBiHandOverBehind, KpfOfferTakeBehind

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.8, "A hand-over and an offered side" and "Corrections of review T40".
Layouts: `docs/spec/forms.md`.

A side of a position of 249 bytes changes hands, by a hand-over (`KpfBiHandOverBehind`) or by the taking of an offered
side (`KpfOfferTakeBehind`; the offer is `KpfOfferPlaceBilateral`'s note, which never reads the position). The switch
changes hands with the side: the newcomer brings its margin or its reserve, whatever the leaver had. Both hold the
take's address (`TAKE_SPK`, `KpfResTakeHandOver`) and count the id's inputs and outputs exactly.

| Leaver | Newcomer | What the transaction does |
|---|---|---|
| in the position | in the position | the key changes and the margin stays (a taking adds `delta`), as the 183 form |
| in the position | behind | the leaver's margin leaves to its key; the newcomer brings a side's least; its reserve takes the leg at its entry |
| behind | in the position | the newcomer brings the counter margin asked of the side, or more; the leaver's note takes the legs out asking nothing, holding the side's least and what the leaver is paid |
| behind | behind | both |

**Who signs.** The leaver and the newcomer (a taking: the newcomer, the offer being the leaver's), and **the side that
stays wherever the side's backing changes** (review T40-1: a losing side handed itself to its own second key and left
the side that stays paid 5 KAS of 50). Without it, the plain form serves: the leaver closes at a price of the grid and
the newcomer enters at the market. RE-3: a newcomer behind only where the side that stays took a side behind (its bit of
the count), and only of a position of one leg; no script takes 183 bytes and writes 249. RE-5: a leaver behind is paid
into its reserve by its note, never to its key.

**Unsafe, said.** The side that stays signs a backing measured at the leg's entry (the tool shows the market beside it);
a leaver and a newcomer that collude pay the leaver's key beside the transaction; a fee owed so far goes with the leg.

**Sizes and stack.** `KpfBiHandOverBehind` 1,710 bytes, 93 of 244; `KpfOfferTakeBehind` 2,033, 119. A hand-over to a
newcomer behind: 7,553 bytes; a taking by a newcomer behind of a side behind: 8,152.
