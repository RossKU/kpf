# KpfResVoidWithdrawByOpenLeg

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

## The withdrawal and its dispute

A withdrawal (kind 5 of KpfStmtState) is stated on a reserve by its owner: 40 bytes, an amount and a price a row. It is
within the rule when the stater is the reserve's owner, the amount is above zero, each row that has a market has a
price above zero and within the market's limit, the reserve is not called, the amount is of coins it holds, and
its equity then (what it holds, and what its net units are worth at those prices, less what its legs were
entered at) is at least its requirement at its upper level: the maintenance rate of the worth of every row's net
units, counted the tolerance more, and the rate on the gross at its upper level of the worth of every row's gross
units (half the maintenance rate less three times the tolerance; at its upper level the larger of that and the
tolerance, and half of that and the lower rate on the net together: docs 17.8f). A dispute names one point:
  point 0        the end: the rule above, and the outputs (the reserve holding the amount less, the amount to its
                 owner): KpfResAnswerWithdraw computes it over the four rows
  point r, 1..4  the price of row r is within the tolerance of the committee's (KpfResAnswerPrice, one citation; a
                 row with no market, and a point beyond the fourth, are answered right)
And whatever was disputed or not: a ledger note to the reserve that landed before the statement and is not applied ends it
(KpfResVoidWithdrawByNote): what the reserve holds and what its rows say is not what it will, once the note is applied.

## What is shown

KpfResVoidWithdrawByOpenLeg: anyone ends a stated withdrawal (disputed at a point or not) by an entry of its reserve that ended and
is not undone (docs 14.4): the ledger the withdrawal was stated on has a leg that did not enter. Shown, under the
reserve's id, at places 1 and 2 of `who`, and written again as it is: a marked position (form 0), or a ledger note that a
leg did not enter (3), whenever it landed. (An entry that stands or is disputed is not shown: written again it
would land again, late: review 51, F82. The entry wrote the reserve's time instead, and no withdrawal is stated before
it is settled or ended.) The reserve again; the stater's bond is lost, half to whoever shows it, half in this
script's copy; a disputer has its bond back.
  void(who, ageb, slotLen, fixed, moving, t0, arg, outs, bond, stater, disputePeriod, maxDelay, held, disputed, dkey, point,
      form, eterms, eroot, emoving, eleg, ekey, rkey)                                              anyone.
  What is shown is opened: the marked position's terms, the chain before its last leg and that leg (form 0), or
  the leg of the ledger note (form 3; the others are then not read). An object nobody opens would be undone or applied
  by nothing, and would end every withdrawal: review 54, F87.
