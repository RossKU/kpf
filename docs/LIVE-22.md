# Live run 22: XAG/KAS on testnet-10, traded at its feed's price (29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

A market of silver in KAS (`markets/xag-kas.feed.txt`: a unit is a lot of 0.01 troy ounce; the price is the
silver perpetual over the KAS perpetual of Binance and of Hyperliquid, the middle of the two), on a shard of its
own under the registry of live run 19. Driven by a subagent from `run/live22/run.sh` (not in the repository),
with `tools/feed/xag_kas.py` read before each trade.

- **The feed** stood at 16.85 to 16.87 KAS a lot through the run (silver about 43.7 USD an ounce, KAS about
  0.0258 USD; a Sunday: the perpetuals trade, spot does not).
- **Ten trades in eleven minutes**, all read by the indexer's folder at its first reading: purchases of two lots
  at 16.96, 16.91, 17.06 and 17 (parts of an offered account), sales of one lot at 16.71 into the clearing
  party's bid (five), and the Executor's loop taking an offer of four lots at 16.56 with the feed's price file
  (`exec-accounts --price-file`). Candles: 9 of a minute, 3 of five minutes; the feed's line: 14 readings
  (`run/live22/chart/`).
- **An entry in one command.** With `--t0` left out the entry was refused six times: its funder's coin was 70 to
  90 DAA old by the time the command ran. The command now makes the coin itself (`s631`): where the funder's
  first coin is older than 30 DAA it sends itself a KAS, waits for it, and enters. **And its time is 30 DAA
  before the coin's score as it is seen** (`s632`): the first try of this was refused by the node, the coin
  having settled one DAA lower than it was first seen at (a block at the tip gave way to another). Run after:
  one command, nine seconds, accepted and applied.
- No defect of a script.
