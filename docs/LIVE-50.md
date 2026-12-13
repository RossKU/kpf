# Live run 50: two drops on one day note, and the migration at the command line (testnet-10, 14 December 2026)

The release build of `51a3c54` (live run 49's finding 1 fixed: decisions 67 to 69), on the library of 78 of live run 49.
A market of hour 0 on BTCUSDT's feed (variant 27, day DAA 648,000,000), its four members with `--day-notes`. Two
covered calls of different keys on it, each an option position merged with a futures position and kept by both sides'
loops (`keep,watch,days`):

| | the option | the futures |
|---|---|---|
| CC1 | `live30-p2` writes `live30-b1` 2 calls at 49 (premium 0.4) | `live30-p2` long 2 against `live30-b1` |
| CC2 | `live30-b2` writes `live30-p1` 2 calls at 49 (premium 0.4) | `live30-b2` long 2 against `live30-p1` |

## The result

The day note: 47.9372 KAS, written by a loop (the calls ended out of the money).

| what ran | the end |
|---|---|
| The settlements at the day | Both applied: CC1 A 14.7439, B 6.0561; CC2 A 14.9930, B 5.8070 KAS |
| The drops on one note (decisions 67 to 69) | Each loop wrote the re-written note's file into its folder ("the day note written again"); each other folder followed its note file to where the note stands ("names ...:1, which stands no more: a reading of the note spent it and wrote it again"). The two drops went one after the other: **no refusal** (live run 49: 84 refused as orphans). Each 7,529 bytes, 0.015058 KAS. Both positions go on with the futures leg alone; both folders hold the newest note |
| The migration (decision 56), at the command line | `market create --from` a copy of the old BTCUSDT futures market onto the committee that writes day tables: a new book (hour 23). An order on the old book: refused, naming the new file; `book --market OLD` lists the new book |

## What the run found

1. Nothing new: live run 49's finding 1 is fixed on the node.
2. A settlement sent with 20 DAA left of its max delay is refused by the tool (three times here), sent again at the next grid time: noise in the log, nothing lost.
3. Not run here: a liquidation of a merged position, the step of several legs, a dispute of a settlement.
