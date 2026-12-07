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

**A leaver behind shows its reserve** (branch par/script, 7 December 2026: `docs/ECONOMICS-AS-BUILT.md`, N8 (b);
`docs/DESIGN-IR-CORRECTIONS.md`, "As built, the script's open items"). What the newcomer pays the leaver beside the
transaction no script sees, and as built it took the side's worth at the market from the leaver's reserve's other
counterparties: a winning leg left the reserve with nothing paid into it. So the leaver's reserve is shown (`res`, its
terms, rows, ledger and moving part, 750 bytes; at the second place of `who` in a hand-over, the third in a taking),
under the position's id, its own id the side's, and written again as it was, the id's third output (position, the
leaver's note, the reserve, then a newcomer's reserve, which its take writes last). It owes nothing (76..84), it is not
called (130..138), and it holds (67..75) what its owner's withdrawal keeps (`KpfResWithdrawBilateral`'s loop): its
basis, the entries of its long legs and the bounds of the fees it pays, and each row's short units worth at the market's
limit, the side's own legs among them. What leaves to the leaver's key beside the transaction is then free coins of
the reserve, as a withdrawal would be. Otherwise the plain form serves: the leaver closes, its note pays its reserve,
and the newcomer enters. The counts are `1 + nb + lb` inputs and `1 + 2 lb + nb` outputs of the id. A leaver in the
position shows nothing (`res` empty; `who` repeats the position, or the note in a taking).

**Unsafe, said.** The side that stays signs a backing measured at the leg's entry (the tool shows the market beside it);
a leaver behind and a newcomer pay what they like beside the transaction, but only out of a reserve that keeps every
leg's worst case (a short side behind is not handed over where the market's limit is the price cap); a fee owed so far
goes with the leg.

**Sizes and stack.** `KpfBiHandOverBehind` 3,003 bytes (1,710 before the leaver's reserve shown), 123 of 244
(93); `KpfOfferTakeBehind` 3,334 (2,033), 148 (119). A hand-over to a newcomer behind: 7,553 bytes; of a side
behind, its reserve shown, to a newcomer behind: 11,034 bytes, compute mass 19,614; a taking of the same: 11,602 bytes,
compute mass 19,282 (8,152 bytes before).
