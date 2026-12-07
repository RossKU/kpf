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
time as `KpfBiState`, with its lock time: `require(tx.daa >= t0)`, so anyone's close dated ahead is refused (review IR12-1;
2,472 to 2,486 bytes, and 2,169 to 2,183 for the twin of several legs). **The bond** (rebuild B, E2 of `docs/DESIGN-IR-CORRECTIONS.md`): twice the greatest of the lesser
margin, the counter margin asked of the stater's side, and what the note asks where its reserve is not the stater's own
(side `ns`'s key is not the stater), at the bond rate, rounded down, 0.2 KAS at the least. A statement that asks
another's reserve stakes a fifth of its ask at the default 1,000 bp: a close on a thousandth of a unit at the price
limit that asks a reserve 999.99 KAS stakes 199.998 KAS, not 0.2 (review IR2-2). A note of the stater's own reserve (a
side behind closing at a loss) and a liquidation (its note is of the liquidator's own reserve) stake the base. Anyone's
close is counted where the note's reserve is not its stater's own (the stater may be the other side's key). The dispute
posts the bond the change names, as before. An honest winner posts the larger bond for about one dispute period and the
max delay, and has it back when the statement is applied.
**What the reserve holds** (rebuild C, review IR4-5): where the reserve the note asks is shown, the ask counts no more
than that reserve holds when the statement lands (its 67..75; coins that come into it before the note is applied may
pay the note more: told). Anyone's close shows the side's called reserve (capped where it is the note's; where its note
asks the other side's reserve, the whole ask counts). **A side's own statement shows the note's reserve** (`who` at
places 1 and 2, called or not, of a bilateral registry, written again as it was: no script reads an output it does not
spend) wherever its note asks that reserve more than the position holds and the ask would raise the bond (review IR5-3);
otherwise it may. So no stater chooses a bond beyond twice the rate of the greatest of the lesser margin, the counter
margin asked, what the position holds and what the reserve holds. A true close asking 100 KAS of a reserve of 10 stakes 2
KAS showing it, and is refused unshown; a lie at the limit asking 900 KAS of a reserve of 20 stakes 4 KAS.

**The outputs are rebuilt, not chosen.** One or two entries. The first is flag 0, the note of kind 33 rebuilt from the
position: the id of side `ns` (behind), the root of the legs, side `ns`, payee the other side's id, key the other side's
key, asking `asked`; the second, where there is one, flag 1 to the key of a side in the position. A lie nobody disputes
can misstate an amount, never who is paid nor which reserve pays. A position of several markets is stated at a price a
leg, each its market's at `t0`; each row is answered against its leg's market.

**Sizes and stack.** `KpfBiStateBehind` 2,157 bytes (2,139 before review IR5's corrections; 2,025 before the reserve a
side's own statement shows; 1,964 before E2; 1,688 before anyone's close), 126 of 244 (126); `KpfBiStateLegsBehind`
2,169 (2,151; 2,040; 1,979; 1,701), 128 as before (not run again apart).
