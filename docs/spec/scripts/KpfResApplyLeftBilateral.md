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
coins in), is not called, and would hold free after it what the rows it keeps on the note's side ask at the note's own
move, of one leg or several, of every market (review IR5-2): each row whose net is on the side of one of the note's legs
(long or short as the reserve is in it; a note with legs of both sides counts both) counts its net's part of what its
legs were entered at (`x`, each rounded up, as the take's gate counts it), and the note's notional at its legs' entries
(`n`, each `floor(size x entry / scale)` and a sompi more) is what its ask is of: `x x asked / n`, rounded down (above
3,000,000,000 both counted in a larger unit, `x` down and `n` up; rebuild C, E4 (4b), decision 5 (iii)). A relative
move, not a price: one market's move is taken for the reserve's other markets on that side. To `key` at the output `outputs.length - 1 - 4j`, or into the payee's reserve by a note of that reserve
with the same legs and the other side, no key, asking what is still owed it, so that the winner's legs leave at once
(RE-4). **Otherwise the note calls the reserve**, so that every claim takes one share and none is paid first come once
a note finds the reserve short of what its rows need, whatever its legs and its market (a merge nobody signs makes no
note of first come): nothing is paid, the whole ask is a claim (a note with no leg) to the
key or the payee, counted in what the reserve owes and in its basis, and the call place is written 1, a mark. No price
is read: the note is the fact. **Under a call** every note that asks the reserve is a claim; one that brings coins comes
in as always. A note with no key is of
another reserve's payer: with legs, what it asks is owed to this reserve (counted at 85, where a reserve of this form
keeps its time; read by the sweep of a called reserve's claims alone, no withdrawal: rebuild B); with none, coins towards it, the count
going below nothing where the coins come before the note that counted them (review T41-5: in either order it ends
where it should). A claim of a reserve not called
is applied by the first payer, whole (such a reserve holds what it owes); a claim of a called reserve is the call's pay's
(`KpfResCallPayBilateral.md`).

**Sizes and stack.** `KpfResApplyLeftBilateral` 3,867 bytes (2,940 before review IR5's corrections; 2,692 before rebuild
C; 2,647 before the call by a fact), 125 of 244 (124); `KpfResApplyLeftManyBilateral` 6,229 (5,070; 4,926; 4,907),
127 (125); `KpfResApplyLeftFeeBilateral` 7,739 (6,793; 6,416; 6,397), 130 (128). The loop over the four rows,
unrolled, is about 800 bytes of each.
