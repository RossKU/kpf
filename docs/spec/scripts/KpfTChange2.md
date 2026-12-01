# KpfTChange2

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2 and 5, and its section 10 (U1 to U6), which holds over the sections
above it; as built: its section 11. Layouts: `docs/spec/forms.md` (an account of two, a statement on an account of
two). Of the build with the feature `two` alone: in no library of the default build.

A statement on an account of two, with a bond: a take (kind 2), a step that ends the line (kind 3) or a close
alone (kind 4). It is `KpfTChange`'s twin for a moving part of 183 bytes, taken by its type; the draws, the calls
and the kinds of a covered account are not in it. Nothing is computed of what is stated: it is disputed a point at
a time (`KpfTPoint`), answered (`KpfTStepEnd2`, `KpfTStepLiq2`, `KpfTStepRow`, `KpfTStepPrice2`), applied
(`KpfTChangeSettle`) or ended as late (`KpfTChangeLate`), all of which serve it as they serve a statement on 138
bytes.

**Who states, and when** (review U2). A take and a close alone are stated by the key of the side said (`said`
0..8); a step on a side by the OTHER side's key, and by no third key. The stater's time (at 166 for A, at 175 for
B) has come: `t0` is at it or after. The statement binds the account with the stater's time already written,
`t0 + 2 (lateness + 2 dispute periods)` (`KpfTCEnd`'s rule), and the other side's as it was; so whatever becomes of
the statement (applied, answered wrong, lapsed, late), the account that comes back carries it. Each side states at
the most once in two lives of a statement.

**What is held.** The account's state is the slot's; the kind is 2, 3 or 4; the form (the terms and the root of the
legs, 122 bytes) closes its fixed part; `t0` is below the lock-time threshold; the claimer signs the whole
transaction (65 bytes, `SIGHASH_ALL`); the lateness is below the mark of a statement that stands again; `said` is
of the length and form of kinds 2 to 4 (116 bytes and rows of 112, its four push bytes where a leg has them) and
its side is 1 or 2.

**Small payments** (2.7, U1, U3, U4). A take says an amount of 0.1 KAS at the least (a take of nothing is no
statement: it was 2.4's one reason for a step over a statement, which review U1 struck). `outs` is one to four
entries; every entry pays 0.1 KAS at the least, and the account as it goes on holds a note's least; a take's first
entry is the account (0) or a payment (1), a step's and a close's a payment (1): no end writes a state under the
registry; the entries after the first are payments, never notes; and they sum to no more than the account holds,
so that the statement can be applied.

**The bond** is the pot at the account's bond rate, rounded down, and a note's least (0.2 KAS) at the least, so that
half of it is a payment. The object goes on under the change's hash holding the bond more; the copy goes on.

**What it does not hold.** That a take's account written is the take's, or that an end pays the dues: those are its
end's (`KpfTStepEnd2`, `KpfTStepLiq2`). A false statement nobody disputes within its period is applied; it holds
that account's coins and no other's (2's section 1.3). The checks of the 138 form's statement of the past are
`KpfTChange`'s, untouched.

**Sizes.** 1,568 bytes compiled (the paper's estimate: 1,450). A statement is 3,133 bytes (a take, a close alone)
or 3,174 (a step), of storage mass 4,683. Its entry has 12 arguments; the most a run asked of the stack was 106 of
244.
