# Live run 26: a member's answer of a disputed price; a late dispute dismissed; review T22's fixes on a node (testnet-10, 29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live26/` (not in the repository), with the release build after review T22's first
round (before the loop's watch over a statement's price), on the second shard of live run 25 (a dispute period of
200 DAA). Every transaction named here was accepted. The funder paid 0.027 KAS of fees.

- **A member's answer of a disputed price**: the first on a node. A leaving stated at 17.81 where the feed said
  16.96; three members signed 16.96 for the statement's time (4.7 s); the price note of it (`note-write --stated
  --market`: 6,131 bytes, 20 s with its wait for a chain block); a dispute of the price from another key
  (4,515 bytes, 3.9 s); the answer citing the note (`stated-answer --note --seed`: 8,900 bytes, 11.5 s). "The
  point 2 is WRONG": the account again as it was, the disputer's bond back, half of the claimer's (3 KAS) to who
  answered, half in the script's copy. The answer landed about 40 s after the dispute, on a dispute period of
  20 s: nothing ends a dispute but a lapse, and no loop was lapsing.
- **A late dispute dismissed**, twice. `stated-dispute` sends a dispute that is late (with `--prices` it refuses
  one of a statement that is the rule's; `--point` says the point). The loop (`--do dismiss,settle`) dismissed it
  in one round and applied the statement in the next. Of the disputer's bond of 6 KAS: 1.5 to who dismissed, 1.5
  to the claimer, 3 in the script's copy.
- **An entry in one command**, three times: 9.6, 8.9 and 7.7 s from the command to "accepted", each with a coin the
  funder sent itself, none refused. A coin fresh enough for no sending was not had: the 20 DAA are shorter than
  what a command takes to begin (3 to 5 s). After the run the coin is sent before the account, the shard and the
  script are read, and lands while they are (not measured yet).
- **A step that is not a round's first act lands in time** (review T22, A1). A round at a price written by hand
  (6.50): a dismiss, a step, a second step 6 s after the first. The steps landed 29 and 22 DAA after their times,
  each time asked of the chain as that step was built; no later round ended one as late. `--do all` without
  `--bond-max` is refused; a price file 193 s old states no step and takes nothing.
- `submit --tx` sent an `acct-open` built without `--submit`. `book --price-file`: "INDEX 16.926 KAS: the best ask
  +0.38 %, and no bid".

Found, and closed after the run:

- `note-write --stated` without `--market` was refused for every covered account ("a signed price of another
  committee"): a covered account's leg holds the time it entered where its committee was (17.2). The market is
  now asked for.
- The lapse's message said "both bonds back" for every kind. For a statement on a covered account nobody answered,
  the disputer has its bond and half of the claimer's (14.1). The message says which; `docs/LIVE-24.md` said it
  wrong and is corrected.

A step stated at the price written by hand stood (its dispute, the driver's own, was sent 83 s after its time
and dismissed): an account of 10 KAS was stepped at 6.50. The keys are the run's own.

Not run: the loop's watch (`--watch-bps`, `--do dispute`), which is of the build after this run; tokens as margin.
