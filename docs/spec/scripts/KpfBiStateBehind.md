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

**Kind 2: a mark, and a part** (docs/DESIGN-MARK-LIVE.md, its "As built" sections; docs/DESIGN-PORTS-LIVE.md, "As built,
parts on the 249 form (P2)"). Since the marks, `KpfBiStateBehind` takes kind 2 too: a withdrawal of the whole of one leg
(with a holding fee or without), one side behind or both, its one output flag 3, the position after computed from the
last row; `KpfBiApplyWithdrawBehind` applies it with the reserves. A part is a mark whose `said` says a cut u at
108..116: the form is then the terms and the one leg (201 bytes, 219 with its holding fee and its clock), whose chain
from 32 zero bytes is the root; 0 < u < n, n the leg's size; the position after has the cut leg's chain (n - u units at
the row's price, a fee leg's clock moved by the whole ticks to `t0`, as the row's second chain moves it) and both counter
margins scaled to (n - u) / n rounded up (above 2^31 units n and n - u first divided by k). 3,542 to 3,994 bytes; its
deepest stack 116 to 118 of 244 (`auditP2_part_behind.rs`).

**The corrections of review IR19** (docs/DESIGN-PORTS-LIVE.md, "As built, the corrections of review IR19"). The form of
the terms and the leg is a part's alone: every other statement, an end above all, is shown the root, so that no note is
written with a leg's first 32 bytes for its root (IR19-1). A part cuts at least the least: `u` at least `n g / 10,000`
and `u`'s worth at the row's price 0.2 KAS or more (IR19-3). Where the stater is behind and the other side in the
position, that side's margin is scaled as the counter margins are and the rest, `f`, where it is 0.1 KAS or more, is a
second entry after the flag 3, a payment to its key, which `KpfBiApplyWithdrawBehind` pays (IR19-2). 3,994 to 4,276
bytes; its deepest stack 118 to 120 of 244 (`auditIR19_part_behind.rs`).

**Kind 2 of several legs** (`docs/DESIGN-LAYOUT-W3.md`, 3.3 and "As built, build LEGS"). `KpfBiStateLegsBehind` takes
kind 2 as `KpfBiStateBehind` takes it of one leg, of a position of the count's n legs (`said` of n rows) with one side
behind: the side `o` other than `ns` is in the position (both behind is refused: not built). The last row gives the gain
and the second chain; a cut names any leg k, 1 to n, its piece read at row k's price. The flag-3 output's fixed part
carries the mark of several legs. Through the side's ticket (a side in the position) any key states the part of the
ticket's leg k, its amount the fee; the ticket's trigger reads row k, as before. The end is
`KpfBiAnswerWithdrawBehind`'s; the apply `KpfBiApplyWithdrawLegsBehind`'s (its page). 3,366 to 4,481 bytes; its
deepest stack 133 to 123 of 244 (the stater's time and the side behind read before the kinds part: build LEGS, by the
compiler's analysis and at the engine, `layout_legs.rs`).

**Kind 3 that names no leg: a step** (docs/DESIGN-LAYOUT-W3.md, 2 and 2.2; "As built, build STEP"). Of one leg, a
liquidation whose `said` names no leg (16..24 nothing) is a step: a mark of the side in the position stated by the side
behind (the other side's key), taken by the mark's branch. It cuts the leg by u above nothing; its amount, the fee, is
any amount (the apply pays it to the stater with its bond), out of the side's margin; the side's loss goes into the
reserve behind at the apply, which takes the piece out at the new entry; no least of the piece. Its one output (flag 3)
is the position after with the side's time raised (D) and the stater's `t0`, the max delay, a dispute period and one,
made odd; A's and B's times written in one expression, no `after` slice built. `KpfBiAnswerWithdrawBehind` answers its
end. 4,603 bytes (4,420 before build STEP); its deepest stack by the compiler's analysis 123 (120 before) of 244.

**Kind 3 of several legs that names no leg: a step** (docs/DESIGN-LAYOUT-W3.md, 2; "As built, build STEP-LEGS").
`KpfBiStateLegsBehind` takes it as `KpfBiStateBehind` takes a step of one leg: the mark's branch, of the side in the
position stated by the side behind, a row a leg; it cuts any leg k (1 to n, `said`'s 100..108) by u above nothing, its
piece at row k's price; its amount, the fee, any amount; no least of the piece; the side's time raised and the stater's
`t0`, the max delay, a dispute period and one, made odd, in one expression. A liquidation that names a leg (16..24) is
of the whole (its note); it names its largest, which `KpfBiAnswerCloseLegsBehind` holds. `KpfBiAnswerWithdrawBehind`
answers the step's end (row k read by 100..108); `KpfBiApplyWithdrawLegsBehind` applies it, as built by LEGS. 4,481 to
4,662 bytes; its deepest stack 123 to 126 of 244 (the compiler's analysis, and at the engine over a ticket's part).
