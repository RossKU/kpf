# Live run 44: the loop on option positions, a call in the money, a dispute answered by the day note, a liquidation by R (testnet-10, 12 December 2026)

The release build of `42dde77` (O1 with the loop's duties on an option position, `f41cf12`), the committee of live run
43 and its four members (`member run --answer --post-days --day-notes`) moved to a market of hour 2 on BTCUSDT's feed
(day DAA 647,208,000). Two series of it: calls at 46 and at 47.5 KAS. Three positions, each kept by `executor run
--dir DIR --keys K --key K` of one side or both:

| | units, strike | holder (A), writer (B) | margins at the match (A, B) | the loop(s) and jobs |
|---|---|---|---|---|
| P1 | 2 at 46 | `live30-b1`, `live30-b2` | 0.5, 13 | A's: `watch` (then `keep,watch`) |
| P2 | 2 at 46 | `live30-p1`, `live30-p2` | 0.5, 13 | A's and B's: `keep,watch` |
| P4 | 4 at 46 | `live30-p1`, `live30-b2` | 0.5, 9.29 | A's: `keep,watch,liquidate` |

## The result

The day note: 47.5281 KAS (band 47.5281 to 47.5281, spread 10 bp). The calls ended in the money by 1.5281 KAS a unit.

| what ran | the end |
|---|---|
| P4: the loop's liquidation by R before the day | B below its line at 47.4550 (grid time 647,171,500): the least step that restores, 2.9375 of 4 units cut, the fee 0.697 KAS; applied by the loop after 600 DAA: A 1.6681, B 2.7731 KAS, the position goes on with 1.0625 units |
| P4: the loop's close at the day note | at the note's price, applied by the loop: A 1.7457, B 2.6954 KAS |
| P2: the close at the day note by both loops | one close landed (DAA 647,216,531), the other refused at the node (its position spent); applied at 647,217,219: A 3.5562 KAS (0.5 and 2 x 1.5281), B the rest |
| P1: a false close by B at 46.5 (by hand, t0 647,214,500) | A's loop judged it WRONG (point 2, the day's price) and disputed it (a bond of 2.6 KAS) |
| P1: the answer | A's loop answered by the day note (read and written again): WRONG, the position again, half of B's bond to the answerer's funder |
| P1: the loop's close at the day note | (`keep` added) at the note's price, applied: A 3.5562, B 9.9438 KAS |

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `position liquidate` (the loop's, by R) | KpfBiStateOption | 0.011766 | 5,883 |
| `position close` (the loop's at the day; and B's false one) | KpfBiStateOption | 0.011766 | 5,883 |
| `statement dispute` (the loop's) | | 0.008118 | 4,059 |
| `statement answer` by the day note (the loop's) | KpfBiAnswerPriceOption | 0.057848 | 4,446 |
| `statement apply` (the loop's) | KpfStmtApply | 0.005468 to 0.005613 | 2,658 to 2,693 |

## What the run found

1. **A written call matched at the least margin can stand below its line at once.** The match asks the writer for
   the maintenance rate of the notional (9.6 KAS for 4 at 47.5, 9.2 for 4 at 46), while R of a call in the money is
   the move of the price itself and more (`units x (P(1 + r) - K)`). P4 was liquidated in the loop's first round after
   its match. The match does not hold the writer to R at the match's price. Open: whether it should.
2. **The loop finds day notes only as files in its folder**, and nothing puts them there. All three loops raised the
   alarm "no day note ... is in the folder" until the member's file was copied in by hand. Being fixed: the loop finds
   the note on the chain.
3. **The member's note file has no DAA** (written before its transaction is accepted), so the loop, which reads its
   folder without the node, refused it until the DAA was written into the copies by hand. The member also writes the
   file to the default `kpf-out`, not its `--dir`.
4. **Judging without a note falls back to the feed.** A's loop judged B's 46.5 WRONG at the feed's reading of the day
   (47.5281, the note's own price) before any note was in the folder, and disputed; the answer needed the note.
5. **The answer by the day note costs five times the others**: a storage mass of 57,848 (its outputs are small beside
   the inputs). For the last phase.
6. **Both sides' loops close at the day.** One lands; the other is refused at the node at no cost. The loser's retry of
   the apply was refused as an orphan after the winner's apply had landed (noise in the log, nothing lost).
7. **A close stated by hand needs its t0 by hand.** Given a grid time two steps ahead, the command refused ("usable
   from ... about 5.0 s") instead of waiting as in run 43; given the present grid time, it landed too late. The next
   grid time, sent within 25 DAA after a grid time, landed.
8. **A series order cannot be cancelled** (built after the run: decision 34 of DESIGN-OPTIONS). `order cancel` reads the order's terms from a futures market file and takes
   no `--series`. Three orders of a failed match (12.6 KAS) wait for a series cancel.
9. **The fixes, run again** (`6323151`, `f06dcd5`): Q1, a call of 2 units at 46.5 on a market of hour 4 (day
   647,280,000), kept by both sides' loops with no file copied by hand. Each loop found the day note on chain (47.43435
   KAS) from the day table's writing and wrote its file to its folder; B's loop closed at the note (landed 647,282,652,
   A's close refused at the node, the position spent) and applied it (647,283,278): A 2.3687 KAS, B 11.1313. On that
   day two members wrote two notes: the newest writing was not yet read at its chain block, and the member took it as
   not written (`2392596`); fixed in `f06dcd5`, the round reads again. Then two markets of one hour (m10 and m11, day
   647,316,000), four members on each: one note each (47.6063 KAS); a member that read the table spent for the other
   market's note alone wrote its own, one that read its own market's wrote none.
10. **Decisions 32 to 34 on the node** (`5ab7d7c`): the three orders of finding 8 refunded after their expiry (`order
   refund --series`, each landed); P4's terms (4 at 46, the writer's 9.25) refused by the writer's guard at the price
   file's 47.6427 (the writer's due 2.7192 KAS against R); B's withdrawal of 1 KAS from Q2 (2 at 46, day 648,180,000)
   with `--next-grid`: the next grid time chosen (the present left under 50 DAA), waited for 3.1 s, landed.
11. **The end answered beside the companion, on the node.** B's withdrawal of 0.3 KAS from Q2 (right) disputed at
   point 0 by hand (A's key); answered by hand: RIGHT, the statement stands again, a quarter of the disputer's bond
   (0.7155 KAS) to who answered. 28,479 bytes, compute mass 32,569, storage mass 31,570, fee 0.056958 KAS: accepted (the
   paper's 3.1 asked 10 kB; the node takes it).
12. **A reorganization the loop did not come back from.** The withdrawal landed (DAA 647,356,025), a reorganization took
   it out and the chain accepted it again; both loops moved its file to undone/ and did not read it again for more than
   4,800 DAA, so neither saw the dispute of it, and the stater's loop did not answer (answered by hand, 11). Fixed in
   `129013c` (an undo brings back from spent/ every object the undone transaction spent, named in its act or not:
   LIVE-36, "Undone means"); seen on the node in live run 45. The four refusals of a hand dispute in 10's run ("not at the node") were likely the same.
13. Not run here: a put, the exercised line, a protective hedge, a dispute of a liquidation, more than one leg (O2).
