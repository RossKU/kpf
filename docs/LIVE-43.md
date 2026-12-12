# Live run 43: O1 on a node, a committee that writes day tables, a day note, an option's life (testnet-10, 12 December 2026)

The release build of `91df257` (O1 of docs/DESIGN-OPTIONS.md: the new committee, the seven option scripts in the
library of 74, the command line of a series; the members' one note a day), a new committee (`committee create --days`,
epochs of 3,000 DAA, a stake bound 25,926,000 DAA after its last epoch), four members of 12 KAS each running `member run
--answer --post-days --day-notes`, a new library of its 74 scripts. Markets of the committee on BTCUSDT's feed, their
hour chosen by the feed text's words (its id's first eight bytes modulo 24). A call of 2 units, strike 47.5 KAS, its day
at hour 23, held by `live30-b1` (A) and written by `live30-b2` (B).

## The result

| what ran | the end |
|---|---|
| the committee, four joins | 48 KAS of stake; a price needs 32.16 KAS |
| the members' rolls | every epoch (one of four racing members lands; the others are refused); a roll whose window holds an hour writes that hour's day table (1 KAS) beside its four epoch tables |
| the day of hour 22 (DAA 647,064,000) | the day table written by the roll at the day; all four members posted; the note at 47.37675 KAS, 234 s after the day; four members wrote four notes (fixed in `91df257`) |
| the day of hour 23 (DAA 647,100,000) | one note, 47.3918 KAS, 212 s after the day; a second writer refused at the node, a third read the day table spent for a note and wrote none |
| the series' orders and their match | 1 KAS of premium to B's margin at the match; A 0.5 KAS, B 11 KAS; the base of every bond 11 KAS |
| A's close at the day note (`position close --day-note`) | at a grid time after the note (DAA 647,105,900), at the note's price: the call out of the money, 0.5 KAS to A, 11 KAS to B |
| its application after the dispute period | the position ended, the stater's bond of 2.2 KAS back |

| | transaction | fee (KAS) | bytes |
|---|---|---|---|
| `committee create --days` | the committee | 0.002083 | 353 |
| `member join` | KpfCommitteeDay | 0.044422 | 22,211 |
| a roll (four epoch tables; and a day table) | KpfCommitteeDay | 0.050214; 0.050628 | 25,107; 25,314 |
| a day note's writing | KpfDayTable | 0.012776 to 0.013688 | 6,388 |
| `library create` (74 scripts), the registry, three copies | | 0.415009 (the genesis) | 7,487 (the genesis) |
| `order place --series` (holder, writer) | KpfOrderPlace | 0.005923, 0.005921 | 2,353, 2,351 |
| `order match --series` | KpfOrderMatchOption | 0.010438 | 5,219 |
| `position close --day-note` | KpfBiStateOption | 0.011766 | 5,883 |
| `statement apply` | KpfStmtApply | 0.005468 | 2,658 |

## What the run found

1. A day is the first DAA of an epoch (36,000 is a multiple of 3,000), so its table is written by the roll of that
   epoch, which cannot land before the day: the members' posts wait for it. The note stood 212 to 234 s after the day.
2. Every member wrote a note of the day where one serves (4 KAS for good where 1 does). Fixed in `91df257`: a member
   that finds the day table spent for a note (at the first output, where a roll writes it after the committee and its
   epoch tables) writes none, and leaves one waiting at the node to land.
3. A close stated at the day itself cannot land: a statement lands within its max delay (100 DAA) of its time, and the
   note is written minutes after the day. The close is stated at a later grid time at the note's price (the CLI waits
   for its lock time: given a time two grid steps ahead, it landed 61 DAA after it).
4. A roll's storage mass reached 204,985 (six coins of 1 KAS of the member's key spent into five outputs): accepted.
5. The library of 74 holds 84 outputs of 8 KAS: 672 KAS a library.
6. Not run here: the loop's duties on an option position (merged after this run, `f41cf12`), a call in the money, a
   dispute of an option statement, a liquidation by R.
