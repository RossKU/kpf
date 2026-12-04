# KpfBackedDeposit

> Of the earlier family, in which side A is always the side in the position and side B always the side behind a reserve (`contracts/README.md`, "What this is"). It is kept until the form with a switch a side has what it has, and then retired. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The text of the comment above `byte[] wt` in `contracts/KpfBackedDeposit.sil`, as it stood before the
comments were rewritten to `contracts/README.md`.

## Why an addition has a position cooldown

An addition is made at will and costs no bond: one made in every block would keep the object
from every other transaction, a liquidation's or a call's (review 55, F98). So a reserve-backed position
says, where a position has its lease, the position cooldown, the time before which nothing is done on it at will:
the transaction shows an input that landed at or after that time (it is that late), and
writes the time its own output landed and a max delay. (Not the age of the output: anybody
lands a position again, by a statement that is not the rule's, and side A would add
nothing. Review 57, F104.)

## A reserve

A reserve is added to at any time, a note's least or more at a time: its owner adds while the
positions it backs close, which is when a call comes (review 56, F101).
