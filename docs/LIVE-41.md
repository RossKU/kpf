# Live run 41: T3 on a node, a token position's withdrawal, its token leg leaving, a hand-over (testnet-10, 12 December 2026)

The release build of `15b31b0` (T3.1 and T3.3 of docs/DESIGN-TOKEN-LIVE.md, and O0 of docs/DESIGN-OPTIONS.md), a
new library of its 67 scripts. A token position of both margins (183): a long of 2 units by side A (`live30-b1`), the
short by side B (`live30-b2`), 6 % margins, 10 units of the token in side A's margin (cap 0.5 KAS, haircut 3,000 bp).
Side B's loop (`executor run --keys B --key B --jobs keep,watch,liquidate`) held the market's log and the token's.

## The result

| what ran | the end |
|---|---|
| side B's withdrawal of 0.5 KAS (`position withdraw --side b --amount 0.5 --next-grid LOG --token-feed LOG`) | accepted 0.52 s after the reading; the most it could take was 0.8276 KAS, its floor in coins and no token counted; side B's loop applied it after the dispute period (its own): 0.5 KAS paid, the position going on with every leg entered again at the price |
| side A's token leg leaving (`--token-out`) | accepted 1.34 s after the reading; side A took out the 0.232637 KAS above its floor; side B's loop judged it and applied it after the period (the other side's: one left unapplied freezes the position); the position went on unmarked, one leg, and the loop paid the vault note: all 10 units back to side A's key |
| a hand-over of side B to P1 (`position hand-over --side b --to P1`), on a second token position | the newcomer faces side A's 10 tokens as the leaver did, in one transaction signed by both keys |

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `library create` (67 scripts), the registry, three copies | | 0.434266, 0.32; 0.012846, 0.012938, 0.020266 | 6,878, 962; 6,423, 6,469, 10,133 |
| `position deposit-token` | KpfBiDepositToken | 0.013027 | 6,487 |
| side B's withdrawal | KpfBiStateTokenWithdraw | 0.009394 | 4,697 |
| its application | KpfStmtApply | 0.005613 | 2,693 |
| side A's token leg leaving | KpfBiStateTokenWithdraw | 0.009476 | 4,738 |
| its application, the vault note paid | KpfStmtApply, KpfBiPayVaultNote | 0.006111, 0.01134 | 2,821, 5,670 |
| the hand-over | KpfBiHandOver | 0.006092 | 1,892 |

## What the run found

1. A withdrawal of a token position sent with `--t0 --price` took 30 to 37 s at the command line (its reads at the node
   each over a new connection) and was refused as late each time; `--next-grid` (the connection opened and the reads
   made before the reading) sent it within 0.5 to 1.4 s. The doc's "As built, T3" said `--next-grid` is not taken by a
   withdrawal of a token position: it is, with `--token-feed`.
2. A script copy given by `--script` is spent by the first command that uses it: the next one names the new copy or
   lets the node find it.
3. Not run here: the 249 form's T3 (not built), two token legs, an order bringing tokens at its match, the fee flag
   (T3.2, T3.4, T3.5: on paper).
