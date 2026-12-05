# KpfResWithdrawBilateral

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 9.4 item 10, 9.6, "Corrections of review T39", "The holding fee" and "The
call, written again". Layouts: `docs/spec/forms.md` ("A reserve of a bilateral registry").

**The withdrawal.** The owner signs; at once, by no statement (a reserve of this form takes none). The reserve's dispute
period is nothing, it owes nothing, is not called, and what claims owe it (bytes 84..93) is nothing or below (review T41-5); `amount` above
nothing goes to the owner's key, and the reserve keeps `basis + sum over rows of worth(short units, the row's limit)`:
each leg alone at its other side's most (a leg it is long, its entry; a leg it is short, its worth at the limit less its
entry) and thirty days of every fee it pays. No gain of the reserve is counted and no leg's loss is set against another's
gain (review T39: what a counterparty can truly pay is each leg's other side's margin, which no row holds). The sum,
not the greatest, is right: each leg's worst can be paid in turn. Each market's row is counted at its own limit. On a
market whose limit is the price cap, a reserve with a short leg open withdraws nothing in practice: its owner closes
its legs first.

**The write-off.** `forgo`: the owner writes off what claims owe its reserve, which otherwise keeps it from
withdrawing for good where the debtor never pays in full. What a reserve is owed is counted as nothing by the
withdrawal either way, so neither the block nor its write-off holds or frees a coin of anyone else; a share paid after a
write-off still comes in.

**Brought back.** `back`: anyone, signing nothing, writes a called reserve not called where no share of its call was
paid and nothing written off (10..18 and 28..36 of its ledger nothing) and it holds at least what its claims ask. Its
claims stay, each paid whole by the payer: a reserve not called holds what it owes.

**Sizes and stack.** 2,326 bytes (1,854 before `back`); 50 of 244 (`back` below 50, `forgo` 29).
