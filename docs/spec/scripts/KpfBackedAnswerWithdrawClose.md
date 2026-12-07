# KpfBackedAnswerWithdrawClose

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The header of `contracts/KpfBackedAnswerWithdrawClose.sil` as it stood before the comments were rewritten to
`contracts/README.md`. It states the rule of the answer of the point 0 of a withdrawal, a close and a liquidation.
The trace and the point numbers are those of `docs/spec/scripts/KpfBackedAnswerRow.md`.

## The old header

```text
A reserve-backed position (docs/ARCHITECTURE.md 13): side A's coins and its legs, and nothing of side B,
which is behind its reserve: the other side is its reserve's ledger. A leg's entry stays. Three kinds of statement are stated on it
(KpfStmtState): side A takes coins out (7), legs leave by side A's statement (8), a step of side A's
liquidation (9). What is stated: the amount (a take's; a step's fee) and the leg that leaves (0 none, -1 every
leg), 8 bytes each; the chain of the leg that leaves alone (blake2b(32 zero bytes + the leg): what its note names
it by); then a trace, a row of 120 bytes a leg (the price, six sums, two chains):
  a_i    the price stated for leg i
  G_i    what the legs 1..i gained or lost at the prices stated            (side A's standing is of this net)
  W_i    what they are worth
  WS_i   what those of them that stay are worth
  LS_i   what those that stay have lost, each counted alone                (a gain of a leg that stays is no coin)
  GL_i   what those that leave gained or lost
  g_i    the chain of the legs up to i          h_i    the chain of those that stay, their entries as they are
A dispute names one point (KpfStmtDisputePoint): 2i - 1 row i (KpfBackedAnswerRow), 2i the price of row i (KpfStmtAnswerPrice), 0 the end
(KpfBackedAnswerWithdrawClose). A point nobody answers costs the claimer its bond: the prices are the claimer's to show.

KpfBackedAnswerWithdrawClose: the answer of the point 0. The end is right when the last row's chain is the position's legs', the
position has nothing of a second party's, and by the last row's sums (m: side A's coins less a note's least,
which stays with side A whatever happens and is no coin of the position's in any test; up: the maintenance
rate and the tolerance; the band: twice the tolerance of what the legs that leave are worth; R: what the legs can
lose by a move of `up`, legs of one market next to one another counted together, of all the legs and of those that
stay, the last group closed here: docs 17.4, 17.8h). The statement's head (the rate, the tolerance, T) is held to
the terms and the position's times.
The position's moving part has, where a position of 138 bytes has its asks, the legs counted and the time before which side
A states nothing again. A take and a leaving are stated at or after that time, and write their own time and
twice the longest a statement lives; a step is held to no time and writes none (docs 14.2).
  7, a take (side A's key; no leg leaves): the coins that stay are at R and at LS. (Of a position of
     no leg: stated with no row.) outs: the position with the amount less; the amount to side A.
  8, a leaving (side A's key). Of every leg (-1): the position ends. Of one leg that gained: the coins are at
     R of what stays and at LS. Of one that lost: the coins pay what it lost, and with G they are at R of what
     stays (the level of an entry). (The position's only leg leaving alone leaves a position of no leg.)
  9, a step (anyone; the fee is stated): due by the prices its rows say, each within the lower rate of its row's:
     the coins and what a step would leave of G and of what the legs gain to those prices (less the band where
     it is above nothing) are below nothing. The leg named lost: it leaves alone where the position lacks less
     without it (R and what it has, before and after) and the coins pay it, its fee no more than the coins hold
     beyond what it lost and what the legs that stay lost together (review 47); a position that holds tokens
     is not taken whole: the leg leaves alone, owing what the coins do not pay. The leg named gained: wrong
     where a leg that stays lost; else it leaves alone where the position lacks less after it (or holds
     tokens). Else every leg leaves; the fee of that is of what is asked (R by the fee's rate over the rate),
     and its band the tolerance of what the legs are worth (the entries') and R by the tolerance over the
     rate (the leaving's): reviews T13, W3, and T14, O1; of what is left when the loss is paid.
Where one leg leaves: the position without it (the second chain), its coins less what the leg lost and the fee;
the fee to the claimer; and the note that the leg left: what the reserve is asked (what it gained beyond the band;
below zero what it lost, and the note holds those coins).
Where every leg leaves: G >= 0, the reserve is asked G beyond the band; G < 0, the coins pay what was lost as far
as they go, a note's least staying with side A. Then the fee, of what is left. outs: what the position held,
less those, to side A; the fee; the note, of the position's own chain.
  answer(who, ageb, slotLen, terms, root, moving, kind, t0, said, outs, bond, stater, disputePeriod, maxDelay, held, dkey,
         point, at, rkey, verdict)                                                                           anyone.
```

## Comments with review ids

The comments in the body of the script that named a review, as they stood.

- (Two outputs of less than this fit in no transaction: where a quarter is no payable amount
  the stater has half, in one output, and nobody is paid for the answer. Review 50, F77;
  0.1 KAS: docs 17.8h, X1.)
- (Tokens stand for no premium: the coins hold the premiums. Review T15, Y1.)
- (What the coins do not pay of it: with no token held the leg does not close alone then,
  review T15, Y3; beside tokens the position owes it, Y1.)
- (What stays is at the level of an entry: without the leg it may be asked more. docs 17.4,
  N65.)
- Due by the prices the rows say (each within the lower rate of its row's): what a liquidation
  would leave the position is below nothing. What the legs gained to those prices counts less
  the band where it is above nothing, and no less than nothing (docs 17.8g, D). (The band of
  every leg closing: the entries' part, the tolerance of what the legs are worth (each
  entered at a price of its own statement); and the close's part, the tolerance of the
  net: R by the tolerance over the rate. Review T13, W3; review T14, O1.)
- A held option is named alone only where every leg that stays is a held option (review T12,
  E13): else every leg closes. (Not beside tokens: a position that holds them is not taken
  whole, and the option closes alone. Review T15, Y2.)
- (A position that holds tokens is not taken whole: the leg named closes alone, and the
  position owes what the coins do not pay. docs 16.18; review T13, W1.)
- The leg named gained: only where no leg that stays has lost (each alone: review T14, O2).
  Its premium is set against what it gained beyond its band, and the coins pay the rest of
  it. A position that holds tokens is not taken whole; with none, it closes alone where the
  position lacks less after it and the coins hold the premiums that stay (O3), and else every
  leg closes.
- (What the position owes its reserve is set against what its legs ask of it: review 64, F112.)
- (What the position owes its reserve is set against what the leg asks of it: the position owes
  that much less. Review 64, F112.)
