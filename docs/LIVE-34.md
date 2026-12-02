# Live run 34: the account of two, step 2 (testnet-10, 2 December 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

The release build of `ce5fe35` with the feature `two`, after review T29 and its second round. The first run on
a node of statements on an account between two users who each post margin, and of a hand-over of a side
(`DESIGN-BILATERAL-STEP2.md`). The founder's own keys on every side. Nothing of the default library was used
or changed. The feed read by ticks of 20 DAA beside it (`tools/feed/xag_kas.py --tick 20`); each statement is
of the feed's last tick (`--tick-log`).

| | | accepted in | its transaction |
|---|---|---|---|
| `two-lib --script-value 7` | a library of 85 scripts (the 75 and the ten of two), 7 KAS a copy, and a registry of two of eight anchors | 3.1 s (two transactions) | 7,748 bytes, storage mass 491,536 of a block's 500,000 |
| `two-order` twice | long and short, 2 units, margin 6 KAS, tip 0.1, a dispute period of 50 DAA | 4.5 s and 4.0 s | 2,136 and 2,016 bytes |
| `two-match` | by a third key at the long's limit: A long 2 units at 16.35 KAS, margins 6 and 6, cushions 1.635 each | 3.4 s | 4,404 bytes |
| `two-take` | side A states a gain of 0.5 KAS taken at the tick's price (16.3336; the most it could take there: 4.17); bond 1.2 KAS (twice the lesser margin at 10 %); A's time written | 5.0 s | 3,519 bytes, fee 0.0070 KAS |
| `two-dispute --point 0` | side B's key disputes the end, posting 1.2 KAS | 4.2 s | 3,659 bytes |
| `two-answer` | the stater answers by `KpfTStepEnd2`: RIGHT; the statement stands again, a quarter of the disputer's bond the claimer's | 5.2 s | 3,583 bytes, storage mass 69,576 |
| `two-settle` | a third key applies it: the account goes on (A 5.4672, B 6.0328), 0.5 KAS to A, its bond back | 3.5 s | 2,696 bytes |
| `two-pass --partial`, `two-cosign --price 1` | side B handed to a newcomer: the newcomer funds, signs first and pays the one that leaves 1 KAS in the same transaction; the one that leaves checks the price, signs last and lands it; the one that stays is not asked | 9.1 s, both commands | 2,281 bytes, fee 0.0098 KAS |
| `two-leave` | side A closes the account alone at the tick's price (16.3426): 5.4851 KAS to A, 6.0149 to the newcomer; bond 1.0934 KAS | 5.0 s | 3,879 bytes |
| `two-settle` | a third key applies it after 50 DAA: both paid, the bond back | 3.8 s | 2,657 bytes |
| `two-order` twice, `two-match --price` | a second account made to be stepped: a long of 1.8 KAS of margin (`--small`) and a short of 6, matched by a third key at the long's limit, 3 % above the feed (16.87 against 16.34): the long stands 3.1 % under its entry at once | 3.9 s, 5.7 s, 3.8 s | |
| `two-liq` | **side B's key steps side A** at the tick's price (16.3422): A is paid 0.5809 KAS, B 7.0556 and the fee of 0.1634 (the stepper's); bond 0.36 KAS; B's time written | 4.3 s | 3,560 bytes |
| `two-settle` | a third key applies it after 50 DAA: the account ends, each paid as stated, the bond back | 3.3 s | 2,750 bytes, storage mass 110,176 |

Every balance is as the statements said (the newcomer holds its 3.34 KAS less the price of 1 and fees, and
the 6.0149 of the side it took).

Found on the way:
- **A placement waited more than a minute at the node** before it was in a block (the second of two
  placements four seconds apart, the second spending the first's copy of `KpfTPlace2`). The match and the
  placement's own repeats were refused meanwhile ("not at the node"; "an output another transaction spent").
  Not understood: live run 33's placements at the same spacing landed at once.
- A library of 85 at 8 KAS a copy is 680 KAS; at 7 KAS a copy its genesis is at 98 % of a block's storage
  mass. A library of more scripts is made in two transactions or at more coins a copy.

Not run: a step DISPUTED (the one above was applied with nobody against it); a price point answered with the committee's citation; a statement ended late, a point
lapsed, a dispute dismissed; `two-watch`; anything of T29-8 (additions against a hand-over).
