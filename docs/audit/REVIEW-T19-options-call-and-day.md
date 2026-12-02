# Review T19: options under a call (step C) and at their day (step D)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Scope: 17.8j as built in `d14012e..HEAD` (`KpfTCStep`'s option branch, `KpfTLeftDC`, `KpfTLeftAllDC`,
`KpfTLeftVoidD`, `KpfTDayIn`, `KpfTDayLeg`, `KpfTShardRowD`'s block for an ended day; their models and builders).

**Verdict.** Step C reads sound: I found no way to take or strand coins by the class counting, the young rule or
the void. Step D is not ready as built: **the two departures from the second writing (D3, D4) do not hold
together.** `KpfTDayLeg` takes one leg of a row out at its day's price while a call takes the other at the call's
price, and a call's trace counts an ended row as a live one, so ending one side of a balanced row makes a sound
shard one a call takes (X1, High: run at the engine). A leg that gained more than its shard holds is ended by
nothing and its shard may not be callable (X2), and from the day a draw takes the buffer of a row whose legs are
not out (X3). Five tests in `crates/kpf-protocol/tests/auditT19_options_call_day.rs`, all pass.

How the tests run: "engine" means built by the builders, signed and run through `verify::verify`; "model" means
the Rust model's verdict alone. The harness makes each input's entry from the state the builder is given, so "an
object of another form at this input" cannot be run by swapping the object; such claims are "by reading".

---

## X1 (High): one leg of a row leaves at its day's price, the other at the call's; ending the first makes the call

Scripts: `KpfTDayLeg.sil` 183-332 (the end, by anyone, of any one leg); `KpfTCStep.sil` 148-166 (an option leg
under a call: no day read, no premium); `KpfTShardRowD.sil` 250 (the day's leaf is read `if (kind == 5 ...)`: a
call counts every dated row as of a day to come).

A row of calls held by account A and written by account B is nothing to the shard (net 0). `KpfTDayLeg` ends
either leg alone. Once B's is out the row is "the clearing side wrote 1,000 calls", and a call's trace asks the
move of it as if the option were alive. The shard is called; A's leg is stepped at the call's price and pays no
premium. A and B may be one person, and the owner signed both entries as a flat pair.

With no move of the price (`t19_x1_with_no_move_of_the_price_the_pair_takes_the_tolerance_and_the_premium`):
1. A holds and B wrote 1,000 calls at 5, entered at 10, premium 0.5 a unit (the owner paid B 500 KAS at the
   entry, 17.8j B2). The shard holds 450 KAS: the least a draw leaves it before the day (model).
2. The day's leaf is written with 10. With both legs in the row the shard is not called at 10 or 10.05 (model).
3. Anyone (B) ends B's leg at 10: it pays nothing and keeps its 500 KAS (engine).
4. In the next transaction a call is stated at 10.05, the tolerance above. Its end is answered right (engine,
   `KpfTCallEnd`). While the call stands the shard is an object of another state, which `KpfTDayLeg` does not
   spend (lines 198, 221: by reading), and once it is called line 203 refuses: nobody "ends the leg first".
5. A is stepped at 10.05: **50 KAS asked, first class, of a shard that holds 450, and the premium of 500 KAS is
   not paid** (engine). The pair is 550 KAS up; the owner is 550 down.

With a move of the price (`t19_x1_one_leg_of_a_pair_ends_at_its_days_price_and_the_other_is_a_claim_at_the_calls`):
ten calls at 11, the leaf says 10 (ended worth nothing), the shard holds 20 KAS. B is ended and pays nothing
(engine). By its leaf the shard owes the row nothing: a draw of 10 of the 20 is the rule's (model). The price goes
to 14: the call's dated rows and its end are answered right (engine); A is stepped at 14 and its note applied:
**a claim of the first class of 30 KAS** (engine); B would have paid those 30 had it not been ended first. This
variant needs A's leg to stay un-ended while the price moves. Nobody is paid to end a leg (the maker pays the
copy's 0.002 KAS and the fee), and A's user holds the account under a statement of its own for a bond a round.

Who loses: the owner's coins in the shard and, at one share, every other claim of that call.

