# KpfBackedAnswerOpenLeg

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The reasons behind `contracts/KpfBackedAnswerOpenLeg.sil`. The story of an entry as a whole is in
`docs/spec/scripts/KpfBackedOpenLeg.md`.

## The answer of a point

The point is right (verdict 1), by anyone's answer. The statement stands again: its dispute period
begins again, another point of it may be disputed until the last time to dispute, and it is not
held to its time again. The disputer's bond is lost: a quarter to the stater (the last output), a
quarter to whoever answered (the one before), and half to this script's copy. A stater that
answers its own other key's dispute loses half a bond a round (docs 14.1).

The point is wrong (0). The position stands again. The disputer's bond goes back (the output
before the last), and half of the stater's goes to whoever answered (the last). The other half of
the bond lost stays in this script's copy.

## A bond too small to split

Two outputs of less than 0.1 KAS fit in no transaction. Where a quarter is no payable amount, the
stater has half, in one output, and nobody is paid for the answer. Review 50, F77; 0.1 KAS: docs
17.8h, X1.

## The end of an entry

- The head of the statement (docs 17.8h): the rate, the tolerance and T that its rows computed with
  are the terms' and the position's, or the end is wrong.
- What the token legs that stay count, as coins: docs 16.12.
- Tokens stand for no premium. Review T15, Y1.
- The place of the leg that enters is the last. Docs 17.8h, review T12, E2.
