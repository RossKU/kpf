# Live run 40: T2, tokens as margin on the 249 form, BTCUSDT (testnet-10, 12 December 2026)

The release build of `6fce67b` (T2: a token position of a side in the position facing a side behind its reserve), a
new library of its 64 scripts and a registry of 8 anchors. Side A (`live30-b1`) in the position holds the tokens; side
B is P2's reserve of 40 KAS. The reserve side's loop (`executor run --keys P2 --key P2 --jobs keep,watch,liquidate`)
held the market's log and the token's (`tools/feed/kob_token.py`, testnet-10's TUSD book standing in, as in run 39 T0);
the committee's four members signed the token's market on both libraries.

## The result

| what ran | the end |
|---|---|
| a token position of the 249 form: a long of 2 units in the position, the short behind P2's reserve, 10 units of the token in side A's margin (cap 0.5 KAS, haircut 3,000 bp) | `position deposit-token` signed by side A's key and the reserve owner's; no reserve spent |
| side A's lie: a close with the token stated at the cap (0.5 KAS, the log 0.41) | the loop judged it WRONG at the token's row (point 4) and disputed it within the round |
| the first lie | lapsed: no member posted (they ran with the old library alone, so they did not see a dispute in the new one): the token position again, both bonds back |
| the second lie, the members given both libraries (`member run --lib OLD --lib NEW`) | three of four posted 0.41463614 KAS; the loop wrote the note and answered WRONG: the token position again, half the stater's bond to the funder |
| a position entered 10 % above the feed, no tokens yet | the reserve side's loop liquidated it as a plain 249 position at the next grid time, before the tokens could go in, and applied its note to the reserve |
| the same again, the loop stopped while the tokens went in | the loop liquidated the token position at a grid time (one try held back with 13 DAA left, the next sent with 45), applied it after the dispute period, applied the reserve's note (`reserve apply-note`, 6.5753 KAS into the reserve) and paid the vault note: 10 units to the reserve owner's key |

## What ran

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `library create --form bilateral --anchors 8` | the library (64 scripts), the registry, three copies | 0.417066, 0.32; 0.012846, 0.012938, 0.020266 | 6,977, 962; 6,423, 6,469, 10,133 |
| `reserve open --held 40` | KpfResOpenBilateral | 0.007838 | 2,268 |
| `order place --reserve` (behind), `order place` (in the position) | KpfOrderPlace | 0.006973, 0.005687 | 2,403, 2,117 |
| `order match --reserve --take` | KpfOrderMatchBehind, KpfResTakeLeg | 0.023754 | 11,877 |
| `position deposit-token` (249) | KpfBiDepositTokenBehind | 0.015174 | 6,964 |
| `position close --token-price 0.5 --next-grid` | KpfBiStateTokenBehind | 0.010168 | 5,084 |
| the dispute, the lapse | KpfStmtDisputePoint, the lapse | 0.009293, 0.023204 | 4,177, 3,900 |
| the price note, the answer | KpfPriceWrite, KpfBiAnswerPriceToken | 0.013126, 0.034361 | 6,563, 8,732 |
| the loop's liquidation | KpfBiStateTokenBehind | 0.009886 | 4,919 |
| its application, the reserve's note, the vault note | KpfStmtApply, `reserve apply-note`, KpfBiPayVaultNote | 0.005658, 0.013546, 0.01134 | 2,728, 6,773, 5,670 |
| the plain 249 liquidation, its application | KpfBiStateBehind, KpfStmtApply | 0.013212, 0.005198 | 6,606, 2,599 |

## What the run found

1. The members answer only disputes in the libraries they are given. A market whose positions live in two libraries
   needs its members on both (`--lib` twice); with one, a dispute in the other lapses.
2. A note into a watched key's own reserve was applied by the loop but not watched, so its spender was never read and
   the loop tried it again every round (44 times, each refused by the node as spending a spent output). Fixed in
   `eadc74e`: such a note is watched; and where a note is refused as spent and the node no longer lists it (a note
   spent before a restarted loop began reading the chain), it is put away in `spent/`.
3. The rule of run 39 held: the loop's liquidation was not sent with 13 DAA left, and went at the next grid time.
4. A position opened under water is liquidated as soon as it stands, before tokens can be added in a second
   transaction: a token position meant to stand on its tokens is matched and deposited where it already stands.
5. Not run here: a stranger's close of a token position facing a called reserve (`--reserve`, the engine's tests
   carry it), the shield on the 249 form (run 39, finding 4).
