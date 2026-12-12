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

## Corrected after the first part (3 December 2026; the tool alone: no script, artifact or rule changed; read by no reviewer; run on no node)

Notes 1, 2, 4 and 5 above, then review T37 (of `53bb77c` and `54fce3f`, by reading). Every number below is of the
tests' nodes of a script (`node::set_test_wire`, or a transport that answers from a table); nothing was sent to a node.

### 1. A statement waits for the feed's next reading (note 1)

`reserve_cmds::grid_tick_pick`, which every statement with `--feed-log` and no `--t0` goes through (`position withdraw`,
`close`, `liquidate` of both forms, `leg close`, `position split`, `mark`, the token kinds, `reserve call`, the surplus
withdrawal of `leg net`). With a node, where the newest reading of the log is more than 80 DAA old at the node
(`FEED_STALE_DAA`), the command says so in one line ("nothing is stated at it; the next reading is waited for, two of
the feed's intervals at the most (its interval taken as I DAA: WHERE), to DAA D") and waits on the DAA score's
notifications of its own connection, reading the log again at each, asking nothing (`feed_step`). The interval is the
spacing of the log's two newest readings where it is within the members' grid of 100 DAA, else the grid
(`feed_interval`, which says which). A reading that comes is taken as before (the grid time no older than the max delay
less 60, else the next, now waited for 120 DAA of the node's where there is a node, twelve seconds where there is
none). None in two intervals: refused with the old words and "; the feed wrote no reading for N DAA: is it running?".
A wall-clock bound (two intervals at ten DAA a second, and 30 s) ends a wait on a node that notifies nothing.
`--no-wait` refuses at once, as before, and is now taken by the reserve-backed statements as well (they had no use for
it: they wait for no landing). The loop's liquidation passes `--no-wait`, so the loop never waits on a stopped feed.
Without a node nothing changed. Test: `listen_cli.rs` `a_statement_waits_for_the_feeds_next_reading` (the reading
written at 31,112 while the close waits from 31,090: the close of 31,100, at most four `getBlockDagInfo` in all; the
feed stopped: refused at 31,290, "290 DAA: is it running?", fewer than ten requests over the 200 DAA; `--no-wait`: at
once).

### 2. The Indexer of a bilateral registry (notes 2 and 5; part B's departure A1)

`registry sync --dir DIR --lib GENESIS-tx.json --registry REGISTRY-tx.json --node URL` keeps the folder of a library of
the 89 and its registry of bilateral anchors (`crates/kpf-cli/src/bsync.rs`, new). Which family a library is, is read
from its genesis (`bsync::is_bilateral`: an output under its id of one of the fourteen's scripts; a bare id with
`--lib-unchecked` by its registry's anchors); the 75's path is untouched. The folder holds:

- the copies of the 89 scripts that stand, a file each in `DIR/scripts/` (`--scripts DIR/scripts` for the commands),
  rewritten from each listing; the anchors that stand; and the bilateral objects under the registry, each rebuilt from
  the chain and held to its output's script (`hash_spk`): orders and offered sides placed through an anchor (from
  `KpfOrderPlace.place`'s and `KpfOfferPlaceBilateral.place`'s arguments alone), positions of a match (from
  `KpfOrderMatch`'s arguments alone: the terms' 201 bytes, both orders' fields, the units, the price and the marks;
  `bwatch::match_made`), and everything `bwatch::made_of` rebuilds from a spent object of the folder: statements,
  disputes, answers, applications, voids, lapses, dismissals, additions, merges, nets, and now **hand-overs and
  takings** (`Bilateral::passed` from the position's landing, the taking's delta added; what the input shown landed
  at is the script's to hold, not what is made). A close by both makes nothing under the id: it is read as an end, as
  it always was. Spent files go to `DIR/spent/`; one that stood, landed and stands no more with no spender read to
  `DIR/gone/`. The terms a match shows are kept in `DIR/terms/`, and an order's file carries them where known.
- The reading is the reserve-backed folder's (`xcmds::follow`'s shape): the place first (`DIR/cursor.json`), one list
  (the 89 scripts' addresses, the anchors', the folder's objects'), nothing more where no copy and no anchor moved;
  else the copies and anchors walked back from where they stand to where they stood, every operation of the family
  spending a copy. `--catch-up`, `--from-now`, `--begin-from` as before; `--only`, `--market1`, `--dispute-daa`,
  `--bond-bps` and `--exit-daa` refused ("a bilateral registry's folder learns its terms from the matches it reads").
- A match is a trade (`DIR/trades.jsonl`: its market, price and units, side and kind "match"): `market candles --dir
  DIR` draws bilateral matches (asked "if it is small": it was).
- (c) The safety check: `bilateral_lib_check` holds such a library to the 89 exactly (the pinned artifacts of both
  lists) and refuses an output under the id that is none of them with the 75's words ("REFUSED: output N under the
  library's id is not one of the family's scripts"); the 75's `lib_check` is unchanged. `registry create` (and every
  75-only command) given a library of the 89 says what it is and where its registry is made.

**The loop.** `executor run ... --listen --sync-dir DIR2 --sync-registry REGISTRY-tx.json --lib GENESIS-tx.json` keeps
the bilateral registry's folder on its one connection (`xcmds::sync_read` sends a bilateral library to `bsync`). Each
round, after the sync, the loop **learns** (`bwatch::learn`): every object of the watched keys (a position, a statement
on one, a note of the keys) that DIR2 holds and DIR does not, by outpoint, is copied into DIR with an alarm line
"newly watched: FILE (KIND of the position ID; its output TXID:N), learnt from the registry's folder DIR2: watched from
the next round on"; an object of DIR that DIR2 holds in its `spent/` goes to DIR's `spent/`. The next round watches it
(listening: its address is held and "read once"). Tests: `indexer_cli.rs`
`the_indexer_keeps_a_bilateral_registry_and_the_delegate_learns_from_it` (a consistent chain of eight transactions
built at the command line: four orders, two matches, an offer and a taking by a third key; the Indexer begun at `c0`
reads them from the copies' walk in one block: two positions, the taking's position equal to the one its builder
wrote, the four orders and the note spent, four anchors, ninety copies, two trades; a delegate of A begun with no file,
listening, learns the second position and not the first, which the taking made C's; one connection, 17 requests; and
`market candles` draws the two trades); `bsync.rs` `a_library_of_the_89_is_held_to_the_89_exactly`.

### 3. Which file is meant (note 4)

`files::ObjFile::from_json`, which every flag that takes an object's file goes through: a file of no `outpoint` is
named by what it holds. A committee's description: "a committee's description (format kpf-committee/1, what `market
create --committee` reads), not the committee's object: give the committee's object file, the newest `*-committee.json`
that `committee create` or `committee roll` wrote". A market's file, a key's file, a price note and a transaction's
file are named the same way ("give the file of the object (`<tag>-out<N>-<kind>.json`, written beside the transaction
that made it)"); any other says its format. Every bare "no `outpoint`" of `ObjFile` was this one; no other flag had its
own.

