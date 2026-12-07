# KpfBackedOpenLeg

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The reasons behind `contracts/KpfBackedOpenLeg.sil`, and the story of an entry that the scripts
KpfBackedOpenLeg, KpfBackedOpenLegOption, KpfBackedAnswerOpenLeg and KpfBackedCancelLeg share. The old headers of those scripts held
it. Section numbers are of `docs/ARCHITECTURE.md`.

## An entry into a reserve-backed position

Design 14.3, kind 10 of a statement. A reserve-backed position is side A's coins and up to six legs,
counted; side A is paid as far as its reserve holds. Its reserve's ledger has every leg from the transaction that
states its entry.

That transaction spends the position and the reserve. It writes the reserve with the leg and the
statement, on the position MARKED. The marked position has the leg at the end of its chain, the coins
added, a leg more counted, and its moving part a push longer (180 bytes: no script that takes a
position takes it).

The statement is disputed a point at a time as a reserve-backed position's are (rows: KpfBackedAnswerRow; prices:
KpfStmtAnswerPrice; the end: KpfBackedAnswerOpenLeg). It is applied by KpfStmtApply (the position with the leg,
unmarked), or ended by the scripts that end a statement (the marked position again). An entry that
ended is undone by KpfBackedCancelLeg: the position without the leg, and a ledger note to the reserve that the leg
did not enter, which takes it out of the ledger at its entry.

Until an entry is settled, a withdrawal of its reserve is ended by showing it (KpfResVoidWithdrawByOpenLeg).

What is said of an entry: the coins side A adds and the reserve's row the leg takes, 8 bytes each;
the leg, 111 bytes; then the position's trace, a row a leg, the leg that enters last. (The old
header said a row of 120 bytes a leg. The scripts take rows of 256 bytes after the first 167 bytes
of what is said.)

## What KpfBackedOpenLeg computes

Side B, the reserve's owner and the position's second key, signs first. Side A signs last and lands
it (a statement that lands late is side A's).

Computed here:

- The position is under no statement, at or after its time, of fewer than six legs, with nothing of
  a second party's.
- The reserve is its own (the same id; its owner the position's second key) and not called.
- The leg is a futures leg within its bounds.
- The row is its market's, or no market's and no other row is its market's.
- The row and what the legs were entered at take the leg, within bounds.

No price of the reserve's is said and no gate on prices is computed here: what holds a reserve to its
requirement is the withdrawal and the call (docs 14, review 49). The script writes the reserve's time, so
that no withdrawal is stated before the entry is settled or ended.

`seed` is what the reserve's id is the hash of beside its committee, its terms and its periods.

## The kinds of a statement

Each kind has scripts that answer its dispute.

- 1: a withdrawal on a position (KpfStmtAnswerWithdrawTwoLegs).
- 2: a withdrawal on a position of any number of legs, answered a point at a time (KpfStmtDisputePoint,
  KpfStmtAnswerRow, KpfStmtAnswerPrice, KpfStmtAnswerWithdraw).
- 3: a liquidation of a position.
- 4: a leg that closes in a position by its party's own statement (the same, and KpfStmtAnswerClose).
- 5: a withdrawal from a reserve by its owner (KpfResAnswerWithdraw, KpfResAnswerPrice, KpfResVoidWithdrawByNote).
- 7 to 9: a reserve-backed position's own: a withdrawal, a close, a liquidation (KpfBackedAnswerRow, KpfBackedAnswerWithdrawClose).
- 10: a leg that enters a reserve-backed position. It is stated by KpfBackedOpenLeg alone.
- 11: a call, stated on a reserve by anyone.

Kind 6 is no kind any more.

A call's bond is the reserve's, no more than a hundred times the terms' least fee of a keeper, and no
less than a note's least (a reserve that holds nothing is called still).

A withdrawal's bond is a KAS at the least: what a round of a withdrawal that is not the rule's costs its owner
is half of it, and no age holds a withdrawal (a third party makes a reserve's output young at will).
Review 56, F101.

## The entry's time is not ahead of the chain

An input that landed at or after the entry's time shows that it is that late. Else an owner's
entries of times ahead take the reserve's time with them, a max delay a block, and one of a time
beyond anything closes the reserve to entries and to withdrawals for good. Review 58, F105.

A max delay of the mark of a statement that stands again, or more, is no max delay. Review 50, F79.

## The committee

The leg is of the reserve's committee: the reserve's id is the hash of its opening, of its committee,
and of the terms and periods of every position under it. A leg of another committee in the ledger
would be a row nobody but its maker prices. Review 51, F80.

The committee is shown, and held so. The leg's second push says the time it entered, which is the
statement's; then nothing, its fee a unit a day, and nothing: a futures leg. Docs 17.2, 15.19.

## The fee a unit a day

A futures leg is charged for being held: a day's fee is its units' worth at the number it says, and
every row and every call close takes the fee to its time off what the leg gained (KpfBackedAnswerRow,
KpfResCallClose). Here the number is held: written as a number is, not below nothing (a fee paid to side A
would be a claim on the reserve that its ledger does not hold), and at most a two-hundredth of the entry.
A leg that says a fee is an eighth of the largest leg at the most: with the thousand days of fee a
leg is charged for, it is in a trace's sums no more than a leg without one, so six such legs are
counted as six legs were. The two signatures of the entry agree to the fee as they agree to the
price.

## The market is one

The four numbers of the market's id, written as numbers are, are its bytes: none of them is
nothing written below zero. Two such ids are one market by their numbers, and a list of prices is
in the order of the numbers. With a row each, no withdrawal and no call over them has a right list.
Review T9, Q1.

## The row's gate

Docs 17.8c. What the reserve holds, less what it owes, is at least the upper requirement of this row
with the leg, at the leg's own entry. Or the row is asked no more with the leg than without it.

It bounds a leg by what its reserve holds: an owner's leg of any size, entered to bring a call
about, is paid for first. Review T3, L4; review T4, T27 and T35.

## The reserve is of this family

The reserve's dispute period is not nothing (review IR8-3). A reserve of a bilateral registry has none
(`KpfResOpenBilateral`): its ledger keeps each leg's floor at 19..27 and what other reserves owe it at 85..93, where
this family keeps its claims and its time, and a statement on a position of a dispute period of nothing stands at once,
undisputed. `KpfBackedOpen` refuses such a position too; a position's id holds its periods, so none names such a reserve.

## The reserve's time

Docs 14.5. The reserve's time is the time before which no withdrawal is stated. It is no sooner than when
this entry is settled or ended (its time, its max delay and two dispute periods). The ledger a withdrawal
reads then has no leg that may yet not enter but one whose entry ended and is not undone, which is
shown to end the withdrawal.

And an entry's time is a max delay after the last: the time this entry writes is a max delay or more
after the time the reserve says. An entry is its two parties' at will: an owner that entered a leg of
its own in every block would keep its reserve from a call. It is not the age of the reserve's output,
which anybody's ledger note makes young. Reviews 56 and 57, F100, F103.

An owner that states entries of times ahead of the chain has them settled by nothing, and its reserve
takes no entry and gives no withdrawal till then.

## The bond

A note's least at the least, as a reserve-backed position's other statements. Review 56, F100, F102.
