# KpfBiMergeBehind, KpfBiMergeHoldingFeeBehind, KpfBiNetBehind, KpfBiNetHoldingFeeBehind

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.8, "Several legs", "The holding fee" and "Legs of several markets (as
built)"; `docs/DESIGN-STEP2-LEGS.md` 3.2 and 3.3 for the bilateral rules they follow. Layouts: `docs/spec/forms.md`.

**The merge.** Two positions of 249 bytes of the same two keys, the same two reserves and the same terms made one (the
second read turned where its keys stand the other way round: sides, reserves and legs turned), no more than six legs.
The legs stand side by side; the margins (nothing for a side behind) and the counter margins sum; each side's birth and time
are taken from the position where that side's time is later (as `KpfBiMerge`; 2 more where the side signs, both for
`KpfBiMergeHoldingFeeBehind`);
a side takes a side behind in the one position where it did in both. **The marks are equal**: without the mark the
legs are of one market, with it of any (every order behind both let its position be merged across markets). Who signs,
and when, as `KpfBiMerge`: nobody, one side's key, or both; unless both sign, two max delays after a position that
carries a position cooldown. No reserve is shown: each leg is already in its reserve's row, rows being by market. Each
side behind had a least in each position: one stays, the other goes back to that side's key. The fee twin keeps each
leg's fee and clock (the turn flips a leg's direction and keeps its fee, so the same key pays), and both keys sign
always (the flag says a fee is there, not who pays it).

**What no merge joins (build STEP-LEGS, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.3 and SL.4).** Each position is shown
by all its legs (`legs1`, `legs2`; the fee twin's with `mask1` and `mask2`). No leg of the second, turned where it is,
is of the market and the direction of a leg of the first (the market's push and the direction compared, the first's
legs kept in five registers `y1` to `y5`): two legs of one market and one direction take no mark, part or step behind a
reserve (the apply holds one leg a row) and no net joins them, so they stay two positions, at no cost in margin (a
reserve's floor `F` is each leg's). Opposite directions stay mergeable, to be netted. Where both sides are behind, both
sign: a position of several legs there takes no mark or part, so a merge, of one market or of two, is both sides' own
act (their times 2 more), never a stranger's. The fee twin is signed by both always.

**The net.** Two legs of one head (market, committee, scale, limit) and opposite directions set off by the smaller's
size `u`, at their own entries: A gains what the `u` units owe between the two entries. The units leave each reserve
behind a side by a note of kind 33 whose root is the chain of the two pieces, as an end's note. A side in the position
that loses pays from its margin into that note (refused below nothing). One leg left: the fixed part of one leg again.
Legs of one direction are not joined (their entries' rounding would stay in a basis). The fee twin pays the fees of the
units that cancel at the net by `KpfBiNetHoldingFee`'s rules. Legs of two markets are never set off.

**Rounding.** A short leg leaves a basis rounded up (review T40-2): a net leaves a basis high by a sompi a piece at
most, never low; a fee's bound by thirty sompi a piece at most.

**Sizes and stack.** Since build BIRTH, `KpfBiMergeBehind` 3,091 bytes and `KpfBiMergeHoldingFeeBehind` 3,174 (each
side's birth and time from the later: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"); before it, `KpfBiMergeBehind` 2,970 bytes, 188 of 244;
`KpfBiMergeHoldingFeeBehind` 3,111, 197;
`KpfBiNetBehind` 2,869, 143; `KpfBiNetHoldingFeeBehind` 4,547, 153.
