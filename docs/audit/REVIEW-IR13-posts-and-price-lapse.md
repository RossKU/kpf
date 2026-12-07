# Review IR13: form P (the members' posts) and P_PRICE as built (7 December 2026)

Corrected on branch `par/ir13` (8 December 2026): `docs/RESEARCH-COMMITTEE-ONCHAIN.md`, section 11, "As built, the
corrections of review IR13". The tests below now hold the corrected behaviour (their assertions marked "THE
CORRECTION"); IR13-11 is left to the founder.

**Scope.** Commits `944c2ef..cf29c71` (branch `par/ir13`): form P on the tool's side and the two script changes of
branch `par/lib` (`docs/RESEARCH-COMMITTEE-ONCHAIN.md`, sections 9 and 10). Read: `crates/kpf-protocol/src/post.rs`;
`crates/kpf-cli/src/posts.rs` (the reader's log, the walks, a member's round, its roll and retire, `price post`,
`price posts`); the posts pass, the legs pass and the forfeit pass of `bwatch.rs`, the lapse paths of `bwatch.rs` and
`bwatch_either.rs`; `member run --answer` in `ccmds.rs`; `price write --from-chain` in `ncmds.rs`; the epoch bound in
`entrance.rs` and the commands that warn; `contracts/KpfStmtDisputePoint.sil`, `contracts/committee/KpfCommittee.sil`
(`roll`, `join`, `topUp`, `forfeit`, `charge`, `slash`), `contracts/committee/KpfEpochTable.sil`; the tests
`post_engine.rs`, `auditPP_price_lapse.rs`, `posts_cli.rs`, `par_tool_cli.rs`. Nothing was sent to a node.
`docs/PRINCIPLES.md` holds over this page: nothing here adds a party; members, writers and loops are participants and
the committee.

Marks: **(m)** measured by the test named; **(c)** computed here (`node -e`); **(e)** estimated. Ten DAA a second.
Fees at the tool's relay floor (100 sompi a gram). The testnet's committee parameters (`CommitteeParams::testnet`):
an epoch of 3,000 DAA, four epoch tables of 1 KAS, a member's least stake 10 KAS, a top-up's least 1 KAS, a quorum of
6,700 bp. The world of the tests: three members of 30, 22 and 15 KAS (a price needs 45).

