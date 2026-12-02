# Live run 19: the account family and its board on testnet-10 (29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

The first run of the account family on a chain: a shard, a covered account, an entry, an order as an object, a
bid, a part of an account, and the Executor's loop reading the chain. Testnet-10 only. Scripts of the run:
`run/live19/run.sh`, `run/live19/run2.sh` (not in the repository); a library of 90 scripts in one copy (10 KAS a
copy, 910 KAS).

| Step | Command | Transaction (first digits) |
|---|---|---|
| The library, the registry | `lib-create`, `registry-create` | `b62e18eb`, `9e6c4542` |
| A shard of 50 KAS; a covered account of 20 | `shard-open`, `acct-open` | `1c0d7457`, `6955d0c2` |
| An entry that landed late is ended, undone, its note applied | `stated-late`, `acct-enter-off`, `shard-note` | `96d14011`, `699acd45`, `e9c6add0` (and five times more) |
| A long of ten from 10 enters and is applied | `acct-enter`, `stated-settle` | `de4840f8`, `83e86d14` |
| A bid for fifteen longs at 12; the long offered at 13 a unit | `bid-open`, `acct-offer` | `cccebdfa`, `53273d15` |
| The Executor's loop: the chain read into its folder, the offer taken for 84.4 KAS | `exec-accounts --rounds 1` | (the taking) |
| Five of the ten sold into a bid at 12: a part, 37.2 KAS paid | `bid-open`, `sell --units 5` | `9467dd20`, `1ce10604` |

**What the run showed.**

- **The reading of the chain works** (it had never run): from an empty folder that began before the entry,
  `registry-sync` wrote the files of the offered account, the offer, the bid and the shard from what their
  transactions published, and moved 40 files of spent objects to `spent/`; the round took the offer from them.
- **A command was missing**: nothing at the command line ended a statement that landed late (`KpfTChangeLate`).
  `stated-late` was added during the run (`s624`).
- **An entry is hard to land in time.** A statement lands within a lateness (100 DAA, ten seconds) of its time,
  and its time is no later than its funder's coin. `acct-enter` took about nine seconds from the coin's landing
  to the end of the command (a debug build, and its questions to the node): six entries landed late before one
  did not. **To be decided**: a longer lateness in the terms, or a faster command (fewer questions to the node,
  a release build), or both.
- **A bid's bound on coins did what it is for**: each entry that was undone left its 5 KAS in the account (55 KAS
  for ten units), and the bid of 3 KAS a unit passed the account over; `sell` said so and went on (review T21,
  Z2). A bid of 6 KAS a unit took the part.
- **Not run on the chain**: an option, a call, a mark, a split, tokens, a dispute and its answer, legs made one,
  `buy`, more than one round of the loop.
