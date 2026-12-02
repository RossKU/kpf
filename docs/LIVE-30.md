# Live run 30: what the tool's path does a second, as a sample (testnet-10, 30 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live30/` (not in the repository), with the release build of `e763e8e`, on run
29's library (65 scripts, one copy each at its start), registry, market and shard. The founder's word on its
size: the shared testnet is not to be filled; send as much as lets a rate be converted. At most 8 commands at
one moment, 40 s a stage. **157 transactions sent, 116 accepted**; the stages took 0.03 to 0.13 % of the chain's
room in their windows. The numbers are the driver's report (per-command output under `run/live30/ho/`); the
author ran nothing again.

**Found first, for it bounds the rest: one account moves at will once in a lateness.** A hand-over, an offer and
a taking are made at will and for no bond, and ask that the account's output, or the payer's first coin, landed
at or after the account's time (15.10, N1; F98): 100 DAA, 10 s. A second hand-over of one account within 10 s
is refused by the tool before it sends ("nothing is done on the account at will before the time it says"). So
an account does one such thing in 10 s whatever the copies; 15.20's "a hand-over each 2 to 4 s" is of different
accounts.

**A. Hand-overs** (`acct-pass`, accounts of 5 KAS with no leg, each between two keys of its own; a loop starts
its next command 8 s after its last acceptance):

| copies of `KpfTPass` | accounts | accepted in the window | at the first try; after the tool's retries | refused | s from a command's start to acceptance, median; worst |
|---|---|---|---|---|---|
| 1 | 4 | 10 in 40.9 s | 6; 4 | 6 (5 by the tool, the 10 s above; 1 by the node after three retries, an orphan) | 4.64; 10.01 |
| 4 | 8 | 24 in 45.7 s | 14; 10 | 0 | 7.10; 11.28 |
| 8 | 8 | 21 in 44.7 s | 19; 2 | 0 | 6.55; 10.64 |

A hand-over: 2,062 bytes, compute mass 6,262, storage mass about 500 (5,700 where the payer's change is small).
No other script's copy collided. The tool's "N of the M copies are spent by transactions waiting there" was
printed by 10 of 45 commands with more than one copy, all in a second round: commands started at one moment
find nothing waiting yet, and two of them picked one copy twice running.

**B. Offers and takings at one moment** (four accounts of one unit long each; `acct-offer` with its note of 5
KAS; `offer-take`, each account by another key):

| | offers, 1 copy of `KpfTOffer` | takings, 1 copy | offers, 4 copies | takings, 4 copies |
|---|---|---|---|---|
| accepted at the first try | 1 | 1 | 3 | 3 |
| after the tool's retries | 3 | 3 | 1 | 1 |
| refused | 0 | 0 | 0 | 0 |
| s to the last | 13.6 | 14.3 | 7.3 | 8.7 |

With one copy an acceptance came each 2.9 to 3.4 s: the tool's round (connect, read the node, build, send), not
a block.

**The fillers and the change in equal parts, on a node.** A taking paid from four coins of 3 KAS: four fillers
and the change of 1.35 KAS each, storage mass 16,945 and 16,835; from two coins of some 15 KAS: 4,050 to 4,063;
from four coins of 4 to 12 KAS: 3,900 and 6,997. Run 29's weighed 30,318 with three fillers of 1 KAS. What a
buyer's coins hold decides it.

**What each weighs** (the median; of them in a block the least of 500,000 over the compute mass, 500,000 over
the storage mass and 1,000,000 over four times the bytes):

| transaction | bytes | compute mass | storage mass | in a block |
|---|---|---|---|---|
| a hand-over | 2,062 | 6,262 | 529 | 79 |
| an offer, its note 5 KAS | 4,961 | 9,531 | 10,010 | 49 |
| a taking | 5,222 | 10,502 | 4,063 | 36 (29 at the heaviest) |
| an entry stated | 7,655 | 13,625 | 14,391 | 32 |
| an entry applied | 2,980 | 5,540 | 34,579 | 14 |
| an account opened, 5 KAS | 2,310 | 6,880 | 22,562 | 22 |
| `lib-copy`, 3 or 4 copies | 2,506 to 5,073 | 5,716 to 8,383 | 33,096 to 39,665 | 12 to 15 |

An offer and its taking together: 20,033 of compute mass, 25 a block, 250 trades a second for the whole chain.

**The conversion.** A command alone takes 4.3 to 4.6 s from its start to the node's acceptance on the driver's
machine (0.7 to 1.7 s of it the process's start; run 28 saw 2.1 to 2.3 s), 6.4 s where eight start at once; a
round again adds 2.9 to 3.4 s. Where commands that start together meet at one copy, one is accepted each 3.0 to
3.4 s: 0.3 a second a copy through the tool, against the 10 a copy turns. So the tool's path does about the
lesser of (accounts / 10 s) and (0.3 x copies) a second; the second term is from one copy alone and was not
measured above it (the commands were too few to fill four copies or eight).

**Found beside.**

- The message of the copies left aside reads "copy of the script KpfTPasss" (corrected after the run).
- A command's third round ended "transaction is an orphan where orphan is disallowed": the copy it took was an
  output of a waiting transaction that did not stand. Not corrected.
- `acct-enter` sends its payer a coin of 1 KAS first, every time (the entry asks a coin that landed late
  enough): one transaction more an entry, and a dry run of an entry is refused for the same coin.
- A plain send that leaves a change of 0.07 KAS weighs 122,796 of storage mass, a quarter of a block; the tool
  says nothing.

**Not done**: more than 8 at one moment and windows of minutes (the founder's word); 0.3 x copies above one
copy; a mark, a leaving, the loop. **Left on the chain**: 8 accounts of 5 KAS (four of one unit long), 8 copies
of `KpfTPass` and 4 of `KpfTOffer`. The funder holds 3,169 KAS (3,000 asked of the testnet's bank arrived
before the run).

**After the run, with the connection kept** (docs 15.22 (a); the build after `32a2ac8`; 7 transactions sent, 4
accepted): four additions of 0.3 KAS at one moment, each to another account, over the one copy of `KpfTAddC`:
accepted 5.0, 6.8, 8.9 and 10.8 s after their start, with 0, 1, 2 and 3 rounds again. A round is 1.8 to 2.0 s
where it was 2.9 to 3.4. An addition: 1,985 bytes, compute mass 5,185, storage mass about 1,000.

**The pick was at fault in this run** (found after it; docs 15.22): on Windows it reached one copy in four, so
the eight copies of `KpfTPass` were two to it and the four of `KpfTOffer` one. "At the first try" above is a
floor. After the correction (15 more copies of `KpfTAddC` written by one `lib-copy --count 15`, two
transactions; 16 live): four additions at one moment, twice: 8 of 8 at the first try. Before it, the same four
over the same sixteen: 2 of 4.

**A process that stays** (`kpf shell`, docs 15.22; 4 transactions): the same four additions, a line each: 2.41,
1.49, 1.50 and 1.49 s from the line to the node's acceptance.