The paper's "whoever would have it otherwise ends the leg first" fails twice: the party that gains chooses which
leg is ended first, and the stated call itself keeps everyone else out.

Smallest fix: go back to the second writing's 11 for a leaf that is written. (a) `KpfTShardRowD`: a call's row of
an ended day whose leaf is written is counted by the leaf, as a draw's is (drop `kind == 5` at line 250 for that
case). (b) `KpfTCStep`: an option leg whose day is at or before the call's time is taken at its day's price with
its premium where the shard's note of the day (tag 23, which `KpfTDayIn` already writes and nothing reads) is
shown, and at the call's price only where none is. (c) `KpfTDayIn` takes no called shard, so that a leaf does not
change between two steps of one call.

## X2 (Medium): a leg that gained more than its shard holds is ended by nothing, and its shard may not be called

Scripts: `KpfTDayLeg.sil` 296 (`require(held >= net)`: all or nothing, no note of the rest; `LEFT` and `REST`,
lines 65-66, are declared and unused); `KpfTShardRowD.sil` 250 (D4); `KpfTCRow.sil` 325 (the account states
nothing).

Test `t19_x2_a_leg_that_gained_more_than_its_shard_holds_is_not_ended_and_its_shard_is_not_called`: ten calls at
11, entered at 10, the leaf says 15. The writer's account holds 5 KAS: ended, it pays 4.8 and owes 35.2 (engine).
The shard holds 24.8. The holder gained 40 less 5 of premium: its leg is not ended, nor with the 24.8 paid in part
(engine). D3 says "the shard is then due for a call", but the price is back at 10 and D4 counts the row there,
worth nothing: the call's end is answered wrong (engine); at 12 it is not due either, at 15 it is (model). A draw
is wrong (model). The account states nothing.

Who loses: the holder. Its 35 KAS wait for the price to return or the owner to add coins; meanwhile every other
note is paid whole out of the 24.8 before it, and if a call does come the leg is paid at the call's price.

Smallest fix: as `KpfTLeftD` does where the shard is not called: pay what the shard holds and write the rest as a
note of the rest (tag 7), counted in what the shard owes. The leg always leaves, and the holder stands with the
shard's other creditors. X1's fix (a) makes the shard callable by its leaf.

## X3 (Medium): from the day a draw takes the buffer of a row whose legs are not out