### 4. One `executor run` over both forms: not reached

Review T37 came first, as asked. Nothing of it was built: `executor run` refuses both forms in one process as before.

### Review T37, corrected

Each below in the review's order of priority; T37-1 and T37-2 first.

- **T37-1 (high).** `listen::run` counts the slow round from the last round that read the chain (`last_chain`), not
  from the last round of any kind; it is `Wake::all`. `executor run --listen` bounds `--resync-daa` by a third of the
  shortest dispute period watched (`bwatch::shortest_period`): unsaid, it is the smaller of 600 and that third (200 for
  the period of 600); said larger, it is refused unless `--force`, with the number ("At most 200"). A position learnt
  later with a shorter period is held to its third all the same: the plan waits for `chain_at + period / 3` and that
  round reads the chain (`chain_due`). Tests: `listen.rs` `t37_1_deadline_rounds_do_not_postpone_the_slow_round` (the
  review's, made to compile: four chain reads in 2,000 DAA of grid deadlines, where one was); `listen_cli.rs`
  `t37_1_a_slow_round_too_rare_for_the_period_is_refused`. The idle hour's count is now 723 requests (180 rounds of
  four, the check and two subscriptions), where it was 243: the cost the review named.
- **T37-2 (high).** A duty that failed or was not finished schedules a round 5 DAA on, the chain read, the pause
  doubling to 40 DAA while it fails (`retry_soon`, `RETRY_FIRST`, `RETRY_MOST`; a retry of a duty, not a poll); a
  round that finishes everything begins the pause again. Counted: a dispute, answer, shield, lapse, dismiss, void or
  application not sent; the chain not read; a spender seen waiting or not found; a walk cut or short of the present; a
  kept transaction not sent again; a round that returned an error. Not counted: a liquidation not sent (its grid
  deadline comes each 100 DAA), a merge, a net, an offer. A dispute refused for "already spent by transaction ID" waits
  for that transaction to leave the node's waiting transactions (`Node::wait_out`, asked every 2 s, within the
  dispute's time less 60 DAA, a minute at the most) and is built again on the copy at the node then, three times at the
  most. `tcmds::found` already takes a copy no waiting transaction spends where the library has more than one; where
  the node lists one copy of `KpfStmtDisputePoint`, the loop alarms once ("Copy it (`library copy`)"). Test:
  `listen_cli.rs` `t37_2_a_dispute_that_failed_is_sent_again_soon` (the busy copy: sent again in the same round after
  `getMempoolEntry`; another refusal: sent again 5 DAA on). The polling loop already reran every `--loop` seconds.
- **T37-5.** `bwatch::lines` returns nothing where the log has no reading of `t0` and has not passed it: the statement
  is not judged yet and is judged again 20 DAA later (`later`); the times either side serve only once the log has
  passed `t0` without it. Test: `bwatch.rs` `t37_5_a_statement_read_before_its_reading_is_not_judged_on_the_one_before`
  (the review's, as given).
- **T37-6.** Step 0: a kept transaction (a dispute or a liquidation) that is neither landed nor gone and that the node
  does not hold waiting (`getMempoolEntry`) is submitted again while its time lasts, and looked at 20 DAA later; a
  refusal that says "already" is taken as the node having it. Test: `listen_cli.rs`
  `t36_7_a_dispute_that_did_not_land_by_the_last_time_to_dispute_is_killed`, its last assertion (the dispute the node
  does not hold sent again before its kill).
- **T37-3.** Read in rusty-kaspa v2.1.0 (`rpc/service/src/service.rs`, `get_virtual_chain_from_block_call`): a batch is
  bounded at ten mergeset limits of chain blocks (2,480 at ten blocks a second) and, with the accepted ids, truncated to
  the chain blocks whose merged blocks fit, so a batch that is not the last may add fewer than 1,000. A walk (the
  loop's `walk_from`, the reserve-backed `follow` and the Indexer's) now pages until an answer adds the snapshot's
  block or adds nothing (`IdStep::reaches`), never by a count. Where 200 answers do not reach it, the cursor moves to
  the last chain block read with what is left kept (the next round reads on from there; a round 5 DAA on), and it
  alarms; it no longer reads the same 200 answers each round. Tests: `bwatch.rs` `t37_3_a_short_batch_is_not_the_present`
  (a lie in the second of two answers, the first adding one block: read), `t36_1_a_cursor_never_moves_past_...`
  turned round (the cursor at the last block read).
- **T37-4.** The snapshot reads the chain's newest block before the copies' list (the list is never older than the
  place), and the cursor keeps the place before it (`prev`); a walk's map begins there. A spend accepted before the
  cursor while the index still listed its input is in the map. Test: `bwatch.rs`
  `t37_4_the_walk_begins_at_the_place_before_the_cursor`.
- **T37-7.** Where the node refuses the outputs' subscription the loop alarms once and reads the chain every half slow
  round (a slow poll; 100 DAA for the period of 600, a sixth), and says so in every round's line; a new connection
  asks the refused subscriptions again (`offered` reset). Tests: `listen.rs`
  `a_node_that_notifies_no_outputs_leaves_a_slow_poll` (turned: six rounds where four), `t37_7_a_refusal_is_asked_again_of_a_new_connection`.
  Not done: where the node notifies no DAA score, the present is still asked every 30 s.
- **T37-8.** The loop that listens looks at the names of its folder's files every ten DAA (about a second; no request
  to the node, `Listen::folder`); a new file starts a round that reads the chain. Test: `listen.rs`
  `t37_8_a_file_written_into_the_folder_starts_a_round`.
- **T37-9.** A bilateral `buy`/`sell` takes an offered side only with `--feed-log` (its maintenance judged at the feed's
  reading), and says so where there is none; `--force` is not given to `offer take`; the cell's words say that a side
  so taken comes with the margin it holds, nothing of `--margin` added. Test: `switches_cli.rs`
  `a_bilateral_buy_takes_an_offered_side_first_where_it_is_better` (with a feed log; without one, passed over).
- **T37-10.** A crossing order ends four max delays after the present (`CROSSING_LIFE`); where its match is not sent the
  command names the time from which anyone may refund it; `--no-save` with `--submit` is refused. Test: `switches_cli.rs`
  `a_bilateral_buy_meets_each_resting_level_at_its_price`.
- **T37-13.** `ocmds::kill_late` says whether it is done; step 0 keeps a statement whose kill waits for its coin's
  transaction and looks at it again. Test: `listen_cli.rs` `t37_13_a_kill_not_sent_now_is_kept`.
