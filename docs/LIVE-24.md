# Live run 24: the loop takes, goes on after its own note, and lapses a dispute (testnet-10, 29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

The three things live run 23 left, under the library of 64 scripts and the registry of that run. Driven by a
subagent from `run/live24/run.sh` (not in the repository). One loop (`exec-accounts --do all --take-max 200`, a
round every 10 s, the XAG/KAS feed's price file), 31 rounds, with `--shard` naming the shard's file inside the
loop's own folder. Nothing was sent by hand that the loop does: no `stated-settle`, `stated-lapse` or
`shard-note`. Every transaction was accepted; no script failed and no defect of the tool was found.

- **The loop takes an offer.** An account of a long of two units entered at 16.92 (applied by the loop after 27
  s) was offered at 16.41 a unit, 3 % under the feed: taken by the loop 28 s after, for 58.98 KAS, which left
  1.02 KAS at the feed's price. An older offer at 16.99 stood untaken (30.2 KAS asked, worth 30.04).
- **The loop goes on after its own note** (the defect of live run 23). The taker stated that its leg leaves: applied
  after 28 s, the note applied to the shard after 56. An entry into the same account after that was applied by
  the loop (32 s): no round lost its shard. One round, the one after the note, found the shard spent a moment
  before and took nothing; the next went on.
- **A dispute nobody answers lapses.** A leaving stated at 17.76 where the feed said 16.91 (5 % off, a long's
  favour) was disputed by another key 5 s after (`stated-dispute --prices 16.91`: a bond of 5.998 KAS, as the
  claimer's). No member answered. The loop lapsed it 20 s after the dispute: the account again. (Corrected after
  live run 26: this page said "both bonds back", as the tool's message did. A leaving is kind 8, and what a point
  nobody answers costs is the claimer's from kind 5 up, 14.1: the disputer has its bond and half of the
  claimer's.)
- Nothing was sent from the funder.

Not run: an answer by a member of the committee; a dispute that comes after the loop's first chance to apply
(here it landed first); the chart page in a browser.