Script: `KpfTShardRowD.sil` 279-284 (an ended row with a written leaf adds its net's worth, nothing to the
gross's worth and nothing asked). Before D2 a draw was wrong while a row of an ended day had a unit.

Test `t19_x3_a_draw_takes_all_a_shard_holds_while_the_legs_of_an_ended_row_are_not_ended`: the pair of X2, both
legs in the row, the shard holds 50 KAS. Before the day a draw at 15 takes at most 43 (model). The leaf is written
with 15: the row's net is nothing, so **the owner draws all 50**: every dated row's point and the end are answered
right (engine). Then the writer's leg pays 4.8 of the 40 it lost and the holder's, which gained 35, is not ended
(model).

Who loses: the holder, 30.2 KAS that the rate on the gross was there to cover. The owner has its coins out at the
moment a writer's default has become certain.

Smallest fix: a draw is wrong while a row of an ended day has a unit (the rule before D2; the owner ends the legs
first, anyone can), or such a row keeps its gross at the rate on the gross until its legs are out.

## X4 (Medium, by reading: not run): an account with an ended leg is stepped by nothing, and the wait is prolonged for a bond

Scripts: `KpfTCRow.sil` 325; `KpfTDayIn.sil` 188, 241 and `KpfTDayLeg.sil` 198, 221 (each holds the shard, and the
last the account, to its plain state). 17.8j D3 says (1) and stops at "anyone writes the leaf".

The wait covers every leg of the account. A user with a large futures leg adds one unit of an option of a chosen
day: from that day no keeper steps the account until the leaf is written and the leg ended, and what the futures
leg loses beyond the account's coins is the shard's. Each of these holds it off while it stands: a statement on
the account by its user (its bond, lost only if someone disputes); any statement on the shard, which stops both
`KpfTDayIn` and `KpfTDayLeg` (a call by anyone for the call's bond, a draw by the owner); a committee that gives
no note of the day (then "none" at the day plus twice the late period and three dispute periods). Each round
costs a bond and is a race for the output, so it is not held for long against an active owner; I did not measure
how long.

Smallest fix: a keeper's step passes over an ended option leg as a leg that stays and asks nothing, so the
futures legs beside it are stepped; or `KpfTDayLeg` pays its maker the terms' least fee out of the account.

## X5 (Low, by reading): the shard's note of the day is read by nothing

`KpfTDayIn.sil` 196-201 and 249-254 write an object of tag 23 holding 0.2 KAS, which nobody owns. D3 replaced the
script that was to read it; no script of the library names tag 23 (`grep`: `KpfTDayIn` alone). Every leaf written
strands 0.2 KAS of whoever writes it. Fix: X1's fix (b) reads it; otherwise drop the output.

---

## Checked and found sound

- **`KpfTDayLeg`** (by reading, and the engine runs above): the account and the shard are of one id and one
  shard; the row and the day's leaf are opened by their paths against the root before the change; a leg is ended
  once (it leaves the chain); a futures leg and a leaf not written are refused; the row's gross does not go below
  nothing; a gain is set against what the account owes first; a loss is paid before a premium and only a loss is
  owed (as the paper says: an unpaid premium is the owner's loss); an account left with no leg goes on, and one
  that owes takes a step or `KpfTOwed.pay` alone. Rounding: each leg's worth is rounded down alone while a trace
  rounds the row's net once: a sompi a leg, not followed.
- **`KpfTDayIn`**: the committee's note is held to the shard's committee by the seed and to the leaf's market and
  day by its state; `KpfTDay` writes it from an attest of that time alone, so no price of another time and no
  leaf of a day to come without the committee signing one. "None" needs an input landed at the fallback's time.
  A leaf is written once. Objects in the fee pool's form under the library's id are written by `KpfTDay` (tag
  22), `KpfTDayIn` (tag 23) and nothing else (`KpfTNote`'s is another form); the tags separate the states.
- **A day's leaf is not rewritten**: `KpfTRowOut` takes it out only where no row of its day stands, and a row
  only with no unit; `KpfTRowIn` lists no row under a written leaf.
- **`KpfTLeftDC` / `KpfTLeftAllDC`**: the dated branch is `KpfTLeftD`'s; two legs of one series are shown the
  leaf as the first left it; the class and young lines are the twins'. Not fuzzed against `left_d_class`.
- **`KpfTLeftVoidD`**: each of its reasons is one for which every applying script refuses, and no other refusal
  of theirs is reachable by a note a script wrote. The two branches 17.8j says were not run are run here
  (`t19_held_a_note_of_a_leg_that_is_no_leg_or_of_another_limit_or_scale_is_spent`, engine).
- **Dead ends 1 to 5 of the list before step C**: closed, but for X2.

## Not verified

- X4's cost in rounds and bonds, and X1's hold of an account under its user's statements: by reading only.
- `Shard::book_of_option` voids a leg whose worth is beyond 64 bits; the script has no such line. Not reachable
  by a leg that entered; not run.
- The price points of the calls stated in X1 (the committee's citation) were not run: the prices are taken as
  the committee's.
- No differential run of `KpfTLeftAllDC` against the model on random notes; no run of the whole workspace.

---

## Second round (the fixes in the working tree, uncommitted)

**Verdict.** X1, X2 and X3 are closed as they were found: their tests are turned round and pass ("XN is closed:").
The fix opens three things of its own, all in `KpfTDayLeg` now that it takes a called shard and writes a note of
the rest: X6, X7 and X8 (Medium each, run at the engine). X4 and X5 stand; X4 is wider. Eight tests, all pass.

| Id | State | In a line |
|---|---|---|
| X1 | closed | A call's trace counts an ended row by its written leaf: the shard of both X1 tests is not called (the call's end answered wrong, engine); `KpfTCStep` 154 refuses an ended leg (engine); the leg leaves a called shard at its day's price and pays its premium (engine). |
| X2 | closed | The leg is ended: 24.8 KAS into the account, a note of the rest of 10.2 to the user's key, the shard's owed up by it (engine; a KAS less owed and no note refused). Before that the shard is called at 10 by its leaf (model). |
| X3 | closed | No draw is traced over an ended row with a unit; a draw stated with a trace's words is answered wrong at the row's point and right by nobody (engine); once both legs are out the owner draws (model). |
| X4 | open, wider | See below. |
| X5 | open | Nothing reads tag 23 still. |

### X6 (Medium): under a call an ended leg that gained is paid whole, ahead of the call's claims

`KpfTDayLeg.sil` 297-304: `paid = min(net, held)` whether or not the shard is called. Every other script pays
nothing out of a called shard (`KpfTLeftDC`, `KpfTLeftAllDC`, `KpfTRest` 127): what is asked is a claim, paid by
`KpfTCallPay` at one share, after the claims' wait. Test
`t19_x6_an_ended_leg_of_a_called_shard_is_paid_whole_ahead_of_the_calls_claims` (engine): a called shard holds 40
KAS and owes first-class claims of 30; a held call that gained 35 is taken out: **35 paid at once, 5 left for the
30** (one share would be 21.5 and 18.5). Who loses: every claimant of the call. With a writer of its own that
cannot pay, a holder empties a called shard this way. Fix: on a called shard `paid = 0`; all of the gain is the
note of the rest (first class, counted in owed), as the twins for a called shard have it.

### X7 (Medium): a leg whose day falls in the call has two ways out, at two prices

`KpfTCStep.sil` 154 takes a leg of a day after the call's time, at the call's price; `KpfTDayLeg` takes any leg
whose leaf is written, and `KpfTDayIn` writes a called shard's leaf. Test
`t19_x7_a_leg_whose_day_falls_in_the_call_leaves_at_the_calls_price_or_at_its_days` (engine): the call's time
6,390 at 10, the day 6,400, the leaf 15. The writer is stepped at 10 and pays nothing (at 15 it lost 40); the
holder is ended at 15 and is paid 35 KAS whole; the step of the holder at 10 is taken as well. This is X1's choice
again, for the days inside a call; such a leg may also be young, and `KpfTDayLeg` has no band. Fix: on a called
shard `KpfTDayLeg` takes a leg only where its day is at or before the call's time (`mv[130..138]`), the complement
of line 154.

### X8 (Medium): the note of the rest takes a gain out of an account whose other legs lost more than its coins

`KpfTDayLeg.sil` 330-335: the rest is a note to the user's key; only what the shard holds goes into the account.
Nothing but what the account already owes is set against it. Test
`t19_x8_the_note_of_the_rest_takes_a_gain_out_of_an_account_whose_other_leg_lost_more_than_its_coins` (engine; the
long's loss is arithmetic): 6 KAS, a long of ten from 10 and a held put at 11; the leaf says 2. The put gained 75
net, the long has lost 80. The shard holds 10 at that moment (the writers' legs are not ended yet, and anyone
chooses the order): 10 into the account, **65 a note to the user's key**; the account's 16 KAS stand against the
long's 80. A shard holding the 75 leaves 81 in the account, which the long's step takes. Who loses: the shard,
64 KAS. Fix (the design's owner to choose): the rest goes to the key only where the account is left with no leg
and owes nothing; where legs stay, either the old rule for that case, or the note is paid into the account.

### X4, as it is now (by reading: not run)

- `KpfTCStep` 154 is a `require` over every leg: one option leg of a day at or before the call's time and the
  whole account is not stepped. Its futures legs, and with them the call's end and every claim (`KpfTCallPay`
  pays none while a row has a unit), wait for the leaf and for `KpfTDayLeg`.
- The step used to end a statement on such an account that landed at or after the call's time. It no longer
  does (line 154 fails first): the statement runs its window or its dispute, and the user states again. A round
  costs a bond and is a race; a called shard held under statements stops `KpfTDayIn` and `KpfTDayLeg` the same.
- Not for good: the leaf is written by anyone ("none" from the fallback's time, counted from the day), and the
  end never fails for want of coins now. I found no row of an ended day that nobody can empty, and no option leg
  stuck under a call for good.
- A call stated between a day and the writing of its leaf counts the row as of a day to come, at the call's
  price, though its legs will leave at the day's: a shard sound by its day's price may be called then (not run).

Not verified in this round: X4's rounds and bonds; the price points of the stated calls; the note of the rest
paid by `KpfTRest` and by `KpfTCallPay` (its form is theirs: by reading).

---

## Third round (the fixes for X6, X7, X8 and X4's wider half, in the working tree)

**Verdict.** X6, X7 and X8 are closed as found; their tests are turned round. One case of X8 is left, and is
X9 (Medium): two ended option legs of one account. X10 (Low) is of the step's new path. Ten tests, all pass.

| Id | State | In a line |
|---|---|---|
| X6 | closed | Out of a called shard nothing is paid: the 35 KAS are a first-class note beside the 30, the shard holds its 40 (engine); the second round's payment is refused (engine). |
| X7 | closed | `KpfTDayLeg` takes no leg of a day after the call's time out of a called shard (the model refuses; the outcome of the same end forced at the engine is refused); the step at the call's price is its one way out (engine). |
| X8 | closed, but X9 | No note of the rest beside a futures leg that stays (model refuses; the second round's outcome refused at the engine); a shard that holds the gain ends the leg into the account's coins (engine). |
| X4 | narrower | The step leaves an ended leg in its account and takes the others (engine, in X10's test), so it ends a statement on such an account again (by reading). Statements on a called shard, a round a bond, as before. |

### X9 (Medium): of two ended option legs of one account, the gain is noted before the loss is owed

`KpfTDayLeg.sil`: `live` counts no other ended option leg (st = 1), and the set-off is against what the account
owes already. Test `t19_x9_of_two_ended_legs_of_one_account_the_gain_is_noted_before_the_loss_is_owed` (engine;
the other order by the model): a called shard, an account of 26 KAS with a spread of one day, a call held at 11
and one written at 9, the leaf 15. The held leg ended first: **35 KAS a note to the user's key**. Then the written
leg (it lost 50): the coins pay 25.8 and 24.2 are owed by an account of no leg. In the other order the note is of
10.8 KAS. Anyone chooses the order; under a call nothing is paid into the account, so it is so every time; not
called, whenever the shard holds less than the gain. Who loses: the shard, 24.2 KAS. Fix: a leg that gained is
noted to the key only where no other option leg of a day at or before the time is left in the account (the legs
that lost leave first; one that gained and is not the last is ended into the account's coins where the shard
holds it and is not called), or all the ended legs of an account leave in one transaction.

### X10 (Low): the KAS kept back for an ended leg stays in an account that owes

`KpfTCStep.sil`: an ended option leg takes the token leg's path, which keeps a KAS back (a token leg is sold
later; an ended option is not). Test `t19_x10_the_kas_kept_back_for_an_ended_leg_stays_in_an_account_that_owes`
(engine): 6 KAS, a long that lost 80, an ended written call worth nothing: the step pays 4.8, the end moves
nothing, and an account of no leg owes 75.2 KAS and holds 1 KAS that neither its user nor a step takes. Fix:
`KpfTDayLeg` pays what the account holds above a note's least against what it owes.

### Attacked and found sound (by reading unless said)

- `require(nt < count)`: an account of ended legs alone is not stepped and needs no step; `KpfTDayLeg` takes it
  (`live == 0`). The order step, then end, is held by the script under a call (X6's and X10's tests).
- What the step leaves owed is set off against a later gain, and a later loss is paid out of the KAS kept back.
- No called shard is held from its end for good: a leg of a day after the call's time is stepped whatever has
  come since; one of a day before it waits for its leaf ("none" at the fallback's time at the latest).
- Not called, a leg that gained more than its shard holds, beside a futures leg, waits (said in the fix); its
  account states nothing meanwhile, so its futures leg is not stepped: X2 and X4's first half, for that case.

Not verified: X4's rounds and bonds; the time of grace a step writes for an ended leg; the whole workspace.
