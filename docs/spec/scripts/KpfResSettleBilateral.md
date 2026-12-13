# KpfResSettleBilateral

Design: `docs/DESIGN-MARK-LIVE.md`, 3.5, 3.9 and "As built, step 3: both sides behind"; `docs/DESIGN-PORTS-LIVE.md`,
"As built, parts on the 249 form (P2)"; `docs/DESIGN-LAYOUT-W3.md`, 4.1. Layouts: `docs/spec/forms.md`.

## What the script is, and its entries

`KpfResSettleBilateral` writes the receiving reserve of a mark (kind 2) on a position of 249 bytes whose both sides are
behind their own reserves. It runs beside `KpfBiApplyWithdrawBehind`, which spends the statement and the paying reserve
in the same transaction and holds this script's address. It decides by the state that script writes, never by an
output's value. Where the position's output is the one the mark names (flag 3), the mark was applied, and the reserve
has its side's gain: its held grows by the whole gain, its basis by its gain by the price (a fee moves its coins alone),
its row's entries by the leg's, and its floors go to the leg's new entry. It is not called, its side's gain is not below
nothing, and it holds what it owes and its floors after it. Otherwise the position was given back, and the reserve is
written again as it was. Where the reserve is called or would not hold its floors, the apply is refused, and the mark
is given back by anyone one grid step after it could first be applied (`KpfBiApplyWithdrawBehind.back`). Of a part (a
mark that cuts the leg by u units), the piece leaves this reserve as it leaves the paying one. Of a part through a
ticket of the side this reserve backs, the ticket's fee, the statement's amount, leaves it too: the apply pays it to
the stater.

**The entry `settle(who, ageb, slotLen, terms, leg, moving, t0, said, outs, bond, stater, maxDelay, held, j, rterms,
rows, gbook, rmoving, r)`.** Anyone, and nobody signs. `who` names the receiving reserve at its three places. `j` is the
input of the statement, which this script reads and does not name. `terms`, `leg` and `moving` are the position as the
statement binds it, its leg of 111 bytes, or of 129 with its holding fee and its clock. The reserve is shown by its
terms, rows, ledger and moving part, and `r` is the leg's row.

**The entry `release(l, k)`.** The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**What it reads and writes.** It reads a statement of kind 2 (`KpfBiStateBehind`), the position the statement's apply
writes, and a reserve of a bilateral registry. It writes the reserve.
