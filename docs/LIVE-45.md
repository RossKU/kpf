# Live run 45: the loop's new duties on option positions (testnet-10, 12 December 2026)

The release build of `7c0759b`:
- the undo after a reorganization, which brings back what the undone transaction spent (`129013c`);
- the loop's remaining duties on an option position: decisions 35 to 40 of DESIGN-OPTIONS (`0298596`).

The setup:
- **Market.** A market of hour 10 on BTCUSDT's feed, with day DAA 647,496,000.
- **Members.** Four members ran `member run --answer --post-days` **without `--day-notes`**, so the note was the loops' to write.
- **Positions.** Two call positions and one lone order, each kept by both sides' loops (`executor run --dir DIR --keys K --key K --listen --committee CO --feed-log M=oracle.jsonl`):

| | units, strike | holder (A), writer (B) | margins at the match (A, B) | the loops' jobs |
|---|---|---|---|---|
| P5 | 2 at 47, premium 1.5 | `live30-b1`, `live30-p2` | 3.5, 20 | A: `keep,watch,liquidate,days`; B: `keep,watch,days --withdraw-surplus` |
| P6 | 2 at 49, premium 0.3 | `live30-p1`, `live30-b2` | 1.1, 6 | A: `keep,watch,days`; B: `keep,watch,liquidate,days` |
| lone order | 1 long at 49, expiry 647,475,600 | `live30-p1` | 0.7 | P6's folder |

P6's holder set its line to exercised by hand, `position withdraw --amount 0 --line exercised`, before the loops started.

## The result

The day note was 48.00825 KAS. P5 ended in the money by 1.00825 KAS a unit; P6 ended out of the money.

| what ran | the end |
|---|---|
| The writer's surplus (decision 36) | B's loop withdrew 15.9614 KAS, everything above its floor at grid time 647,474,900. A's loop judged it right, and B's loop applied it: A 2.2712, B 5.2674 KAS. |
| The lone order at its expiry (decision 35) | The owner's loop cancelled it at its expiry. |
| The day note by the loop (decision 40) | No member wrote the note. Three loops built it once the members' posts reached the quorum; one landed, about 2,300 DAA after the day, and the others found it standing. No second note. |
| P5 closed at the day | Both loops closed at the note's price. One close landed and both applied, the second refused at the node. A 2.5165 KAS (0.5 and 2 × 1.00825), B 5.0221 KAS. |
| P6 closed at the day | B's loop closed it (landed 647,498,892), and it was applied at 647,499,631: A 0.5, B 6.6 KAS. |
| The reorganization (LIVE-44, finding 12) | An apply of P5 was undone ("1 back from spent/") and read again where the chain accepted it again. |

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `position withdraw` (the loop's, the writer's surplus) | KpfBiStateOption | 0.011766 | 5,883 |
| `order cancel` (the loop's, a series' order at its expiry) | KpfOrderCancel | 0.005811 | 2,621 |
| `day write` (the loop's) | KpfDayTable / KpfDayNote | 0.012536 | 6,268 |
| `position close` (the loop's, at the day) | KpfBiStateOption | 0.011766 | 5,883 |
| `statement apply` (the loop's) | KpfStmtApply | 0.005198 to 0.005614 | 2,599 to 2,694 |

## What the run found

1. **A position spent before the loop starts stays live in its folder.** The hand line statement landed about 1,300 DAA before the loops started. The loops know what was spent before their first round only from the folder's files, so neither saw the statement. Its files were then copied into the folder by hand. The loops read and applied the statement, but the spent position file stayed in the folder as a live position. At the day, both loops tried to close it every round: the node refused 255 transactions as orphans. Building those closes also delayed the real position's close by about 600 DAA. Being fixed.
2. **A statement file with no DAA alarms every round** ("give --node, or its DAA"), although the loop runs with `--node`. This happened 473 times in Q2's folder, where a statement had been copied in by hand after the reorganization of LIVE-44. Being fixed: it will be confirmed at the node, as a day note is (decision 31).
3. **A cancelled series order stays in the folder.** The owner's loop cancelled it, but its file stayed. The other side's loop raised "not refunded" twice, then went quiet. Being fixed.
4. **Three loops built the same note.** One landed; the other two were not sent or were refused (the day table was spent), at no cost.
5. **Not run here:**
   - the holder's line set by the loop (decision 37), and coins before D − T (decision 38), because the loops learned of P6's exercised line only 1,800 DAA before the day;
   - the roll in D's epoch (decision 39), because the members roll every epoch;
   - a refund of another's expired order (decision 35), because the owner's loop cancelled it first.
