# Review A24E: the fixes of the statement path (24 December 2026)

**Scope.** Of `main` at `2480cb00`, what was merged since `7214fd7f`: `KpfStmtDisputePoint`, `KpfStmtHold`,
`KpfStmtAnswerRow`, the 24 answers' `RIGHT_AGE`, `KpfBiAnswerNoPrice` (decisions 352 to 367), and the loops' and members'
side (440 to 447). No script and no tool code is changed.

Shown at the engine: **(e)** `crates/kpf-protocol/tests/auditA24E_fixes.rs` and `auditA24E_options.rs`. Shown with the
loops as they run, on a test's node that runs no scripts but refuses a double spend as rusty-kaspa does: **(l)**
`crates/kpf-cli/tests/auditA24E_loops_cli.rs`. **(m)** the model in `auditA24E_fixes.rs`. **(c)** computed, **(r)** read.

## Verdict

**The scripts do what decisions 352 to 366 say. What is left open is the clock, and the loops do not keep it.** Enumerated
over every order of moves on one to three prices, no lie ends applied where each move of the loop lands in under 300 DAA; no point
was found that nobody can answer. But a lie whose price is true and whose end is false leaves its victim **one** window
of 1,200 DAA, with no second dispute after it, and the answer the loop sends in that window is the one send it neither
forces past a held script copy (E1) nor prices for that window (E2). On a busy node that costs the margin.

| # | Severity | Who, with what keys | It costs them | The loss | Shown |
|---|---|---|---|---|---|
| **E1** | **high** | a side, its own key; to stop everybody's prices, anyone | about 3 KAS on a position of 20 KAS a side, and some 0.01 KAS a copy held; needs a busy node | the other side's margin (19.5 of 20 KAS); or every disputed price of the library lapses | e, l |
| **E2** | **high** | a side, its own key | about 3 KAS; needs fees that rise within two minutes | the same margin | e, l; the race itself c |
| **E3** | medium | a side, its own key, where a price's source is silent | F more, burned | the margin, thirty days later | m, l; the race itself c |
| **E4** | medium | a side, its own key, while the victim's feed of another market of the position has a gap | fees; its bond if a third party disputes | what the lie takes, on positions of both margins without options or tokens | l |
| **E5** | medium | a side below its line | about 8 KAS a day a market | no exit by price on that market for most of a day; the loser's position runs on | c, r |

## E1 (high): a held script copy stops an answer, where it does not stop a dispute

**Where.** `bwatch.rs`: `point_sent` meets a copy held by a waiting transaction with another copy, or sends its dispute as
that transaction's replacement (review IR3-4). Nothing else does. `answer`, `shield`, `price_answer_183`, `note_sent` and
their twins in `bwatch_either.rs`, `bwatch_option.rs` and `bwatch_token.rs` go through `send`, are refused ("already spent
by transaction"), alarm, and try the same again. The genesis writes **one** copy of each answer and of `KpfPriceWrite`, two
of `KpfPriceCite` (`FOUR_COPIES`, `EXIT_COPIES`: the dispute, the statements, the applies and the lapse have four).

**The path to a margin.**

1. A closes at the true price and writes outputs that give it 39.5 of the 40 KAS. Row and price are right, the end false.
2. In the next block A disputes the price itself. The members post, as they should, and A writes the note.
3. A leaves a transaction on the one copy of the end's answer waiting at the relay floor (a `library copy`, or an answer
   on a small position of its own). Live run 61 had such floors wait 10, 75 and 87 minutes on a busy node.
4. B's loop sees the shield, builds the end WRONG, and is refused, each round.
5. At 1,200 DAA A answers its true price RIGHT. The one price is spent, so the statement takes no dispute at any point (e).
   The job `freeze` only delays: the committee signed nothing false, so no record voids it. The apply follows.

**What it costs.** One dispute's bond less the quarter that comes back and the 0.1 KAS its own answer is paid: 2.9 KAS on
that position, and the held transaction's fee. `library copy` also puts a copy's value away for good, some 8 to 13 KAS, but
only if it lands; the holder can replace it by a cheap one before.

**What it does not do.** On a quiet node a floor transaction lands in about a second and the copy is free again. To hold it
there takes a chain of real uses, one a block for two minutes: some 1,200 transactions, about 10 KAS (c). That pays
against a position of some hundred KAS a side, if the holder wins each race; not measured on a node.

