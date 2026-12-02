# Notes of the scripts

A page here holds what moved out of a script's comments when they were rewritten to the rules
of `contracts/README.md` (29 November 2026): the long rationale, the worked examples, and what
the reviews found, as it was written, with its review ids. A script links to its page with
`// Rationale: docs/spec/scripts/<Name>.md.` A family shares one page (`KpfTLeft.md`,
`KpfTPoint.md`, `KpfTEnterS.md`, `KpfTCRow.md`, `KpfTAddSpot.md`). The layouts every script
opens are `docs/spec/forms.md`.

## What the rewrite found

The comments were rewritten against the code, by six readers, comment-only. Where an old
comment and the code differed, the new comment follows the code. No code line changed, and no
artifact did.

**Old comments that were not the code's** (corrected in the comments):

- A reserve's row is 105 bytes, not 102 (the last 9 are what its legs were entered at).
- A trace's row is 256 bytes, not 120 (`KpfTEnterS`, `KpfTCEnter`, `KpfTEnterOff`, `KpfTEnterSD`,
  `KpfTCEnd`).
- The lists of an entry's arguments in the headers of 15 scripts (`KpfTLeftAll`, `KpfTLeftAllC`,
  `KpfTLeftVoid`, `KpfTShardEnd`, `KpfTCallEnd`, `KpfTShardRow`, `KpfTShardRowD`,
  `KpfTShardPrice`, `KpfTCallPay`, `KpfTStepPrice`, `KpfTStepEnd`, `KpfTStepLiq`,
  `KpfTChangeDispute`, `KpfTMarkNote`, `KpfTLegMerge`).
- `KpfTLeft` takes the tags 6 and 8 (9 is `KpfTLeftC`'s). The called twins of `KpfTLeftD` and
  `KpfTLeftAllD` are `KpfTLeftDC` and `KpfTLeftAllDC`.
- `KpfTShardPrice` answers the points 5 to 100, not 1 to 4.
- `KpfTCallPay` pays two classes and writes the claim again where it is not paid whole; it asks
  that the sum of the rows' gross units is zero.
- `KpfTCStep` answers the kinds 7 to 9 and 12 to 15. The note's least is the position's own.
- `KpfTCRow` takes the ways 1 to 7 (option legs too).
- `KpfTPoint`: a point nobody answers costs the stater its bond for every kind of 5 and up but
  10.
- A payment is at `outputs.length - 1 - 4 * j`: the last output only for the first place
  (`KpfTOffer` and the answers said "the last output").
- `KpfSlot`: the input is at least as old as the signature script says.

**For the last phase** (code, not touched here):

- Branches that are never reached: `called == 0` after `require(called != 0)` in `KpfTLeftC`,
  `KpfTLeftAllC`, `KpfTLeftDC`, `KpfTLeftAllDC` and `KpfTMarkNoteC`; `kind >= 7` and
  `kind == 10` in `KpfTStepRow`.
- Declared and not used: `head` in `KpfTLeftVoidD`; `NOTE_OFFER` in `KpfTLegMerge`; the
  functions `becomes` (`KpfTEnterS`, `KpfTEnterOff`, `KpfTEnterSD`), `changeHash`
  (`KpfTEnterOff`), `below` and `up` (`KpfTDayIn`), `below` (`KpfTDayLeg`); `asked`, `band` and
  `g2` in `KpfTStepLiq`.
- Kind 6 is no kind, and `KpfTChange` and `KpfTStepPrice` still let its number through a
  comparison (`KpfTPoint.dispute` refuses it).
- `KpfTStepLiq` opens a position of 138 bytes: the form before the reserve-backed position. With the
  thin position family out of the library, what still reaches it (and `KpfTTake`, `KpfTKind`) is to
  be looked at.
- A state held as a type. The scripts open a state by byte offsets written by hand (`.slice(`,
  about 2,000 places, and no `struct`). The compiler in use has a typed state (`struct`,
  `validateOutputStateWithTemplate`, `readInputStateWithTemplate`), which the chess example of
  the SilverScript repository (`silverscript-lang/tests/apps/chess/`) is written in. To try on
  one script first and measure the size. Every artifact changes with it.

**For a reviewer**: the paragraphs the readers were not sure of are labelled neutrally and say
what the old comment said. Among them: the classes of a claim in the scripts of a called reserve
(`KpfTLeftC` and its twins, `KpfTMarkNoteC`); which option ways are "held" and which "written"
in the dated scripts; the other legs of `KpfTDayLeg`; bytes 144 to 152 of a row in `KpfTCEnter`.
