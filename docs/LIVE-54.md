# Live run 54: O3c on the node, the taker of options and the reserve owner's loop (testnet-10, 17 December 2026)

The release build of `c43d2f8` (O3c merged: decisions 107 to 115, no new script; the library of 86 of live run 53). The
market of hour 5 (day DAA 651,636,000) and its four members; a series of calls at K 42. Beside the feed,
`tools/feed/volatility.py --sample 300 --follow 600`: 73.4 % a year over the last day, which the taker reads at three
quarters (55.1 %). B (`live30-b2`) writes behind its reserves at a premium of 0.5 a unit, below the call's value (about
1.0 a unit as the taker reads it, the market near 42.9). A (`live30-b1`) holds; A's loop runs the take job
(`--vol-log`, `--take-budget`), B's loop keep and days with the same log.

## The result

| What ran | Bytes | Compute mass | Fee (KAS) | The end |
|---|---|---|---|---|
| B's writer's order 1 behind its reserve of 50 (the reserve of live run 53) | | | | landed; the reserve takes it as it stands |
| `buy --series` by A: its order | 2,354 | 5,924 | 0.005924 | landed; valued 0.782 a unit against 0.5, taken |
| its match beside the take | 15,158 | 18,998 | 0.030316 | landed by hand: the copy of `KpfResTakeOption` passed was spent (below, 3) |
| B's writer's order 2 on that reserve | | | | the reserve no longer takes 10 units |
| **B's loop ends orders 2 and 4 firm** (decision 113) | **13,630** | **17,660** | 0.027260 | each from its firm time, its reserve shown: a taker would take them and A's budget did not cover one |
| B's second reserve of 80 (`reserve open`) | 2,388 | 8,958 | 0.008958 | landed |
| `buy --series` by A of order 3 on it, one command | 2,354; 15,158 | 5,924; 18,998 | 0.036240 | **the order placed, its landing waited for, the match sent** (decision 109) |
| **A's loop takes order 5** (10 units; job take, decision 110) | **2,352; 15,157** | **5,922; 18,997** | 0.036236 | its holder's order 100 DAA before the rest's end, the match at it: before B's firm time |
| A's loop takes order 6 (5 units) | 2,352; 15,157 | | | the same, within what was left of its budget |
| **`registry sync`** of a fresh folder (decision 115) | | | | the take of order 6 rebuilt from the chain: the reserve after the take and the option position **the same as the loop's files**, the series kept, an `options.jsonl` line (`option match`, 5 units at 0.5) |

Not run yet: the close at the day 651,636,000 of the four positions and the written notes applied to B's reserves by
B's loop (decision 112), a writer's order ended firm at its expiry (decision 114: every order here was taken or ended
before it).

## What the run found

1. **A take budget below one whole order raises an ALARM every round.** With `--take-budget 8` the loop could take no
   part of a 10-unit order (its least fill is the whole), and said so as an ALARM each round, about every 100 DAA, until
   B's loop ended the order. A note once an order would be enough.
2. **A reserve of the 249 form takes no deposit.** `reserve deposit` refuses it (it is the 171 family's); a writer that
   wants more room behind its orders opens another reserve, and a taker that faces only the first does not see it until
   it holds a position facing the second. Not in the design's lists of what is not built.
3. **The take's script is passed by hand and must be the newest copy.** Each match writes `KpfResTakeOption` again; the
   library's original had been spent by live run 53's match, and the node refused the match (`UTXO ... is not at the
   node`). The other scripts are found at the node by the tool; `buy` and `order match` could find this copy the same way.
4. **The owner's loop and a taker in budget do not collide.** The taker matches at the rest's end; the owner ends firm
   from its firm time, a minute later. The owner's line says "the market moved since it was placed" of an order that
   was below its value when placed.
5. Every size is the agent's dry run within a byte or two (2,353 and 15,157).