**The path to everybody's prices.** The same on `KpfPriceWrite`, which every market of the library writes its notes
through. No price note can be written, so every disputed price of the library lapses at 1,800 DAA, both bonds back: a side
below its line disputes each liquidation and each close, free. Nobody's key is needed.

**The fix**, in the tool, no bytes: `point_sent`'s ladder (a copy of the loop's own, another copy, a replacement at the
node's estimate) for every send with a deadline: the answers, the price note, the citation, the freeze, the lapse. Beside
it `library create` could write three more of `KpfPriceWrite` and of the ends' answers; more copies alone only raise the
price of the hold.

**The papers.** `DESIGN-STAKE-CAP.md`, "The times, by numbers": "a WRONG that misses its 120 s has the second dispute".
Not where the shield was the price itself. On a position of one price there is then none.

Tests: `a24e_1_a_false_end_behind_a_true_price_has_one_window` (e, to the paid apply);
`a24e_1_a_held_copy_of_the_answer_makes_the_lie_final` (five rounds over the window, nothing sent; the control answers at
once), `a24e_1_held_copies_of_the_dispute_are_replaced` (the dispute gets through the same hold),
`a24e_1_a_held_copy_of_the_price_write_lapses_every_disputed_price` (l).

## E2 (high): the answer WRONG is priced against the lapse, and never raised

**Where.** Every answer is signed with `Bound::Before(landed + lapse_age)`, 1,800 DAA. An answer WRONG inside a shield races
the answer RIGHT, which may land at 1,200. `fees::pick` takes the cheapest bucket within half the time to its bound: up to
90 s, of the 120 there are. A round that comes 60 s after the shield still accepts 60 s and lands, by the estimate, as
the RIGHT may.

And it is sent once. A dispute that waits at too low a fee is replaced at the estimate (`replace_stuck`, kept as `Unwaited`);
an answer is not kept there. While it waits, every round says "left to it, looked at again once it lands or leaves". So an
answer sent at the floor before fees rise lies there until the RIGHT, sent later at the new rate, lands over it. A liar need
not raise the fees itself: it states when they are rising. To raise them alone for 120 s costs about 600 KAS at 100
sompi a gram of full blocks (c).

**The fix**, in the tool: an answer WRONG bound to `landed + RIGHT_AGE` where the point disputed is right (a shield), and
kept with the disputes, so that `replace_stuck` raises it. No bytes.

Test: `a24e_2_an_answer_wrong_is_priced_for_the_lapse_and_never_raised` (l): priced "after DAA 35330", the RIGHT due at
34,730; the estimate goes from 100 to 1,000 and four more rounds send nothing.

## E3 (medium): the second dispute is priced against the apply, not the freeze

**Is 30 seconds enough?** For a loop that listens, on a node that is not busy, yes: live run 61's loop froze two statements
4 and 6 DAA after the answers it waited for, and disputed within 45. A loop at ten-second rounds lands within some 15 s.
What fails is again the price: `Statement::dispute_by` gives 600 DAA from the standing again, and `pick` takes half of
what is left. Sent 65 DAA after, it accepts a bucket of 25 s, and lands about 315 DAA after; the stater freezes at 300.

**What if it is missed.** The freeze shuts the silent price for good: thirty days, the thaw, the apply. No record voids it
where the committee was silent. In the model this is the only thing that ends a false price applied: at 300 DAA of delay,
whatever the number of prices and whether the source is silent or late.

**The fix**, in the tool: a second dispute bound to `landed + freeze_age` (300) while the statement may be frozen; after it,
as now. No bytes. A longer wait in the script (`disputePeriod / 2` to two thirds) would leave the honest freezer 200 DAA
before the apply: not advised, the fee is the cause.

Tests: `a24e_model_a_lie_ends_applied_only_past_these_delays` (m), `a24e_3_a_second_dispute_is_priced_past_the_freeze` (l).

## E4 (medium): on the 183 form, one market without a reading hides a lie at a later leg

**Where.** `bwatch.rs`, `judged_at`: a leg whose market has no log, or no reading at the statement's time, returns at once
("its price is not judged yet"). The legs after it are not looked at. The three other families (`bwatch_either.rs`,
`bwatch_option.rs`, `bwatch_token.rs`) keep the reason and go on, as review T42-1 taught.