- **T37-12.** An unlabelled `--feed-log` serves the folder's one market from the first round that holds one, kept in
  the state and never given to another; another market is said (`unlabelled_serves`). Test: `bwatch.rs`
  `t37_12_an_unlabelled_log_is_never_given_to_another_market`.
- **T37-11.** The reserve-backed loop that listens waits for the next time of the price grid (plus 30) where
  `liquidate` is asked, and a round that failed is tried again 5 DAA on, the registry read, the pause doubling to 40.
  No test of its own (the round's closure is not reachable from a test without a reserve's world of files and a node).
- **T37-14.** The book prints the asks lowest first (best first, as the help says) and says what its rank leaves out
  (the fee a day, an order's tip, the counter margin; orders of other terms, library or registry that `buy` passes
  over); `told(Cell::Bilateral)` gives the loop's whole command; `ARCHITECTURE.md` names `--fee-bps` and
  `--fee-a-unit` in place of `--fee-max-a-unit`; a dispute sent whose chained answer failed is said as such. Test:
  `switches_cli.rs` `the_one_book_lists_both_forms_with_their_switches`.

### Departures, and why

1. **The interval of note 1's wait is the feed's, read from its log**, not the members' grid alone: a feed of 20 DAA
   that stopped is found in 40 DAA. A log of one reading, or of a spacing beyond the grid, is taken as the grid's 100.
2. **The wait for a later grid time is 120 DAA of the node's where there is a node** (it was twelve seconds of the
   clock): the wait reads the DAA score's notifications and so can be tested on the tests' node; the words of the
   refusal say "in 120 DAA" there and "in twelve seconds" without a node.
3. **The Indexer walks every copy of the 89** (not the fifteen the watch walks): a placement, a match and a cancel spend
   copies of scripts the watch never needed; a copy made by `library copy` is followed too.
4. **What the delegate learns comes at the end of the round**, after the sync: it is watched from the next round, which
   a listening loop holds at once ("read once"). Learning first would delay every round's disputes by the sync's walk.
5. **A taking and a hand-over are rebuilt from the position's landing**, as `Bilateral::passed` writes the side's time;
   a file whose landing is not the chain's (a dry run's file kept by hand) rebuilds nothing, and is said.
6. **T37-1's bound is a third of the shortest period, as the review asks; the review's alternative of refusing above
   `period − 100`** was not taken: a third leaves two more tries in a period.
7. **T37-2's busy copy is waited for in the round**, a minute at the most within the dispute's time: the round's other
   duties wait behind it. Chaining the dispute on the busy transaction's own copy, unconfirmed, is not built.
8. **T37-11 and T37-7's DAA part**: as said above.

### Tests

