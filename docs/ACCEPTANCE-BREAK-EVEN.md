# The measure of acceptance: for whom a lie pays (3 December 2026)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

The founder's word: "at bottom, all that can be done is to show that a lie does not answer its time, its cost
and its risk, and to run on that in ordinary times." A lie cannot be made impossible here; what is built is to
be accepted where, for each party that can lie, **what it gains is less than what it stakes times the chance it
is caught**, with numbers that were measured and not assumed. Where no such inequality can be had, the loss is
bounded by something that does not ask it (a side's margin in its own position; a payout limit), and the limit is
said to the user before it signs.

This page is the table. Every number names its source; "assumed" marks one that no run has measured. It is
kept beside `DESIGN-WHOLE.md` (whose last sections hold) and is filled again after each step that is built.

## Who lies, what it gains, what it stakes

| Who | The lie | It gains | It stakes | It pays where | Now (as built) | After the steps decided |
|---|---|---|---|---|---|---|
| A stranger, on a reserve-backed position or a reserve | a false statement nobody disputes (X13, X15) | what it states: up to all a reserve holds | a bond of 0.2 KAS, given back where nobody disputes | it is disputed less often than the break-even | **pays always for one way (a position of no dispute period: no watch stops it); else unless disputed more than 0.9959 of the time** (review T30; `research_whole`) | step 1: at least 600 DAA for a watch, and a stranger states neither a withdrawal, a liquidation nor a sale. Step 4 (outputs held; a bond of a fifth, the answer's half to the disputer): **it loses where the watch catches more than 0.83 to 0.91** (`research_whole`) |
| Anyone, against a watch that has gaps | the same lie, stated when the watch is seen to be down | the payout limit's burst in a gap | fees | the gap is long enough | after step 1 alone a reserve of 100 KAS pays it where the watch has a daily gap of five minutes (+25 KAS a day; the last reading, Z9) | the payout limit of 5 % at once and 2 % an hour: +152 KAS a day against a reserve of 4,264 with a daily gap of ten minutes (10 % at once: +365). **Not made unprofitable: bounded.** The loop's own transactions must not show when it is down |
| A user of a reserve-backed position | it chooses when each leg closes and states a losing price the tolerance in its favour (X12) | about 24 basis points a leg beyond a fair close (8 at a hundred times) | nothing | always | **pays always**; the reserve loses about 19 a leg at a spread of 5 (the passive reserve's review, W1) | step 4: a losing leg's price checked on one side; honest users then pay the safety, 7 to 15.5 basis points a losing close |
| A user, on its own position | it holds off its own liquidation by statements it disputes itself (X11) | time: the option of the price | half a bond a round (0.1 KAS at the least) | the price's move in a round is worth more | pays for small positions against large moves | step 4: its side cooldown written when it states: one statement in two lives |
| Anyone, against a right statement | it disputes the price point and no citation comes in time (X14) | half the stater's bond (0.08 KAS at the least bond; 4.98 at a bond of 10) | its own bond, returned | the committee is silent, slow (a citation took about 40 s against 60) or refuses that time | **pays whenever no citation comes**; the loop answers no dispute | step 1: the pool's half burned and the loop answers. Step 4: both bonds back on a user's own kinds, a statement's time on the members' grid. Under a true silence a price's lie is then free to try (the last reading, Z2): bounded by the payout limit alone |
| A third of the committee's weight | it refuses citations of chosen times | through an accomplice that disputes, and through the fee pool, the bonds of right statements | nothing: refusing is not charged | always | **pays** (K1, K2) | step 1 closes the pool; the accomplice until step 4. With "no price since S": it moves value to whoever lost since the last strike (K6). **A limit, said to the user** |
| Two thirds of the committee's weight | false prices, for T hours | from a reserve: what the payout limit lets out; from users: their margins, liquidated at the false price | its members' stake, where a charge is decided | T lasts and the stake is less than the withdrawal | **takes every position it faces; T is 13 hours at the least and not bounded above** (15.29's correction) | the payout limit: about a quarter of a reserve's coins in 13 hours and about two thirds in 48 (the bond-behind review, B3); users' margins are not bounded by it (about 2,200 KAS of forty users in `research_whole`). **Not made unprofitable.** What bounds it: a side's margin in its own position; a committee named by both sides; in the end a price carried in blocks |
| A side of a bilateral position | a false statement the other side does not dispute | the other side's margin, and no more | a bond of twice the greater of the lesser margin and the counter margin asked OF THE STATER at the rate (T29-12, as built) (20 % of what it takes at margins of 20 and 20) | the other side does not watch | bounded to the position; only its two keys state (review T29) | the watch's loop and a delegate (the rest of the bilateral position) |
| A side of a bilateral position | it holds the other's close or hand-over | time | fees (a hand-over: about 98 KAS a day; T29-8) | never in coins | bounded: one statement's life in two | a side offered by a note: additions no longer hold a hand-over |

## What is assumed and not yet measured

| The number | Used for | State |
|---|---|---|
| A watch catches a lie with probability 0.99 | every break-even above | **assumed** (two watchers each up nine tenths). To be measured: a loop's time up over days, its longest gap, and whether its gaps can be seen from outside |
| A watch's round | the least dispute period | measured: 17 to 35 s (live run 27); the worst with acceptance 51 s |
| A citation's time | whether a right statement can be defended | measured once: about 40 s (live run 26). Whether members sign any time asked, or their grid alone: not built |
| How long a quorum's lie lasts | the stake against the payout limit | 13 hours at the least by the judge's parameters; no run |
| A jump's size and how often | every number "at a jump" | **assumed**: the feed's log (about 60 hours) has none above 2 % in ten minutes |
| That a fronter is there on the day of a jump | prompt payment under the payout limit | **assumed** |

## Read so

In ordinary times, with a committee that answers and a watch that runs, the first five rows are to be made
losing by the steps decided, and each step's review says whether its row turned. The sixth and seventh rows
are not made losing by anything decided: they are bounded and said. Nothing of worth goes into a reserve before
the rows that say "pays always" are gone and the payout limit bounds the rest (after step 5), and no bilateral
position is opened with a stranger before its watch runs (after step 3).

## After step 1 (review T31, at the engine; 3 December 2026)

| Row | As it now stands |
|---|---|
| A stranger, on a covered account or a shard | The way with no clock is closed, and a stranger's draw, step, sale and user's kinds are refused when stated. **Still pays: its OWN account (both keys its own) whose note names any shard, unless disputed more than 0.998 of the time (T31-1); a stranger's call, unless disputed 0.91 of the time at a shard of 100 KAS to 0.990 at 20,000.** A watch has 700 DAA |
| Anyone, against a right statement | **The cell above was wrong**: the loop answers ends and rows, not prices. A disputer still nets about 0.08 KAS at the least bond and 4.98 at a bond of 10; on a right call up to a hundredth of the shard, half of it burned |
| A third of the committee's weight | The pool's way is closed (members earn the operation's fee either way). The accomplice's way is open: 0.08 or 4.98 KAS a round, 100 KAS on a right call against 20,000 |
| The other rows | Not moved by step 1 |

**With the grid in the scripts (review T31, second round).** *Anyone, against a right statement*: what a
disputer gains is unchanged (about 0.08 KAS at the least bond, 4.98 at a bond of 10, up to a hundredth of the
shard on a call), but every statement is now of a time of the grid, which each member signs and keeps by itself (`member run`;
nothing is published: the committee is read where a statement is disputed), so its citation can exist before
anyone disputes: the lie pays only where NOBODY BRINGS that citation within 600 DAA; the loop still answers no
price by itself. *A third of the committee's weight*: nothing reaches the fee pool from a lapse, a late end or
a dismissal; refusing a chosen time now means not publishing a grid time, which everybody sees; the accomplice
still gains where no citation is brought. *A stranger*: unchanged (T31-1).

