# Live run 38: W3 on a node, BTCUSDT and ETHUSDT (testnet-10, 10 December 2026)

The release build of `40e78a8` (the review line made main), a new library of its 56 scripts with a registry of 8
anchors, and the committee of run 37 (four members, each market its own process, all eight answering this library).
The markets BTCUSDT and ETHUSDT, each read at every grid time of 100 DAA (`tools/feed/quote.py --tick 100`). The
market's max delay is 100 DAA, the orders' dispute period 600 DAA. The founder's own keys on every side. The node was
quiet (100 sompi a gram in every bucket).

A run of the same steps on the scripts main held before the review line was adopted (`563c7b7`) passed too; its
library is not the pinned one any more, so only this run is recorded.

## The result

| docs/DESIGN-LAYOUT-W3.md | what ran | the result |
|---|---|---|
| 2, a STEP (183 bytes) | a long of 2 units entered 0.6 % above the feed, liquidated by the other side's key | leg 1 cut by 0.37067222 units, the least that leaves the side at its floor; the fee 0.0936242 KAS; the other side paid 1.14296018 KAS at the apply; the position goes on with 1.62932778 units |
| 3.1, a PART of several legs behind a reserve (249) | BTC and ETH each matched behind one reserve, merged into one position of 2 legs; leg 2 cut by 1 of its 2 units by the side in the position | applied by KpfBiApplyWithdrawLegsBehind: 17,013 bytes, relayed at the floor fee (0.034026 KAS) |
| 2 and STEP-LEGS, a step of several legs behind a reserve | BTC and ETH each matched behind reserve 2, the long in the position entered under water (about 4.0 % of margin against a line of 4.6 %), merged into 2 legs; stated by the reserve's key at a common grid time | leg 1 cut by 1.12511878 of its 2 units at 48.9903 KAS, the fee 0.27559953 KAS; applied by KpfBiApplyWithdrawLegsBehind (17,013 bytes, 0.034026 KAS); the statement 6,877 bytes |
| 4, a TICKET's part | a take-profit of the short side keeping 1 unit; executed by a key of neither side at a grid price past the level | the leg went on with 1 unit from 50.2296 KAS, the counter margins scaled to 2.53984001 KAS, both sides' tickets ended |

## What ran

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `library create --form bilateral --anchors 8` | the library, the registry, three `library copy` | 0.433725, 0.320423 | 6,041, 962 |
| `reserve open` (two, 40 KAS each) | KpfResOpenBilateral | 0.007838 | 2,268 |
| `order place` (in the position) | KpfOrderPlace | 0.005687 | 2,117 |
| `order match` (both in the position) | KpfOrderMatch | 0.00919 | 4,595 |
| `position liquidate` (a step) | KpfBiState | 0.011162 | 5,581 |
| `statement apply` (the step) | KpfStmtApply | 0.005613 | 2,693 |
| `order match` (one side behind), BTC and ETH | KpfOrderMatchBehind, KpfResTakeLeg | 0.023754, 0.023994 | 11,877, 11,997 |
| `position merge` (two markets into two legs) | KpfBiMergeBehind | 0.012402 | 6,201 |
| `position withdraw --cut 1 --leg 2` | KpfBiStateLegsBehind | 0.013522 | 6,761 |
| `statement apply --reserve` (the part) | KpfBiApplyWithdrawLegsBehind | 0.034026 | 17,013 |
| `position exit --take --take-keep 1` (the ticket) | KpfOfferPlaceBilateral | 0.078714 | 9,621 |
| `position exit --execute` (the ticket's part) | KpfBiState | 0.034879 | 6,184 |
| `statement apply` (the ticket's part) | KpfStmtApply | 0.00913 | 3,130 |

## What the run found

1. The apply of a mark of a side behind wants `--reserve`; without it the tool refuses before signing. The window is
   one grid step (100 DAA) after the dispute period: a second try landed in it, by hand. The loop applies at once.
2. `position exit --anchor` given an anchor another transaction had spent is refused at the node's read; the tool
   could choose a free anchor of the registry itself, as `order place --lib` does.
3. The stranger's execution landed 18 DAA before its max delay (a new grid time waited for, then 4.8 s to build and
   send). The known pitfall: a statement made by a process started at the grid time has under 10 s.
4. `library create` needs about 390 KAS on the funder, then three copies of 30 KAS each; it stopped after the
   registry for want of coins, and the copies were made by hand (`library copy --count 3`).

5. The step of two legs was refused twice by the tool as late (it took 9 s from the grid time; the chain had passed
   the max delay by 28 and 6 DAA), and landed at the third grid time. The same pitfall as 3; a loop that keeps its
   connection open is the way out.
   Built after the run (`4e8da0f`, `--next-grid FEED-LOG[,...]`: the node's connection and reads made first, then
   the next reading waited for): a step of position A stated this way was accepted 1.58 s after the reading of DAA
   645734400 appeared in the log, 85 DAA before its max delay.
6. Each match behind a reserve spends a copy of KpfResTakeLeg and writes a new one (output 4); the library's copies
   (outputs 30 and 59) were spent by the first matches, so later matches name the newest copy.

Not run here: a BIRTH's chained seed and the price BAND beyond what every order and match above already passed
through.
