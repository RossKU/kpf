# KpfBiStateNoPrice, KpfBiStateNoPriceBehind, KpfBiStateNoPriceOptionBehind, KpfBiAnswerNoPrice

Design: `docs/DESIGN-SILENCE.md` (3.1 to 3.5, the review S1 to S9, "As built", decisions 146 to 180). Layouts:
`docs/spec/forms.md` ("A statement of no price (kind 6)").

## What the scripts are, and their entries

A side states, with a bond, that no price of one leg's market came since its time t0: a statement of kind 6. Unanswered
for Q (the terms' fallback period, a day at the least), anyone applies its fallback close with `KpfStmtApply` as built:
the family's close at every leg's entry with no fee of a liquidation, each holding fee to t0 + Q, each option unwound
(its premium back to its holder less what the holder's marks took of it, not below nothing). A price of the leg's
committee and market at a time at or after t0 ends it before. Nothing of it is disputed: the state script computes
its outputs, so no point is left that a dispute could judge.

- **`KpfBiStateNoPrice.state(who, ageb, slotLen, moving(183), fam, base, terms(90), legs, mask, t0, said, stater, s)`**:
  a position of both margins, futures (fam 0, fee legs of 129 bytes), a token leg (fam 1, the last leg of 144 bytes) or
  options (fam 2, option legs of 138 bytes, its bond counting `base`).
- **`KpfBiStateNoPriceBehind.state(who, ageb, slotLen, moving(249), fam, terms(90), legs, mask, t0, said, stater, s)`**:
  a position of 249 bytes of futures: one leg (fam 0), several (fam 3, the mark of several legs last in the fixed
  part), fee legs, A behind, B behind or both; or a token leg of the side in the position, the other behind (fam 1).
- **`KpfBiStateNoPriceOptionBehind.state(who, ageb, slotLen, moving(249), base, terms(90), leg(138), t0, said, stater,
  s)`**: one option leg, the holder behind (O3a, A) or the writer behind (O3b, B).
- **`KpfBiAnswerNoPrice.answer(who, ageb, slotLen, position, t0, said, outs, bond, stater, period, maxDelay, held, rkey,
  dday, dp, dspread, dlo, dhi)`**: anyone; the statement opened by its hash (kind 6 fixed), the price at place 1 of
  `who`.

## The rules, and why

- **Who and when.** The side's own key (of a side behind, its reserve's owner's), at a grid time t0 at or after its side
  cooldown, the lock time at or after t0. A stranger, a ticket or a delegate states none (decision 147): a silence
  turned into a hold by anyone would be a hold of every priced exit.
- **What is named.** One leg k, folded with every leg to the root, so a market that is no leg of the position is named
  by nobody (the review's place 3). The day asked is leg k's D where it is an option ended at t0; every other option
  ended at t0 is of that day (S2), so an ended option whose day note stands is never unwound by a silence of another
  market: it is dropped at its note first.
- **What it pays.** The family's end at the entries: on 183 bytes A's margin and G within the pot, B the rest, a due
  below a payment to the other side, the vault note of a token leg paying every unit back; on 249 bytes the note of the
  side behind, as the family's close writes it at a price where nothing moved but the fees and the premiums (its
  payers apply it as a close's note: the legs leave the reserve at their entries). The tests hold every family's
  outputs to its own close at the entries (an option's at K + x, a fee's at t0 + Q).
- **The bond.** The family's statement bond: twice the greatest of the lesser margin, the counter margin asked of the
  stater, an option's base and, on the 249 form, what the note asks of a reserve not the stater's own (decision 165), at
  the bond rate, 0.2 KAS at the least; a token's fifth of its worth at its cap beside it.
- **Q in the period's place.** `KpfStmtApply` waits the period its change binds; the stater's cooldown and the void's
  late window count the position's own dispute period (decision 156), so a statement of no price is never a longer
  hold of the side's next statement than any other.
- **The answer** (review S1). Any price of the leg's committee and market at a time at or after t0 ends it. A time
  within `P_PRICE` (1,800 DAA) of t0 shows the committee spoke at S: the statement was false, half its bond to whoever
  answers and the rest to the other side. A later time, or D's day note answering "no day note of D", shows only that
  the silence ended: 0.1 KAS to whoever answers and the rest back to the stater, so an honest stater is not charged
  for the committee's outage. A citation is read as the price answers read one (its head, the library's id), but for
  its time, at or after t0 in place of equal to it; its band and spread are not read: that the quorum signed is all
  the answer asks.

## What it does not protect

`docs/DESIGN-SILENCE.md` 6.6: a third of the weight that stops signing moves the move since the last strike (K6),
which the honest side bounds by marking; a silence shorter than Q holds every priced exit as before; nobody watching
for a day lets a false statement stand.
