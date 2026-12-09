# KpfBiApplyWithdrawLegsBehind

Design: `docs/DESIGN-LAYOUT-W3.md`, 3.3, 3.4 and "As built, build LEGS". Layouts: `docs/spec/forms.md` ("A position with
a switch a side", "A mark of several legs"). The apply of one leg is `KpfBiApplyWithdrawBehind` (`docs/DESIGN-MARK-LIVE.md`,
its "As built" sections; `docs/DESIGN-LAYOUT-W3.md`, "As built, build L").

`KpfBiApplyWithdrawBehind` of a position of 249 bytes of two to four legs, one side behind its reserve (cells a and b).
Its statement is `KpfBiStateLegsBehind` of kind 2 (a mark, a part, or a ticket's part), whose one output is flag 3, the
position after computed from the last row; or kind 3 with a cut, a step (build STEP-LEGS: its amount the fee, paid to
the stater with its bond; the side's loss into the reserve; the stater's time given back as of one leg). It is applied
with the reserve
behind in one transaction, or the position is given back. Both sides behind of several legs is not built: its apply
would show two reserves and weigh near a block's transient mass (section 3.3).

**What it is shown.** `who` names the statement (place 0) and the reserve (places 1 and 2, the same input). The position
as the statement binds it is shown by its terms, its legs and its moving part: `legs` are its legs as its fixed part
folds them, leg i of 129 bytes (its holding fee and its clock) where bit i of `mask` is set and of 111 otherwise; their
chain is the root, and the fixed part closes the terms, the root and the mark of several legs (`i9(34)`), so that the
statement that stood (`stood`, as the one-leg apply) is of this position. The count says the legs: two to four, a row
of `said` a leg. The reserve is shown by its terms, rows, ledger and moving part; it is the side behind's, of a bilateral
registry (its dispute period nothing, its second key nothing), under the position's id; the id has these two inputs and
two outputs. `r` says each leg's row, two bits a leg from the first.

**One leg a row.** Each leg is a futures leg in its own row of the reserve: the row's market, committee, scale and limit
are the leg's, its last three numbers of a row key nothing (no option row is taken for a futures leg), and no two legs
name one row (`used` holds a bit a row). So two legs of one market are refused (the tool nets them first), and each
row's price is its own market's by construction.

**The fold.** For each leg, at its row's price `e2` (row i's first number):
- its notional at its entry and at `e2`, rounded down (`we`, `wp`); A's gain by the price (`wp - we`, the other way
  where A is short), and, of a fee leg, the fee counted in whole ticks from its clock to `t0` (a thousand days at the
  most, rounded up), its clock moved by them;
- its second chain: the leg at `e2`, the cut leg with `n - u` units, a fee leg's tail moved;
- the floors' part of its entry out (rounded down) and of its new entry in (rounded up), at the reserve's maintenance
  (5 % at the least); thirty days of its fee (`bd`);
- its row's entries moved by `wp - we`, not below nothing; and, for the test, its row without the leg: gross less its
  size, entries less `we` (not below nothing), units less the reserve's in the leg, nothing where what is left is on the
  other side.
The last row must state A's whole gain over the legs and their second chain; otherwise the mark is given back.

**The cut.** `said`'s 100..108 names leg k and 108..116 the units u. A cut naming no leg, or of u not 1 to the leg's size
less one, gives the mark back. Applied, the piece (u units at leg k's price) leaves leg k's row as a payer takes a leg
out: its units and gross lose u, its entries the piece's notional (rounded down, not below nothing), the ledger's gross
u, the basis the piece's notional (a long's rounded down, a short's up) and thirty days of its fee where this reserve pays
it; the piece's floor leaves the floors.

**Whole.** The reserve is not called, and after the mark it holds what it owes and its floors: `F` less the floors' part
of the old entries (not below nothing), plus that of the new ones, less the piece's floor (not below nothing). Where it
pays (its side's whole gain `gq` below nothing) it holds free the same move for every other row it keeps: `x`, each row
without the legs (a leg's own row as above, every row no leg took as it is) its net's part of what its legs were entered
at, rounded up (above 3,000,000,000 units counted in a larger unit), must be covered at `G / ws`, `ws` the legs'
notional at their entries and `G` the reserve's loss by the prices, or beyond the legs' floors (their rate of the entries
`fd` and the fees' bounds `bd`) its whole loss less the lesser of the two where that is more; `x G / ws` rounded down,
both counted in a larger unit above 3,000,000,000, against what it holds free. One move for the whole position is
asked of the other rows, as the payer of several legs (`KpfResApplyLeftManyBilateral`) asks the note's whole ask over
the legs' notional: no price is said for a whole reserve.

**The outputs.** Applied: the position as the mark names it (flag 3, its value at least the entry's); the reserve with
its held moved by its whole gain, its basis by its gain by the prices (and the piece), its rows and its floors as above,
its value moved by the whole gain; the stater paid its amount and its bond at the last output (four a place of the
statement); a part of the side behind pays the side in the position, at the one before, the statement's second entry.
Given back: the position as the statement binds it, the time the statement wrote (`t0`, twice the max delay and two
dispute periods, and one) written again at either side that holds it as `t0`, the max delay, a dispute period and one,
made odd (a stranger wrote none, and none is written); the reserve written again as it was; the bond to the stater.

**`back`.** One grid step after the statement could first be applied, anyone gives the position back, whatever the
reserve holds and with no reserve shown, paid `ENDER_PAY` (0.1 KAS) of the stater's bond, the stater the rest.

**Sizes and stack** (build LEGS, measured). 14,611 bytes (the paper's trial 12,786); its deepest stack 195 of 244, by
the compiler's own analysis of every path (the entry padded with unused `int` arguments until refused) and at the
engine over `layout_legs.rs`'s paths (the deepest a mark given back after the reserve's test fails; 190 where it is
applied). The heaviest transaction: an apply of four legs with one reserve, a
part by the side behind paying the side in the position, 18,146 bytes, compute mass 22,736, transient mass 72,584 of
a standard transaction's 100,000; a plain mark's apply of four legs 18,052 bytes and 72,208.
