# Live run 37: the three kinds of position on a node, BTCUSDT (testnet-10, 9 December 2026)

The release build of `449ca57` (the integrated head), and the corrections below as they were made. The first run on a
node of a position with a side behind a reserve (249 bytes), of both sides behind, of the one book, and of a disputed
price answered by the committee's posts on the live forms. The market BTCUSDT (Binance USD-M futures and Hyperliquid,
lot 0.001 KAS a point, about 47 KAS a unit), its feed read at each grid time of 100 DAA (`tools/feed/quote.py --tick
100`); a new committee of three members of 12 KAS each, a fourth joined later; epochs of 3,000 DAA. The founder's own
keys on every side. The market's max delay is 100 DAA, the orders' dispute period 600 DAA. The node was quiet (100
sompi a gram in every bucket); a new connection to it from this machine took 4 to 8 s.

## The result

Every kind of position opened, closed and was lied on, and the lie was caught, on the node:

| | both margins in the position (183 bytes) | one side behind its reserve (249) | both sides behind (249) |
|---|---|---|---|
| opened by the one book | yes, with and without a holding fee | yes | yes |
| an honest close at the feed's reading | yes (the fee to its time moved: 0.00169939 KAS, 5 bp a day of 47.87 for 0.071 day) | | |
| a lie of 10 % by one side | judged WRONG and disputed by the loop | (the first lie: not disputed, bug 2) | judged WRONG and disputed |
| the members' posts, the price note, the answer | **4 of 4 members posted; the loop wrote the note (47.67 KAS) and answered: WRONG** | | **the same: WRONG** |
| what the answer paid | the position again (20 KAS), the disputer's bond back (2 KAS), half the stater's bond (1 KAS) to who answered, half in the script's copy | | the position again (2 KAS), the disputer's bond back (0.99 KAS), half the stater's bond (0.50 KAS) to who answered |

Lies 2 to 10 on the way found the bugs below; each ended as the design says where the committee could not answer (the
point lapsed: the position again, both bonds back) and none took anything but the first.

## What ran

| | | accepted in | its transaction |
|---|---|---|---|
| `committee create`, three `member join`, `committee roll` | a new committee (the one of run 26 is not of the pinned templates any more); 36 KAS staked | 3.5 s, 6 to 18 s, 4.7 s | the roll 20,165 bytes |
| `library create --form bilateral` | the 55 scripts of the live kinds, 6 KAS a copy, a registry of eight anchors, three more copies of three scripts (five transactions) | 7.6 s | the genesis 5,834 bytes, storage mass 426,626; fee 0.426626 KAS |
| `order place` twice, `order match` | both in the position, no fee: 1 unit at 47.79, 10 KAS a side | 8.8, 8.3, 7.0 s | the match 4,584 bytes |
| the same with `--fee-bps 5` and `-5` | both in the position, a holding fee: the long rests and asks 5 bp a day; 0.023935 KAS a day from the later landing | 4.1 s (the match) | 4,584 bytes |
| `reserve open` twice | P1's reserve and P2's, 40 KAS each | 7.4 s | 2,388 bytes |
| `order place --reserve`, `order place`, `order match --reserve --take` | one side behind (P1 short), the other in the position (B1, 10 KAS): matched 600 DAA after the order behind landed | 8.8 s | 11,786 bytes, fee 0.023572 KAS |
| two `order place --reserve`, `order match` with two reserves and two takes | both sides behind (P2 long, P1 short) | 7.5 s | 17,487 bytes, fee 0.034974 KAS |
| `position close --feed-log`, a lie (one side behind) | landed; not disputed (bug 2); applied | | 6,667 bytes |
| `reserve withdraw --amount 5` | refused: the reserve keeps 47.53 KAS (the most its long leg's other side can gain) and held 40 | | |
| `reserve deposit --amount 10` | 51 KAS | | |
| `member join` (a fourth member) | 12 KAS; three of four is 75 %, past the quorum of 67 % | | |

## Bugs found and corrected in this run

1. **A statement on a position with a side behind could not wait for the feed**: `position close|liquidate`,
   `withdraw`, `mark` and `close --both` of the 249 form took `--t0` and `--price` only; a time picked by hand landed
   late each time (three refusals, "it would land late"). They take `--feed-log FILE` as the 183 form does
   (`either_cmds::time_and_prices`, through `grid_tick_pick`).
2. **A loop that holds or watches both sides' keys judged neither side's statements**, and answered no dispute of
   them: one side's lie on the other stood and was applied (a delegate watching two participants who trade with each
   other, or one person with two keys). A statement of a key the loop holds is judged, disputed and answered as a
   counterparty's where the side it would harm is also held or watched and the loop's funder did not state it
   (`bwatch::guards_other`, both forms; a unit test).
3. **A member began its log of the chain one selected parent a request** (3,000 requests over a link of a quarter
   second; minutes without a signature), and so did the search of a transaction older than the log (`body_at`, up to
   20,000: a loop that needed a roll's tables answered nothing for an hour). Both jump by the headers' parents of the
   highest levels first (`posts::back_to`; 71 requests at the run).
4. **A committee file written before its transaction was accepted holds no DAA, and was read with no node, in
   silence**; members and loops then looked for the committee in every block of their log. It is read with the node,
   or from the file alone where a later step spent it (`posts::committee_file_at`); a file not read is said.
5. **A member's answers made it miss grid times**: an answer round ran past the next grid time; and its clock, counted
   at 9.5 DAA a second between readings once a minute, fell behind a score that ran at twelve and passed the same times
   over in every member at once (all four missed the time of one lie). The answers run in a thread and on a connection
   of their own; the clock is the DAA score the node notifies (`member run`; the estimate stays for a node that does
   not notify, its rate measured, read every 10 s).
6. **The Indexer rebuilt nothing a loop sharing its folder had read first** (`made []; NOT rebuilt`, an alarm every
   round): the loop moved what was spent to `spent/` before the Indexer read the transaction. The Indexer looks there
   too (`bsync::spent_aside`; test `live37_indexer_cli.rs`).
7. **A dispute's coin held its bond and fees and no change**: the 1.01 KAS a lapse had given back was chosen for a bond
   of 0.96, the change was too small to write, and the dispute was not sent until its time passed. A coin holds 1 KAS
   of change beyond them (`bwatch::coin_for`).
8. `tools/feed/quote.py` called the listening clock of `xag_kas.py` with its old arguments and stopped at once.

## Found, not corrected

- **Three members of equal stake and a quorum of 67 % need all three** (24 of 36 KAS is 66.7 %): one member that
  misses a time makes every dispute at it lapse. A committee for use holds four members or more.
- **A member's or a loop's follower of the committee loses it after a step that is not a roll** (a member's join,
  here) older than its log: it then neither rolls nor posts. Given the newest committee file it goes on. Following
  such a step from the chain alone is open.
- **Epoch tables are written for the epoch of the present only**: a time that no table covered (an hour, here, while
  nobody could roll) can never be answered.
- A new Indexer folder begins at the present; what came before is known from the files given to it (by design).
- `show` of a position with a side behind says a leg's units in the market's scale (100000000 for 1 unit).
