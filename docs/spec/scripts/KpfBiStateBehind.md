# KpfBiStateBehind, KpfBiStateLegsBehind

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.5, 9.4 item 6, 9.5, "Several legs" and "Legs of several markets (as
built)", "The call, written again". Layouts: `docs/spec/forms.md` ("A position with a switch a side", "A note of kind 33").

`KpfBiState` of a position of 249 bytes, kinds 3 (a liquidation) and 4 (a close of every leg) alone: a withdrawal from
the position is not built. The twin of several legs is the same script with the mark of several legs (34) in the fixed
part it rebuilds, so that neither rebuilds the other's position (an answer whose verdict 0 writes the position again,
shown a statement of another rule, would void every true statement of it).

**The stater.** Of kind 4 the side said's key; of kind 3 the other side's key, and the side said is in the position: a
side behind is never liquidated in the position. **Anyone's close**: where the stater is not that key, a close of kind 4
of a side behind whose reserve is called; `who` names the reserve at places 1 and 2, shown by its fixed hash and its 171
bytes (`rfixed`, `rmoving`), under the position's id, its id the side's, of a bilateral registry, its call place not
nothing, and written again as it was (the id's second output, its script the input's, its value no less). The stater
holds the bond of that side's close and writes that side's time. Nothing else changes, so its end is the side's own
close at its price, disputable by the position's two sides. The time, the max delay, the said's shape and the stater's
time as `KpfBiState`. **The bond** (rebuild B, E2 of `docs/DESIGN-IR-CORRECTIONS.md`): twice the greatest of the lesser
margin, the counter margin asked of the stater's side, and what the note asks where its reserve is not the stater's own
(side `ns`'s key is not the stater), at the bond rate, rounded down, 0.2 KAS at the least. A statement that asks
another's reserve stakes a fifth of its ask at the default 1,000 bp: a close on a thousandth of a unit at the price
limit that asks a reserve 999.99 KAS stakes 199.998 KAS, not 0.2 (review IR2-2). A note of the stater's own reserve (a
side behind closing at a loss) and a liquidation (its note is of the liquidator's own reserve) stake the base. Anyone's
close (the stater is no side's key) is counted. The dispute posts the bond the change names, as before. An honest winner
posts the larger bond for about one dispute period and the max delay, and has it back when the statement is applied.

**The outputs are rebuilt, not chosen.** One or two entries. The first is flag 0, the note of kind 33 rebuilt from the
position: the id of side `ns` (behind), the root of the legs, side `ns`, payee the other side's id, key the other side's
key, asking `asked`; the second, where there is one, flag 1 to the key of a side in the position. A lie nobody disputes
can misstate an amount, never who is paid nor which reserve pays. A position of several markets is stated at a price a
leg, each its market's at `t0`; each row is answered against its leg's market.

**Sizes and stack.** `KpfBiStateBehind` 2,025 bytes (1,964 before E2; 1,688 before anyone's close), 123 of 244;
`KpfBiStateLegsBehind` 2,040 (1,979; 1,701), 125 (both as before).
