# Review A24D: the committee, the library and the rest (24 December 2026)

**Scope.** Of `main` at `7214fd7f`: the struck family (committee, exit, charge, seal, record, epoch and day tables, day
note), `KpfPriceWrite`, `KpfPriceNote`, the three fee scripts, `KpfLibCopy`, `KpfObject`, `KpfStmtHold`, `KpfStmtVoid`,
the silence (`KpfBiStateNoPrice`, `KpfBiAnswerNoPrice`), and of the tool: the members' loop, a side's loop on a statement
of no price, and what `order place` checks before it trusts a library, a registry or a market. No script and no tool code
was changed.

**All six are closed in the tool the same day** (a line **Done** under each; decisions 440 to 447 of
`docs/DESIGN-SILENCE.md`), with no script and no pinned artifact changed. The tests named below were turned round: each
now holds the corrected behaviour. "What was done, beside the findings" lists the same pattern elsewhere.

**(e)** shown at the engine, `crates/kpf-protocol/tests/auditA24D_committee.rs`; **(l)** shown with the loops and the
commands as they run, on a test's node that runs no scripts, `crates/kpf-cli/tests/auditA24D_loops_cli.rs`; **(r)** read;
**(c)** computed here.

**Conclusion.** No finding is in a script of the committee. All six are in what stands around them: **the committee's
silence is guarded by loops that do not see it.** A side that is losing can state "no price came", falsely, and be paid
its margin back a day later, because the other side's own loop never reads such a statement (A24D-1).

## Findings

| | Severity | Who, with what keys | It costs them | The loss | Shown |
|---|---|---|---|---|---|
| **A24D-1** | **high** | a side, its own key | fees; the bond comes back | the other side's whole gain, a day later, unless a third party's loop answers | l |
| **A24D-2** | **high** | a side, its own key, and two keys more | the same, and a small position of its own | the same, with every loop blind, third parties' and members' too | e, l |
| **A24D-3** | **high** | a side, its own key | fees; the disputer's bond comes back | every exit by price of the other side undone, as often as it is stated | e, l |
| **A24D-4** | **high** | anyone with a position of its own; an honest statement does it too | fees, about 0.03 KAS a day, where its own second key answers it (c) | each member's budget of posts for the market, in 92 minutes; then no disputed price is answered for the rest of the day | l, the rest of the day c |
| **A24D-5** | medium | as A24D-1 | 96 transactions, about 1 to 2 KAS (c) | hides a statement from the members, as A24D-2, less surely | l |
| **A24D-6** | medium | whoever hands a user files | nothing | the margin of an order, put into a false library or a market of a false committee | l, the theft itself r |

## A24D-1 (high): a side's own loop never follows a statement of no price

**Where.** `bwatch.rs`: `WALKED`, the 51 sources whose copies the loop walks, holds none of `KpfBiStateNoPrice`,
`KpfBiStateNoPriceBehind`, `KpfBiStateNoPriceOptionBehind` and `KpfBiAnswerNoPrice`, and none of the longer lists does.
`position_of` has no arm for `BilateralObj::NoPrice`, so `is_watched` is false of every such statement.

**What happens.** A is long at 10, the price is 11. B states "no price since now". The members post, as they should. A's
loop, in each of the three ways it can be run:

| A's loop | What it does |
|---|---|
| its own folder | finds no spender of the position, moves it to `gone/`, alarms once ("spent before the reading began"), answers nothing |
| `--sync-dir DIR2`, as RUNBOOK says | the same; DIR2 rebuilds the statement, and `learn` does not take it |
| one folder for both | the same: the position is in `gone/` before the registry's reading comes to it |

After Q, a day, anyone applies it: each side its margin. At the engine, with 20 KAS a side, A has 20 where it was due 30.

**What limits it.** An Executor's loop over the registry's folder, which watches neither key, does answer (the control in
`a24d_4_...`: posts, note, answer, half the bond). DESIGN-SILENCE 5.1 and 6.2 give the duty to each side's own loop,
"always", and say that a round of any loop in a day answers it. It has not been run on a node (7.5 waits).

**The fix**, in the tool: the four sources in `WALKED`, the three state scripts in `WALKED_FIRST`; an arm for `NoPrice`
in `is_watched`; `sync_candidates` tried beside `candidates` where the loop follows a spender, as `bsync` does. No bytes.
Then the alarm of `gone/` should not say "before the reading began" of a position the loop held.