**What holds.** A post proves nothing a script does not check again: the attest refuses a changed price. A position's
legs are held to the statement's own transaction before a member believes them (`Shown::holds`): forged legs are
passed over. Two prices of one key are found only where both signatures verify, and a member's journal of signing
refuses it a second price of a time. The script change of `P_PRICE` is exactly
the page's, and every lapse and every answer's bound in the tool waits `Pointed::lapse_age()` (Checked 1). The findings
are about whether the members' prices reach a note at all: the reader's view of the chain, the files a loop is given,
the walks' bounds, and the budget.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR13-1 | high | CLI | A reader's log of the chain begins thirty chain blocks behind the sink the first time it is needed, and a transaction is read only from a block of that log. A loop reads posts only while a price is disputed in its folder, so the loop that should write the note, begun a few seconds after the posts landed, reads none of them; `price posts` and `price write --from-chain` by hand read none; a member started (or restarted after five minutes down) after a dispute landed never sees it. 9.2 b's "reads it where its coin still stands" is not so |
| IR13-2 | high | CLI | Anyone tops a member up by 1 KAS (no key). From the next roll every member's loop and every writer's loop finds no epoch table of a time (they look only for the member table of the files they were given): no post, no roll, no note, until each is restarted with the newest files. One top-up an epoch, 288 a day; a griefer that is a member tops itself up and pays fees alone |
| IR13-3 | high | CLI | The members read a hint-less dispute's market from the legs at a side's address, by a walk of at most 96 transactions, the largest id first, depth first. Side A, disputing B's right liquidation with no hint, lands 96 self-transfers at its own address whose last id sorts above the legs': B's legs are never read, nobody posts, the right statement lapses. 0.16 KAS a hold (m) |
| IR13-4 | medium | CLI | Where the legs are not read, the hint names the market. A self-position's statement, disputed by the griefer's other key with a hint, makes every member of any market of the committee post; the budget, 1 KAS a day a key for all its markets, is gone after 551 disputes (m; about 16 KAS of the griefer's fees, two self-positions, c), and the members are silent everywhere for the rest of the day |
| IR13-5 | medium | engine | The roll one epoch back lets stake that joins after a lie was disputed price the lie's epoch: D joins with 140 KAS after the lie of 11,800, the roll to 12,000 serves 11,800, D alone is its quorum and its note at twice the price is taken. Chargeable by anyone with the bond; a slash takes the judge's NO total at the most |
| IR13-6 | medium | engine | Members' loops roll each epoch and pay the four tables' 4 KAS, meaning to take them back at `nf + 3E`; `retire` asks no key, and anyone retires them first: 1,152 KAS a day at the testnet's parameters (c), against the page's 11 to 20 |
| IR13-7 | low | reading | The walk from a dispute back to the statement's own transaction stops at eight steps; each earlier dispute of the statement answered RIGHT adds two. A griefer that disputes a statement four times (three bonds' worth lost) and then its price with no hint leaves the members no market |
| IR13-8 | low | reading | Node load: a member re-reads everything each round (the dispute walks, 104 transactions a price dispute, every member's posts), and a round runs on every change at the two dispute addresses, which every library on the network shares |
| IR13-9 | low | reading | `member run` signs the present grid time when it starts, however late in the grid (a later price under t0); the kept file `price-T0-KEY8.json` names no market, so one key's two markets in one folder (the default folder) overwrite each other's and one of them has nothing to post |
| IR13-10 | low | reading | The epoch bound is a refusal at `committee create` and a warning at the terms; the scripts do not hold it. What breaks past it is narrow: a time with no roll to its epoch or the next before someone rolls past it. A committee rolled every epoch serves a period up to 4,450 |
| IR13-11 | low | reading | Every member's signature is public now: whoever writes a note (the liar too) picks p within the spread of the posts, and two notes of one time race to the answer. A stater's price may so pass up to twice the spread in its favour |

---

## IR13-1 (high): a reader begun after the posts landed reads none of them

**Path.** No call of the node gives a transaction by its id (9.2 b), so a reader keeps a log of the chain's accepted
ids (`posts::ChainLog`) and reads a transaction only from the block of its log that accepted it (`posts::body`: `let
Some(acc) = map.get(id) else { return Ok(None) }`). A new log begins thirty selected parents behind the node's sink
(`BEGIN_BACK`), and a log older than `KEEP_DAA` (3,000) begins anew. The walks (`txs_at`, `disputes_of`) start from the
coins the node lists, but each coin's transaction is read through `body`: a coin whose transaction landed before the
log began is passed over, standing or not.

A loop begins its log in `posts_pass`, and only where a price is disputed in its folder (`ChainLog::at` has no other
caller in `bwatch.rs`). So:

1. **The writer of the note.** The stater's loop (for RIGHT) learns of the dispute at its next round: a listening loop
   in seconds, a polling one at a grid time or later. The members post about 6 to 7 s after the dispute where they
   listen (the page's 3.6 to 4.9 s and 2 s). Thirty chain blocks are a few seconds at ten blocks a second (e). A
   writer that begins its log after that misses every post that landed before; the members do not post again (their
   journal and the chain say they did); the point lapses at `P_PRICE`. The same for the disputer's loop (for WRONG) wherever its
   first posts pass of the dispute comes more than those few seconds after the posts.
2. **By hand.** `price posts` and `price write --from-chain` begin a log in `--dir` (default `kpf-out`): they read the
   posts of the last few seconds, or of a log some command kept in that folder within five minutes.
3. **A member.** `disputes_of` reads a dispute through `body` too. A member whose answer loop starts, or starts again
   after five minutes, after a dispute landed never sees it, though the dispute may wait 1,800 DAA (`P_PRICE`) for its
   post. A member restarted with new files (IR13-2) is so blind to the disputes in flight.

The page says the opposite: "a reader begun after a post landed reads it only where its coin still stands at its
address, or while it waits" (9.2 b). The test's node holds fewer than thirty chain blocks in every test of
`posts_cli.rs`, so each log there began at the root and read the whole world.

**Numbers** (m, `ir13_1_a_reader_begun_after_the_posts_landed_reads_none`). B's right close of 33,500 is disputed by a
stranger at 33,530; the three members post at 33,540 (a block at 33,545); the chain grows by 31 empty blocks. B's loop
begun at 33,535 reads the three posts at 33,580 and writes the note at 10 KAS. The same loop with a fresh folder at
33,580: "0 of the 3 member(s)", no note; it cannot read the dispute's own transaction either and writes the legs again
for a dispute that carries them. `price posts` with a fresh folder: "0 post(s) of them read", no price; `price write
--from-chain`: refused, "no price from the posts". Every post's change still stands at its member's address.
(m, `ir13_1_a_member_started_after_the_dispute_landed_never_sees_it`): members 1 and 2 post (37 KAS of the 45 needed);
member 0, holding its kept signature of 33,500, starts its answer loop 31 blocks after the dispute and says nothing of
it; A's loop reads two posts and no quorum.

**Proposed correction.**

1. Begin a log where the oldest transaction it may need landed, not thirty blocks back: a dispute may be answered until
   `landed + max(P, P_PRICE)`, so a reader of a dispute's posts needs the chain from the dispute's landing (which is
   at most `maxDelay + P` after its t0; the last answer 2,500 DAA after t0 at the tool's terms), and a reader of
   disputes the chain from `now - max(P, P_PRICE)`. Walk back by DAA score, not by a count of blocks.
2. Keep the log of every loop that holds a position read on each round (one `getVirtualChainFromBlock` from its tip),
   whether or not a price is disputed, so that it never begins late; and a member's log likewise across restarts.
3. Where a coin stands at an address read and its transaction is not in the log, say so (the reader cannot vouch for
   what it did not read) and look for its block by the coin's DAA score.
4. Correct 9.2 b, and give `posts_cli.rs` a chain longer than thirty blocks.

## IR13-2 (high): a top-up by anyone stops every loop until it is given new files

**Path.** A member's loop and a writer's loop find the epoch table of a time t0 among the tables they were given
(`--epoch-table`), else at the node among the tables of the same member table as a given one, another `from`
(`posts::table_for`: `EpochTable { from, until, ..t.s }`). A member's roll begins from the committee's file
(`--committee`) or a roll of that file found at the node (`committee_live`). Both fail once the member table changes,
and the page tells the operator to give the newest files (9.2 f, 9.6.3). What the page does not say is who can change
the member table: `KpfCommittee.topUp` is anyone's, no key, at least 1 KAS, to any taken member, once the committee
UTXO is 20 DAA old. A join of an empty member (10 KAS), a leave and a forfeit change it too. The change is in every
table the next roll writes.

So a griefer that tops up any member by 1 KAS in an epoch makes, from the next roll on, every `member run --answer`
and every loop's posts pass, given the files of before, find no table of the new epoch's times: no member posts, no
member rolls ("give its newest file"), no writer reads posts. It lasts until every operator, members and every
participant's loop, restarts with the newest committee and table files; one top-up an epoch keeps it so. The griefer's
1 KAS goes into a member's stake; a griefer that is a member (10 KAS of stake) tops itself up and pays fees alone, its
KAS back when it leaves.

**Numbers** (m, `ir13_2_a_top_up_by_anyone_stops_the_posts_until_every_loop_is_given_new_files`). A stranger tops member
2 up by 1 KAS at 33,060; the committee is rolled to 36,000. B's right close of 36,100 is disputed. Each member's loop
with the files it began with: "not posted for DAA 36100: no epoch table of the committee covers DAA 36100 at the node"
and "NOT ROLLED ... give its newest file"; B's loop: "the members' posts ... were not read: no epoch table of the
committee covers DAA 36100 at the node". Member 0 given the newer table posts at once. To keep every epoch so: 288
top-ups a day (c), 288 KAS into stakes and a top-up's fee each.

**Proposed correction.**

1. A reader that follows the committee's own output (9.6.3's "before mainnet", now): the committee's covenant id is
   known; its UTXO is listed at the address its state gives, and a reader that cannot rebuild the address after a
   change can follow the lineage by the id (the node's listing of that id's outputs, or the chain's spends of the last
   known output in the reader's log). Then the tables of any epoch are rebuilt from the committee's member table and
   held to the node by their address.
2. Until then, a member's loop and a loop's posts pass say, at every round after a change of the committee they can
   see (its known output spent), that their files are stale, as an alarm, not a line among others.
3. Say in the page that `topUp` is anyone's and that every operator's files go stale with it.

## IR13-3 (high): a side fills the legs' walk with its own transactions

**Path.** A dispute with no hint and no legs is answered only once a loop that holds the position writes the legs at a
side's address (9.2 c, 9.6.1). The members find those legs by `txs_at(n, log, net, &[a, b], t0)`: the coins standing at
the two sides' addresses that landed at t0 or later, sorted by transaction id and taken from the largest, each walked
back depth first along the spends of coins of the two keys, at most `WALK_MAX` times the keys, 96 transactions in all.
One of the two addresses is the griefer's own when the griefer is a side: the losing side of a right liquidation, which
is who holds one.

So A disputes B's right liquidation with no hint, and lands at its own address after t0 a chain of 96 self-transfers
(one input, its change back to A) whose last id sorts above the legs' (A varies the last one's payload: a few tries
where it answers B's legs, about 65,536 where it builds the chain first and aims at an id beginning `ffff`). The walk
pops A's last transaction first, follows its 95 ancestors, and stops: B's legs are never read. The members say "carries
no hint, and its market is not read yet: no legs of the position are published yet" every round until the point lapses
at `P_PRICE`; B's loop writes the legs once (a mark) and reads no post. A chain of 96 needs 96 acceptances in sequence
(a block's transactions do not spend each other): about 10 to 20 s at testnet-10's pace (e), within the 700 DAA a
dispute may come after t0, or begun at t0. Several shorter chains, each tip ground high, add up the same.

**Numbers** (m, `ir13_3_a_side_fills_the_walk_with_its_own_transactions_and_the_legs_are_never_read`). B's right close at
10 KAS, disputed by A with an empty payload at 33,530; the members' loops, running from 33,540, find no legs and post
nothing, as built; B's loop writes the legs at B's address (in a block at 33,552); A lands its 96 transactions at
33,560 to 33,655, the last one's id above the legs'. At 33,700 the three members still post nothing (without A's
transactions they read B's legs and post: `posts_cli.rs`, `a_right_close_griefed_with_no_hint_is_answered_right_from_posts`); B's loop at 33,710 reads "0 of
the 3 member(s)" and does not write the legs again; at 35,931 the point lapses, the close undone. A self-transfer of A
at the relay floor costs 167,800 sompi (m); the 96 cost 0.161 KAS (m), A's coins otherwise its own.

**Proposed correction.**

1. The legs travel with the statement, not after it: the stater's own `state` transaction carries `kpf-legs-1` in its
   payload (the tool writes it; the reader already reads that transaction in `statement_of`), so no walk over addresses
   a side controls is needed. A stater whose tool omits them has made its own right price unanswerable from posts, which
   is its loss, not the other side's lever. Payloads are paid by the byte: about 0.0001 KAS a leg (e: about a hundred bytes, as the hint's 81).
2. Not enough alone: reading the standing coins before walking any back, or passing over payloads that are not
   `kpf-legs-1`, still leaves a bound a side fills with coins or with legs of its own making at its own address; the
   bound has to be on an address no side writes to.
3. And the dispute's builder in every tool writes the legs; a member treats a price dispute that carries none as the
   griefer's and says so, as it does.

## IR13-4 (medium): a hint makes the members of any market post, and the budget runs out

**Path.** Where `market_read` fails (the statement's legs neither in the dispute's payload nor at a side's address,
IR13-3; or the statement's transaction not in the member's log, IR13-1), a member takes the market of the hint where the
hint's time is the dispute's own. The hint is the disputer's. So a dispute of any position of a library the members
serve, whose sides publish no legs, makes the members of whatever market of the committee the hint names post their
price of that time. Every member's posts pay from one budget, `--post-max` a day (1 KAS by default), counted from the
key's journal of posts (`KEY.posted.jsonl`), so one for all the markets a key serves. Once it is spent the member posts
nothing ("NOT POSTED ... beyond --post-max") for a rolling day.

The griefer's cheapest source of disputes is a position of its own two keys: a statement each 2,601 DAA (332 a day), its
price disputed by its other key with a hint, the point lapsed by itself, both bonds back. A member's round runs on every
change at the dispute scripts' addresses, so disputes a few seconds apart each make a post of one record.

**Numbers.** (m, `ir13_4_a_hint_naming_another_market_makes_its_members_post`): a stranger's dispute of B's close, a
statement of market X, hinting market Y of the same committee: Y's member posts its price of Y for 33,500; X's members
post nothing. The post of one record cost the member 181,300 sompi, read from its journal: 1 KAS pays 551 posts (m;
275 at twice the floor). (c): a dispute that lapses costs its griefer a statement, a dispute and a lapse, about 0.010
+ 0.0095 + 0.0095 = 0.029 KAS (`docs/ECONOMICS-AS-BUILT.md`): 551 disputes are about 16.0 KAS a day (8.0 at 275), from
1.66 self-positions. Every
member posts for every dispute, so the one stream empties every member at once.

**Proposed correction.**

1. Post on the hint alone only for a dispute whose position's legs cannot be read because the statement is not in the
   log, never where the legs are merely unpublished; and count hint-alone posts against a budget of their own, smaller.
2. A budget per market and per library, and a post's priority by what the position holds (the bond at stake), so a
   stream of cheap disputes does not spend what a large position's dispute needs.
3. Say in the page what silence costs: a member out of budget is a member silent at every price.

## IR13-5 (medium): a quorum bought after a dispute prices the epoch before it

**Path.** A roll to `nf` writes tables of `[nf - E, nf + E)` with the member table as it stands. A member that joined
after the roll to `nf - E` is in them, and so signs every time of `[nf - E, nf)`, times before it joined (10.5). The
builder accepted it as "a false price by a quorum, which is chargeable". It is chargeable: `KpfCommittee.charge` is
anyone's with the bond and checks the member's signature of the market and time, not the table of that time; the judge's
stake refutes it and `slash` takes the member's stake up to the NO total of that verdict (`takeOf`): what the judge's
stakers risked, not what the price moved.

What is new is the order of events. Before, a quorum that answers a time had to stand at that time's epoch, before the
lie it would cover. Now a liar lies in the last part of an epoch, waits to see whether its lie is disputed, and only
then buys the quorum: with free members a join of about twice the stake standing (J >= 0.67 (S + J): J >= 2.03 S, c) makes the joiner alone the quorum
of the next roll's tables, which serve the lie's time. Its note of that time and the honest members' note (from the
earlier table) are both valid; whichever answer lands first decides (two notes of one time, `docs/ARCHITECTURE.md`,
review T11's D1). The honest answer comes first where the members post in time; the liar needs it delayed past the
epoch's end (IR13-1 to IR13-4, a busy epoch table, or a lie at the epoch's last grid time).

**Numbers** (m, `ir13_5_a_quorum_bought_after_a_dispute_prices_the_epoch_before`). The three members' note of 11,800 at
10 KAS is taken beside the roll to 9,000's table. D joins at 11,900 with 140 KAS; the roll to 12,000 serves [9,000,
15,000) with a quorum of 139 KAS of 207 (c): D alone. D's note of 11,800 at 20 KAS is taken beside it; the three
members make no quorum of it. Before the roll reached back, the roll to 12,000's table did not serve 11,800. A charge of
D's price by anyone is taken. On the testnet a quorum costs about 136 KAS of stake against the 67 standing (c), held until the exit's
release (`from + E + U`, two hours).

**Proposed correction.**

1. A table of `[nf - E, nf)` written by the roll to `nf` holds the member table of the roll to `nf - E`'s epoch for
   those times: the roll keeps the previous table's hash in the committee's state and writes it into the tables beside
   the new one, and `attest` takes for `t0 < nf` only members of the previous table. About the size the page estimated
   for the window (e), a new committee.
2. Or a joiner's signature counts only for times after its join: the member table keeps each member's join epoch, and
   the table's attest refuses a bit of a member that joined after `t0`'s epoch began.
3. Until either: say it in 10.5 as an attack with its order of events, not only as a joiner's risk.

## IR13-6 (medium): anyone retires the tables a member's roll paid for

**Path.** Recommendation 4 as built: where no table covers the present, a member's loop rolls the committee, paying
the epoch tables (`epochTables x epochTableValue`, 4 KAS on the testnet) from its key, and retires them at `nf + 3E`
"their carriers back to its key" (`retire_duty`). `KpfEpochTable.retire` asks no key and names no payee: whoever sends
it at `tx.daa >= until + (until - from)` takes what the table holds. A watcher that retires every table at its first
DAA (a lock time it can sign in advance) takes every roller's 4 KAS. The member's loop finds its table gone and says
nothing (`table_at` finds none; the loop's journal keeps the line).

**Numbers** (m, `ir13_6_anyone_retires_a_members_roll_and_takes_its_tables`): the roller paid 4 KAS; a stranger retires
a table at 18,000 (9,000 + 3E) and takes its 1 KAS. (c): one roll an epoch, 288 a day: 1,152 KAS a day taken from
whichever member's loop rolls, against the page's "11 to 20 KAS a day a committee" (4.4). Since the window reaches
back, three rolls' tables stand at once: 12 KAS of the rollers' coins.

**Proposed correction.**

1. `retire` pays what a table holds to a key the roll wrote (the roller's, in the table's state: a new template, which
   `KpfPriceWrite`, `KpfPriceWriteExpiry` and `KpfFeePay` pin), or burns all but a small reward.
2. Or the loops roll only where a disputed time needs a table (the window reaches back, so "a roll at the first dispute
   is enough", 10.5), not every epoch, and the page counts what a retire-taker takes.

## IR13-7 (low): eight steps back to the statement

**Path.** `statement_of` walks from the output a dispute spends back to the statement's own `state` transaction,
`STATEMENT_STEPS` (8) transactions at the most. A statement that stands again after a dispute answered RIGHT was
written by the answer, which spent the disputed point, which the dispute wrote from the statement: two steps a cycle.
`KpfStmtDisputePoint.dispute` takes a statement standing again while it was written before `t0 + maxDelay + P`, so a
statement may be disputed again and again within its window. After four cycles the state transaction is the ninth step:
`statement_of` fails, and a fifth dispute of the price with no hint is passed over ("its market is not read yet"), with
a hint of another market believed (IR13-4).

**Numbers** (c). Each cycle a disputer answered RIGHT loses three quarters of its bond where it answers its own dispute
of a right row (or of an even point beyond the trace) RIGHT itself, which anyone may at once: a quarter to the stater,
half to the copy, the answerer's quarter back. Three bonds for the four cycles, 0.6 KAS at the least bond of 0.2, more on
a large position; eight transactions in sequence within the 700 DAA a statement may be disputed.

**Proposed correction.** Walk back to the position's object (the walk ends at the transaction that spent the position,
however many cycles), or bound the walk by the time window instead of a count.

## IR13-8 (low): node load as built

**Path** (9.3 says: "each round, ... for each new dispute its accepting block and that block's merge set's bodies").
`answer_round` reads everything again each round, with no cache between rounds: the walk of the dispute copies (96
transactions at the most), for each price dispute in its window `market_read` (8 steps back and a walk of the two sides'
addresses, 96), its own posts (48) and every member's posts (48 a member, 720 for fifteen). Each transaction read is a
`getBlock` of its accepting chain block and of the merged blocks until it is found, with their bodies. A round runs at
each grid time and, between them, whenever a UTXO changes at the two dispute scripts' addresses (`wait_disputes`), which
every library on the network shares: every dispute, lapse and dismiss of anyone's library wakes every member. A side's
padding (IR13-3) or payments to members' addresses fill each walk to its bound every round.

**Numbers** (c). With one price dispute open: up to 96 + 104 + 48 + 720 = 968 transactions read a round, each one to
several `getBlock` calls with bodies; at a round each 10 s and on every dispute anywhere.

**Proposed correction.** Keep what was read across rounds (a transaction read once is read for good: its block does not
change unless the chain reorganises, which the log sees), state the load in 9.3 as a bound per round and per wake, and
wake only on the libraries served (the copies' covenant ids in the notification).

## IR13-9 (low): what `member run` keeps

- **A late start signs t0 late.** `member run` signs, on its first round, the grid time of the present less the lag,
  however late in the grid it starts (`t0 > last` with `last = -1`): started at `t0 + 99`, it signs the feed of then as
  the price of `t0`. Page 2.1 says a member "down at `t0 + 20` has no signature of `t0`". A price ten seconds late is
  within the spread where the market is quiet, not otherwise, and is what the member then posts. Correction: sign a
  grid time only between `t0 + lag` and `t0 + lag + a few DAA`; else wait for the next.
- **One folder, two markets.** The kept file is `price-T0-KEY8.json`, which names no market, and `--dir` defaults to
  `kpf-out/signed-prices`. Two processes of one key for two markets in one folder overwrite each other's file each grid
  time (`sign_and_write` refuses a second price only of the same market); `kept` then finds the other market's file and
  the member has nothing to post for one of them. No forfeit (the signer's journal is by market). Correction: name the
  market in the file, or refuse a folder that holds another market's file.

## IR13-10 (low): the epoch bound

**Path.** `committee create` refuses an epoch below 2,500 DAA; the commands that make or take a pair's terms warn where
`maxDelay + P + max(P, P_PRICE)` passes the committee's epoch. The scripts do not hold the bound (10.5). A committee
made by an earlier tool with a shorter epoch is taken by every command. What breaks past the bound, exactly: a time t0
of an epoch `[e, e + E)` is served by the rolls to `e` and to `e + E`; their tables retire at `e + 3E` and `e + 4E`. Where
either of those rolls happened, t0 is served until its tables retire, so a committee rolled every epoch serves any
pair whose last answer comes within `3E` of t0's epoch's end: a period up to 4,450 at a max delay of 100 (c). The bound
binds only where neither roll happened and someone rolls to `e + 2E` before the last answer: then t0 has no table.

**Correction.** Say both cases in 10.5 and in the warning; the warning is right to stay a warning.

## IR13-11 (low): price shading by the writer of the note

**Path.** Whoever writes a note picks p and the posts it includes, each within the spread of p (`KpfEpochTable.sil`
27-34); an answer judges a stated price within the citation's spread in the stater's favour and within g against it.
With posts, every member's signature of a disputed time is public on chain: the liar writes its own note at the edge
of the spread toward its lie, and two notes of one time are both valid; the first answer to land decides. A stater's
price may so pass up to about twice the spread from the posts' prices in its favour (c: the posts within s of p, the
price within s of p). Before posts the liar had to ask the members for their signatures. **Correction.** The answer
reads the note whose p is the median of what it includes, or the citation carries the posts' least and most and the
answer judges against the band of the posts, not of p.

---

## Checked, no finding

1. **The lapse at `Pointed::lapse_age()` everywhere.** `bwatch.rs`: `plan_of` (the listening loop's deadline),
   `lapse_at` (the draw within a period after the age), the 183 form's round gate (`bwatch.rs` 1973; `lapse_now` is inside it),
   the alarms' "unanswered by" and the retries, every answer's `Bound::Before` (`price_answer_183`, `answer`, `shield`);
   `bwatch_either.rs`: the lapse gate, the alarms, the retry, `answer`, `answer_row`, `price_answer`; `either_cmds.rs`
   `answer`; `statement lapse` refuses before the age where the present is known. The uses of `st.dispute_period` left
   are an undisputed statement's apply time, a row's alarm (a row lapses at the period), the terms' words and the
   draw's width. A member's window is `landed + max(P, P_PRICE)` for a price point. No path lapses a price point at the
   period.
2. **`P_PRICE` and the stater's next statement** (10.3): a lapse at `t0 + maxDelay + P + max(P, P_PRICE)` comes before the
   stater's time `t0 + 2 (maxDelay + 2P) + 1` for every period a match writes (600 or more); tight at 600 and 0. Under a
   silent committee the other side's room to state shrinks from 1,300 to 101 DAA a cycle (the page's 10.4), but under
   silence its statement is disputed and lapsed either way: no new harm.
3. **P_PRICE and the other rules of a hold.** A held statement changes no row, so the exposure rule's take of a reserve
   (its gate reads every row at its entry), IR9's firm cancel (an order's own 1,200 DAA) and a reserve's withdrawal
   (which keeps every unit's worth at its limit) are untouched. A holding fee is counted to a statement's t0, and the
   stater's next t0 is set by its time rule, not by the lapse: no more fee accrues for the hold.
4. **Forfeit safety.** A signature names the committee, the market and t0, not a table: one signature serves both tables
   of a time and is no proof alone. A third party can only copy a member's signatures (a payment to its address
   carrying them, passed over where they do not verify). The signer's journal refuses a second price of a time
   (`sign_and_write`); the journal of posts is written before a post leaves and a refused one is marked; a member reads
   its posts on chain too (within the reach of IR13-1: with both journals lost and the log begun late, it posts the
   same price again, a fee, no proof). A forfeit sent by several loops lands once; a miner may take the tenth, the
   member is emptied either way.
5. **Forged legs.** A `kpf-legs-1` payload is believed only where its legs fold to the root the statement showed and
   root and terms give the fixed part the statement's position hashed (`Shown::holds`, `state_shown`): a griefer's legs
   at a side's address are passed over.
6. **The leg of a point.** The point `2i` is row `i`, leg `i - 1`, in the hint (`hint_of`), the members' reading
   (`market_read`), the posts pass and every answer builder.
7. **The roll's window and the exit.** A member that left signs until its epoch ends (the window reaches back, not
   forward) and its exit is released `U` after that; a joiner's stake is under the committee from its join, and two
   prices of a time before it joined forfeit it (`pp9`, `pp10`).

## Tests added

- `crates/kpf-cli/tests/auditIR13_posts_cli.rs` (5 tests, command line, the test's node of `posts_cli.rs`):
  - `ir13_1_a_reader_begun_after_the_posts_landed_reads_none` (IR13-1)
  - `ir13_1_a_member_started_after_the_dispute_landed_never_sees_it` (IR13-1)
  - `ir13_2_a_top_up_by_anyone_stops_the_posts_until_every_loop_is_given_new_files` (IR13-2)
  - `ir13_3_a_side_fills_the_walk_with_its_own_transactions_and_the_legs_are_never_read` (IR13-3)
  - `ir13_4_a_hint_naming_another_market_makes_its_members_post` (IR13-4)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR13_posts_cli`: 5 passed.
- `crates/kpf-protocol/tests/auditIR13_roll_back.rs` (2 tests, engine):
  - `ir13_5_a_quorum_bought_after_a_dispute_prices_the_epoch_before` (IR13-5)
  - `ir13_6_anyone_retires_a_members_roll_and_takes_its_tables` (IR13-6)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR13_roll_back`: 2 passed.
- Each test passes by showing the defect: its assertions marked "THE DEFECT" turn when the finding is corrected.
  `[[test]]` entries added to both crates' `Cargo.toml`. No script, model, builder, tool code or existing test changed.
- Default run (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace`) with these: 1,039 passed, 0 failed, in 131 binaries
  (1,032 in 129 at `cf29c71`, and the seven above).
