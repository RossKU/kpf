# Live run 46: the holder's line on the node, and a loop that does not follow the committee's rolls (testnet-10, 13 December 2026)

The run used the release build of `7c0759b`, the same build as live run 45, for the loops:
- the market was of hour 12 on BTCUSDT's feed, with day DAA 647,568,000 and T of 2,500 DAA;
- four members ran without `--day-notes`;
- both sides' loops ran `keep,watch,days`, with no `liquidate`, so that the holder's own duty could be seen.

Each holder set its line to exercised by hand (`position withdraw --amount 0 --line exercised`), while its loops ran.

| | units, strike | holder (A), writer (B) | margins at the match (A, B) | for |
|---|---|---|---|---|
| P7 | 2 at 49 (out of the money), premium 0.3 | `live30-p1`, `live30-b2` | 3.6, 6 | decision 37: the line out of the money |
| P8 | 2 at 46 (in the money), premium 2.2 | `live30-b1`, `live30-p2` | 4.7, 13 | decision 37: the line in the money |
| P9 | 2 at 46, premium 2.2 | `live30-b1`, `live30-p2` | 6.4, 13 | decision 38: coins before D - T |

## The result

The day note was 48.2041 KAS.

| what ran | the end |
|---|---|
| P8: the holder's line written by the loop (37) | A stood below its line on the exercised line: R 5.2929 KAS on it against 4.2349 on the worthless line, at 48.1174 (grid time 647,536,500). The loop wrote worthless by a withdrawal of no amount, and it was applied: A 4.5349, B 13.1651 KAS. |
| P7: the line not written (37) | A's due of 3 KAS was below its line at the liquidation's rate on the exercised line, where the worthless line asks a sompi. The loop raised the alarm and wrote nothing, as decided: the end reads R of the line as it stands. |
| P9: coins before D - T (38) | Nothing was added, and none was due. A held 2 KAS beside its premium, so its due with the credit lapsed (6.3008) stood above R on the worthless line (4.2349). The duty fires on a holder with nothing beside its premium, as in its test; that was not run here. |
| The day note | **The loops neither found nor wrote it (finding 1).** The note was written by a member restarted with `--day-notes` (48.2041 KAS), and its file was copied into the three folders by hand. |
| The closes at the day | P7: A 3, B 6.6 (out of the money). P8: A 4.7082, B 12.9918. P9: A 6.4082 (2 and 2 x 2.2041), B 12.9918. All three were applied. |
| Q2's folder on `bf981cd` (decisions 41 to 44) | The two statement files copied in by hand after live run 44's reorganization, with no DAA and not at the node, raised one alarm each and went to `gone/`. A position spent by a file in the folder went to `spent/`. Q2's position stands with no alarm. |

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `position withdraw` (the loop's, the holder's line) | KpfBiStateOption | 0.011682 | 5,841 |
| `position close` (the loop's, at the day) | KpfBiStateOption | 0.011766 | 5,883 |
| `statement apply` (the loop's) | KpfStmtApply | 0.005198 to 0.005468 | 2,599 to 2,658 |

## What the run found

1. **The loop does not follow the committee's rolls.** The loops started with the committee file of an older roll. The members rolled about ten times after that, once every 3,000 DAA. The roll into D's epoch landed after D, at 647,568,163, and wrote D's day table. The loops did not follow any of these rolls, so they did not know the tables and every round said "no day table of DAA 647568000 stands ... for the members and the roller of the epoch tables known". Their posts reader also said "the roll of the committee to DAA 647568000 was not read (its transaction ... is older than this reader's log)". The roll duty (39) then concluded that "the day's epoch and the one after it passed unrolled", which was wrong. In live run 45 the loops followed once just before the day, which was luck. Being fixed: the loop is to follow the committee's output by its id through every roll, and read each roll's transaction directly.
2. **A one-leg holder's line matters only in a narrow band** (as decision 37 says). Out of the money, on the exercised line, the holder is below its line at the liquidation's rate unless its margin nears the whole strike: about 50 KAS for one unit at 49. In the money, the loop writes worthless as soon as the side stands below its line on the exercised one. Each writing costs a statement and an apply, about 0.017 KAS.
3. **Not run here:**
   - coins added before D - T (38), which needs a holder with nothing beside its premium on the exercised line, inside the window from D - 2T to D - T;
   - the roll in D's epoch (39), which the members do every epoch.