Test, as found: `a24d_1_a_loop_does_not_follow_a_statement_of_no_price` (the three ways; the same loop follows a close).

**Done** (decision 440): as the fix says, and one reading of what a state, an answer, an apply or a void wrote, for every
family (`silence_made`). Tests: `a24d_1_a_loop_follows_a_statement_of_no_price_and_answers_it` (249 bytes, the three
ways, to the answer and the position's file again), `a24d_1_a_loop_follows_it_on_183_bytes_and_on_options`.

## A24D-2 (high): a statement behind another is read by nobody

**Where.** `no_price::stated_in`, `shown_in` and `answered_in` return the first copy found in a transaction. The members
(`posts::no_prices_of`), the registry (`nprice_cmds::sync_candidates`, `stated_token`) and the Indexer read by them.

**The path.** B puts two statements in one transaction: first one on a small position between two keys of its own, then
the false one on its position with A. Each script asks as many outputs of the library's id as inputs, and each writes its
own, so both pass (e). The reader sees the first. The members post nothing. The registry's folder says "NOT rebuilt", so
the Executor's loop that answers the lone statement does nothing here. A day later B is paid.

**The fix.** Read every copy of the transaction, each with the object its own `who` names, as `thin_read::spender_args`
does since review T35-2. `sync_candidates` takes the copy that names the object it follows. No bytes.

Tests, as found: `a24d_2_two_statements_of_no_price_and_the_reader_sees_the_first` (engine, to the paid fallback close);
`a24d_2_a_statement_of_no_price_behind_another_is_seen_by_no_loop`.

**Done** (decision 446): `no_price::stated_in` and `answered_in` give every one, each with its object, its position, its
output and its library. Tests: `a24d_2_two_statements_of_no_price_are_both_read` (the decoy before and after),
`a24d_2_the_middle_of_three_by_one_key_is_read` (three in one transaction, one key, one time, a decoy on another market),
`a24d_2_a_statement_of_no_price_beside_another_is_answered` (members and the Executor's loop, both orders).

## A24D-3 (high): a dispute behind another asks no member

**Where.** `post::dispute_of` reads the first dispute of a transaction, and takes as its statement the first object in
it. `post::state_shown` reads the first state script and the first object the same way (r).

**The path.** A closes at the right price. B disputes the price, and in the same transaction, first, the end of a
statement between two keys of its own. The members read a dispute of an end, which "asks no post", and pass over it. After
1,800 DAA the price lapses: A's close is undone and **B has its whole bond back** (e). B does it again at A's next close.

**What is known, and what is not.** That a price nobody answers lapses with both bonds back is accepted. Its written cost
is the bond, lost wherever the committee speaks. Here the committee speaks, and is not asked. A side below its line holds
off its liquidation so for as long as it likes, while its loss passes its margin.

**The fix.** As A24D-2: every dispute of the transaction, each with the object its `who` names; in `state_shown`, the
state script that names the object followed. Until then a side whose dispute stands unasked can dispute nothing better: a
member's `price post` by hand answers it.

Tests, as found: `a24d_3_a_dispute_beside_another_asks_no_member` (engine), `a24d_3_a_dispute_behind_another_is_posted_for_by_nobody`.

**Since decision 357** (`docs/DESIGN-STAKE-CAP.md`) a dispute of any point is posted for, so the decoy was too, at its own
legs and time; the dispute behind it was still not read.

**Done** (decision 446): `post::disputes_in` and `states_shown` give every one; the walk back from a disputed statement
goes from the output that wrote it to the input that output's binding names (`state_written`, `object_before`), so what is
stated beside an answer or a close on the way is not read in its place. Tests:
`a24d_3_a_dispute_beside_another_asks_the_members` (two closes in one transaction, then two disputes in one, both
orders), `a24d_3_a_dispute_beside_another_is_posted_for`.

## A24D-4 (high): one statement of no price spends every member's posts

**Where.** `posts::answer_round` lists the statements of the last 900,000 DAA and never asks whether one still stands.
From 1,800 DAA after its time `no_price::post_time` gives the newest grid time the member keeps, which is another at each
grid time. So the member posts again every ten seconds, for 25 hours, for a statement answered in its first minute.

**The numbers.** A post is 181,300 sompi at the relay floor (l). The default `--post-max`, 1 KAS a day a market, pays 551
of them: 92 minutes (c). Then "NOT POSTED ... beyond --post-max" until the first of them is a day old. In between no price
of the market is posted for a dispute: every disputed close and liquidation lapses, right or false. It also costs each
member 1 KAS a day.

**Who.** Anyone who states one on a small position of its own and answers it. An honest statement does the same, so this
needs no attacker: the first live run of the silence would show it.

**What it does not do** (c): keep a false statement of no price unanswered for all of Q. The budget comes back a day after
the drain began, before the Q of a statement made after the drain ends.

**The fix.** Post for a statement only while its output stands at the node (its object's address is asked, or the answer
read by `no_price_answers_of`), and once for each: after a post for it, no other until the quorum's posts for that time
fail to come. A share of the budget kept for disputes. No bytes.

Test, as found: `a24d_4_an_ended_statement_of_no_price_spends_every_members_budget`.

**Done** (decisions 441 to 443). A member posts while the statement stands, once; again only where the quorum's posts did
not come, at a time every member takes. A quarter of `--post-max` is the silence's and three quarters the disputes' and
the days'. What it costs to use them up (c; a statement of no price pays 0.0083 KAS, a close 0.0076, a dispute 0.0055, a
lapse 0.0065, each with the copy's 0.002; bonds and margins come back):

- **With statements of no price, the disputes' share cannot be touched** at any cost. Their own share, 0.25 KAS, is 137
  posts, and a post is asked only by a statement no quorum's posts answer yet: 69 of them, one a grid time, then 68 more,
  one in three minutes. That is 137 statements over three and a half hours, each on a position of its own or one just
  answered: 1.2 KAS and more. It gains nothing. The share comes back a day after its first post, and a false statement
  made once the share was empty has its Q end later than that, stands first (the oldest unanswered), and is answered
  with every later one by a single post.
- **With disputes of one's own statements**: 0.75 KAS is 413 posts, a dispute of a new grid time each, so 69 minutes and
  413 closes, disputes and lapses: about 8 KAS a day a market, against 0.75 KAS from each member. Then a disputed price of
  that market waits, as before, until the first of them is a day old. `--post-max` is a member's to raise: its cost and
  the attacker's rise together, at one to eleven.

Tests: `a24d_4_a_statement_of_no_price_is_posted_for_once_while_it_stands`,
`a24d_4_without_a_quorum_it_is_posted_for_again_at_the_next_common_time`,
`a24d_4_statements_of_no_price_spend_nothing_of_the_disputes_share`, `members_post_time` (113 posts in Q, not 8,640).

## A24D-5 (medium): ninety-six transactions hide a statement from the members

**Where.** `posts::copies_walked` reads `WALK_MAX * 2` = 96 transactions at the most for the whole day it covers, from
whichever copies the node lists last, with no order by landing and nothing kept for the next round. `disputes_of` has the
same bound over 3,000 DAA (r).

**The path.** B's statement stands. Then 96 statements on positions of the attacker's own go through copies of the state
scripts. A member that begins its round after them does not reach B's. The test chooses an order in which the node lists
the attacker's last. On a real node the order is not known, so a member may still read B's in some rounds, and one whose
round falls between the statement and the flood reads it at once: hence medium.

**The fix.** The newest landing first, and what is left kept for the next round, as `walk_with` does (reviews IR3-5,
T36-1).

Test, as found: `a24d_5_ninety_six_spends_of_a_copy_hide_a_statement`.

**Done** (decision 444), for the disputes as well: the walk keeps its place in a file and reads on, the oldest landing
first, at once while it is behind, with an alarm. No count hides one; a backlog that lies before it delays it. A round
reads 480 transactions, or 96 and what four seconds more give: at the slowest 23 a second (c).

- **To outrun a dispute**: a post has to stand about twenty seconds before the 1,800 DAA are over, so the member has some
  160 s: 3,700 disputes landed just before, 20 KAS of fees, for one lapse. On a node that gives 480 in a second it is
  twenty times that.
- **To outrun a statement of no price** for Q less an hour: two million, 16,000 KAS.

Test: `a24d_5_no_number_of_transactions_hides_a_statement` (600 before it; every round a process of its own).

## A24D-6 (medium): an order trusts the library its anchor's file names

**Where.** `bilateral_cmds.rs` (`place`, and `buy` and `sell` at 1692-1697) and `option_cmds.rs` (a series' order): with
no `--lib`, the library's id is read from the anchor's file. `anchor_bilateral_of` then holds the registry to that id, and
says the registry is right.

**The path.** The attacker writes a library with every script and one coin of its own under the id, and a registry of it.
`library check` refuses that genesis: "whoever can spend it can take every object of this library". `order place --anchor
F --registry R` takes it without a word, and 20 KAS of margin go in (l). `KpfObject.go` asks only that an input of the
library's id names it, so the coin's owner takes them (r).

**The market too.** The same commands read the market by `cmarket_from`. A file with no genesis facts of its committee,
which `market check` refuses because such a committee can hold forged tables, is taken. The one line said is that the
committee's stake is not checked.

**Why medium.** The user has to take the files from the attacker.

**The fix.** Without `--lib`, refuse, or ask `--lib-unchecked` as a bare id does; `checked_market` in place of
`cmarket_from` where an order, a reserve or a series is made.

Test, as found: `a24d_6_an_order_goes_into_a_false_library_and_a_market_of_an_unproved_committee`.

**Done** (decision 445): `order place`, `buy`, `sell` and `reserve open`, of every kind, read the three births or refuse.
The library is read by `partial::lib_or_anchors`, the function that branch has, word for word. Test:
`a24d_6_no_order_goes_into_a_false_library_or_a_market_of_an_unproved_committee`. The takes, the hand-overs, the match, the
close by both, the merge and the deposits are another branch's (`worktree-agent-aa97bee2f3e6d2199`). Not changed: a note
or a ticket offered on a position one holds already (its margin stands in that library), and the loop's takes, whose
library is that of a position the loop holds.

## Smaller, by reading

- **"No day note of D" said falsely costs 0.1 KAS, not half a bond.** `KpfBiAnswerNoPrice` treats every answer of a day
  asked as late, also where D's note stood before the statement. DESIGN-SILENCE 3.4 says the statement "was true when
  stated". A writer who owes a payoff can so hold its position for the time of an answer, once in 2,601 DAA. Low: the
  holder states its close in between. No script can tell when a note was first written, as `read` writes it again.

  **Can the tool settle it? No** (24 December 2026): the script pays the one who answers 0.1 KAS and the stater the rest,
  whatever transaction the tool builds. What the tool does shortens it: each side's loop now sees the statement (A24D-1)
  and shows D's note at once, so the hold is one answer's time. **A script could**, and the sentence above is half right:
  no script can tell when a note was first written, but it can tell that this writing of it landed before the statement
  did, which is enough. In `KpfBiAnswerNoPrice`, where a day is asked:

      require(tc == asked);
      if (OpTxInputDaaScore(u) + 600 <= OpTxInputDaaScore(j)) { late = 0; }

  A note written a minute before the statement landed shows it false: half the bond, as any false one. The minute keeps an
  honest stater whole whose statement crossed the note. A stater who reads the note again after its statement (`read`
  writes it again, younger) is safe only if no older copy of the note stands: the loops, or anybody, keep one
  (`KpfDayNote.copy`, 1 KAS). It adds 15 bytes, 949 to 964 (compiled as the library is, not pinned);
  without the minute 11. Not built: it is a new library, and the loss is low.

  **Built since** (decision 367 of `docs/DESIGN-STAKE-CAP.md`), against `t0` and not the statement's landing: held up on
  its way, an honest statement would have lost half its bond to a note written meanwhile. And an older copy kept does not
  make it safe against a liar who tries: `read` is anyone's, so it makes every copy young first, for a fee each.

## What was done, beside the findings

**The same pattern, "the first one found", in other readers** (each read; "right" where it already took every one):

| Reader | As it was | Now |
|---|---|---|
| members: `posts::disputes_of`, `no_prices_of`, `statement_of` | the first | every one, by its own object |
| registry, Indexer, `registry read-tx`: `nprice_cmds::sync_candidates`, `stated_token` | the first; the value of output 0 | the one on the position read; its own output |
| **a match of a side behind** (`bwatch_either::fee_clock`): the Indexer and the loops | the fee and clock of the transaction's first take, so a match behind another's was not rebuilt | the take at which the position fits an output (`match_in`) |
| a match of a series' book behind a reserve (`behind_made`), an apply of a mark of both sides (`args_of_script`) | the first take, the first apply | each |
| a deposit of tokens (`deposited_of`); a holder's mark applied beside a reserve | output 0; output 2 | the output that fits, under the id |
| **a day note's writing** (`committee_build::day_note_written`, `ccmds::day_notes_found`) | the first day table; a table at another output than the first was taken for its roll's, so a note written behind another operation was said not to exist | every attest, and the walk ends at a transaction that wrote no note (`day_notes_written`) |
| **a charge on a leaving member's stake** (`committee_read::exit_step`) | the withdrawal of an exit of another committee put before the charge was read in its place: the member charged, whose loop defends it, saw no charge | passed over; read behind it |
| the committee's lineage (`cfollow::read_step`) | walked back along the first committee input | along the step's own |
| the posts and the notes of a committee (`posts::txs_at`, `note_records`) | 48 transactions a key, the same ones each round: coins paid to the members' addresses hid their posts | a round counts what it asks the node for, the next goes on past it |
| `thin_read::spender_args` and what reads by it, `committee_read::step`, `charge_step`, `records_again`, `thin_read::read_tx`, `follow::walk`, `bwatch::walk_with`, `posts::attest_in` | right | |
| price notes, KOB orders, seals of one's own charge | right: read from a file or from an object's own address, no transaction is searched | |
| `asks_read` (`close --both` asked by a coin), `reserve_cmds::chain_apply` (the frozen 171 family) | one a transaction, by its one payload | left |

**A forged post silenced a member** (high, found here, closed: decision 447). `posts::published` took any price of the
member's key in a payload it read for one the member had published, without its signature. A coin of 0.2 KAS paid to a
member with a post's payload saying another price of the disputed time made it hold its own back ("a second price for one
time is proof against the member"). A third of the weight so paid, no disputed price of that time is answered. Test:
`a_forged_post_paid_to_a_member_silences_nobody`.

**The same command twice** (docs/LIVE-61.md, finding 7): the second says `ALREADY SENT`, waiting or landed, and sends
nothing. Inside a loop, and of a `--next-grid` statement, it is not asked: their seconds count. Test: `the_same_command_twice_says_that_it_was_already_sent`.

Not run on a node: all of it is held by tests on a test's node. The rate a real node gives transactions at, on which the
two costs of A24D-5 rest, is not measured.

## What was attacked and held (by reading)

- **A price without its quorum.** The attest counts each seat once, by its place; a key in two seats has two stakes. The
  table's window, committee and market are in what is signed or in the id. `KpfPriceWrite` pins the template, the entry
  and every offset, and binds the committee, market, time, spread and band into the note.
- **A stake that counts and cannot be charged.** A member that leaves and joins again as it was makes the next table reach
  an epoch back; the times in it before the new stake's first are those its exit answers for.
- **Two charges, or two stakes, of one settle.** The seal names the charge and the stake's birth, no two joins spend
  outputs of one score, and the slash, the clear, the seal and the charge each count the id's inputs and outputs.
- **A copy, or a free output of the library's id.** `release` runs only beside a script that names it. Every place of
  `who` in the live library's scripts was listed: each is held to an object's state, a pinned script, or another place.
  `KpfResCallPayBilateral`'s third is used where it differs (`nd == aged`).
- **A KOB bid's refund and a stake's payment** (the pattern of A24B-3). `KobBid.refundTo` refuses a place whose input has
  another covenant id, so what an exit, a table's retire, a slash and a note's reclaim pay at their own index is safe.
- **The hold's payments** are counted from the end as the others of A24B-3; its fix should take `KpfStmtHold` with it.
- **The genesis checks** of a library, a registry and a committee, where they are run: each recomputes the id from every
  output under it, and refuses one more.
- **A member made to sign twice.** One journal a key, written before the signature leaves; a market's day and its grid
  time are one signature.

## Not covered

- `KpfStake` beyond its first half, and the bundles, which are a design and not built.
- The plain and the day families but for what the struck family shares; `KpfBiStateNoPriceBehind` and
  `KpfBiStateNoPriceOptionBehind` line by line; `KpfPriceWriteExpiry`, `KpfStmtVoidWrongKind` (legacy alone).
- `KpfFeePool`, `KpfFeeSweep`, `KpfFeePay`: read once. The live libraries have no pool, and the commands are refused.
- Masses and stack limits beyond the transactions of these tests. No random walk was written.
- A real node: how it orders the copies (A24D-5), and any race. testnet-10.
