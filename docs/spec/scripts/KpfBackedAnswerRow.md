# KpfBackedAnswerRow

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The statement of a reserve-backed position and its trace, which KpfBackedAnswerRow, KpfBackedAnswerWithdrawClose, KpfBackedAnswerSplit,
KpfBackedAnswerMark and KpfBackedAnswerTokenOut answer. Below are the comments of `contracts/KpfBackedAnswerRow.sil` as they stood
before the comments were rewritten to `contracts/README.md`.

## The statement and its trace

```text
A reserve-backed position (docs/ARCHITECTURE.md 13): side A's coins and its legs, and nothing of side B,
which is behind its reserve: the other side is its reserve's ledger. A leg's entry stays. Three kinds of statement are stated on it
(KpfStmtState): side A takes coins out (7), legs leave by side A's statement (8), a step of side A's
liquidation (9). What is stated: the amount (a take's; a step's fee) and the leg that leaves (0 none, -1 every
leg), 8 bytes each; the chain of the leg that leaves alone (blake2b(32 zero bytes + the leg): what its note names
it by); then the head (the rate, the tolerance, T and the lines, 8 bytes each: docs 17.8h) and a trace, a row of
256 bytes a leg (the price, six sums, a step's price, sixteen numbers more, two chains; the model is crow.rs):
  a_i    the price stated for leg i
  G_i    what the legs 1..i gained or lost at the prices stated            (side A's standing is of this net)
  W_i    what they are worth
  WS_i   what those of them that stay are worth
  LS_i   what those that stay have lost, each counted alone                (a gain of a leg that stays is no coin)
  GL_i   what those that leave gained or lost
  g_i    the chain of the legs up to i          h_i    the chain of those that stay, their entries as they are
A dispute names one point (KpfStmtDisputePoint): 2i - 1 row i (KpfBackedAnswerRow), 2i the price of row i (KpfStmtAnswerPrice), 0 the end
(KpfBackedAnswerWithdrawClose). A point nobody answers costs the claimer its bond: the prices are the claimer's to show.
```

## What makes a row right

```text
KpfBackedAnswerRow: the answer of a point 2i - 1. Row i is right when, for the leg the trace has there (a futures or a
token leg), its price is above zero and within the market's limit, a step's second price is within the lower
rate of it (any other statement's is the same), a leg of the market of the leg before says that row's prices
and a leg of another closes the group (the leg before is shown, and held to the row before's chain), its sums
are the sums before with the leg's at those prices (what it gains to the two ends of a move of the rate among
them: crow.rs), its
second chain is the one before with the leg (or as it is, where the leg leaves), and, where the leg leaves alone,
it is the leg the statement names by its chain. A point beyond the trace is of nothing: answered right here.
```

## The end of an answer

The comment above `ends`, the same in the five scripts that answer a point.

```text
The answer of a point. The point is right (1), by anyone's answer: the statement stands again (its dispute
period begins again; another point of it may be disputed until the last time to dispute; it is not held to
its time again), and the disputer's bond is lost: a quarter to the claimer (the last output), a quarter to
whoever answered (the one before), half to this script's copy (a claimer that answers its own other key's
dispute loses half a bond a round: docs 14.1).
The point is wrong (0): the position again, the disputer's bond back (the output before the last) and half of
the claimer's to whoever answered (the last). The other half of the bond lost stays in this script's copy.
```

## Comments with review ids

The comments in the body of the script that named a review, as they stood.

- (Two outputs of less than this fit in no transaction: where a quarter is no payable amount
  the stater has half, in one output, and nobody is paid for the answer. Review 50, F77;
  0.1 KAS: docs 17.8h, X1.)
- (A token leg adds nothing to what is asked: its worth is counted at its row's price alone,
  whatever it is at the ends. Review T13, W9.)

## The fee of a futures leg

A futures leg says, after its time, how long before that time its fee for being held is counted
from, and its fee a unit a day (docs 15.19). What it owes at the statement's time is a day's fee
(its units' worth at that number) by the whole ticks of 864 DAA since, a million at the most, over
a thousand, rounded up; nothing where the number is not above nothing, where it charges the units
nothing, or where the statement's time is not later. It is taken off what the leg gained before
anything reads that: the first sum, what a leg that stays lost alone, what a leg that closes is
asked or pays. Of a mark the named leg's fee is off what it has beyond the entry said, the first
sum, and not off what the mark's ledger note asks: the fee stays with the leg. Nothing of the price is in
it, so the sums of what a position is asked are as they were.
