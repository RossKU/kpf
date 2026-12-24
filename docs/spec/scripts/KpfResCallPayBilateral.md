# KpfResCallPayBilateral (and the call by a fact)

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, "The call, written again" (on paper and as built);
`docs/DESIGN-RESERVE-SOUND.md`, 4.4 (rebuild D). Layouts:
`docs/spec/forms.md` ("A reserve of a bilateral registry", "A call of such a reserve").

A reserve of this form that cannot pay in full is called by a fact, not by a statement: nobody says a price for a whole
reserve. The scripts that did (`KpfResStateShortBilateral`, a call stated with a list of prices, and
`KpfResCallCloseBehind`, a close at those prices) are in `contracts/legacy/`; three readings found a way for one such
statement to take or to free a whole reserve (reviews T41-2, T42-1, T42-3).

**Called by its note** (the payers, `KpfResApplyLeftBilateral.md`). A note that asks more than the reserve holds free
of its floors and its claims, or whose own move asks more of the rows on its side beyond their floors than the reserve
then holds free (rebuild C, E4 (4b); rebuild D), is paid its legs' floors and the rest is a claim; the call place is
written 1. From then every note that asks it is paid its floors and the rest is a claim; a note that brings coins comes
in.

**Its positions, one by one.** By either side's own end, as any; or by anyone's close of the side behind it
(`KpfBiStateBehind.md`): a close of kind 4 at one price a leg, the reserve shown and written again, disputable by the
position's two sides and judged by the reserve's claimants' loops (a claimant's loop learns the called reserve's other positions,
their statements and their notes from the registry's folder, `executor run --sync-dir`: review IR1-4; without that
folder it holds only what its own folder holds).

