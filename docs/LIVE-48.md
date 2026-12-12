# Live run 48: option objects in the registry's folder and the Indexer (testnet-10, 13 December 2026)

This run tested `c3d1dac`, the registry's folder and the Indexer for option objects (decisions 49 to 55), on the node.

- **The registry.** `registry sync --dir REG --lib L --registry REG-tx --node --committee CO` was run once before the orders (`--from-now`), once after the match, and once after the day (`--catch-up`).
- **The market.** A market of hour 16 on BTCUSDT's feed (variant 19), with day DAA 647,712,000. Its members ran with `--day-notes`.
- **P11.** A call at 47, premium 1.2. A's order was for 3 units (`live30-p1`) and B's for 2 (`live30-b2`), so 1 unit of A's order rested until its expiry at 647,706,000. Both sides' loops ran `keep,watch,days`.

## The result

| what ran | the end |
|---|---|
| The registry after the match | It rebuilt both series' orders, the match (`KpfOrderMatchOption`: a series' order and an option position) and the resting order. `series/` held the series. `options.jsonl` got one "option match" line: 2 units at a premium of 1.2. |
| The resting order at its expiry | A's loop cancelled it (decision 35). The order was then read as spent by the cancel and moved to `spent/` (decision 44). |
| The day note | Written by A's loop (decision 40) at 47.8185 KAS, before any member wrote one. No second note. |
| The close at the day | A's loop closed at the note, and the close was applied: A 1.9703 KAS (0.97033 and 2 x 0.8185), B 12.763 KAS. |
| The registry after the day | The catch-up read 37,575 transaction ids in 16 calls. It followed the cancel, the close statement and its apply, and the committee to its newest roll. It found the day note on chain and wrote its file; `listing.json` lists 1 day note and 1 series. `options.jsonl` got an "option close" line: 2 units at 47.8185. |
| The Indexer | `market candles --dir REG --market M --now-daa N` wrote `options.json` with 3 settled rows: the match, the day note and the close. |

## What the run found

1. A sync stopped for more than a few minutes asks for `--catch-up`, which reads every transaction id the chain accepted since. Here that was 37,575 ids for 33 minutes. A registry wants a sync every few minutes, or a loop with `--sync-dir`; the loop with `--sync-dir` was not run here.
2. Nothing else: no alarm, nothing left unrebuilt.
