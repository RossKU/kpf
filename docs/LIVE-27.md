# Live run 27: the operating numbers measured; the loop's watch on a node (testnet-10, 29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live27/` (not in the repository), with the release build of `d12ba79`, over three
shards of one owner: dispute periods of 200, 600 and 1200 DAA (20, 60 and 120 s), a lateness of 100 each. One
loop at a time, `exec-accounts --do all --every 10 --take-max 20 --bond-max 3 --price-file` (the watch at its
reach of that build, 200 basis points), on the feed of XAG/KAS. The funder paid nothing; the run's keys about 140
KAS, 60 of them held in the two new shards. The counts of the loops' lines were read again from the logs by the
author; the seconds are the driver's.

**A round of the loop** (seconds from one round's first line to the next's; least, middle, most):

| shard | rounds with nothing to do | rounds that acted |
|---|---|---|
| 200 | 17.4, 22.0, 29.6 (82 rounds) | 26.9, 29.7, 34.7 (18) |
| 600 | 23.2, 24.0, 27.1 (15) | 28.6, 30.5, 37.0 (7) |
| 1200 | 23.2, 24.0, 28.3 (26) | 28.8, 30.8, 37.0 (7) |

Ten of those seconds are the wait between rounds: a round with nothing to do takes 7 to 14 s of its own. The
first round over a folder read from nothing took 48 s.

**A leaving stated 5 % over the feed**, three times a shard (seconds from the statement's landing):

| dispute period | disputed in time | the loop's dispute | its lapse, nobody answering |
|---|---|---|---|
| 200 DAA | 1 of 3 | +21.5 | +56.2 |
| 600 DAA | 3 of 3 | +25.8 to +28.3 | +103.8 to +115.6 |
| 1200 DAA | 3 of 3 | +23.2 to +35.4 | +147.3 to +197.5 |

The two the loop did not dispute at 200 DAA it did not apply either ("this loop does not apply it", every
round): they stood until the driver applied them by hand, each 0.85 KAS from the shard to the claimer. Not
applying is no defence: anyone applies a statement that stood its period. The defence is a dispute in time, and a
period of 20 s does not hold a round of 17 to 35 s with 10 s kept for the dispute to land.

**A leaving stated at the feed**, applied by the loop (seconds from its landing): 29.8 and 42.3 at 200 DAA, 88.8
at 600, 131.5 at 1200. None was disputed.

**The board**: an account offered at 1 % under the feed was taken by the loop 24.9 and 26.0 s after the offer
landed (a round); the offer's command took 2.5 and 2.8 s. `buy` against a resting offer, one transaction: 6.7 and
7.0 s. `book --price-file` with nothing resting: "INDEX 17.01 KAS: nothing on the board".

**An entry in one command**, 14 accepted: 6.2 to 10.5 s, the middle 7.9 (8 to 10 s in live run 26, before the
coin was sent first). Every one sent itself a coin.

**A round with no price**: the feed stopped, the price file 10 minutes old. Two rounds said of a right statement
"is not applied by this loop: the round has no price to hold it to", and took nothing. The feed back, the
statement was applied 17.8 s later.

**The feed over the four runs' hours** (353 readings 30 s apart, about three quiet hours; basis points):

| after | middle | 9 in 10 under | 99 in 100 under | most |
|---|---|---|---|---|
| 30 s | 1.7 | 4.9 | 10.0 | 12.3 |
| 60 s | 2.6 | 7.5 | 14.5 | 20.0 |
| 120 s | 3.9 | 10.5 | 25.5 | 29.1 |
| 300 s | 5.7 | 15.0 | 46.8 | 54.4 |

Its two venues were 7.9 apart in the middle and 19.1 at most.

Found, and closed after the run:

- After a statement of its user's an account takes no other of an earlier time than that statement's and twice
  the longest a statement lives (two latenesses and four dispute periods: 100, 260 and 500 s on the three
  shards). It is the rule (`c_end`, `c_enter_end`), and the refusal named three causes and not which: entries at
  1200 DAA were refused 90, 186 and 278 s after a leaving was applied and nothing said why. The commands now say
  the time and how long.
- The watch's reach was 200 basis points: a statement 2.5 % off passed. It is 50 now (with the market's
  tolerance of 50: 1 %), against a feed that moved 29 at most in 120 s.

The driver's own: two offers sent 0.3 s apart spent one copy of the script, and the second was refused (a copy is
one output: sent again, accepted); a leaving sent right after another of the same funder was an orphan once.

Not run: a loop with less than 10 s between rounds; a busy hour of the feed; tokens as margin.
