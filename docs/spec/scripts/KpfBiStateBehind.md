# KpfBiStateBehind, KpfBiStateLegsBehind

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.5, 9.4 item 6, 9.5, "Several legs" and "Legs of several markets (as
built)". Layouts: `docs/spec/forms.md` ("A position with a switch a side", "A note of kind 33").

`KpfBiState` of a position of 249 bytes, kinds 3 (a liquidation) and 4 (a close of every leg) alone: a withdrawal from
the position is not built. The twin of several legs is the same script with the mark of several legs (34) in the fixed
part it rebuilds, so that neither rebuilds the other's position (an answer whose verdict 0 writes the position again,
shown a statement of another rule, would void every true statement of it).

**The stater.** Of kind 4 the side said's key; of kind 3 the other side's key, and the side said is in the position: a
side behind is never liquidated in the position (its line is its reserve's call). The time, the max delay, the said's
shape, the bond and the stater's time as `KpfBiState`. The bond: twice the lesser margin, and no less than twice the
counter margin asked of the stater, at the bond rate; where a side is behind the counter margin decides (1 % of the
notional at the defaults), 0.2 KAS at the least.

**The outputs are rebuilt, not chosen.** One or two entries. The first is flag 0, the note of kind 33 rebuilt from the
position: the id of side `ns` (behind), the root of the legs, side `ns`, payee the other side's id, key the other side's
key, asking `asked`; the second, where there is one, flag 1 to the key of a side in the position. A lie nobody disputes
can misstate an amount, never who is paid nor which reserve pays. A position of several markets is stated at a price a
leg, each its market's at `t0`; each row is answered against its leg's market.

**Sizes and stack.** `KpfBiStateBehind` 1,688 bytes, 119 of 244; `KpfBiStateLegsBehind` 1,701, 121.
