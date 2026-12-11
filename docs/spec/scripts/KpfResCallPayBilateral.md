# KpfResCallPayBilateral (and the call by a fact)

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, "The call, written again" (on paper and as built). Layouts:
`docs/spec/forms.md` ("A reserve of a bilateral registry", "A call of such a reserve").

A reserve of this form that cannot pay in full is called by a fact, not by a statement: nobody says a price for a whole
reserve. The scripts that did (`KpfResStateShortBilateral`, a call stated with a list of prices, and
`KpfResCallCloseBehind`, a close at those prices) are in `contracts/legacy/`; three readings found a way for one such
statement to take or to free a whole reserve (reviews T41-2, T42-1, T42-3).

**Called by its note** (the payers, `KpfResApplyLeftBilateral.md`). A note that asks more than the reserve holds free
of its claims (`held - owed`, the note's own coins in), or a note of one leg whose own move asks more of the rest of
its row on that side than the reserve then holds free (rebuild C, E4 (4b)), pays nothing; its whole ask is a claim; the
call place is written 1. From then every note that asks it is a claim, nothing paid first come; a note that brings
coins comes in.

**Its positions, one by one.** By either side's own end, as any; or by anyone's close of the side behind it
(`KpfBiStateBehind.md`): a close of kind 4 at one price a leg, the reserve shown and written again, disputable by the
position's two sides and judged by the reserve's claimants' loops (a claimant's loop learns the called reserve's other positions,
their statements and their notes from the registry's folder, `executor run --sync-dir`: review IR1-4; without that
folder it holds only what its own folder holds).

**The pay** (`KpfResCallPayBilateral`). Once no row has a unit, a claim of kind 33 is paid `asked x W / owed` rounded
down (`W` what the reserve holds and has paid its claims, counted at 10..18 of its ledger; the 171 family's scaling
above 3,000,000,000 sompi owed), less what it was paid (its side's place). To a key at its output; to a reserve by a
note of coins. A claim's key may end its claim (its signature of the whole): its part now, however small, with the
claim's own coins, the rest written off. Unsigned, a part below a note's least that does not make the claim whole ends
it the same way, the sweep, where nothing is owed to the reserve (84..93 nothing or below): then nothing comes in by any
rule and the share is final; a claim to a reserve is swept into it by a note of coins asking the part and the rest, so
that the payee's count falls by the whole claim. **A claim to a reserve is swept by age** (rebuild B, review IR1-5):
where the paying reserve is still owed, such a claim whose part is below a note's least is swept once the called reserve
and the claim are thirty days old (`ageb` of 25,920,000 DAA or more, which `KpfObject` holds each of them to): nothing
came in, and nothing it waits for moved. Since rebuild C (review IR4-1) only where that payee alone owes the paying
reserve: the payee's own claim to it is shown at place 2 (its `dpaid`, `dkey`, `damount`), as old, its rest at least
what claims owe the paying reserve (85), and written again as it was. So two called reserves that owe each other end; a
third reserve's debt keeps the claim, whose later share is then paid. A claim to a key is not swept
by age: its key ends it. **What is written off is counted apart** (28..36 of the ledger), never taken off what is owed,
so no claim's share depends on the order claims are paid or ended. The payment that makes what was paid and written off
equal what is owed ends the call: not called, owing nothing, both counts nothing; what is left is the owner's.

**Brought back** (`KpfResWithdrawBilateral.back`). Anyone, signing nothing: a called reserve of which no share was paid
and nothing written off, holding at least what its claims ask, is not called again; its claims are then paid whole by
the payer.

**Unsafe, said.** A note of several legs is paid first come until one finds the reserve short. A disputed price of an end lapses unless its stater answers it with the committee's note (the loop answers
rows, not prices), so a side that disputes every close of a called reserve's position by its price keeps its rows from
emptying while nobody answers by hand. One default calls the next (T41-3). A close by both and a hand-over are not
refused under a call. The sweep writes off for good: an owner's later addition reaches no swept claim. Three or more
called reserves that owe each other in a ring stay called until each is paid (the sweep by age takes pairs).

**Sizes and stack.** `KpfResCallPayBilateral` 2,181 bytes (1,863 before the payee's claim shown; 1,843 before the sweep
by age; 1,710 before the sweep and the end), 134 of 244 (128; the sweep by age with the payee's claim shown 134).
