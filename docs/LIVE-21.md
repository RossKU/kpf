# Live run 21: trades for the chart, and a call, on testnet-10 (29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

On the library, the registry and the shard of live runs 19 and 20, with a release build. Driven by a subagent
from the script `run/live21/run.sh` (not in the repository).

**Part 1, the board and the indexer.** A folder began its reading of the chain; the user offered its account at
changing prices a unit, a third key bought parts of it (`buy`), and sold parts into the clearing party's bid
(`sell`). Eight trades in some nine minutes: purchases of 2, 3, 2, 2 and 2 units at 12.6, 12.9, 13.1, 12.8 and
13.4 KAS a unit, sales of 2, 2 and 1 units at 12. `registry-sync` wrote seven of them to `trades.jsonl`, and
`candles` made 7 candles of a minute, 3 of five minutes, 1 of an hour and 1 of a day (`run/live21/chart/`).
**The one it missed**: an account made before the folder began was sold into a bid, and a bid filled was read
from the account's file. Now it is read from what the transaction publishes (`s629`).

**Part 2, a call.** A call was due at 14 (the shard held 19.69 KAS against ten accounts). Stated, applied; all ten
accounts stepped and their notes applied: ten claims of the first class, 54.69 KAS in all. At the time of the
claims each was paid its part of what the shard held, 34 % (0.768 KAS of 2.26; 6.798 of 20), and written again.
**The call did not end while a claim was owed**: `shard-call-end` was refused. The owner added 36 KAS and then
0.2 (a shard is added to by a note's least at a time; 36 left every claim a few sompi short), the claims were
paid whole, and the call ended: the shard is not called, holds 0.1 KAS, and no row of it has a unit.

**No defect of a script.** Of the tool: the indexer's miss above. `buy` and `sell` say "no bid on the board
crosses" where the bid's file in the folder is of a bid that is spent: a folder that is read from the chain does
not have such a file.
