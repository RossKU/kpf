# KpfResOpenBilateral

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.2, 9.4 item 1 and 9.6. Layouts: `docs/spec/forms.md` ("A position
with a switch a side", "A reserve of a bilateral registry").

A reserve of the position with a switch a side, opened in a bilateral registry through one of its anchors (tag 28): it
is `KpfResOpen` taking that anchor's state, with **a dispute period of nothing**. Its owner signs.

**Why a dispute period of nothing.** In a bilateral registry the one source of an object of any state was a statement
on a reserve (`KpfStmtState`, kinds 5 and 11), whose outputs nobody holds when it is stated: undisputed, it writes
under the registry's id a note naming any reserve, or an order "placed" by any key (RE-6, X15). `KpfStmtState`
refuses a statement on a reserve whose period is below `DISPUTE_MIN`, so nothing is stated on this reserve: it is called
by the note it cannot pay ("The call, written again"). Its owner withdraws at once (`KpfResWithdrawBilateral`); nothing
else spends it but a take beside its owner's order or signature, a payer of a note of this form, the pay of a called
reserve's claim, anyone's close of a called reserve's position (which writes it again as it was), `back` and the
owner's addition (`KpfBackedDeposit`).

**What is written.** The anchor again; the reserve under the anchor's id: the owner's key, a second key of nothing,
what it holds, four empty rows, a ledger of nothing (its 36..69 a push of 32 zero bytes since rebuild D: no floor of a
claim, no ask counted whole, no call brought back; before it, the root of option rows this form never had), its id (the hash of the opening's seed, the committee, the ten
terms, the max delay, a dispute period of nothing and the bond rate), holding what it holds and 1 KAS. Two reserves
face each other only where they share a committee, terms and periods (the id holds them; a take rebuilds it).

**Held byte for byte.** The moving part is compared whole with an empty reserve's: its owner chooses its key, what it
holds, its max delay and its bond rate, and nothing else. Before review A24C-2 what the reserve is owed (85..93) and five
push bytes were what the owner showed: a count below nothing wrote its claims off while it was still owed.

**Sizes and stack.** 771 bytes (802 before rebuild D); the most stack a run asked: 45 of 244.
