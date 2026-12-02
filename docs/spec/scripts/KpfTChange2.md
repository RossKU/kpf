# KpfTChange2

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2 and 5, and its section 10 (U1 to U6), which holds over the sections
above it; as built: its section 11; read at the engine: its section 12 (review T29), corrected: its section 13.
Layouts: `docs/spec/forms.md` (an account of two, a statement on an account of two). Of the build with the feature
`two` alone: in no library of the default build.

A statement on an account of two, with a bond: a take (kind 2), a step that ends the line (kind 3) or a close
alone (kind 4). It is `KpfTChange`'s twin for a moving part of 183 bytes, taken by its type; the draws, the calls
and the kinds of a covered account are not in it. Nothing is computed of what is stated but a take's outputs
(below): it is disputed a point at a time (`KpfTPoint`), answered (`KpfTStepEnd2`, `KpfTStepLiq2`, `KpfTStepRow`,
`KpfTStepPrice2`), applied (`KpfTChangeSettle`) or ended as late (`KpfTChangeLate`), all of which serve it as they
serve a statement on 138 bytes.

**Who states, and when** (review U2). A take and a close alone are stated by the key of the side said (`said`
0..8); a step on a side by the OTHER side's key, and by no third key. The stater's time (at 166 for A, at 175 for
B) has come: `t0` is at it or after. The statement binds the account with the stater's time already written,
`t0 + 2 (lateness + 2 dispute periods)` (`KpfTCEnd`'s rule), and the other side's as it was; so whatever becomes of
the statement (applied, answered wrong, lapsed, late), the account that comes back carries it. Each side states at
the most once in two lives of a statement.

**What is held.** The account's state is the slot's; the kind is 2, 3 or 4; the form (the terms and the root of the
legs, 122 bytes) closes its fixed part; `t0` is below the lock-time threshold and a multiple of 100 DAA, the
members' grid (`GRID`, as `KpfTChange`'s: review T31; 1,952 to 1,960 bytes); the claimer signs the whole
transaction (65 bytes, `SIGHASH_ALL`); the lateness is below the mark of a statement that stands again; `said` is
of the length and form of kinds 2 to 4 (116 bytes and rows of 112, its four push bytes where a leg has them) and
its side is 1 or 2.

**Small payments** (2.7, U1, U3, U4). A take says an amount of 0.1 KAS at the least (a take of nothing is no
statement: it was 2.4's one reason for a step over a statement, which review U1 struck). `outs` is one to four
entries; every entry pays 0.1 KAS at the least, and the account as it goes on holds a note's least; a step's and a
close's first entry is a payment (1): no end writes a state under the registry; the entries after the first are
payments, never notes; and they sum to no more than the account holds, so that the statement can be applied.

**A take's outputs** (review T29-6) are held when stated to those its end holds it to (`KpfTStepEnd2`): exactly two
entries, the first the account as the statement binds it (the stater's time written) with its leg at the price of
`said`'s last row, A's gain there moved to A's margin, the amount out of the side's margin, no margin below zero,
holding what the account held less the amount (flag 0); the second the amount to the claimer. A take has a row at
the least. So a take of flag 1, or one that writes in the account's place an anchor, an order, another key, another
cushion or another time, is refused when stated; a false take nobody disputes lies of its amount and its last row
(the price, the gain, the legs re-struck) alone, and writes no state under the registry but this account's.

**The bond** (reviews T29-1 and T29-7) is twice the lesser of the two margins, and no less than twice the lesser of
the two cushions, at the account's bond rate, rounded down, and a note's least (0.2 KAS) at the least, so that half
of it is a payment. The cushions are written at the match and nothing moves them: a side whose margin a winner's
take wrote down to nearly nothing states a false close for no less than they give. A dispute posts the same (`KpfTPoint`). On a
balanced account it is the pot's at the rate, as before; what a side adds to its own margin moves no bond, so that
neither side is asked more than twice the rate of its own margin to state or to dispute. The object goes on under
the change's hash holding the bond more; the copy goes on.

**What it does not hold.** That a take's prices are right, or that an end pays the dues: those are its points'
(`KpfTStepRow`, `KpfTStepPrice2`) and its end's (`KpfTStepLiq2`). A false statement nobody disputes within its
period is applied; it holds that account's coins and no other's (2's section 1.3). The checks of the 138 form's
statement of the past are `KpfTChange`'s, untouched.

**Sizes.** 1,952 bytes compiled (1,568 before review T29, 1,842 before its second round; the paper's estimate:
1,450). A statement is about 3,517 bytes (a take, a close alone) or 3,558 (a step): 110 more than measured before
the second round, by the script's size; of storage mass 4,683. Its entry has 12 arguments; the most a run asked of
the stack was 106 of 244.

## Several legs (docs/DESIGN-STEP2-LEGS.md 2.2, 3.4 and its last section)

**The bond's floor is the cushion asked of the stater** (review T29-12): B's ask (130) where A states, A's (121)
where B does; twice the greater of it and the lesser margin, at the rate, 0.2 KAS at the least. One read where there
were two: 1,919 bytes compiled (1,960 before).

**A take names no leg**: `said` 16..24 is 0 for a take, refused otherwise when stated (its end answers it wrong).

**The stater's time is odd** (the review's L1): `t0 + 2 (lateness + 2 dispute periods) + 1`. `t0` is of the grid
of 100, so the time is odd, and a hand-over keeps the parity it finds: an odd time tells a stater's from a
hand-over's, which `KpfTGather2` and `KpfTNet2` read. The readers of a side's time: this script (`t0` no earlier than
the stater's time: the next statement is the first grid time at or after the odd time, the same as the rule's
where the rule's time is off the grid and 100 DAA later where it is on it, as at the testnet's lateness of 100 and
period of 600), `KpfTPass2` (a hand-over from the side's time, one DAA later), the gather and the net. The bound is
one DAA later than the rule's, never earlier: no statement is earlier than before.

**n legs.** A take's first entry is built from the last row and carries 84..183 (the count and the mark among
them); kinds 3 and 4 are of the whole as built (a first flag of 1). The most stack a run asked: 110 of 244.
