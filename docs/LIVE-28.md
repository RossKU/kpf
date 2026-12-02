# Live run 28: a holding fee on a node; more copies of a script and eight hand-overs at one moment (testnet-10, 30 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live28/` (not in the repository), with the release build of `b056cd7`: a new
library of 65 scripts (one copy of each, 6 KAS a copy, with a fee pool), a registry of 8 anchors, one shard (held
60 KAS, a dispute period of 200 DAA) and one loop, `exec-accounts --do all`, on the feed of XAG/KAS. The funder
paid 695 KAS: the library 402, the registry 8, seven users 189, the copies 96. The numbers are the driver's, from
its notes of each transaction (`run/live28/progress.txt`); the author read those notes and ran nothing again.

**What it made** (seconds to the node's acceptance; storage mass of a block's 500,000):

| transaction | s | bytes | fee, KAS | storage mass |
|---|---|---|---|---|
| the library, 65 scripts | 5.8 | 6,259 | 0.033409 | 446,604 |
| the registry, 8 anchors of 1 KAS | 2.9 | 962 | 0.005282 | 320,000 |
| the shard | 4.0 | 3,095 | 0.009665 | 40,333 |
| an account opened, 25 KAS; 30 KAS | 4.1 to 7.8 | 2,310; 2,550 | 0.00688; 0.00912 | 45,921 to 45,932; 42,209 |
| an entry stated | 6.7 to 8.2 | 318 | 0.002038 | 10,005 to 10,052 |
| a leaving stated | 4.6 | 4,561 | 0.009122 | 3,641 |
| a leaving applied, its note of 0.230169 KAS written | (the loop) | | | 183,465 |
| an offer, its note 0.2 KAS | 6.4 | 4,962 | 0.009924 | 201,557 |
| the offered account bought | 4.5 | 5,051 | 0.010102 | 14,968 |
| a hand-over, an account of 25 KAS | 2.1 to 2.3 | 2,062 | 0.006262 | 5,732 |
| eight more copies of `KpfTPass`; of `KpfTOffer` | 4.5; 5.5 | 2,941; 5,508 | 0.008001; 0.011016 | 66,247; 66,356 |

A genesis of one copy a script at 6 KAS is nine tenths of a block; eight anchors of 1 KAS are two thirds of one.

**The loop**: 131 rounds; 17.3 s a round with nothing to do, 22.4 s one that acted. It applied the entry 28.8 s
after its landing, the leaving 30.5 s after, the leaving's note 54.5 s after.

**A holding fee (docs 15.19), to the sompi.** One unit long at 16.90, entered with `--fee-bps 25`: "charged
0.04225 KAS a day". Left at 16.87, 4,244 DAA after the entry's time: 4 whole ticks.

| | KAS |
|---|---|
| the price's difference | -0.03 |
| the fee, ceil(4,225,000 sompi x 4 / 1000) | 0.000169 |
| what the statement took from the account, in the note | 0.030169 |
| the note as the loop applied it | "holds 0.030169 KAS that the account paid" |

On the board, a second account (entered at 16.85, 0.042125 KAS a day): `acct-offer --unit-price 17.03` offered
it for 30.17995787 KAS (its 30 KAS of coins, 0.18 of gain, less one tick of fee); `book` two ticks later showed
17.03008425 a unit; `buy` at four ticks said 17.03012637 a unit and paid the 30.17995787 asked, in 4.5 s.
`buy` with no `--pay-max` was refused by the tool, nothing sent: the offer asks 30 KAS for the account's coins.

**More copies (docs 15.20).** `lib-copy --count 8` of `KpfTPass` and of `KpfTOffer`: one live copy before, nine
after, each new one holding what the copied one held (6.016 and 6.004 KAS: the fees it had gathered with it).

**Eight hand-overs at one moment**, eight users' accounts of 25 KAS each handed to another key, the eight
commands started within 0.45 s (the first round) and 0.07 s (the others):

| copies of `KpfTPass` | commands | accepted at the first try | after the tool's own retries | refused after three | s to the last acceptance |
|---|---|---|---|---|---|
| 1 | 8 | 1 (2.28 s) | 3 (5.10, 7.96, 10.67 s) | 4 | 10.67 |
| 1 | the 4 refused, again | 1 (2.12 s) | 3 (4.83, 7.58, 10.39 s) | 0 | 10.39 |
| 9 | 8 | 5 (2.1 to 2.2 s) | 3 (one retry, 4.8 to 4.9 s) | 0 | 4.91 |
| 9 | 8 | 4 (2.1 s) | 4 (one retry, 4.8 to 5.0 s) | 0 | 4.97 |

- With one copy the four were accepted 20 to 37 DAA apart: one hand-over each 2 to 4 s, the time of a try, not
  the block's. With nine, five were accepted at one DAA score and three 8 DAA later; then four and four.
- The refusal is the node's "already spent by transaction ... in the mempool", the one the tool runs the command
  again for.
- Nine copies still collide: the tool picks a copy by chance among those the node shows, and the node shows one
  another command's transaction has taken until that is in a block. The first tries of the third round picked
  copies 3, 9, 3, 1, 5, 3, 5, 4. Not built: asking the node which copies a transaction waiting there spends.
- Eight anchors were enough for the eight openings.

**Found.**

- `kpf help` names none of `acct-...`, `shard-open`, `lib-copy`, `book`, `buy`: the driver read the flags from
  older runs' scripts.
- `keygen --out` refuses a file inside a git working tree, as it should; the run's eight keys are in the tool's
  own folder.
- `book` has no `--registry`.

**Not done**: eight offers at one moment (the eight accounts have no leg); a fill of a bid with a fee; a merge
of legs with fees; the fee at a call's step. **Left open on the chain**: the eight users' accounts, two accounts
of the run's keys.
