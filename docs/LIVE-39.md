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

## A lie on a token position, disputed

Three times side A closed a new token position (2 units, 10 tokens) at 1.1 times the feed's reading, sent by
`--next-grid` on a log of the lie, while side B's own loop (`executor run --jobs keep,watch --listen`) watched and the
committee's four members ran on both libraries. Each lie was accepted within 0.6 s of its reading.

| try | build | the loop | the members | the end |
|---|---|---|---|---|
| 1 | `a864db7` | WRONG, disputed point 2 | posted nothing | lapsed: the token position again, both bonds back |
| 2 | `32ce881` | the same | all four posted the price of the time | lapsed: the loop read no posts of a token statement |
| 3 | `4f2def8`, the loop given `--committee` | the same; read the four posts, wrote the price note | as 2 | answered WRONG: the token position again, half the stater's bond to the funder |

| transaction | fee (KAS) | bytes |
|---|---|---|
| the dispute (KpfStmtDisputePoint) | 0.008354 | 4,177 |
| the lapse | 0.019889, 0.019843 | 3,900 |
| the price note from the posts (KpfPriceWrite) | 0.013435 | 6,565 |
| the answer (KpfBiAnswerPriceToken) | 0.030457 | 8,666 |

What the tries found:

1. The members followed the committee only 64 epochs past their file, and it was 182 past: each round read every block
   of the log, about 27 minutes, longer than the log keeps, so the dispute was never seen. Their rolls failed on coins
   under 1 KAS. Fixed in `32ce881`: the roll is searched to the present, a round reads at most the newest 100 blocks,
   and a roll takes up to 16 coins.
2. The loop's reading of the posts took the disputes of futures positions only. Fixed in `4f2def8`: a token
   statement's disputed price, a leg's or the token's own, is read from the posts too.
3. A reorganization took the statement out and put it back after the loop's dispute had spent it. The loop read it as
   live again, tried a second dispute (refused as late) and after its answer kept saying that the statement's spender
   is not read. Fixed in `13ef862`: a statement read again is followed to its dispute in the same round. A fourth lie
   on the restored position, on that build, was disputed, its note written from the posts and answered WRONG, with no
   alarm after (no reorganization came that time; the tests carry it).
4. With no log of the token's market (`--feed-log` of it), the loop says each round that the token's leg is not
   judged. Here the token's price was given by hand (0.5 KAS), so the alarm was right.

## T0: the token's price from a book, and a lie on it

The position's token has no book, so testnet-10's KOB book of TUSD stood in: `tools/feed/kob_token.py --depth 1000
--scale 1000000 --tick 100` (0.01 TUSD a unit of the leg's scale, under the cap of 0.5 KAS). The four members ran
`member run --token-market` on the token's market, side B's loop took `--feed-log TOKEN-MARKET=` that log, and side A
closed with `--next-grid` and `--token-feed` of a log at 1.5 times the token's.

| step | what happened |
|---|---|
| the log | about 0.41 KAS a unit where the bids reach 1,000 KAS; readings of 0 where they do not (394 KAS of bids at times), which drew the ten-minute average down to about 0.21 |
| the members | signed the token's market at every grid time, about 0.41 KAS at first |
| the lie | the token stated at 0.5 KAS (1.5 times 0.3777, held to the cap), accepted 0.51 s after the reading of DAA 646451300 |
| the loop | WRONG at the token's row (point 4) from its log; disputed; read the four posts; wrote the note (0.37765965 KAS); answered WRONG: the token position again, half the stater's bond to the funder |

| transaction | fee (KAS) | bytes |
|---|---|---|
| the dispute | 0.008354 | 4,177 |
| the price note (KpfPriceWrite) | 0.013433 | 6,563 |
| the answer | 0.029413 | 8,634 |

An earlier lie on the token's price stood: the loop ran a build without the token's duties (the run's script took the
binary of the run's old settings) and read past it. Given its file afterwards, the right build judged it WRONG from the
log but neither disputed it (past its last time) nor applied it (a statement judged wrong is not the loop's to apply);
side A applied it and its note paid the 10 units back.

## The loop's last token duties: a void, a liquidation, a shield

The build of `d5a920d` (the loop's shield, void and liquidation of a token position), then `9da04ca`. Side B's loop
ran `--jobs keep,watch,liquidate` with both logs, the members as before.

| duty | what ran | the end |
|---|---|---|
| a late statement voided | side A's close of a grid time built offline and sent after its time and max delay (the command refuses to send one late), landed 557 DAA after its time | the loop voided it in its next round: the token position again, side A's bond cut |
| a liquidation by the loop | a new position, the long entered 10 % above the feed, 10 units in side A's margin; the loop given side B's `--key` | at the grid time 646558500, sent 56 DAA after it and landed 72 after: side A owed 3.67 KAS beyond its coins; applied by the loop after the dispute period, and its note paid by the loop: 10 units to side B |
| a shield | side A's lie at the token's cap, and a dispute of its own end (point 0, right) by side A or by another key | not seen on the node: the loop disputed the lie 8.5 s after it landed, before a shield sent by the command line (about 20 s) could; where the loop started after the shield it answered point 0 RIGHT at once, and its dispute of point 4, chained on it, came after the last time to dispute (the loop started 36 s after the shield) |

| transaction | fee (KAS) | bytes |
|---|---|---|
| the void (KpfStmtVoid), the other side's statement | 0.016558, 0.01652 | 2,949 |
| the void of the loop's own statement | 0.005898 | 2,949 |
| the liquidation (KpfBiStateToken) | 0.01046, 0.0107 | 5,230, 5,350 |
| its application, its note paid | 0.005613, 0.01134 | 2,693, 5,670 |
| the answer of the shield (point 0 RIGHT) | 0.051629 | 7,713 |

What the duties found:

1. `executor run --keys` names whose positions are watched; the loop signs with `--key`. With job liquidate and no
   `--key`, it liquidated nothing and said nothing. Fixed in `9da04ca`: refused at the start.
2. The loop's first liquidation was priced 15 DAA before its time and max delay (the loop's first round took 9.6 s)
   and landed 7 DAA after it: the loop voided its own statement in the next round (side B's 0.1 KAS and part of its
   bond). Fixed in `9da04ca`: no statement is sent with under 30 DAA left; it is stated at the next grid time.
3. A round after a liquidation was sent, the loop tried it again and said that the position is not at the node (its
   spender not read yet). It is the next round's to see; the alarm is harmless.
4. The shield's case on the node needs a lie and its shield landing within about 8 s of each other; the tests carry
   it (`the_loop_counters_a_shield_of_a_wrong_token_statement`).
5. A fifth lie (the token at the cap, 0.5 KAS) was disputed and answered WRONG from three of the four members' posts
   (0.31076743 KAS): dispute 0.008354, note 0.013126 (6,563 bytes), answer 0.028711 (8,602 bytes).
