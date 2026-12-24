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

**A step (docs/DESIGN-LAYOUT-W3.md, 2).** A liquidation of the side in the position by the key of the side behind that
names no leg and cuts it is written as a part of that side (flag 3), its fee any amount out of the side's margin (paid
with the bond at the apply), no piece least, the stater's time in the position after t0 + 701.

**The scale said and the cut (review IR24-1).** Both scripts, where a piece is read (a part, a step, and of several
legs a leg out), hold the scale said at 91..99 to 1 to `SCALE_MAX`, 10^9 (`require(SCALE_MAX / sc > 0)`), and the cut
to above nothing (`require(u > 0)`; a leg out's units are their size already), as `KpfBiState` does
(`docs/spec/scripts/KpfBiState.md`, "The scale said and the cut"): the piece at `u - 1` that
`KpfBiAnswerWithdrawBehind` computes beside the one at `u` then stays within 64 bits, and so does row k's `size - u`.
Before, a step of a scale and a cut of 10^18 was taken, and its end answered by neither verdict. `KpfBiStateBehind`
4,531 to 4,546 bytes, `KpfBiStateLegsBehind` 4,773 to 4,789; the deepest stacks unchanged, 123 and 129.

**What is said, six rows at the most (review IR26-5).** Both scripts hold `said` to `SAID_MAX`, 788 bytes, as
`KpfBiState` does (`docs/spec/scripts/KpfBiState.md`, "What is said, six rows at the most"), so that an end's answer,
which carries it, stays under the standard masses: at the cap the answer of a whole of two legs padded to six rows is
7,691 bytes (transient 30,764). `KpfBiStateBehind` 4,546 to 4,559 bytes, `KpfBiStateLegsBehind` 4,789 to 4,802; the
deepest stacks unchanged.

## What the script is, and its entries

The scripts' headers say this in short and point here.

### KpfBiStateBehind

`KpfBiStateBehind` states a change of a position of 249 bytes, a side or both behind a reserve, with a bond: a mark
(kind 2, a withdrawal of the whole), a liquidation (kind 3) or a close (kind 4). It is `KpfBiState` of that form, but
for what it holds of the outputs. An end writes one ledger note, its first output, to the reserve of a side behind. The
note is rebuilt here from the position: its reserve, its leg, the side, who it pays and to which key. The stater says
only which side's note it is and what it asks. A second output pays the side in the position. The amounts are answered
at a dispute (`KpfBiAnswerCloseBehind`). A mark writes no note: its first output is the position as it goes on, flag 3,
computed here from the last row, which only `KpfBiApplyWithdrawBehind` applies, with the reserve, in one transaction (of
a part by a side behind, a payment to the side in the position after it). Its end is answered by
`KpfBiAnswerWithdrawBehind`. A mark may cut the leg by u units: a part (`docs/DESIGN-LAYOUT-W3.md`, 3.1), the cut
written in the row's second chain, the counter margins scaled by the notional that stays, a piece of at least the least
a mark settles. Where the side said is behind, the side in the position is paid its margin on the cut units at the apply
(`docs/DESIGN-PORTS-LIVE.md`). A liquidation that names no leg and cuts it is a step (`docs/DESIGN-LAYOUT-W3.md`, 2), of
the side in the position by the key of the side behind: its first output is the position after, flag 3, as a part's, the
fee its amount out of the side's margin, the stater's time in it t0, the max delay, a dispute period and one, made odd.
Its end is answered by `KpfBiAnswerWithdrawBehind`, and `KpfBiApplyWithdrawBehind` applies it.

**Entry `state(who, ageb, slotLen, fixed, moving, kind, t0, said, outs, stater, form, ns, asked, rfixed, rmoving, xn,
s)`.** The stater signs (`s`). Of kinds 2 and 4 it is the key of the side said, or any key's through the side's exit
note at the third place of `who` (an offer note of tag 31 to `EXIT_MARK` and a time, shown by `xn`: its low and high
levels, its time, its expiry, its gift (the fee), its leg k and the units each level keeps of leg k, 8 bytes each, then
the chain before leg k and leg k; `docs/DESIGN-LAYOUT-W3.md`, 4). Through the note it states either a close, at row k's
price past a level that keeps nothing by half the tolerance or at or after the time, the fee the last entry of `outs`,
to the stater, paid when the close is applied (`KpfBiAnswerCloseBehind`), or a part, past a
level that keeps units, its amount the fee, paid at the apply. A side in
the position pays the fee out of its due or its margin. A side behind pays it out of the ticket's own coins, which the
statement holds beside what the position held (`held` counts it), less what the position holds beyond its margins and
its leasts, a fee a failed execution left there; no reserve pays one (review A24C-4, decision A24C-F1). A part
where both sides are behind brings the whole fee, whatever the position holds (review A24F-1, decision 380). The note is
written again under the id, holding no less but for that, after a reserve shown. Of kind 4 it is also anyone's where
that side is behind a called reserve, shown by its fixed hash and moving part (`rfixed`, `rmoving`) and written again as
it was. Of kind 3 it is the other side's key, the side said being in the position. A side's own key writes its own time,
and a key that is not a side's writes none. A side's own statement shows the reserve its note asks the same way where
that is another's reserve and the note asks it more than the position holds. `t0` is a multiple of 100 DAA. `ns` is the
side whose note the end writes, and `asked` what the note asks of its reserve. Of a mark, `ns` is the side behind and
`asked` the gain of the side in the position where that side won, nothing otherwise. Where both sides are behind, `ns` is
the side said's other side and `asked` the side said's gain where it won, nothing otherwise. A part is a mark whose
`said` says the cut u at 108..116, its leg's scale at 91..99 and the leg at 100..108.

**Entry `release(l, k)`.** The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**Reads and writes.** It reads a position of 249 bytes. `form` is its terms and the root of its legs, 122 bytes: no
statement shows a leg (layouts: `docs/spec/forms.md`). It writes the hash of the change, as `changeHash` builds it.
Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.5, 3.6 and 9; of a mark, `docs/DESIGN-MARK-LIVE.md`, 3.3;
`docs/DESIGN-LAYOUT-W3.md`.

### KpfBiStateLegsBehind

`KpfBiStateLegsBehind` states a change of a position of 249 bytes of several legs, a side or both behind a reserve, with
a bond: a mark (kind 2), a liquidation (kind 3) or a close (kind 4). It is `KpfBiStateBehind` of such a position, whose
fixed part closes its terms, the root of its legs and a mark. An end writes one ledger note, its first output, to the
reserve of a side behind, rebuilt here from the position. A mark is of one side behind and the other in the position.
Its first output is the position as it goes on, flag 3, which `KpfBiApplyWithdrawLegsBehind` applies. A part cuts leg k.
A leg out (`docs/DESIGN-LEG-OUT.md`) names leg k at 16..24, one of the n legs (`require(lo <= n)`, review IR23-4), and
takes it out whole: a part of the whole leg, no piece least, the count one less, and of one leg left the position
after's fixed part without `i9(34)` (it goes on under `KpfBiStateBehind`). Through a side's ticket a level that keeps
nothing, and the time, take the ticket's leg out; a close through a ticket is taken only where no leg out is built: the
count's legs above four, or both sides behind. A liquidation that names no leg and cuts leg k is a step
(`docs/DESIGN-LAYOUT-W3.md`, 2 and "STEP-LEGS"), written as a part of the side in the position, with any fee, no piece
least and the stater's time t0, the max delay, a dispute period and one, made odd (t0 + 701 at the testnet's max delay
of 100 and period of 600). `KpfBiAnswerCloseLegsBehind` answers an end, `KpfBiAnswerWithdrawBehind` a mark or a step.

