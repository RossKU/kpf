# Live run 36, first part: the offered side, the late statement's split, a loop that listens (testnet-10, 3 December 2026)

The release build of `53bb77c` with the feature `bilateral`. The first run on a node of step 3's offer notes
(`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`), of `KpfStmtVoid` as review T35 left it, and of the connection that
listens (`executor run --listen`, `node daa --listen`). The founder's own keys on every side. The feed read at each
grid time of 100 DAA by a clock that listens (`tools/feed/xag_kas.py --tick 100`). The market's max delay is 100 DAA,
the orders' dispute period 600 DAA. The node was quiet: its fee estimate stood at 100 sompi a gram in every bucket.

| | | accepted in | its transaction |
|---|---|---|---|
| `library create --form bilateral` | a library of 89 scripts, 9 KAS a copy (810 KAS locked), and a bilateral registry of eight anchors | 3.3 s (two transactions) | 8,096 bytes, storage mass 399,985; fee 0.399985 KAS, on the mass a block counts (live run 35's third note) |
| `order place` twice, `order match` | long and short, 2 units, margin 6 KAS a side; matched by a third key at 18.30 | 7.8 s, 3.2 s, 4.3 s | 2,028 and 2,268 bytes; the match 4,590 |
| `executor run --watch-for A --listen` | a delegate's loop for side A, with a third key's coins: one connection, subscribed to the DAA score and to the outputs of what it watches; its first round asked 7 requests | | |
| `position close --side b --force`, a lie | side B states a close 3 % off the feed (A paid 4.909 KAS where about 6.0 was due); bond 1.2 KAS. The tool waited for it to land: "landed: the statement stands" 87 DAA after its time | 10.0 s with the wait | 3,486 bytes |
| the loop's dispute | **read from the notification of the position's output, judged wrong at its price, disputed**: 4.9 s from the statement's landing to the dispute's | | the dispute's bond 14.4 KAS with the statement's object |
| the loop's lapse | nobody answered the price (no member signs on this testnet): at the DAA score the folder waited for, the point lapsed, the position again, both bonds back | a round of 1.9 s | |
| `offer place` | **side A offered by a note beside the position**, price 6 KAS, the note 5 KAS | 4.3 s | 2,864 bytes, storage mass 49,754 |
| `offer take` | refused before any signature: the position's 12 KAS pass half the least stake of the committee's quorum (22.11 KAS) | | |
| `offer cancel` | the note ended by its leaver, all it held back | 7.9 s | 2,742 bytes |
| `order place --small` twice, `order match --small`, `offer place --gift 0.2` | a position of 1 unit, margin 4 KAS a side, and side A offered for 4 KAS | 3.5 s, 3.2 s, 3.4 s, 4.7 s | the note 2,868 bytes |
| `offer take --delta 0.5` | **a third key takes side A by its own signature alone**: the leaver paid 8.8 KAS (the price 4, the note's 5 less the gift 0.2) | 4.3 s | 2,750 bytes |
| `position close --side b`, built and held, `node submit` | a right close of side B (bond 0.8 KAS) built at its grid time and sent 307 DAA after it: accepted by the node, out of its time | | 3,486 bytes |
| `statement void` | **the late statement ended by a third key, the split of review T35**: 0.1 KAS to whoever ended it (in its change), 0.175 KAS into the other side's margin (the position's output 8.5 to 8.675 KAS), 0.525 KAS back to the stater; nothing burned | 4.3 s | 2,631 bytes, compute mass 6,911, storage mass 25,517; fee 0.006911 KAS at the relay floor |

**The load, as the loop counted it** (`node-load.txt`), over 12,443 DAA (about 21 minutes) with one dispute and one
lapse in them: 1 connection opened; 124 requests (`getUtxosByAddresses` 74, `getBlockDagInfo` 27, `getBlock` 6,
`getVirtualChainFromBlock` 3, `getMempoolEntriesByAddresses` 3, `getFeeEstimate` 2, `submitTransaction` 2, 4
subscriptions begun and 3 ended); 12,452 notifications of the DAA score and 9 of outputs; 58 kB sent, 3.55 MB
received. Idle, a slow round every 600 DAA asked 4. Left running, over 38,308 DAA (about 64 minutes) in all: the
same one connection, never made again; 296 requests; 38,294 notifications of the DAA score. The feed's clock: one connection, 2 requests, then nothing asked.
The loop that polls every 2 s would have asked about 3,100 in that time (computed: 5 a round by its test, 30 rounds
a minute); it was not run here.

Shown by this run of what only a node could show: the subscriptions' frames are the node's; a notification of outputs
names a covenant's address; a round starts at the DAA score the folder waits for; a statement past its time is refused
before it is sent ("it would land late") and one sent is waited for until it stands.

Found on the way:

1. **A statement command is refused where the feed's last reading is more than 80 DAA old**, and does not wait for the
   next reading. A reading takes 1.0 to 1.4 s to make; a command started in the last part of a grid interval, or by a
   slow shell, is refused and has to be sent again. It should wait for the next grid time, as a liquidation does.
2. **The Indexer was not run on the loop's connection.** `registry create` and `registry sync` refuse the library of
   89 ("output 76 under the library's id is not one of the family's scripts"): the registry's folder is kept for a
   library of the 75 alone (part B's A1; `DESIGN-SWITCHES.md`'s review, SW-3). `--sync-dir` is tested offline only.
3. A lie disputed where no committee answers costs its stater nothing: the point lapses and both bonds go back. Known
   (no member signs on this testnet); a committee's citation was not run.
4. `offer place --committee` and `offer take --committee` ask the committee's object file, and answer a committee's
   description with "no `outpoint`": the message should say which file is meant.
5. The delegate's folder learns no new position of the watched key by itself (part B's A1): the second position was
   not watched.

Not run: a statement killed (`statement kill`: on a quiet node every statement landed); the fee under congestion
(items 4 and 15 of step 3's lists); a merge of two fresh positions of two markets; `--reoffer`; a shield; a dispute
answered by a citation and `--resume`; a flood of the library's copies against the loop; the reserve-backed loop
listening; the connection made again after a drop.
