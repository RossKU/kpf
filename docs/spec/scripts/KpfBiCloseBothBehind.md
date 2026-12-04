# KpfBiCloseBothBehind, KpfBiCloseBothLegsBehind, KpfBiDepositBehind

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, "An addition, a close by both, and a buy that matches at once" and
"Several legs". Layouts: `docs/spec/forms.md`.

**A close by both.** `KpfBiCloseBoth` of the 249-byte form. The two sides sign every output. The one object it writes
under the id is the note an end writes: of side `ns`, which is behind, its reserve, root, payee and key rebuilt from the
position, asking what the two agreed, holding a note's least, and a side's least more where it pays into the other
side's reserve. So each leg leaves each reserve behind a side when the note is applied, as after an end. The tool
writes the note an end at the prices given writes, with no fee (`position close --both --price X` or `--prices`). The
twin of several legs carries the mark 34 in its fixed part.

**Unsafe, said.** Not refused under a call (no script that writes it reads the reserve): under a call the signers set
what the note asks or brings, and a reserve's owner can give its winning legs away from its claimants (5.4's class).

**An addition.** `KpfBiDeposit` of the 249-byte form: anyone adds, nobody signs; the margin of a side in the position
is raised and the position holds the addition, its time written as a bilateral addition writes it. A side behind is
refused at the script: the place of its reserve's id holds 32 bytes that are not zero (RE-13).

**Sizes and stack.** `KpfBiCloseBothBehind` 776 bytes, 49 of 244; `KpfBiCloseBothLegsBehind` 790, 51;
`KpfBiDepositBehind` 589, 34.
