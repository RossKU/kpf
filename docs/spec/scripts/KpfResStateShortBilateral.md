# KpfResStateShortBilateral, KpfResCallCloseBehind, KpfResCallPayBilateral

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.7, "A reserve that cannot pay in full", "The call at the command line,
in the watch and in the Indexer", "The loop's duties on a call, run from the chain" and "Legs of several markets (as
built)". Layouts: `docs/spec/forms.md`.

A reserve of this form that cannot pay in full: called by anyone, its positions closed by anyone at the call's prices,
every claim paid one share of all it held for its claims, never first come.

**The call** (`KpfResStateShortBilateral`). Kind 11, by anyone, with `KpfStmtState`'s bond of a call. **Its outputs are
the script's, never the stater's** (review T39 is not reopened): the reserve again, called at the statement's time and
holding the terms' least keeper's fee less; the call (`blake2b(i9(12) + push(sid) + i9(11) + i9(t0) + push(prices))`,
the list of a price a row); that fee to the stater where the reserve holds it. Exactly what `KpfResAnswerCall` computes,
so the built answers serve it (no twin: a twin with another rule would let whoever answers pick the verdict). What the
reserve still owes on claims is in its basis, which that rule reads. Its dispute period is a constant (600 DAA), the
reserve's own being nothing. A reserve called already, or of the other form, is refused.

**No byte of the trace is free** (review T41-2). A reader rebuilds a call from the bytes it said (`either::short_read`:
`arg = blake2b(said)`, the outputs from the list said), never from its prices, and the script holds what no answer reads
to one form: a trace row that adds nothing to the worth of the gross units names the first entry (its price's place
is 0); each entry is of no later day; the entries stand in the list's order, no market twice (two prices of one market
would let whoever closes choose). Every other byte is read by an answer: each row's place, price's place and sums by
`KpfResAnswerRow`, each price, its order and day by `KpfResAnswerPrice`, the end by `KpfResAnswerCall`. Every byte of
a right call changed one at a time is refused, or read and convicted (`auditT41_either::t41_2c_...`).

**The call's close** (`KpfResCallCloseBehind`). Any position of this form a side of which is behind the called reserve,
at rest, of one leg or several, with or without a fee (counted to the call's time), the other side in the position or
behind its own reserve. By no statement, in one transaction with the call, which is written again as it is. Each leg at
the call's price of its market (the entries named two bits a leg): what an end at those prices writes, with no fee.
Nobody is paid for closing it (principle 5). Where both sides are behind it shows the other side's reserve, writes
it again as it is, and refuses where that reserve was called earlier (at one time, side A's reserve's call closes): the
earlier call's prices close the position, whoever sends it (review T41-4).

**The pay** (`KpfResCallPayBilateral`). Once no row of the called reserve has a unit, a claim of kind 33 is paid
`asked x W / owed` rounded down (`W` what the reserve holds and has paid its claims; the 171 family's scaling above
3,000,000,000 sompi owed), less what it was paid; a claim's side holds what a call paid of it, so a share paid again
after more came in pays the difference. To a key at its output; to a reserve by a note of coins. A claim's key may end
its claim (its signature of the whole): its part now, however small, with the claim's own coins, the rest written off,
what the reserve owes that much less (review T41-6: a part below a note's least otherwise waits for good). The built
`KpfResCallPay.end` ends the call where every claim is whole or ended.

**Unsafe, said.** A call nobody disputes within its 600 DAA stands; a note applied before the call lands is paid first
come; the call counts the reserve's gains at the market; a close by both and a hand-over are not refused under a call;
the keeper's fee to the caller (an Executor's pay for work anyone may do) comes from the creditors' pool; one default
calls the next (review T41-3).

**Sizes and stack.** `KpfResStateShortBilateral` 3,254 bytes (1,264 before its list's order was read), 106 of 244;
`KpfResCallCloseBehind` 5,808, 117; `KpfResCallPayBilateral` 1,710, 118. A call close of both sides behind, the other
reserve shown: 8,079 bytes.
