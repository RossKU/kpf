# KpfFeePay

The reasons behind `contracts/KpfFeePay.sil`, moved out of the script's header as they stood.

## In arrears

The fees are paid in arrears, to the table of an epoch that has ended. Paid by the table of the present,
a large stake that took a member when the pool was full was paid for the work of those before it and left; in an
ended epoch's table are the members that served it. The fees of several unpaid epochs go to the epoch whose epoch table
is shown: anyone pays, for a part of what it pays.

## All or none

Every member is paid in one transaction or none is. An output is not writable below some value (its storage
mass), so the fee pool is paid when the smallest member's share can be written, and a large member cannot be paid ahead
of a small one.

## Weight, not signing

A member is paid for its weight, not for having signed the signed price shown. Whoever sends chooses which
signatures the epoch table is shown (a quorum's), and would leave the others out to be paid their part.

## A table that stands

The table is that of an epoch table that still stands: an epoch's epoch table stands until somebody retires it.

## Alone

A payment is alone in its transaction (review T1b, F22). Each member's output is held to a key and an
amount, and an output that another script of the same transaction asked for the same key would answer both: two
libraries with one committee were paid by one set of outputs, and the sender kept the smaller fee pool. The four inputs
are fixed, and the fourth is a coin of a key, which asks nothing of the outputs.

## The fee pool keeps the rest

The fee pool keeps what was not shared: the sender has its twentieth and no more (review T1b, F23).