The whole suite: 1,223 passed, none failed (1,210 at `54fce3f`). New: `indexer_cli.rs` (one), `listen_cli.rs` (five:
the feed's wait, T37-1, T37-2, T37-13, and T37-6 in an old one), `listen.rs` (three: T37-1, T37-7, T37-8), `bwatch.rs`
(four: T37-3, T37-4, T37-5, T37-12), `bsync.rs` (one). Turned round: the idle hour (723 requests where 243;
renamed `an_idle_hour_of_the_loop_listening_is_180_slow_rounds`), the node that notifies no outputs (six rounds where
four), T36-1's cursor that did not reach the present (it moves on), `switches_cli.rs` (a feed log for the offered side,
the expiry, the book's order). `kpf-artifacts check` passes with nothing regenerated; `tools/check-sil-comments.py` is
clean.

### What is left

- One `executor run` over both forms (section 4).
- The Indexer: an order's terms where no match of them was read (an order placed and not matched has a file without
  them, and `order match --dir` cannot use it until a match of those terms is read); `--only KEY`; a reorganized chain
  block (the walk reads added blocks only, as the reserve-backed folder's).
- The loop learns from the registry's folder only what that folder rebuilt: a position that entered before the
  Indexer's first reading is known from files only.
- T37-7: a node that notifies no DAA score is asked the present every 30 s; T37-11 has no test; T37-2's dispute is not
  chained on a busy copy's unconfirmed successor.

### What only a node can show

1. A statement started late in a grid interval waits for the next reading and lands: how long the wait is on testnet-10
   (a reading 1.0 to 1.4 s after its grid time), and that the feed's clock and the command each keep one connection.
2. `registry sync` of the bilateral registry of live run 36 from its genesis: every object of the run rebuilt (the
   taking of the third key, the late void's position), and `node-load.txt`'s count; the scriptPublicKey of a listed
   copy as the node writes it (the Indexer sorts by it: an entry without one is no copy).
3. A delegate begun before a second match learns it within a round of the Indexer's reading, on one connection.
4. The slow round every 200 DAA: the hour's count against 723.
5. A dispute against a copy kept busy by another key's chain of waiting transactions: waited for, built again, landed
   within its time.
6. `getVirtualChainFromBlock`'s batches on testnet-10 (their `added` per answer), and a walk across several.
7. A dispute evicted from the node's waiting transactions (a node restarted under the loop) sent again.

### What argues against it

- The slow round three times a period triples the idle requests (243 to 723 an hour); the review accepts it.
- A busy copy waited for inside a round delays the round's other duties up to a minute.
- The Indexer trusts nothing but the output's script, and so rebuilds only what its folder or the arguments show: a
  library flooded with operations before the Indexer began leaves positions it cannot learn.
- `--no-wait` now means two things on a bilateral statement (no wait for the feed, none for the landing), and one on a
  reserve-backed one.
- The folder is looked at every ten DAA by its names alone: a file rewritten in place (same name) starts no round.
- A retry has no end of its own: a watched object whose spender is never found (spent before the cursor, or by a
  transaction the walk cannot read) keeps a round every 40 DAA that reads the chain, about 3,600 requests an hour,
  for as long as it is said. The duties with a time (a dispute, an answer) stop being tried at their time.

## The chain followed as the reference follows it (3 December 2026; the tool alone: no script, artifact or rule changed; read by no reviewer; run on no node)

Live run 36, second part: the Indexer of a bilateral registry, on the loop's one connection, asked 118 chain answers
and took 74 s for about 1,000 DAA, and the loop watched nothing meanwhile. The readers took a snapshot of the node's
sink and read until an answer added that block; a reorganization set it aside within seconds (an answer of
`getVirtualChainFromBlock` regularly removes one or two chain blocks), and the reading chased the tip. Commit 484c67c
stopped the chase. This builds what the reference project's Indexer does
(`vendor/kob/crates/kobd/src/indexer/follower.rs`, `ingest.rs`, `rpc/window.rs`, `reads.rs`), for all three readers of
the tool.

### What was built, and where

- **One follower** (`crates/kpf-cli/src/follow.rs`, new). Its store is the reader's cursor file (`DIR/watch-cursor.json`
  of the watch, `DIR/cursor.json` of a registry's folder; format `kpf-chain/1`; a file of the forms before is read as a
  chain of one block, its `prev` where it kept one). It holds the chain behind the cursor: each chain block read, the
  node's DAA score when it was read, whether the stored block before it is its parent, and **what the folder did of
  each transaction it accepted** (`acts`: the files written, the files moved to `spent/`, the lines added to
  `trades.jsonl`, the outpoints the transaction spent). The cursor (`hash`) is the newest block the folder applied;
  blocks read after it (`read`) wait, with their accepted ids, for the reader's walk.
- **Each answer is asked from the newest block read** (`follow::read`). Its `removedChainBlockHashes` are taken first
  (`node::IdStep::removed`, read now): held to the stored chain, then what the folder did of each removed block undone,
  the newest first. Then its added blocks are stored, with their ids. **The present** is an answer that adds and
  removes nothing, or one the node did not cut (`IdStep::uncut`: fewer than nine chain blocks, no window asked); never a
  snapshot of the sink. 484c67c's bound is kept for that use alone (`IdStep::reaches`, and its test's words about the
  snapshot's block, are gone): at ten blocks a second an answer that adds nothing needs the request to fall between two
  chain blocks, which a node that answers in 0.6 s rarely gives, and without it a reading chases the tip to its budget.
- **Undone means**, for each kind of file: a file the transaction wrote goes to `DIR/undone/` (its object was never
  made; a name already there is kept and the new one numbered: nothing is deleted or replaced); a file it moved to
  `spent/` comes back (the object stands again), and so does any file of `spent/` whose object's output it spent,
  named in its act or not, as the reference sets unspent what a reverted block spent (live run 44: two loops kept one
  folder, the other loop had moved an option position to `spent/` before this one's act looked, and the position
  stayed spent after its statement was undone; the statement accepted again was never read); a line it added to
  `trades.jsonl` is taken out (the trade was not made); what it spent is the reader's place again (`stood`), and what
  it made is not. A file a later round rewrote (a landing) goes with it. The transaction that the new chain accepts again is read again by the reader's walk, from
  the new block, with that block's landing; one it does not accept stays undone. What is not undone: the terms and
  templates a folder learnt (`terms/`, `templates/`: facts of a template, true whoever matched), the copies' files
  (`scripts/`, rewritten from each listing), and an object moved to `gone/` (see "What is left"; the watch moves one
  there since live run 45: docs/DESIGN-OPTIONS.md decision 42). An object the watch moved to `spent/` because a file of
  the folder says its transaction spent it (decision 41: a statement given by hand) is kept under no block: it comes
  back by the rule above where the reading read that spender and kept its act, else by hand.
- **The failure policy of the reference**, as a command-line tool with folders holds it:
  - a transport error, a timeout, `consensus is currently in a transitional ibd state`, and an answer that removes
    and adds nothing: nothing moves; the reader says so and tries again (the loop's retry rounds, T37-2: 5 DAA,
    doubling to 40);
  - a timeout: the next answers are asked within a window of blue score ahead of the place read
    (`minConfirmationCount` = the sink's blue score less the place's and the window; the reference's `BatchWindow`,
    `follow::Window`: 600 to begin, a quarter after a timeout, halved above 2 s an answer, doubled below 1 s, the
    answer's own wait doubled where it cannot shrink); a request is never repeated unchanged after a timeout;
  - `cannot find header`: the stored chain is walked back by halves (`getBlock`) to the newest block the node knows,
    and what the folder did above it undone; the reading goes on from there;
  - none known, or `retention root`: the reading stops (`gap`, kept in the store) and asks nothing more; every round
    says so, with how to begin again: `--from-now` (the reading begins at the present; what happened meanwhile is
    known from files only) or `--begin-from DIR` (another folder's files and place; a folder whose reading stopped is
    now begun from another, its stopped cursor kept as `watch-cursor-stopped.json` or `cursor-stopped.json`);
  - a removed list that contradicts the stored chain (its first block not the one asked from, or one that skips a
    stored block, or an added block already stored): a gap, nothing changed, never a guess.
- **The three readers** now read the chain first and list after it (review T37-4's order: what the list shows was
  accepted by a block read): the watch (`bwatch::read_chain`, its walk `walk_with`), the Indexer of a bilateral
  registry (`bsync::sync_read`), and the reserve-backed registry's reader (`xcmds::sync_read`, `xcmds::walk_apply`, and
  the reserve-backed executor's rounds, `xcmds::turn`). Each walk takes its map of which block accepted which
  transaction from the store (`Store::map`: the blocks not walked, and the ids of the newest 300 behind the cursor), and
  each transaction applied is kept under its block (`follow::Shot`, `follow::act_since`: the folder before and after).
  Review T37-4 stays closed by those kept ids, where it was by re-reading from the place before the cursor (`prev`,
  gone): a spend the node's index lists after its block was read is in the map of the next round (test
  `t37_4_a_spend_listed_late_is_read_from_the_blocks_kept_behind_the_cursor`).
- **Bounded steps.** A reading takes a budget (`follow::Budget`): answers, bytes, and time by this machine's clock,
  checked between answers. Where it ends short of the present, nothing past the cursor is applied, nothing is taken
  for gone, and the next reading goes on from the last block read: never the same answers again, and the cursor kept
  exactly. In the loop, the duties on the watched keys' own objects run before the registry's folder is read (it was
  already so; `xcmds::SYNC_SHORT` and `Runtime::sync_again` now read the rest in a round 5 DAA later, whatever wakes
  it). What a round costs at most:
  - the watch's own reading: 16 answers, 16 MB, 3 s (`follow::ROUND`), each answer waited for 10 s at the most
    (`ANSWER_WITHIN`; `Transport::call_within`, new): 13 s, and 16 chain requests, two more an answer while a window is
    asked (the place's blue score, the sink's);
  - while a watched object's spender is unread: read on to 200 answers, 256 MB, 30 s (`follow::MISSING`: review
    T36-1, a lie is read whatever it costs);
  - a registry's folder kept on the loop's connection: one `follow::ROUND` a round, after the duties;
  - `registry sync` run alone: 200 answers, 256 MB, 120 s (`follow::COMMAND`), then "run it again".
  In the idle hour the loop asks what it asked: 723 requests; the chain's newest block each round became one chain
  answer from the cursor (179 of them, and the newest block once, where the reading begins).
- **Confirmations.** What a folder holds says its landing (`daa`, the accepting block's score, as before); how deep it
  is is said where it is listed, settled at **100 DAA** (`follow::SETTLE_DAA`, the reference's `settle_depth_daa`,
  about ten seconds): `registry sync`'s count ("N of M settled"), each line of `book` (at `--now` or the node's present;
  "settled (N DAA deep)" or "N DAA deep, not settled"), and `market candles` (each trade of `trades.json` says
  `settled`, and its count). **The watch does not wait for depth**: a lie is disputed as soon as it is read.

