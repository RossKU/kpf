# Live run 39: T1, tokens as margin on a node, BTCUSDT (testnet-10, 11 December 2026)

The release build of `4e8da0f` (T1, the tokens a run takes, and `--next-grid`), a new library of its 61 scripts with
a registry of 8 anchors. The market BTCUSDT read at every grid time of 100 DAA (`tools/feed/quote.py --tick 100`),
its max delay 100 DAA, the orders' dispute period 600 DAA. The founder's own keys on both sides. The node was quiet
(100 sompi a gram in every bucket).

## The result

| docs/DESIGN-TOKEN-LIVE.md | what ran | the result |
|---|---|---|
| a token leg on the 183 form | a long of 2 units entered at 50.1883 KAS, about 6 % above the feed; 100 units of KOB's reference KCC-20 put into side A's margin, the cap 0.5 KAS a unit, the haircut 3,000 bp | they count 35 KAS in side A's standing; a vault owns them; the statement's stake 7 KAS more |
| coins first, the rest in tokens | side A's own close at a grid time, the token's price stated 0.5 KAS | side A owed 0.6231 KAS beyond its coins: side B paid 10.0778 KAS in coins (both margins), and a vault note of 2 units to side B, 98 back to side A |
| the note paid later | `statement apply` after the dispute period, then `vault pay` by any key | the vault paid 2 units to side B and 98 to side A, and ended |
| a token position liquidated whole | a second long of 2 units at 50.155 KAS with 2 units of the token (0.7 KAS at the cap); side B's key liquidated side A with `--next-grid`, the reading of DAA 646159800 read 0 DAA after it | side A owed 1.126505 KAS beyond its coins (the fee 0.473105 KAS among it): side B paid 10.0712 KAS in coins and both units by the note; the 0.126505 KAS the units do not cover is side B's loss; applied and the note paid as above |

## What ran

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `library create --form bilateral --anchors 8` | the library (61 scripts, 71 outputs), the registry | 0.399931, 0.32 | 6,716, 962 |
| the same, the exit's copies | three `library copy` | 0.012846, 0.012938, 0.020266 | 6,423, 6,469, 10,133 |
| `order place` (long, short) | KpfOrderPlace | 0.007927, 0.005687 | 2,357, 2,117 |
| `order match` | KpfOrderMatch | 0.010355 | 4,955 |
| `token create --amount 1000` | KCC20Ref 3/3, its whole supply | 0.004442 | 712 |
| `position deposit-token --amount 100` | KpfBiDepositToken | 0.013791 | 6,681 |
| `position close --token-price 0.5` | KpfBiStateToken | 0.01046 | 5,230 |
| `statement apply` | KpfStmtApply | 0.005613 | 2,693 |
| `vault pay` | KpfBiPayVaultNote | 0.011726 | 5,863 |
| `position liquidate --token-price 0.5 --next-grid` | KpfBiStateToken | 0.01046 | 5,230 |
| `statement apply`, `vault pay` (the liquidation) | KpfStmtApply, KpfBiPayVaultNote | 0.005613, 0.01134 | 2,693, 5,670 |

## What the run found

1. The debt beyond the coins is paid in whole units, rounded up for the side owed: 0.6231 KAS at 0.5 KAS a unit is
   1.2462 units, and the note paid 2.
2. `library create` of 61 scripts and its copies took about 560 KAS from the funder (run 38's 56 scripts: about 390,
   then 90 for the copies).
3. `position deposit-token` writes two holdings, `-out3-tokens.json` (the vault's) and `-out4-tokens.json` (the token
   side's rest); `vault pay --tokens` wants the first. A script that takes the newest file can take the wrong one.

Not run here: a dispute of the token's price (the committee's members answered the library of run 38, not this one,
and no one disputed); the token's price read from a market rather than given by
hand (`--token-price`, T0).
