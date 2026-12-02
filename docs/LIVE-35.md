# Live run 35: bilateral positions, the step of the legs, under the new names (testnet-10, 3 December 2026)

The release build of `3a5a541` with the feature `bilateral`: the first run on a node after both batches of the
rename (every script under its new name, 36 entries of new dispatch tags), and the first of the step of the legs
(`DESIGN-STEP2-LEGS.md`): positions of the same two keys merged by nobody's signature, legs combined and set off,
statements on what came of them. The founder's own keys on every side. The feed read at each grid time of 100 DAA
beside it (`tools/feed/xag_kas.py --tick 100`); each statement is of the feed's last reading on the grid
(`--feed-log`). The market's max delay is 100 DAA, the orders' dispute period 600 DAA. The node was busy: its fee
estimate stood at 115 to 700 sompi a gram, and the tool pays 100 unless told (`--fee-rate`).

| | | accepted in | its transaction |
|---|---|---|---|
| `library create --form bilateral` | a library of 87 scripts under their new names, 8 KAS a copy (704 KAS), and a bilateral registry of eight anchors | 5.8 s (two transactions) | 8,042 bytes, storage mass 439,989 of a block's 500,000; the registry 962 bytes, storage mass 320,000 |
| `order place` twice, `order match` | long and short, 2 units, margin 6 KAS a side, tip 0.1; matched by a third key at 17.32 | 6.2 s, 4.4 s, 5.9 s | 2,028 and 2,268 bytes; the match 4,470 |
| the same again | a second position of the same two keys, 2 units at 17.36 | | |
| `position merge` | **the two positions made one by nobody's signature**: two legs side by side, margins 12 and 12, the counter margins summed | 18.8 s with the coin it sent itself first | 4,492 bytes |
| `leg net` | **the two legs of one direction combined**: one leg of 4 units at 17.34, the promised prices written again | 8.0 s | 5,410 bytes |
| orders the other way, `order match`, `position merge` | the first short key buys 1 unit at 17.38 from the first long key: a position with the sides the other way round, merged into the first ("A long 4 at 17.34; A short 1 at 17.38"; margins 18 and 18) | | 4,492 bytes |
| `leg net` | **the legs set off**: A long 3 at 17.34; the 0.04 KAS A gained on the unit that cancelled moved to its margin (18.04 and 17.96); the counter margins scaled from 4.337 to 2.601 | 2.9 s | 5,406 bytes |
| `position withdraw --leave 8` | side A states a withdrawal of 7.2888 KAS at the grid's price 17.3788 (the most it could: 15.2888); bond 3.592 KAS; A's side cooldown written | 3.7 s | 3,486 bytes |
| `statement apply` | after the dispute period: 7.2888 KAS to A, its bond back, the position goes on (A 10.8675, B 17.8437) | 4.0 s | 2,694 bytes |
| three times `order place --small`, `order match`; `position merge` twice | a position to be liquidated: three longs of 1.8 KAS of margin matched 3 % above the feed (17.90, 17.89, 17.89), merged to **one position of three legs**, A's margin 5.4 KAS against B's 18. The first merge, of two positions fresh from their matches, was taken at once | 4.4 s and 22.1 s | 4,372 and 4,492 bytes |
| `position liquidate` | **side B's key liquidates side A on the three legs as a whole**, one price of one grid time (17.3974): A is paid 1.9026 KAS, B 20.9755 and the fee of 0.5219; bond 1.08 KAS | 12.0 s (it waited for the next grid time: the last reading was 46 DAA old) | 3,752 bytes |
| `statement apply` | the liquidation applied after its dispute period, its bond back | 4.0 s | 2,752 bytes |
| `position close --side b` | side B closes the first position alone at 17.4004; bond 2.1735 KAS. **It landed 802 DAA after its time** (see below) | accepted in 5.8 s | 3,486 bytes |
| `statement void` | the close ended as void by a third key: the position again, B's side cooldown kept, **half the bond burned (1.0867 KAS) and half to whoever voided it** | 7.8 s | 1,953 bytes |
| `position close --side a --fee-rate 400` | side A closes the same position alone at 17.4163: it landed 45 DAA after its time | 3.9 s | 3,726 bytes, fee 0.0361 KAS |
| `statement apply` | A is paid 10.9802 KAS, B 17.7310, the bond back | 3.3 s | 2,659 bytes |
| orders in two markets, `position merge` | a pair of marked orders in the first market and a pair in a second (the same committee, another feed text: a market id made for this run), then **the two positions merged across markets** into one of two legs, margins 12 and 12 | 7.6 s | 4,492 bytes |
| `position close --both` | the position of two markets ended by both signatures, 12 KAS to each | 4.2 s | 1,593 bytes |

Every balance is as the statements said. Nothing was disputed.

Found on the way:

1. **A right statement lost its whole bond to the node's queue.** The tool pays 100 sompi a gram of compute
   mass; the node's estimate was 115 at the least. Side B's close of grid time 638,989,400 was accepted by the
   node 4.6 s later and was in a block at 638,990,202, 802 DAA after its time, against a max delay of 100. It
   could only be voided: its stater lost 2.17 KAS (half burned, half to whoever sent the void) and cannot state
   again on that position for a statement life twice over. With `--fee-rate 400` the same statement landed 45
   DAA after its time. **To do: every statement asks the node its fee estimate and pays for the time it has
   (refused, unless forced, where the estimate for that fee is past the max delay); the tool says what it
   pays.** The same holds for a dispute and an answer, whose times are the dispute period's.
2. **One copy of a script, one transaction waiting.** Of eight pairs of placements seconds apart, the second
   was refused three times ("an output another transaction spent", after the tool's three tries) and once
   landed only on its third try: the first
   placement's spend of the one copy of `KpfOrderPlace` was still waiting at the node. The same as live run 34's
   first note, now understood: on a busy node a copy is taken for as long as its last spender waits. More
   copies of the scripts every user reaches for (`KpfOrderPlace`, `KpfOrderMatch`, `KpfBiState`), or the tool
   chaining on the waiting transaction's output.
3. **The registry's transaction waited about five minutes.** Its storage mass is 320,000 (eight anchors of 1
   KAS) and its fee is of its compute mass (5,282): 1.65 sompi a gram of what a block counts. Orders were
   refused meanwhile ("no anchor at the node"). The library's own transaction, of 9.8 sompi a gram so counted,
   was in a block at once.
4. `position merge` and `leg net` on a position that carries a cooldown ask a coin that landed after it; the
   tool sends itself one and tries again, and on a busy node was refused twice before the coin was in a block
   ("no input landed at or after"). The merge across markets of two positions fresh from their matches asked
   such a coin too, where the merge of two fresh positions of one market did not: not understood, to be read.
5. `leg net --feed-log` was refused once because the feed's last reading was 12 s old (a reading comes every
   10 s and takes two or three to arrive): a netting needs no price, and the flag was left off.
6. The tool's line of a position of several markets does not say which market a leg is of.
7. `market check` still speaks of "a claim" and "a pair" (the wording of the earlier families).

Not run: a statement DISPUTED and a price point answered with the committee's citation (no committee was run:
live run 34's library is gone with the rename, and the members' epoch was not rolled); a merge or a net signed
by one side alone after the other stated (T32-2's correction); a liquidation of one leg alone; the loop
(`executor run --jobs merge,net`); a hand-over.