**The pay** (`KpfResCallPayBilateral`; rebuild D, 4.4). As due, rows open or not: a claim counted whole (marked so in its
root, or of a call count below the reserve's: written before it was last brought back) is due what it asks; another
is due the level's part of its floor and no more than it asks, the level `(W' - Cr) / (Eu + F)`, `W'` what the reserve
holds beyond its floors and what the call has paid claims (10..18), `Cr` the asks counted whole (45..53), `Eu` the
floors of the claims not counted whole (37..45), `F` the open legs' floors (19..27). The one product is split: `Eu + F`
rounded up and the claim's floor down to a unit of a thousand, a million and so on below 3,000,000,000. A claim the
level covers is counted whole from then: its floor leaves 37..45, its ask joins 45..53, its root marked. So every
open leg holds its part of every claim, the level never falls, and no part is taken back. The part paid is what is due
less what was paid (its side's place), within what the reserve holds beyond its floors and what its claims are still
owed. To a key at its output; to a reserve by a note of coins. A claim's key may end its claim (its signature of the
whole): its part now, however small, with the claim's own coins, the rest written off; its floor leaves 37..45 and
what it was paid joins 45..53. Unsigned, a part below a note's least that does not make the claim whole waits while a
row has a unit, and while another claim not counted whole could still be counted whole and raise its level; once no
row has a unit and the claim is counted whole or the last not counted whole (or the reserve and the claim are thirty
days old: anyone could have tested every claim, and two claims to reserves, which no key ends, wait no longer), it ends
the claim the same way, the sweep,
where nothing is owed to the reserve (84..93 nothing or below): then nothing comes in by any rule and the part is final
(an earlier sweep would leave the rise of the level to whoever the coins fall to at the call's end); a claim to a reserve is swept into it by a note of coins asking the part and the rest, so
that the payee's count falls by the whole claim. **A claim to a reserve is swept by age** (rebuild B, review IR1-5):
where the paying reserve is still owed, such a claim whose part is below a note's least is swept once the called reserve
and the claim are thirty days old (`ageb` of 25,920,000 DAA or more, which `KpfObject` holds each of them to): nothing
came in, and nothing it waits for moved. Since rebuild C (review IR4-1) only where that payee alone owes the paying
reserve: the payee's own claim to it is shown at place 2 (its `dpaid`, `dkey`, `damount`, `droot`), as old, its rest at least
what claims owe the paying reserve (85), and written again as it was. So two called reserves that owe each other end; a
third reserve's debt keeps the claim, whose later share is then paid. A claim to a key is not swept
by age: its key ends it. **What is written off is counted apart** (28..36 of the ledger), never taken off what is owed.
The payment that makes what was paid and written off equal what is owed ends the call, rows open or not: not called,
owing nothing, its counts and 37..53 nothing; what is left is the owner's.

**A claim's root** (review IR8-1, IR8-2). The claim shown is a note of this form, as an end note is; what tells them
apart is the root. A payer writes a claim's root as its floor (0..8), its mark (8), the call count (16..24), and nothing
at 9..16 and 24..32; an end note's root is the chain of its legs, a hash. The pay holds the claim's root, and the
counter claim's of a sweep by age, to those fifteen bytes of nothing (`claimRoot`), which a hash is once in 2^120. So a
note a leg left reaches the reserve by the payer alone: its floor at once, its rest a claim. Before (`362f527`), an end
note shown here was paid as a claim counted whole (its bytes 8..16 read as the mark): its whole ask at once, ahead of
every claim, its legs never leaving the rows; and an end note of the payee passed as its claim to the reserve.

**Brought back** (`KpfResWithdrawBilateral.back`). Anyone, signing nothing: a called reserve holding its floors and at
least what its claims are still owed has every claim count whole (45..53 what they ask less what they wrote off, 37..45
nothing, the call count at 61..69 one more), 3,600 DAA after the call's time, which a first step of the same entry
writes at 130 (decision 381). Where nothing of the call was paid or written off it is not called again,
and the payer pays them. Where something was, it stays called, this script pays each whole, in any order, and the last
ends the call (review A24C-3, decision A24C-F4).

**Unsafe, said.** A note of several legs is paid first come until one finds the reserve short. A disputed price of an end lapses unless its stater answers it with the committee's note (the loop answers
rows, not prices), so a side that disputes every close of a called reserve's position by its price keeps its rows from
emptying while nobody answers by hand. One default calls the next (T41-3). A close by both is not refused under a
call (a hand-over or a taking of a side behind is, since branch par/script: its reserve is shown and must owe nothing
and hold what its owner's withdrawal keeps). The sweep writes off for good: an owner's later addition reaches no swept
claim. **Rings, bounded** (branch par/script, 7 December 2026): three or more called reserves that owe each other in a
ring stay called (the sweep by age takes pairs alone: a third reserve's claim at place 2 is not the payee's). Such a
ring stands only while no claim's part reaches a note's least: a part of 0.2 KAS or more is paid by anyone, and what a
reserve holds is the sum of its open claims' parts (the shares of what it held, less what they were paid) and the
later shares of claims already ended. So what a stuck ring keeps is under 0.2 KAS a claim of the ring and each claim's
own 0.2 KAS, beside those later shares, which are its owner's at a call's end as built; a claim to a key is ended by
its key with its part. To close a ring by the script asks every reserve of it and every claim of it shown (six objects
for three), two copies at once, and its owners' counts each held to its claim: not built.

**Sizes and stack.** `KpfResCallPayBilateral` 3,148 bytes (3,095 before review IR8's claim root; 2,181 before rebuild D;
1,863 before the payee's claim shown; 1,843 before the sweep by age; 1,710 before the sweep and the end), 162 of 244 at
its deepest in `auditIR8_rebuildD.rs` (159 before).

## What the script is, and its entries

`KpfResCallPayBilateral` pays a claim of a called reserve of a bilateral registry its part as due. A reserve is called by
the note it cannot pay (`KpfResApplyLeftBilateral` and its twins). From then a note that asks it is paid its legs'
floors at once and the rest is a claim. Each claim is paid what it asks where it is counted whole, else the same
multiple of its floor as every other claim not counted whole, never more than it asks: the level, what the reserve
holds beyond the floors of its open legs, with what the call has paid claims, less the asks counted whole, over the
floors of the claims not counted whole and of the open legs. So every open leg is counted at its floor, and the claims
are paid as due while rows are open: the level never falls, and no part is taken back. A claim the level covers is
counted whole from then. The payment is never first come, and never from the floors (`docs/DESIGN-RESERVE-SOUND.md`,
4.4). What a claim writes off is counted apart. The last claim paid or ended ends the call.

**The entry `pay(who, ageb, slotLen, terms, rows, gbook, moving, paid, payee, key, amount, croot, dpaid, dkey, damount,
droot, s)`.** Anyone pays, or the claim's key ends its claim (`s`). The reserve is at place 0 of `who`, the claim at
place 1, and place 2 repeats place 1 or shows a third input, the payee's own claim to this reserve. The claim asks
`amount`, has been paid `paid`, and its root `croot` holds its floor, whether it is counted whole, and the call count at
its writing: a claim written before the reserve was last brought back, with a call count below the reserve's, counts
whole. The root is a claim's, not a chain of legs, so that a note a leg left is paid by the payer alone. A key is paid at
its output, and a reserve by a note of coins. The claim is spent where it is whole or ended, and written again
otherwise. Once no row has a unit, a part below a note's least ends the claim, unsigned, where nothing is owed to the
reserve. Of a claim to a reserve it also ends at thirty days (`ageb`) where that payee alone owes this reserve: its
claim to it (paid `dpaid` of `damount`, to `dkey`, its root `droot`, a claim's) is shown at place 2, as old, its rest at
least what is owed to this reserve, and written again as it was.

**The entry `release(l, k)`.** The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**Numbers.** A script's numbers are of 64 bits. Above 3,000,000,000 sompi of floors, the level's two numbers are counted
in a unit of a thousand, a million and so on, so that no product is beyond them: the floors rounded up and the claim's
down, so that rounding only pays less.