### What a reorganization can do to this protocol that it cannot do to an order book

An order book's reorganization takes a fill back. Here every deadline is counted from a landing, and the loop acts on
landings within the dispute period:

1. **A statement's landing changes when its block is replaced** (in time, then late; or the reverse). The landing is
   the new block's: the walk rewrites the file from the new block's header, and the listing from the node's
   `blockDaaScore`. Every deadline the loop keeps (`plan_of`: the period's end, the last time to dispute, the void's
   time, the max delays) is recomputed from the folder's files before and after each round, so after an undo too.
   A transaction sent on the old landing (a dispute, an apply) that the new one refuses is refused by the node, and
   the duty is tried again in a round soon, on the new landing.
2. **A statement accepted in one chain and a conflicting spend of the same position in the other.** The statement's
   act is undone (its file to `undone/`, the position back from `spent/`); the walk then reads the position's new
   spender from the new chain, as any spender. A dispute the loop sent of the statement that is no more cannot land
   (its input is gone): the next round's look at it finds the statement's output gone and drops it from the loop's
   state, as T36-3's look drops any statement that cannot land; its coin was never spent.
3. **The loop's own dispute accepted, then removed.** Its act is undone: the disputed object's file goes to `undone/`,
   the statement comes back from `spent/`. Where the new chain accepts the dispute again, it is read again from the
   new block. Where it does not, the statement stands again and is disputed again in the same round (it is judged
   WRONG, and no dispute of it is waiting: the one that landed left the loop's state when it landed), on **the
   dispute's coin, which stands again** at the funder's address with the first dispute out of the chain (the coins
   are listed again, a notification of the funder's address woke the round). Where the new chain takes the lie out
   too, the position stands again and nothing is disputed; the dispute's coin stands at the funder's. A dispute that
   has not landed when its statement's block is removed is looked at the next round: its statement's output gone, it
   is dropped from the loop's state (nothing to kill: its coin was never spent). Tests: `listen_cli.rs`
   `a_reorganization_undoes_the_lie_and_the_loops_dispute_and_reads_them_again`,
   `a_reorganization_that_drops_the_lie_leaves_the_position_and_the_disputes_coin_standing`. A file the loop wrote when
   it sent a transaction (its dispute's object) is undone with it: what a transaction did is the files it wrote or
   wrote again (`follow::Shot` keeps each file's time and length). Where the statement's block is removed before any
   round read the dispute, and the new chain accepts both (live run W3), the round that undoes the statement's act
   walks the two together: the statement read again is followed at once to the dispute in that round (to `spent/`, the
   dispute's object written with its landing), never left standing behind the cursor nor disputed a second time
   (`docs/DESIGN-TOKEN-LIVE.md`, "As built, a statement and its dispute read in one round"). Where the new chain drops
   the dispute alone, it is sent again as it is, its inputs standing again.
4. **`watch-state.json`.** `unwaited` (the loop's own statements and disputes sent): looked at each round against the
   node (landed, gone, or waiting and sent again, T37-6); a removed one is waiting again, or gone. `wrong` and `voided`
   are kept by the statement's hash while its file is in the folder: a statement undone and not accepted again drops
   them at the round's end; one accepted again keeps them (its hash does not hold its landing). `disputed` (a bond
   lost, by the statement as it would stand again) and `pending` are by hash and unchanged; `known` and the
   latencies measured are not taken back (a measure of a landing that a reorganization moved stays in the last 50).

### Differences from the reference, and why

1. **The stored chain is not every chain block for twelve hours.** The reference keeps every chain block of its reorg
   window in SQLite. A folder keeps a JSON file rewritten each round: the newest 1,000 chain blocks (`follow::DENSE`),
   and beyond them only the blocks the folder did something of, for twelve hours (`REORG_WINDOW_DAA`). A removed list
   is held to the stored blocks as the reference holds it to its table; a removed block the store does not hold is
   counted ("held nothing of the folder's"), and where the stored blocks have a gap (`linked`), allowed there. A
   reorganization deeper than 1,000 chain blocks that removes only blocks of no act is followed without a contradiction
   check of those blocks.
2. **Reading and applying are two steps, not one transaction.** The readers walk back from where the copies stand,
   which needs the chain read up to the present: a reading short of it stores the blocks read with their ids and
   applies nothing. The reference applies each batch in one SQLite transaction. Here the files and the store are
   written one after the other: a process stopped between them reads the span again (applying a transaction twice
   writes the same files), but a move to `spent/` done before the stop and not recorded is not moved back by a later
   undo.
3. **Accepted ids, not whole transactions.** The reference reads every transaction (`getVirtualChainFromBlockV2`,
   verbosity High). The tool reads ids (about 70 bytes each) and fetches only its own transactions, walked back from
   the list of outputs: so the list's index can lag the chain (T37-4), closed by the ids kept behind the cursor.
4. **The window is asked after a timeout only.** The reference bounds every request by its window. The tool asks the
   whole answer (the node's own bound, 2,480 merged blocks) until an answer times out, then windows (the place's
   blue score and the sink's: two more requests an answer) until an answer asked whole reaches the present within
   2 s. An idle round asks one request where the reference would ask three.
5. **The present by an uncut answer**, as above; the reference polls without end and needs none.
6. **No cross-checking node, no failover, no prefetch, no record log**: one node, one connection, a folder.
7. **A budget by the clock** (3 s a round) besides answers and bytes: the loop's rounds must not hold its duties; the
   reference bounds by its window's target time.
8. **`gone/` is not undone.** An object moved there (it stood, stands no more, and its spender was not read) is not
   brought back if a reorganization makes it stand again; whoever holds its file has it (as before).

### Numbers, and where they come from

- **Reorg window: 432,000 DAA** (twelve hours at ten a second): rusty-kaspa's finality depth at 10 BPS (a twelve-hour
  finality duration), and the reference's `reorg_window_hours = 12`. A block deeper is final. The merge depth (one
  hour, 36,000 at 10 BPS) bounds how deep a block can be and still be merged by a new chain.
- **Dense chain: 1,000 blocks**, about two to three minutes; the reorganizations measured remove one or two.
- **Ids kept behind the cursor: 300 chain blocks, 20,000 ids at the most** (T37-4: the index's lag is milliseconds to
  a second).
- **Settle depth: 100 DAA**, the reference's.
- **A round's budget: 16 answers, 16 MB, 3 s; 200, 256 MB, 30 s while a spender is unread; 200, 256 MB, 120 s for a
  command.** An answer: 10 s at the most. The window: the reference's (600 to begin, a target of a fifth of the wait).

### Tests

- `follow.rs` (seven): a reorganization of the newest block and of the one before (acts undone, the newest first, the
  place given back); the chase of live run 36 (the place read set aside: one answer, the removed block taken first; a
  cut answer read on); a cursor the node does not know (rewound by halves, what was above it undone), none known and
  `retention root` (a gap, nothing more asked, kept in the file); a contradiction (the first removed block not the one
  asked from; one that skips a stored block: a gap, nothing changed); transport, IBD, removed-without-added and a
  timeout (nothing moves; the window asked through `minConfirmationCount`); the budget (the cursor kept, the reading
  goes on from the last block read); the settle depth.
- `bwatch.rs`: `a_reorganization_of_the_newest_block_and_of_the_one_before_is_read_again` (the lie's act undone and the
  lie read again from the new block, its new landing); `t37_4_...` (as above); T35-3, T36-1 (both), T37-3 turned to
  the store (the cursor the newest block read, not the dag's sink; nothing applied past a reading short of the
  present, which goes on next round).
- `indexer_cli.rs`: `the_indexer_follows_a_reorganization_of_the_newest_block_and_of_the_one_before` (the bilateral
  Indexer: (a) the newest block set aside and both its transactions accepted again 30 DAA later: the taken position
  made, its landing the new block's; (b) only the note's placement accepted again: the taking not made, its file in
  `undone/`, the position it took back from `spent/`; (c) the two newest set aside and accepted again: the second
  match's position and trade at the new landing, two trades);
  `the_reserve_backed_reader_follows_a_reorganization_of_the_newest_block_and_of_the_one_before` (a reserve opened and
  a position on it: the newest block not accepted again, the position's file in `undone/`; both set aside and accepted
  again 40 DAA later, at the new landing).
- `listen_cli.rs`, on a test's node of a chain (`Mini`: it takes the transactions sent in a block at the next score,
  lists what stands, answers the chain and the blocks, and sets blocks aside at a score): the loop's own dispute
  removed (above; the lie read from the chain, disputed, the dispute read; the two blocks set aside; the lie read again
  at 31,060 and disputed again on the coin that stands again);
  `a_reorganization_that_drops_the_lie_leaves_the_position_and_the_disputes_coin_standing` (neither accepted again: the
  position back from `spent/`, the lie's statement and the dispute's object in `undone/`, no dispute sent after, the
  dispute's coin standing);
  `a_registry_far_behind_is_read_a_round_at_a_time_after_the_duties`
  (a registry's folder 1,800 chain blocks behind, sixteen answers a reading at the most, at least twelve readings; a
  lie landing meanwhile is disputed in the round its notification woke, before that round's answers of the registry);
  the idle hour (723 requests, as before) and the notified round turned to the chain answer.

The whole suite: 1,236 passed, none failed (1,223 at 484c67c). `kpf-artifacts check` passes with nothing regenerated;
`tools/check-sil-comments.py` is clean.

### What is left

- `gone/` is not undone (difference 8); an object made in a stretch the folder never read is known from files only.
- What the reserve-backed executor sent itself (`turn`'s expected copies) is not walked and so not kept as an act: a
  reorganization of its own transaction is seen as a copy that moved, and read; its own files are not moved to
  `undone/`.
- A reorganization deeper than 1,000 chain blocks is held to the act blocks only (difference 1).
- The crash window between the files and the store (difference 2).
- Of review T37's list: one `executor run` over both forms; T37-7's DAA part; T37-11's test; T37-2's chaining on a busy
  copy.

### What only a node can show

1. How often an answer of testnet-10 removes blocks, how many, and whether a removed block's transactions come back in
   the same answer's added blocks (the follower undoes and reads them again either way).
2. A reading at the tip: how many answers a round asks (one where the last was uncut), and whether the node at ten
   blocks a second ever gives an answer that adds nothing.
3. `cannot find header` and `retention root` as rusty-kaspa v2.1.0 words them for `getVirtualChainFromBlock` and for
   `getBlock` of an unknown hash (the follower reads "cannot find header", "retention root" and "node rejected the
   request").
4. Whether `minConfirmationCount` bounds the answer with accepted ids as it does V2's (the reference's test is of V2).
5. The bytes of an answer at testnet-10's traffic, and a round's time against the 3 s budget.
6. The Indexer of live run 36 again on the loop's connection: the round's time, with the duties first.
7. A dispute whose block a reorganization removes on testnet-10: accepted again by the new chain (the usual case on a
   DAG), read again with its new landing.

### What argues against it

- The store is rewritten each round: about 70 KB for 1,000 dense blocks, more with ids behind the cursor (300 blocks'
  ids) and much more while a long backlog is read (every id of the blocks not walked, kept until the walk).
- A round's clock budget makes how far a round reads depend on the machine.
- The present by an uncut answer is the node's when it answered: a block accepted a moment later is read in the next
  round, not this one.
- Undo moves files a user may have opened; `undone/` grows and is never pruned.
- Two requests an answer more while a window is asked.

## Live run 36, second part (testnet-10, 4 December 2026; the release build of e154a18)

A delegate's watch loop for key A, on one connection, for 40 minutes: `executor run --dir W --watch-for A --listen
--node URL --sync-dir IDX --sync-registry REGISTRY-tx.json --lib GENESIS-tx.json --from-now ...` (the library of 89 and
its bilateral registry); then `buy` without `--reserve` by key B against A's resting order.

### What ran and worked

1. The Indexer on the loop's connection: the round that read a new order took 5.1 s and 4 chain answers (74 s and 118
   before the follower of the section above).
2. A real reorganization was followed without complaint: "26 chain block(s) added, 3 removed" in one round.
3. `buy` without `--reserve` placed a crossing order and sent its match in 12.6 s: a position between A and B.

The load of the 40 minutes: 1 connection, 96 requests (getUtxosByAddresses 34, getVirtualChainFromBlock 24,
getBlockDagInfo 14, getSinkBlueScore 13, getBlock 4; 5 subscriptions begun and 2 ended); 4,259 notifications of the DAA
score and 11 of outputs; 104 kB sent, 5.74 MB received. 8 of the chain answers in that time removed blocks.

### Two defects, as found

**1. The match was never read, the position was never made in the Indexer's folder, the watch never learnt it, and no
alarm said so.** The loop's lines (`run/live36/w3/loop.txt`):
- round 8 (DAA 639768480): the crossing order read ("af8a09c4 KpfOrderPlace: made [bilateral order, bilateral
  anchor]"); "read to DAA 639768480: 4 calls ... 2 of the library fetched, 1 of this registry; WARNING: 1 transactions
  of the library are older than the span read"; then "1 object(s) of the folder stand no more and what spent them was
  not read: moved to IDX\gone".
- round 9 (DAA 639768528): "the chain: ... 26 chain block(s) added, 3 removed; at the node's present"; "nothing moved
  in the registry since the last reading (every copy of a script and every anchor stands where it stood): no
  transaction fetched"; again one object to `gone/`; the folder: 0 positions, 0 orders, from then on; "no alarm".

`IDX/gone/` holds both orders, the resting one (61f6cd71) and the crossing one (af8a09c4); no position, no trade.

The cause, in `crates/kpf-cli/src/bsync.rs` at e154a18. Since review T37-4 the reader reads the chain first (line 463)
and lists the node's outputs after (line 474): the list is newer than the chain read, and the match landed between the
two. The walk from the list met the match's copy, whose transaction no block read accepted, and counted it as older
than the span read (line 213: it was newer). The resting order, which the list showed spent, went to `gone/` as an
object "whose spender was not read" (line 418). Where every copy and anchor stood was then taken from that list (line
513): the next round compared against a place that already held the match's copy, saw nothing moved (line 485) and
never fetched the match; the crossing order, written in round 8 and spent by the match, went to `gone/` in round 9.
The window is not rare. A node lists the outputs of a transaction its virtual block accepts, at the virtual's DAA
score, before any chain block accepts it; a chain answer names it only once one does. Every transaction is in the
window for a moment.

**2. An order the Indexer rebuilds has no `template`, so `book` and `buy` do not see it.** The placer's own file holds
the terms' 201 bytes; an order read from the chain shows their hash alone (`KpfOrderPlace.place`'s arguments). `book`
passed over an order's file without `template` silently, and `buy` read resting orders with `order_at`, which refused
it: with only the Indexer's folder, `book --dir IDX --market M.json` said "nothing on the book" and `buy --dir IDX`
found nothing to meet.

### Corrected (4 December 2026; the tool alone: no script, artifact or rule changed; read by no reviewer; run on no node)

**Where the copies stood is the chain read's (rule 2): `follow::Place`, one for the three readers.** Where the copies
and anchors stood is what stood at the cursor: the place before, less what each transaction walked spent, with the
copies and anchors it wrote. A copy or an anchor the list shows, written by a transaction no block of the store
accepted, is ahead where it landed within `AHEAD_DAA` (100) of the present: it never enters the place, what stood
before stays (its spender may be that transaction), and the reading owes it. Landed earlier, it is older than the
stored chain: taken as standing, and said once. One written by a block read and not walked (the watch walks only where
a watched object went) stands. With nothing ahead, what stood, is listed no more and was written by no block of the
store leaves the place. Where a reading begins, what landed at the present or after is ahead (`Place::at_begin`). A
transaction walked that changed no file is kept as a light act (what it spent) for the newest 1,000 blocks, so that a
reorganization that removes it gives the place back.

**Nothing is put aside while its spender may lie beyond the reading (rule 1): `bsync::classify`.** An object of the
Indexer's folder that the list does not show, that landed and was asked for, is owed: in a reading short of the
present; while anything is ahead; and, for an object the folder saw standing or made (its spender came after the
cursor), until three readings to the present (`OWED_ROUNDS`) and 100 DAA have passed with nothing ahead. Its spender is
then older than the stored chain, and only then does it go to `gone/`, with an ALARM line that names it and says why.
A file given that the folder never saw standing goes at once where nothing is ahead, as before, and is said. The store
keeps the objects owed (`owed`, each with the DAA it was first owed at and the readings since), what the folder saw
standing (`objects`) and the outputs under the registry not rebuilt (`unrebuilt`).

**Never silent (rule 3).** Every reading of `registry sync` prints an `OWED:` line for each thing owed (what landed
after the reading; each object spent whose spender is not read yet; each output under the registry not rebuilt, while
it stands) and an `ALARM:` line for each thing said once (what went to `gone/`, what is older than the chain read, a
transaction not found in the blocks its chain block merged); its summary ends "it owes nothing" or "it OWES N".
`xcmds::SYNC_OWES` gives them to a loop that keeps the folder: the lines said once are alarms of that round, the owed
lines an alarm every round until the next reading, and where the folder owes what landed after its reading a round
soon reads on (5 DAA, the pause doubling to 40 while it owes: review T37-2's), within the round's budget. Round 8 of the
run would now have owed the match's copy and the resting order, read on 5 DAA later and made the position there.

**The other two readers (rule 4).**
- The reserve-backed registry's (`xcmds::sync_read`, and its executor's rounds, `turn`). Rule 2 was broken the same way
  (`set_ops("stood", &seen.stand)` at line 635 of e154a18, `std::mem::take(&mut seen.stand)` at line 1280; `out.lost`
  counted a newer transaction as older): corrected with `Place`, `walk_apply` returning what each transaction spent and
  wrote. Rule 1: its `registry sync` puts nothing aside (kept); its executor's rounds moved a file the node had not
  listed for ten minutes to `gone/` whatever the reading: now only in a round that read to the present with nothing
  ahead. Rule 3: its `registry sync` prints the same `OWED:` and `ALARM:` lines (an object of its folder that the list
  does not show is said while it is there) and gives them to a loop; its executor prints them in its round's lines.
- The watch's (`bwatch::read_chain`). Rule 2 was broken (`stood = snap.stand.clone()` at lines 1855, 1937 and 1949; the
  place where a walk stopped at its bound, `top`, took the list's copies too, line 1952): a lie that landed between the
  chain and the list of copies was never walked, and every round alarmed that its spender was not found and asked a
  human for it. Corrected with `Place` (the copies listed with their landings); `top` holds no copy ahead. Rule 1: the
  watch never moved a watched object aside (kept); where something is ahead, a spender not found is said as not read
  yet and read in a round soon. Rule 3: as it was (it alarmed every round).

**The terms of an order (defect 2).** `registry sync --market M.json` (one or more; the loop gives it the markets of
`--feed-log MARKET=FILE` named by their files): an order that shows its terms' hash alone is held to each market given
at the tool's dispute period and bond rate (600 DAA, 1,000 basis points) and at those the folder knows (of the terms
learnt from matches, and of its positions); where one hashes to it, its file gets its `template` and the terms are
kept in `DIR/terms/`. An order no terms known here hash to is said, with its price and what is left ("of terms not known
here"). `book` holds such an order to the market's terms at the pairs the folder knows and lists it, or says it beside
the book; `buy` and `sell` hold it to the terms the user's own order would have (`--market`, `--dispute-period`,
`--bond-bps`), meet it where they hash to it (the terms kept in `DIR/terms/` for the match), and pass over, and say, one
of terms not known here; `order_at` (`order match`, `order cancel`) reads a file without `template` by the terms its
folder keeps. What stays unknown: an order whose market no reader was given, or whose dispute period and bond rate are
none the folder knows and not the user's: a hash is not reversed.

Where: `crates/kpf-cli/src/follow.rs` (`Place`, `AHEAD_DAA`, `OWED_ROUNDS`, light acts), `bsync.rs` (the reading,
`classify`, the terms), `xcmds.rs` (`Owes`, `SYNC_OWES`, the reserve-backed reader and its executor's rounds),
`bwatch.rs` (`read_chain`, the loop's alarms and reading on, the markets given to the folder), `bilateral_cmds.rs`
(`order_terms`, `book`, `buy`, `order_at`, the help), `lib.rs` (the help of `registry sync` and `book`),
`docs/RUNBOOK.md`.

### Tests

- `follow.rs`: `the_place_at_the_cursor_is_the_chain_reads_and_never_the_lists` (ahead, older, a walked transaction, what
  leaves the place with nothing ahead, a reading that begins).
- `listen_cli.rs`, on the test's node of a chain (`Mini`, which now can list ahead of its chain answers, land
  transactions between a chain answer and the list after it, land empty blocks, and list the outputs' scripts):
  `a_match_that_lands_between_the_chain_and_the_list_is_read_and_learnt` (the run's own sequence: A's resting order read;
  B's crossing order and the match land between the chain reading and the list at 31,050; at 31,053 the node sets the
  four newest blocks aside, the three the Indexer read among them, and accepts both again in one block: the position is
  made in the Indexer's folder, one trade, both orders spent, nothing in `gone/`, the resting order's file with its
  terms, the delegate holds the position, nothing owed at the end);
  `a_list_ahead_of_the_chain_for_rounds_in_a_row_puts_nothing_aside` (the chain answers stop before five blocks for 50
  DAA while the list shows them: three readings or more in that time, and the same end).
- `indexer_cli.rs`: `an_order_the_indexer_read_is_on_the_book_and_met_by_buy` (two resting orders of A read by an
  Indexer given the market's file and no key: one of the tool's terms on `book` and met by B's `buy` from that folder
  alone; one of a dispute period of 700 DAA said beside the book and passed over by `buy`, as of terms not known here);
  `an_object_whose_spender_is_older_than_the_chain_read_goes_to_gone_only_then` (a file the node never listed goes at
  once; one the folder saw standing is owed for three readings and 100 DAA, then goes).
- The three tests of the run's defects fail on e154a18's source: "the match's position made in the Indexer's folder:
  []"; two readings, not three, while the list was ahead; `--market` unknown.

The whole suite: 1,241 passed, none failed (1,236 at e154a18). `kpf-artifacts check` passes;
`tools/check-sil-comments.py` and `tools/check-words.py` (on the files touched) are clean.

### What is left

- `gone/` is still not undone; a file that went there with an ALARM comes back by hand.
- An object owed stays owed while anything is ahead: on a registry whose list is always ahead of the chain read, an
  object whose spender is older than the stored chain is said every round and never put aside.
- An output not rebuilt leaves the store where a transaction walked spends it, or where its own transaction is undone;
  a reorganization that undoes its spender does not bring it back.
- The Indexer's list is two or three calls (50 addresses a call): a transaction landing between them can make a copy
  look unmoved while an object it spent is gone. That object is owed and read on; a copy that left the place so is then
  said once as older than the chain read when its spender is walked.
- `bwatch::walk_from` (a test's copy of the watch's reading) still takes the list for the place.
- The reserve-backed executor's own sends are still not walked (as before).

### What only a node can show

1. How often the list is ahead of the chain read at a round on testnet-10 (the run met it once in 40 minutes, at a
   match), and by how much: `AHEAD_DAA` of 100 takes an output the virtual block accepted to be named by a chain answer
   within ten seconds.
2. Whether such an output is listed at the virtual's DAA score and then again at its accepting chain block's (the
   reader takes either).
3. The round that reads on: that 5 DAA later the chain answer holds the match, and what it costs.
4. A list of two or three calls against transactions landing between them.
5. Run 36's sequence again: an order met by `buy` while the delegate's loop and its Indexer run, the position learnt
   within a round or two, `book` and `buy` from the Indexer's folder alone.

### What argues against it

- Owed lines are alarms: an ordinary landing inside the window makes one round of alarms (read on 5 DAA later), and a
  busy registry may alarm often.
- A round that reads on asks four or five requests every 5 to 40 DAA while something is owed.
- The rule that puts an object aside (three readings and 100 DAA with nothing ahead) is chosen, not read from the
  chain.
- `buy` writes `DIR/terms/` where it meets an order of its own terms without `template`, and the Indexer rewrites an
  order's file to add its terms: a read of the folder is no longer free of writes.
- Light acts make the store larger: one act a transaction of the library walked (what it spent), for 1,000 blocks.

## Live run 36, third part: the corrections on a node (testnet-10, 4 December 2026)

The release build of `94fe5b1`. The same library, registry and keys. The delegate's loop for key A with the Indexer
of the bilateral registry on its one connection, both begun from the present with empty folders.

| | | |
|---|---|---|
| `order place` by side B | read by the Indexer from the chain; **`book --dir` of the Indexer's folder alone shows it**, its terms resolved from the market's file | the second defect, corrected |
| `buy` by side A, from the Indexer's folder alone | a crossing order at the resting order's price and its match | 21.1 s for the two |
| the Indexer, the round after | the list was ahead of the chain read again, as in the second part: "1 copy or anchor output(s) the node lists were written by transactions the chain read does not hold yet" and "stands no more and its spender is not read yet (owed ...)", both alarmed; read on; **"KpfOrderMatch: made [bilateral position]"** | the first defect, corrected: nothing went to `gone/` |
| the delegate | **"newly watched: ... learnt from the registry's folder"**: one object of the watched key | |
| a reorganization | "112 chain block(s) added, 3 removed (2 of them held nothing of the folder's)": followed | 32 of the chain's answers in 17 minutes removed blocks |
| a false close by side B on the learnt position, 3 % off the feed | **disputed by the delegate 3.6 s after it landed** | |
| the lapse | refused once by the node ("is an orphan where orphan is disallowed": the loop chained on an output not yet at the node), sent again by the retry round, and the point lapsed: the position again, both bonds back | |

**The load** over 10,150 DAA (about 17 minutes), with an order, a match, a dispute and a lapse in them: 1 connection;
387 requests (`getUtxosByAddresses` 162, `getVirtualChainFromBlock` 137, `getBlockDagInfo` 27, `getSinkBlueScore`
25, `getBlock` 16, and the rest); 57 rounds. It is about four times the first part's rate (296 requests in 64
minutes): the slow round comes every 200 DAA where it came every 600 (review T37-1), the Indexer reads on the same
connection, and what a folder owes starts a round soon. The loop that polls every 2 s would have asked about 2,500 in
that time (computed).

Found: the loop's first lapse was refused as an orphan and sent again a round later; a statement command started by a
slow shell is still refused where its grid time is past ("it would land late"), which is right, and the run's script
now asks the node its score and sends at the next grid time. Not run: a statement killed, the fee under congestion, a
citation, a position with one side behind a reserve on a loop that listens.
