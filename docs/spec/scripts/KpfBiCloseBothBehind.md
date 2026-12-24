# KpfBiCloseBothBehind, KpfBiDepositBehind

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, "An addition, a close by both, and a buy that matches at once" and
"Several legs"; `docs/DESIGN-RESERVE-SOUND.md`, rebuild D, and `docs/RESEARCH-RESERVE-EXPOSURE.md`, section 4 (F1).
Layouts: `docs/spec/forms.md`.

**A close by both.** `KpfBiCloseBoth` of the 249-byte form. The two sides sign every output. The one object it writes
under the id is the note an end writes: of side `ns`, which is behind, its reserve, root, payee and key rebuilt from the
position, **asking the reserve nothing** (rebuild D: `asked` is nothing), holding a note's least, and a side's least
more where it pays into the other side's reserve. So each leg leaves each reserve behind a side when the note is
applied, as after an end, and only what the position itself holds moves, as the two agree. A gain a reserve owes closes
by a statement, whose price anyone may dispute: otherwise two signers entered at the market could take a reserve's free
coins in rounds, its floor a round, with no price (the research's section 4: 59.31, 25.41 and 11.15 KAS of `ir2_3`'s
book in three rounds; rebuild D's first form, which let a close by both ask up to the legs' floors, is replaced). The
tool writes the note an end at the prices given writes, with no fee (`position close --both --price X` or `--prices`),
and refuses where it would ask a reserve anything.

**One script for three families** (`docs/DESIGN-H3-H4.md`, 2.3). It is shown what the fixed part is the hash of, whole: 123
bytes of futures of one leg, 132 of several (the mark 34 last), 141 of an option (the mark 38 and the bond's base first).
The root is read at 109 of 141 bytes and at 91 of any other, after a push of 32 bytes. A token position's preimage has the
terms' last push of 8 bytes there, so it is refused: no note would pay its vault. The note of an option held by the side
behind (side A) is the note of no legs, side, payee or key an end writes to that reserve, which keeps no row of it; the note
of an option the side behind wrote is its row's, asking nothing (`KpfResApplyLeftOptionBilateral`). The script writes it,
and the two who sign do not choose it.

**Unsafe, said.** Not refused under a call (no script that writes it reads the reserve): under a call the signers move
only the position's coins; what a winning side behind brings into its own reserve is its own.

**An addition.** `KpfBiDeposit` of the 249-byte form: anyone adds, nobody signs; the margin of a side in the position
is raised and the position holds the addition, its time written as a bilateral addition writes it. A side behind is
refused at the script: the place of its reserve's id holds 32 bytes that are not zero (RE-13).

**Sizes.** `contracts/README.md`.
