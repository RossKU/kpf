# Live run 25: an option ended at the committee's price of its day; what an answer of a price lacked (testnet-10, 29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live25/` (not in the repository), with the release build as it stood before review
T22's fixes, under the library of 64 scripts and the registry of live run 23. A second shard was opened for it
(100 KAS, a dispute period of 200 DAA: an account has its shard's terms, and `acct-open --dispute-daa` is refused),
and one loop served it (`exec-accounts --do all`, a round every 10 s: 21 s a round with its work). Nothing was sent
from the funder.

- **An option ended at the committee's price of its day**: run whole, in about 15 minutes. Three members joined a
  committee (11 KAS each) and the epoch was rolled (four tables, 20,682 bytes). A call struck at 16 of a day was
  listed (`shard-row`), 3 units held were entered at a premium of 0.5 and applied. After the day the three members
  signed 16.93 (`price-sign`), anyone wrote the committee's note of the day (`day-note`: 5,773 bytes), the day's
  leaf was written beside it (`shard-day --note --seed`: 6,944 bytes), and the leg left at the day's price
  (`acct-day-end`: 9,167 bytes): the account's coins changed by -1.47 KAS (0.03 of worth against 1.5 of premium).
  From the signatures to the leaf: 14 s.
- **A member's answer of a disputed price: not run. The tool lacked it.** A leaving stated 5 % off the feed was
  disputed at its prices (`stated-dispute --prices`), and `stated-answer` asks for a price note of the leg's
  market at the statement's time. The note's only writer, `note-write`, took an object of the position family,
  which is in no library. Nobody answered, and the loop lapsed each dispute 26 to 30 s after it.
  **Closed after the run**: `note-write --stated FILE` (the market of the account's leg, or `--market`), with a test
  at the command line. To be run on a node.
- **A dispute late in its period.** The loop looks at a statement about 21 s after it lands, and a dispute is in
  time up to about 25 s after. In one attempt the loop applied a wrong statement 27 s after it landed, and a
  dispute sent 1.2 s later found nothing to dispute: a leg left at 17.78 where the feed said 16.93, and the shard
  paid it (1.4 KAS). In four the dispute landed 22 to 25 s after the statement: the loop passed it over and lapsed
  it a round later. A settle that failed against a dispute was not produced.
  What this says of the terms: with a dispute period of 20 s a watcher has one round of 21 s. The period is the
  shard's to choose (`--dispute-daa`), and a watcher's round is to be well inside it.
- **Found beside**: `submit --tx` did not send the files the account commands write (closed after the run: it
  sends a transaction that was verified where it was built); a round after the loop's own note took nothing
  (review T22, A5: a round now takes first).

Not run: tokens as margin (`acct-spot-add --tokens` asks for a token of the order book, and none is on
testnet-10 in these runs); an answer on a node; `stated-dismiss` on a node; review T22's fixes on a node.
