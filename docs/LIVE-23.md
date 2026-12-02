# Live run 23: a library of 64 scripts, and an Executor that keeps house (testnet-10, 29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

The first run after the position family left the library (docs/ARCHITECTURE-CLEARING.md, 15.17). Driven by a
subagent from `run/live23/run.sh` (not in the repository). Every step was accepted; no script failed.

- **A new library and registry.** The genesis writes the 64 scripts once each and the citation's a second time:
  65 outputs of 6 KAS, 390 KAS, in one transaction of 5,921 bytes (fee 0.031 KAS; storage mass 433,291). The
  registry: six anchors, 788 bytes. The committee's file and the XAG/KAS market's file of the runs before were
  taken as they were.
- **An entry with nothing done by hand**: no `--t0`, no coin made beforehand (the command sends itself one), no
  `stated-settle`. The Executor's loop (`exec-accounts --do all`, a round every 10 s, the feed's price file)
  applied it 16 s after the node took it (13 and 23 s the other two times).
- **A leg left**: the user's statement was applied by the loop after 27 s, and its note to the shard by the loop
  27 s after that.
- **A statement that landed late** (its time said 130 DAA back) was ended by the loop after 23 s; the note of the
  entry undone (`acct-enter-off`, by hand) was applied by the loop 10 s after.
- **A step by the loop** (the mechanics only: at a price file of 1.5 written by hand, which nobody answers for): a
  step stated in the first round, applied 24 s after, its note applied 23 s after that.
- **The board under the new library**: an account offered at 16.99, two of its four units bought, the trade read
  by the indexer's folder, candles written.
- In the loops' logs: nine things done, none that was "not done"; four lines of a round that found a coin or the
  shard spent a moment before (the next round went on).

**Found: the loop lost its shard.** Where `--shard` named a file of the folder itself, the loop's own `shard-note`
spent it, the folder moved the file to `spent/`, and every round after could not read which shard it serves
(nine rounds of the second loop kept no house). Now the loop reads the shard's id once where it begins and
finds the shard's file of the moment by it each round (`s642`; a test at the command line removes the file given
between two rounds).

Not run here: a round that takes an offer under this library; a dispute; the chart page in a browser.
