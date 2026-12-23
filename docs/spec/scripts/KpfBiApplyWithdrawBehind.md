# KpfBiApplyWithdrawBehind

Design: `docs/DESIGN-MARK-LIVE.md`, 3.5, 3.6 and 3.8; of a part, `docs/DESIGN-PORTS-LIVE.md`, 3.3 and "As built, parts on
the 249 form"; the cut in the row, the ticket's fee and the time given back, `docs/DESIGN-LAYOUT-W3.md`, 2.3, 3.1 and
4.1. Layouts: `docs/spec/forms.md`.

## What the script is, and its entries

The script's header says this in short and points here.

`KpfBiApplyWithdrawBehind` applies a mark (kind 2) that stood on a position of 249 bytes, one side behind its reserve,
with that reserve in one transaction, or gives the position back. Applied, the leg is entered again at the price stated
in the position and in the reserve's row together. The reserve's held and basis move by its side's gain, its row's
entries by the leg's, its floors to the new entry. A leg with a holding fee also pays its fee to the mark's time: the
reserve's held alone moves by it, its basis and its floors keep the fee's bound, and the leg's clock moves by the whole
ticks counted.

A reserve that pays does so only where it is not called and, after it, holds its floors and free the same price move for
every other row it keeps, of either side, and for the rest of the leg's own row on the leg's side. Where its whole loss
passes the leg's floor, the move is that loss less the lesser of the fee's bound and the floor's part of the entry,
where that is the larger. Otherwise the position is given back with the stater's time at the first time it could surely
have been applied, made odd, where the statement wrote the stater's time (none for a stranger's), and the reserve as it
was. One grid step after it could first be applied, anyone gives it back, paid from the stater's bond.

Where both sides are behind their own reserves, the reserve shown here is the one that pays, and the one paid is written
by `KpfResSettleBilateral` beside this script, whose address it holds. That script decides by the position this one
writes.

A part (a mark that cuts the leg by u units, the cut written in the row's second chain: `docs/DESIGN-LAYOUT-W3.md`, 3.1)
takes the piece out of the reserve as a payer takes a leg out at the new entry, its floor among it, and the test counts
the leg's floor at n - u units. Where its side said is behind, the side in the position is paid what the statement's
second entry says, its margin on the cut units. A part through a ticket of a side behind pays the ticket's fee, the
amount, out of that side's reserve: this one where it is the side said's (`docs/DESIGN-LAYOUT-W3.md`, 4.1). A step
(kind 3 with a cut, flag 3) is taken as a mark. A whole liquidation (flag 0) never is.

**Entry `apply(who, ageb, slotLen, terms, leg, moving, kind, t0, said, outs, bond, stater, maxDelay, held, rterms, rows,
gbook, rmoving, r, t)`.** Anyone, and nobody signs. `who` names the statement and the reserve. `kind` is the statement's,
2 or 3, its first entry flag 3. `terms`, `leg` and `moving` are the position as the statement binds it, its leg of 111
bytes, or of 129 with its holding fee and its clock. The reserve is shown by its terms, rows, ledger and moving part, and
`r` is the leg's row. The mark is applied, or given back where the reserve does not pay or the row does not say the leg's
move. Where both sides are behind, `t` is the input of `KpfResSettleBilateral`, which names the receiving reserve. It is
not read otherwise.

**The give-back by anyone** is `KpfBiGiveBackBehind.back` since the split (`docs/DESIGN-SPLIT.md`, decision 271), one script
for this one, for a mark of several legs and for an option's: one grid step after the statement could first be applied the
position is given back, and `ender` is paid `ENDER_PAY` of the bond. Nobody signs, and no reserve is shown.

**Entry `release(l, k)`.** The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**Reads and writes.** It reads a statement of kind 2 or 3 (`KpfBiStateBehind`), whose first output is flag 3, and of a
part of a side behind a payment after it where it has one, and a reserve of a bilateral registry.

## KpfBiApplyWithdrawLegsBehind: a leg out (docs/DESIGN-LEG-OUT.md, 4.2)

`KpfBiApplyWithdrawLegsBehind`, this script of a position of two to four legs (each in its own row of the reserve:
`docs/spec/forms.md`, "A mark of several legs behind a reserve"), applies a leg out as a part whose piece is all of leg
k's units. At the entry's start, where the stack is shallow, it reads the leg k and its cut: of a leg out `said`'s
16..24 and a cut marked -1; else 100..108 and 108..116, nothing or more. In the loop leg k's piece is
`cut + (size + 1) x (1 / (cut + 2))`: the cut of a part (1 to the size less one), the whole size of a leg out. The piece
leaves the reserve as a payer takes a leg out at the new entry (the row's units and gross, its entries, the ledger's
gross, the basis, its floor and, where this reserve pays its fee, the fee's bound), so all of the leg's entries and
floor leave its row, and the second chain passes the leg by (`u / size` picks the chain before or the chain with the
leg). A row the leg out leaves with no unit is written as the empty row, its entries nothing, as a payer leaves it, so
that the reserve may take another market there: `e1 = 1 / (gross - u + 1)`, 1 there and 0 where a unit is left, picks
the empty head at `78 x e1` and writes the entries times `1 - e1`. (Review IR23-2: the build's `78 / (gross - u + 1)`
was between 1 and 39 where 1 to 77 base units were left, and shifted that row's head; IR23-3: the entries kept a part's
rounding, a sompi, and the row was not the empty row `KpfResTakeLeg` takes a market in.) The position after is the one
`outs` names, of one leg less: no apply counts legs. 14,088 bytes compiled (13,694 before the leg out, 14,048 before
review IR23); the deepest stack by the compiler's count 195 (193 before the leg out) of 244.

## A mark that stands again (decisions 201 and 206 of `docs/DESIGN-STAKE-CAP.md`)

`stood` takes a mark that stands again (its max delay carries the mark) a dispute period after it stood again, wherever
its answer landed: the time a freeze (`KpfStmtHold`) has before it is applied. Of what the statement's object holds above
`held` and the bond (what an answer RIGHT kept of the disputer's bond), `keptOf` gives the stater a quarter of the bond,
in its own output (`amount + bond + kq` applied, `bond + kq` given back, `bond - ENDER_PAY + kq` by `KpfBiGiveBackBehind`), and the
rest to the copy (`goesOn(kr)`). `KpfBiApplyWithdrawLegsBehind` and `KpfBiApplyWithdrawOptionBehind` hold the same. 4,485
bytes (4,324 before), 9,108 of several legs (8,949), 3,597 of an option (3,445); the deepest stack 64 (61) of 244.
