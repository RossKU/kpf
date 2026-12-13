# Live run 51: the joined library of 79 on the node, the sort's out (S1) and O2 again (testnet-10, 14 December 2026)

The release build of `f5df17a`: the review line joined (S1 of the sort, reviews IR24 to IR26), their fixes on the
option forms (decisions 70 to 75), and a new library of 79 names with its registry (`library create --form bilateral
--anchors 8`, nine transactions, 8 KAS a copy).

## The result

| what ran | the end |
|---|---|
| **The sort's out (S1), on the node** | K (`live30-p1`) long 2 against P (`live30-b1`) and short 2 against Q (`live30-b2`), futures of one market and terms; `position out --long --short --price` by K: `KpfBiOut`, 5,124 bytes, compute mass 8,524, fee 0.010248 KAS, landed. The two of equal size were re-paired whole: P and Q face each other, K is out |
| O2 on the new library: a covered call | `live30-p2` writes `live30-b1` 2 calls at 49 and is long 2 futures against it, merged (market of hour 8, variant 17, day 648,288,000) |
| The writer's surplus, disputed at point 0 by hand | P's loop answered by the end of two legs (now reading only the position's own trace, decision 71): **RIGHT, 79,291 bytes, compute mass 84,681, transient 158,582: accepted**, fee 0.158582 KAS |
| The roll in D's epoch (decision 39) | Again by a loop: no day table of D by the epoch's middle |
| The day note | Written by a loop: 47.6313 KAS |
| Settled and dropped at the day | Settled by a withdrawal of no amount (applied: A 5.2295, B 6.2368 KAS), the ended call dropped, the re-written note's file in the folder (decision 68); one leg, the futures, goes on. One orphan refusal (the side that lost the race) |

## What the run found

Nothing new. The review line's fixes and the option ports change no size that matters on the node (the end of two
legs 79,291 bytes against 78,911 in live run 49). Not run here: a T3.1 token withdrawal disputed through the loop and a
249 token end on this library; the sort's split of a larger position (S1 takes equal sizes and re-pairs the smaller
whole; here both were 2).
