# KpfTEnterS

The reasons behind `contracts/KpfTEnterS.sil`, and the story of an entry that the scripts
KpfTEnterS, KpfTEnterSD, KpfTCEnter and KpfTEnterOff share. The old headers of those scripts held
it. Section numbers are of `docs/ARCHITECTURE-CLEARING.md`.

## An entry into a covered account

Design 14.3, kind 10 of a stated change. A covered account is its user's coins and up to six legs,
counted. Its shard's books have every leg from the transaction that states its entry.

That transaction spends the account and the shard. It writes the shard with the leg and the
statement, on the account MARKED. The marked account has the leg at the end of its chain, the coins
added, a leg more counted, and its moving part a push longer (180 bytes: no script that takes an
account takes it).

The statement is disputed a point at a time as a covered account's are (rows: KpfTCRow; prices:
KpfTStepPrice; the end: KpfTCEnter). It is applied by KpfTChangeSettle (the account with the leg,
unmarked), or ended by the scripts that end a statement (the marked account again). An entry that
ended is undone by KpfTEnterOff: the account without the leg, and a note to the shard that the leg
did not enter, which takes it out of the books at its entry.

Until an entry is settled, a draw of its shard is ended by showing it (KpfTDrawEntry).

What is said of an entry: the coins the user adds and the shard's row the leg takes, 8 bytes each;
the leg, 111 bytes; then the account's trace, a row a leg, the leg that enters last. (The old
header said a row of 120 bytes a leg. The scripts take rows of 256 bytes after the first 167 bytes
of what is said.)

## What KpfTEnterS computes

The owner of the shard, who is the account's second key, signs first. The user signs last and lands
it (a statement that lands late is its user's).

Computed here:

- The account is under no statement, at or after its time, of fewer than six legs, with nothing of
  a second party's.
- The shard is its own (the same id; its owner the account's second key) and not called.
- The leg is a futures leg within its bounds.
- The row is its market's, or no market's and no other row is its market's.
- The row and what the legs were entered at take the leg, within bounds.

No price of the shard's is said and no gate on prices is computed here: what holds a shard to its
requirement is the draw and the call (docs 14, review 49). The script writes the shard's time, so
that no draw is stated before the entry is settled or ended.

`seed` is what the shard's id is the hash of beside its committee, its terms and its periods.

## The kinds of a statement

Each kind has scripts that answer its dispute.

- 1: a take on a position (KpfTTake).
- 2: a take on an account of any number of legs, answered a point at a time (KpfTPoint,
  KpfTStepRow, KpfTStepPrice, KpfTStepEnd).
- 3: a step of a liquidation of an account.
- 4: a leg that leaves an account by its party's own statement (the same, and KpfTStepLiq).
- 5: a draw from a shard by its owner (KpfTShardEnd, KpfTShardPrice, KpfTDrawNote).
- 7 to 9: a covered account's own: a take, a leaving, a step of a liquidation (KpfTCRow, KpfTCEnd).
- 10: a leg that enters a covered account. It is stated by KpfTEnterS alone.
- 11: a call, stated on a shard by anyone.

Kind 6 is no kind any more.

A call's bond is the shard's, no more than a hundred times the terms' least fee of a keeper, and no
less than a note's least (a shard that holds nothing is called still).

A draw's bond is a KAS at the least: what a round of a draw that is not the rule's costs its owner
is half of it, and no age holds a draw (a third party makes a shard's output young at will).
Review 56, F101.

## The entry's time is not ahead of the chain

An input that landed at or after the entry's time shows that it is that late. Else an owner's
entries of times ahead take the shard's time with them, a lateness a block, and one of a time
beyond anything closes the shard to entries and draws for good. Review 58, F105.

A lateness of the mark of a statement that stands again, or more, is no lateness. Review 50, F79.

## The committee

The leg is of the shard's committee: the shard's id is the hash of its opening, of its committee,
and of the terms and periods of every account under it. A leg of another committee in the books
would be a row nobody but its maker prices. Review 51, F80.

The committee is shown, and held so. The leg's second push says the time it entered, which is the
statement's; then nothing, its fee a unit a day, and nothing: a futures leg. Docs 17.2, 15.19.

## The fee a unit a day

A futures leg is charged for being held: a day's fee is its units' worth at the number it says, and
every row and every step of a call takes the fee to its time off what the leg gained (KpfTCRow,
KpfTCStep). Here the number is held: written as a number is, not below nothing (a fee paid to a user
would be a claim on the shard that its books do not hold), and at most a two-hundredth of the entry.
A leg that says a fee is an eighth of the largest leg at the most: with the thousand days of fee a
leg is charged for, it is in a trace's sums no more than a leg without one, so six such legs are
counted as six legs were. The two signatures of the entry agree to the fee as they agree to the
price.

## The market is one

The four numbers of the market's id, written as numbers are, are its bytes: none of them is
nothing written below zero. Two such ids are one market by their numbers, and a list of prices is
in the order of the numbers. With a row each, no draw and no call over them has a right list.
Review T9, Q1.

## The row's gate

Docs 17.8c. What the shard holds, less what it owes, is at least the upper requirement of this row
with the leg, at the leg's own entry. Or the row is asked no more with the leg than without it.

It bounds a leg by what its shard holds: an owner's leg of any size, entered to bring a call
about, is paid for first. Review T3, L4; review T4, T27 and T35.

## The shard's time

Docs 14.5. The shard's time is the time before which no draw is stated. It is no sooner than when
this entry is settled or ended (its time, its lateness and two dispute periods). The books a draw
reads then have no leg that may yet not enter but one whose entry ended and is not undone, which is
shown to end the draw.

And an entry's time is a lateness after the last: the time this entry writes is a lateness or more
after the time the shard says. An entry is its two parties' at will: an owner that entered a leg of
its own in every block would keep its shard from a call. It is not the age of the shard's output,
which anybody's note makes young. Reviews 56 and 57, F100, F103.

An owner that states entries of times ahead of the chain has them settled by nothing, and its shard
takes no entry and gives no draw till then.

## The bond

A note's least at the least, as a covered account's other statements. Review 56, F100, F102.
