# KpfResApplyLeftBilateral, KpfResApplyLeftManyBilateral, KpfResApplyLeftFeeBilateral

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.6, 9.4 item 9, "Several legs", "The holding fee", "The call, written again", "Corrections of review T40" (T40-2) and "Legs of several markets (as built)". Layouts:
`docs/spec/forms.md` ("A note of kind 33", "A reserve of a bilateral registry").

The payers: a note of kind 33 applied to the reserve it names, by anyone. One leg or a claim (no leg) by the first, two
to six legs by the second, one to six legs of which one at the least carries a holding fee (129 bytes, bit i of `mask`)
by the third. Each is shown the legs and holds them to the note's root.

**The legs leave.** Each leg leaves its market's row of the reserve from the side the note names (`+size` where that
side is long in the leg): its units leave the row's net, its size the row's gross (not below nothing), and what it was
entered at leaves the basis (a short leg rounded up: review T40-2) and, rounded down, the row's last number (not below
nothing, nothing where its gross is: rebuild C, E4 (4a)); a row left with nothing is written empty; the gross sum loses
the sizes. The rows are shown two bits a leg, the first leg's lowest (one leg: its row), so a note of several
markets leaves up to four rows. The fee twin takes each fee's thirty days out of the basis where the side the reserve
backs pays it.

**The coins.** What the note holds less 0.2 KAS (the applier's), and less a side's least where a reserve is paid, comes
into the reserve. What it asks is paid whole where the reserve holds it free of its claims (`held - owed`, the note's
coins in), is not called, and, of a note of one leg, would hold free after it what the units its row keeps on the leg's
side ask at the note's own move (`us x asked / size`, rounded down, above 3,000,000,000 units both counted in a larger
unit: rebuild C, E4 (4b), decision 5 (iii)): to `key` at the output `outputs.length - 1 - 4j`, or into the payee's reserve by a note of that reserve
with the same legs and the other side, no key, asking what is still owed it, so that the winner's legs leave at once
(RE-4). **Otherwise the note calls the reserve**, so that every claim takes one share and none is paid first come once
a note of one leg finds the reserve short of what its row needs (a note of several legs is paid as far as the reserve
holds it free): nothing is paid, the whole ask is a claim (a note with no leg) to the
key or the payee, counted in what the reserve owes and in its basis, and the call place is written 1, a mark. No price
is read: the note is the fact. **Under a call** every note that asks the reserve is a claim; one that brings coins comes
in as always. A note with no key is of
another reserve's payer: with legs, what it asks is owed to this reserve (counted at 85, where a reserve of this form
keeps its time; read by the sweep of a called reserve's claims alone, no withdrawal: rebuild B); with none, coins towards it, the count
going below nothing where the coins come before the note that counted them (review T41-5: in either order it ends
where it should). A claim of a reserve not called
is applied by the first payer, whole (such a reserve holds what it owes); a claim of a called reserve is the call's pay's
(`KpfResCallPayBilateral.md`).

**Sizes and stack.** `KpfResApplyLeftBilateral` 2,940 bytes (2,692 before rebuild C; 2,647 before the call by a fact),
124 of 244 (116); `KpfResApplyLeftManyBilateral` 5,070 (4,926; 4,907), 125; `KpfResApplyLeftFeeBilateral` 6,793 (6,416;
6,397), 128.