**The path.** A position of two markets, both margins in. The victim's feed of the first stops (a source closed, a feed
restarted). The other side closes with a false price of the **second**. The loop has that market's reading and says nothing
of it until the last time to dispute, 70 s, is past; the lie is applied. The other side learns of a gap where the source is
public, or tries: where the loop is well it loses a bond. A closed source is also what makes a price silent, the case
decision 364 is for. Older than the fixes under review.

**The fix**: `unjudged.get_or_insert(..); continue;` as the other three.

Test: `a24e_4_a_price_with_no_reading_hides_a_lie_at_a_later_leg` (l), with its control.

## E5 (medium): the members' budget, and which default

**What it buys.** The disputes' share of 1 KAS a day, 0.75, is used up by 413 disputes at new grid times: 69 minutes and
about 8 KAS (review A24D; its numbers were checked: 0.0196 KAS for a close, a dispute and a lapse). From then until the
first post is a day old, some 23 hours, no disputed price of that market is posted. Nothing false can be applied by it: a
price nobody posts lapses. But a losing side then undoes every close and every liquidation by price with a dispute whose
bond comes back. It keeps, for a day, a position whose loss past its margin nobody pays. At 5 % maintenance and a day's move
of 3 %, that is worth about a quarter of the margin (0.4 x 3 % x 20, c). One attack serves every losing side of the
market, so it pays from about **33 KAS of margins at their line, over the whole market**.

**The day's post is paid out of the same share.** A writer who owes a payoff can empty it before the day. It does not reach
the money: the oldest time is posted first, so the day's post leaves as soon as the first of the drained posts is a day
old, 69 minutes before Q of a statement made at the day ends. On a node where a post costs 500 sompi a gram the drain
takes 83 posts and 14 minutes, and the margin is 14 minutes (c). A purse of its own for the days costs nothing.

**The default.** A member posts at most once for a grid time and a market, and a day has 8,640 of them. At the relay floor
(181,300 sompi) that is 15.7 KAS. So a disputes' share of 15.7 KAS **cannot be used up** at the floor, whatever is spent
against it: `--post-max 21`. At the 141 sompi a gram the members paid in live run 61 (0.00256 KAS a post) it is 22 KAS:
**`--post-max 30` is what I recommend**, and an alarm at a tenth of it. It is a bound and not a cost: with nobody
attacking, a member pays for the disputes there are. To make four members pay 16 to 22 KAS each, an attacker pays some
170 KAS a day (c) and gets nothing. A member that cannot risk that says a smaller number knowingly; 1 KAS as a default
sells the market's exits for 8.

## 1,800 DAA for the members and the answer

180 s, of which the note took 38 to 69 s when measured. Members pay the estimate for 15 s, at most 500 sompi a gram, and
an answer is retried to the end, so on a busy node the time holds, **if no copy is held (E1)**. Held, the time does not
matter. A longer time would move the lapse past the stater's next statement (353) and helps only against slowness, which
is not what fails.

## The day note's rule (367)

Held. The note's landing is read against `t0`, which the stater names; a note at least a minute older than the time named
stood when it was named. An honest stater held up on its way loses nothing. A liar who names an older `t0` lands past its max
delay. That `read` makes every copy young again for a fee each is written there, and accepted.

## What was attacked and held

- **Every order of moves (m).** One to three prices, each true or false, prompt, late or silent, the end true or false: 477
  false statements, by ticks of 50 DAA, the liar first in every tick, with any keys, disputes at any point, late ones too,
  answers, lapses, dismissals, freezes. The least delay of the watching loop at which one ends applied or frozen: **300** with
  a false price, **600** with a false end (it is applied undisputed). No state is without a move.
- **An honest statement** is never answered WRONG, and is undone only where its RIGHT comes 600 DAA late (both bonds back).
  Applied, against a griefer at every point, by t0 + 4,300 DAA with one price, 6,100 with two, 7,900 with three, and each
  dispute adds the loop's own delay twice (at 100: 4,800, 6,800, 8,800). A freeze adds thirty days and 600 DAA, once. This
  is what the paper says, but for the delay, which it leaves out.
- **A point nobody can answer (e).** Every number a statement says at 13 edges, alone, beside every cut, and two at a time
  at the ends of 64 bits, each row's chain its own or one nobody opens: 68,018 statements, closes and parts of two and three
  legs with and without a holding fee on 183 bytes, closes of one and two legs and of a fee leg on 249, a token position on
  both, and closes and withdrawals of a call, a covered call and a call behind a reserve (its close alone). In each, some point is WRONG, or every
  one RIGHT, or the state script refuses it (a side of neither 1 nor 2, a scale past its
  bounds; a part's and a withdrawal's asked with the outputs the model computes for it).
