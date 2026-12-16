# Live run 52: O3a on the node, the holder behind its reserve (testnet-10, 16 December 2026)

The release build of `f960076` (O3a merged: decisions 76 to 91) and its library of 83 names, written for this run
(`library create --form bilateral --anchors 8`, nine transactions, 9 KAS a copy). A market of hour 22 (day DAA
650,520,000), its four members on this build. A (`live30-b1`) holds 10 calls at 45 for a premium of 0.5 behind its own
reserve of 50 KAS; B (`live30-b2`) writes them with 25 KAS in the position. Both sides' loops (keep, watch, liquidate,
days).

## The result

| What ran | Bytes | Compute mass | Fee (KAS) | The end |
|---|---|---|---|---|
| A's reserve (`reserve open --held 50`) | 2,388 | 8,958 | 0.008958 | landed |
| A's order naming its reserve, B's order | | | | landed |
| **The match, `KpfOrderMatchBehindOption`** | **5,828** | **8,328** | 0.011656 | landed; the model's numbers exactly (5,828; 8,328) |
| B's surplus by its loop (`--withdraw-surplus`) | 4,759 | 8,159 | 0.009518 | 7.25 KAS at 44.49, its floor what it wrote at the maintenance (22.75 KAS); stood its period, applied |
| The day note of 650,520,000 | | | | written by a loop: 44.5657 KAS, 7,607 DAA after the day (below) |
| The close at the day by B's loop (`KpfBiStateOptionBehind`) | 4,759 | 8,159 | 0.009518 | out of the money: 1 KAS in a note to A's reserve, 22.75 KAS to B |
| Its point 0 disputed by hand | 3,797 | 5,997 | 0.007594 | lapsed unanswered, both bonds back (3,901 bytes; 6,821): see below |
| The close again by B's loop | | | | stood, applied (`KpfStmtApply`, 2,694 bytes; 5,614): the note's file into the folder |
| **The note into A's reserve, `reserve apply-note`** (`KpfResApplyLeftBilateral`) | 6,813 | 10,213 | 0.013626 | the reserve takes in 0.8 KAS (the note's 1 less the applier's 0.2) |
| A second position on the next day (651,384,000): the match | 5,828 | 8,328 | 0.011656 | landed |
| B's withdrawal of 2 KAS by hand, its point 0 disputed from a third key's funds | 4,759; 3,797 | 8,159; 5,997 | | landed |
| **The answer by the end beside the companion, `KpfBiAnswerWithdrawOptionBehind`** (B's loop) | **28,086** | **32,176** | **0.056172** | **RIGHT: the statement stands again** (storage 21,893, transient 56,172); the model's 28,079 and 32,169 to 32,269 |

## What the run found

1. **A dispute funded by the loops' own funder is answered by neither loop.** `statement dispute` makes its funding
   key the disputer. Both loops here share one funder, so each read the dispute as its own and left it (a loop does not
   answer its own dispute); it lapsed. An artifact of the run, not of the scripts: disputed again from a key no loop
   funds, B's loop answered it at once. The loop's rule stands; this note is for whoever runs several loops on one
   funder.
2. **The day note 7,607 DAA late.** The committee had not been rolled for 317 epochs; the loop rolls in D's epoch only
   when it is half gone (decision 39), and the members' posts of the day reached the quorum after the roll. The note
   stays, so the close at the day lands on it whenever it comes; the cost is time. An idle committee could be rolled
   ahead of a day it serves (for the last phase).
3. **Nothing else.** Every size on the node is the model's within a few bytes. The holder behind wrote no line and
   added no coins (decisions 78, 89).

Not run here: B's least step and whole liquidation stated by A's loop (the price stayed near the strike), a series'
order naming a reserve ended at its expiry by the loop, the reserve owner's loop applying the note (decision 90).