**Entry `state(who, ageb, slotLen, fixed, moving, kind, t0, said, outs, stater, form, ns, asked, rfixed, rmoving, xn,
s)`.** As `KpfBiStateBehind`'s, with the one difference that a mark of several legs is of one side behind and the
other in the position. The stater signs (`s`). Of kinds 2 and 4 it is the key of the side said, or any key's through
the side's exit note at the third place of `who` (shown by `xn`, as `KpfBiStateBehind` reads it, at row k's price;
`docs/DESIGN-LAYOUT-W3.md`, 4, and `docs/DESIGN-EXIT-ONE.md`, 2.3; the note written again under the id (less the fee of a side behind), after
a reserve shown). Of kind 4 it is also anyone's where that side is behind a called reserve, shown by its fixed hash and
moving part (`rfixed`, `rmoving`) and written again as it was. Of kind 3 it is the other side's key, the side said being
in the position. A side's own key writes its own time, and a key that is not a side's writes none. A side's own
statement shows the reserve its note asks the same way where that is another's reserve and the note asks it more than
the position holds (review IR5-3). `t0` is a multiple of 100 DAA. `ns` is the side whose note the end writes, and
`asked` what the note asks of its reserve. Of a mark, `ns` is the side behind and `asked` the gain of the side in the
position where it won, nothing otherwise.

**Entry `release(l, k)`.** The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**Reads and writes.** It reads a position of 249 bytes of several legs. `form` is its terms and the root of its legs,
122 bytes (layouts: `docs/spec/forms.md`). It writes the hash of the change, as `changeHash` builds it. Design:
`docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.5, 3.6, 9 and "Several legs"; of a mark, `docs/DESIGN-LAYOUT-W3.md`, 3.3 and "As
built, build LEGS"; of a leg out, `docs/DESIGN-LEG-OUT.md`, 2 to 4. Sizes: 4,789 bytes (4,577 before the leg out, 4,767
before review IR23-4, 4,773 before review IR24-1), the deepest stack by the compiler's count 129 (126 before the leg
out) of 244.
