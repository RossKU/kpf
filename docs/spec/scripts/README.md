# Notes of the scripts

A page here holds what moved out of a script's comments when they were rewritten to the rules
of `contracts/README.md` (29 November 2026): the long rationale, the worked examples, and what
the reviews found, as it was written, with its review ids. A script links to its page with
`// Rationale: docs/spec/scripts/<Name>.md.` A family shares one page (`KpfResApplyLeft.md`,
`KpfStmtDisputePoint.md`, `KpfBackedOpenLeg.md`, `KpfBackedAnswerRow.md`, `KpfBackedDepositToken.md`). The layouts every script
opens are `docs/spec/forms.md`.

**One script a call** (23 December 2026, `docs/DESIGN-SPLIT.md`): the library holds a script of each entry or case of the
sources that had several; a page keeps its source's name and says what every part does. Three sources are new and have no
page: `KpfOrderEndBehind` (what was `end` of the two matches of a side behind), `KpfOrderEndHeldOption` (the end of a
holder's order of a series) and `KpfBiGiveBackBehind` (what was `back` of the three applies of a mark). The bytes and
stacks the pages give are of the scripts as they were when each was written; `contracts/README.md` has today's bytes.

**The position with a switch a side** (249 bytes, `docs/DESIGN-RESERVE-EITHER-SIDE.md`; its layouts in `forms.md`, "A
position with a switch a side"): one page a script or a group of twins, written from the scripts' headers and the paper
on 5 December 2026 (each script's header names the paper, not its page). `KpfResOpenBilateral.md`;
`KpfOrderPlace.md` (and the cancel; one book a market); `KpfOrderMatchBehind.md`; `KpfResTakeLeg.md` (the take of
a match, its fee twin, the take of a hand-over); `KpfBiStateBehind.md` (and the twin of several legs);
`KpfBiAnswerCloseBehind.md` (the end's two answers and the price's three); `KpfBiCloseBothBehind.md` (the close by both,
its twin, the addition); `KpfBiMergeBehind.md` (the merges and the nets); `KpfResApplyLeftBilateral.md` (the three
payers); `KpfResWithdrawBilateral.md`; `KpfBiHandOverBehind.md` (and the taking of an offered side);
`KpfResCallPayBilateral.md` (the call by a fact, the pay, the sweep and the reserve brought back).

**Token collateral** (steps T1, T2 and T3.1, `docs/DESIGN-TOKEN-LIVE.md`, "As built, T1", "As built, T2" and "As
built, T3"): one page for the eleven, `KpfBiDepositToken.md` (the deposit, the end's statement and its two answers, the
vault note's payment, the three twins of the 249 form, the withdrawal's statement and its answer, and the hand-over of
the 249 form).

**The 171-byte family** (side A always in the position, side B always behind a reserve: `KpfBacked*` but
`KpfBackedDeposit`, `KpfRes*` but those of a switch a side (`KpfRes*Bilateral`, `KpfResTakeLeg`), `KpfBid*`, `KpfOfferPlace`, `KpfOfferTake`, `KpfOfferTakePart`,
`KpfOfferCancel`) moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting
its features to the form of 249 bytes. Its pages stay here as the record of the scripts as they were, and each says so
at its top. `KpfBackedDeposit.md` and `KpfStmtState.md` are of live scripts (a reserve's addition, which the 249 form
takes too; the statement machinery).

## What the rewrite found

The comments were rewritten against the code, by six readers, comment-only. Where an old
comment and the code differed, the new comment follows the code. No code line changed, and no
artifact did.

**Old comments that were not the code's** (corrected in the comments):

- A reserve's row is 105 bytes, not 102 (the last 9 are what its legs were entered at).
- A trace's row is 256 bytes, not 120 (`KpfBackedOpenLeg`, `KpfBackedAnswerOpenLeg`, `KpfBackedCancelLeg`, `KpfBackedOpenLegOption`,
  `KpfBackedAnswerWithdrawClose`).
- The lists of an entry's arguments in the headers of 15 scripts (`KpfResApplyLeftMany`, `KpfResApplyLeftManyCalled`,
  `KpfResVoidLeft`, `KpfResAnswerWithdraw`, `KpfResAnswerCall`, `KpfResAnswerRow`, `KpfResAnswerRowOption`,
  `KpfResAnswerPrice`, `KpfResCallPay`, `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`,
  `KpfStmtDispute`, `KpfResApplyMark`, `KpfBackedNet`).
- `KpfResApplyLeft` takes the tags 6 and 8 (9 is `KpfResApplyLeftCalled`'s). The called twins of `KpfResApplyLeftOption` and
  `KpfResApplyLeftManyOption` are `KpfResApplyLeftOptionCalled` and `KpfResApplyLeftManyOptionCalled`.
- `KpfResAnswerPrice` answers the points 5 to 100, not 1 to 4.
- `KpfResCallPay` pays two classes and writes the claim again where it is not paid whole; it asks
  that the sum of the rows' gross units is zero.
- `KpfResCallClose` answers the kinds 7 to 9 and 12 to 15. The note's least is the position's own.
- `KpfBackedAnswerRow` takes the ways 1 to 7 (option legs too).
- `KpfStmtDisputePoint`: a point nobody answers costs the stater its bond for every kind of 5 and up but
  10.
- A payment is at `outputs.length - 1 - 4 * j`: the last output only for the first place
  (`KpfOfferPlace` and the answers said "the last output").
- `KpfObject`: the input is at least as old as the signature script says.

**For the last phase** (code, not touched here):

- Branches that are never reached: `called == 0` after `require(called != 0)` in `KpfResApplyLeftCalled`,
  `KpfResApplyLeftManyCalled`, `KpfResApplyLeftOptionCalled`, `KpfResApplyLeftManyOptionCalled` and `KpfResApplyMarkCalled`; `kind >= 7` and
  `kind == 10` in `KpfStmtAnswerRow`.
- Declared and not used: `head` in `KpfResVoidLeftOption`; `NOTE_OFFER` in `KpfBackedNet`; the
  functions `becomes` (`KpfBackedOpenLeg`, `KpfBackedCancelLeg`, `KpfBackedOpenLegOption`), `changeHash`
  (`KpfBackedCancelLeg`), `below` and `up` (`KpfResWriteExpiry`), `below` (`KpfBackedExpireLeg`); `asked`, `band` and
  `g2` in `KpfStmtAnswerClose`.
- Kind 6 is no kind, and `KpfStmtState` and `KpfStmtAnswerPrice` still let its number through a
  comparison (`KpfStmtDisputePoint.dispute` refuses it).
- `KpfStmtAnswerClose` opens a position of 138 bytes: the form before the reserve-backed position. With the
  thin position family out of the library, what still reaches it (and `KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtVoidWrongKind`) is to
  be looked at.
- A state held as a type. The scripts open a state by byte offsets written by hand (`.slice(`,
  about 2,000 places, and no `struct`). The compiler in use has a typed state (`struct`,
  `validateOutputStateWithTemplate`, `readInputStateWithTemplate`), which the chess example of
  the SilverScript repository (`silverscript-lang/tests/apps/chess/`) is written in. To try on
  one script first and measure the size. Every artifact changes with it.

**For a reviewer**: the paragraphs the readers were not sure of are labelled neutrally and say
what the old comment said. Among them: the classes of a claim in the scripts of a called reserve
(`KpfResApplyLeftCalled` and its twins, `KpfResApplyMarkCalled`); which option ways are "held" and which "written"
in the dated scripts; the other legs of `KpfBackedExpireLeg`; bytes 144 to 152 of a row in `KpfBackedAnswerOpenLeg`.