- **The outputs a stater writes** are the one input of the end's arithmetic that the sweep above does not move (an exit's
  fee is taken off a due): each is held to `PAY_MIN` and their sum to what the position holds, where it is stated (r).
- **The marks (r, e).** `maxDelay / mark % 2` reads the bit whatever the max delay, which is below the first mark; a dispute
  adds its bit once; the late test subtracts the dispute's own mark; a dismissal and a thaw close every bit. A point beyond
  the rows on a first dispute spends a bit of no row. A second dispute shown a hash for its words has no row, and is refused.
- **Two objects or a stranger's input** beside an answer, a lapse, a void, a thaw: `alone` counts them.

## Not covered

- No node: that a floor transaction holds a copy is live run 61's measurement, not repeated; whether a holder can win a
  copy block after block on a quiet node is not measured.
- The sweep: liquidations and steps, parts and leg outs on the 249 form, four to six legs, token withdrawals, a futures leg
  with a fee beside an option. By the argument of `DESIGN-STAKE-CAP.md` (the first wrong row) they hold; read, not run.
- The model counts no fees and no failed sends, and takes the rows as true; four to six prices are not run.
- The option and token loops were read for E1 and E2 and not run. `KpfBiApplyWithdraw*Behind` was not read.

## Fixed (24 December 2026)

In the tool; no script is changed. Decisions 370 to 379: `docs/DESIGN-STAKE-CAP.md`, "What a send with a deadline meets on a
busy node". The code: `bwatch_ladder.rs` (one ladder for the four families), `fees.rs` (`answer_bound`, `dispute_bound`).
Tests in `auditA24E_loops_cli.rs`, on a node that replaces as rusty-kaspa does: one waiting transaction, at a higher rate.

| # | What was done | Decision | Test |
|---|---|---|---|
| E1 | every send of a deadline goes on another copy, else replaces the hold over its rate; so do an epoch table's and a day note's. Four copies of `KpfPriceWrite` | 370, 376 | `a24e_1_a_held_copy_of_the_answer_is_replaced`, `a24e_1_held_copies_of_the_dispute_are_replaced`, `..._of_the_price_write_stop_no_note`, `..._of_the_freeze_and_the_lapse_are_replaced`; options and tokens: `a24e_1_and_2_on_the_option_and_token_loops` |
| beside E1 | the same hold needs no copy: the liar's own slow answer WRONG, or dispute, on the object itself, which the loop left to land. Replaced where it pays less than what lands in time | 371 | `a24e_1_a_slow_transaction_on_the_point_is_replaced` |
| E2 | bound to landed + `RIGHT_AGE`; an answer, a freeze and a price note that wait are raised, by a loop started again too | 372, 373 | `a24e_2_an_answer_wrong_is_priced_for_the_right_and_raised`, `a24e_2_a_price_note_that_waits_is_raised`, and the option and token one |
| E3 | bound to landed + `freeze_age` while that is ahead, and raised against it | 374 | `a24e_3_a_second_dispute_is_priced_before_the_freeze` |
| E4 | the reason kept, the next leg judged | 375 | `a24e_4_a_price_with_no_reading_hides_no_lie_at_a_later_leg` |
| E5 | 30 KAS, a purse for the days, an alarm at a tenth left | 377 | `a24e_5_the_members_purse_is_thirty_and_says_when_a_tenth_is_left`, `posts::purse_tests` |

The commands by hand take the same bounds; they have no ladder (a hand sees the refusal, and `--fee-rate`).

**Two scripts held by two transactions**, left open at first, is closed too (decisions 378 and 379), with no script changed. A
node replaces one waiting transaction at a time, so an option's end (its answer and its companion), an answer by a citation
and a price note were stopped by two, three and eight transactions at the floor. The loop takes all but one from their holders by
a `library copy` that it replaces at once by a payment to itself, which leaves the copy free and puts nothing away. A holder that
comes back is outbid at twice the rate each round. Tests: `a24e_1_two_scripts_held_by_two_transactions_are_let_go` (and
`KpfLibCopy` held by a third; the control, a funder without a copy's worth), `a24e_1_a_citation_and_a_note_held_whole_get_in`,
`a24e_1_a_holder_that_comes_back_is_outbid_at_twice_the_rate`. Not run on a node: that the first of the two never lands.
