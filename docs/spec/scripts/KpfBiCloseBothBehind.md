# KpfBiCloseBothBehind, KpfBiCloseBothLegsBehind, KpfBiDepositBehind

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
and refuses where it would ask a reserve anything. The twin of several legs carries the mark 34 in its fixed part.

**Unsafe, said.** Not refused under a call (no script that writes it reads the reserve): under a call the signers move
only the position's coins; what a winning side behind brings into its own reserve is its own.

**An addition.** `KpfBiDeposit` of the 249-byte form: anyone adds, nobody signs; the margin of a side in the position
is raised and the position holds the addition, its time written as a bilateral addition writes it. A side behind is
refused at the script: the place of its reserve's id holds 32 bytes that are not zero (RE-13).

**Sizes and stack.** `KpfBiCloseBothBehind` 776 bytes, 49 of 244; `KpfBiCloseBothLegsBehind` 790, 51;
`KpfBiDepositBehind` 589, 34.
