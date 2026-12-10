# Review IR22: the W3 set across its features, on paper (10 December 2026)

**Scope.** The features built on 9 and 10 December and reviewed one at a time, read here for what they do to each other:
the birth a side and the chained seed (BIRTH), the statement layout and the ticket's parts and keeps (L), the default
in steps (STEP), several legs behind a reserve (LEGS), the price band (BAND, IR13-11), the steps of several legs and
gaps A to C (STEP-LEGS), the sort's out S1 with IR21's fixes (`KpfBiOut`), merges and nets, holding fees, the one book,
marks, the library's copies and the oracle fee, and the loop's jobs (`keep`, `watch`, `liquidate`, `merge`/`net`,
`sort`, `offers`, `exits`, `close-both`) and the Indexer. Read: `docs/PRINCIPLES.md`, `docs/DESIGN-LAYOUT-W3.md` (whole,
every "As built" and every decisions list), `docs/DESIGN-SORT-LIVE.md`, `docs/DESIGN-PRICE-BAND.md`,
`docs/DESIGN-ONE-BOOK.md`, `docs/spec/forms.md`, `contracts/README.md`, reviews IR18 to IR21; then the scripts and the
loop where a sequence needed it: `KpfBiState`, `KpfBiStateBehind`, `KpfBiAnswerWithdraw`, `KpfBiApplyWithdrawBehind`,
`KpfBiMerge`, `KpfBiNet`, `KpfBiOut`, `KpfLibCopy`; `crates/kpf-cli/src/bwatch.rs`, `bwatch_either.rs`, `exit_cmds.rs`,
`ocmds.rs`, `bilateral_cmds.rs`; `crates/kpf-protocol/src/bilateral_build.rs`, `either.rs`, `oracle_build.rs`, `thin.rs`.
Built at `9e32f16`. Nothing was compiled, run at the engine or sent to a node; the numbers marked (c) are a `node`
model kept outside the repository. `docs/PRINCIPLES.md` holds over this page.

Attacked as L (the side stepped or liquidated), W (the side that steps it), K, X and Y (the sort's middle and
stayers), a stranger and an Executor, and as the participant's own loop running several jobs in one round.

Marks: **(r)** read from the file and lines named; **(c)** computed here from the reference terms (maintenance 500 bp,
tolerance 50 bp, liquidation fee 50 bp, bond rate 1,000 bp, max delay and grid 100 DAA, dispute period 600 DAA, the
testnet's spread 10 bp, ten DAA a second); **(e)** estimated. Books as `docs/DESIGN-LAYOUT-W3.md` names them (P183: A long
10 units at 10 against B, 10 KAS each).

## What to change

1. **The 183 loop liquidates a position of several markets** (IR22-1, medium; tool). A merge of two marked positions
   of two markets, which anyone may send and which both participants' own merge jobs send by default, makes a position
   the job `liquidate` refuses ("by hand"): L below its line is neither stepped nor liquidated by W's loop, and what L
   loses past its margin is W's.
2. **The loop's jobs fund their transactions from the round's coins** (IR22-2, medium; tool). The jobs run as commands
   (`liquidate`, `merge`/`net`, `sort`, `offers`, `exits`, `close-both`) each spend the funder's four largest coins, read
   from a node list that still shows coins a waiting transaction spends, and record nothing in the loop's spent set. So
   in a round only one transaction of them is taken, and none where the loop's own apply, void or answer of that round
   took the largest coin.
3. **The loop executes its participant's own ticket by a key that is not the side's** (IR22-3, low; tool). Executed by
   the side's own key (the loop's funder is that key), a part writes the side's time, and the stop on what stays cannot
   be executed by anyone for 2,601 DAA.
4. **The give-back of a mark of one leg is rebuilt at the stater's place** (IR22-4, low; tool). Three places of the
   Indexer and the loop write the side said's time where the script writes the stater's: a ticket's part given back is
   not rebuilt where the counterparty executed it, and the cell-c give-back's file is wrong for a stranger's part.
5. **Each leg's price shaded by its own direction** (IR22-5, low; tool). The loop states one price, shaded for the
   first leg, on every leg of a market: on a 183 position holding opposite legs of one market (merged, before its net)
   the opposite leg's row is 12 bp in the stater's favour, beyond the 10 bp spread a price answer allows.
6. **Four copies of the 183 statement and of the two applies of a mark** (IR22-6, low; `library create`). Every W3
   operation on the 183 form goes through the one copy of `KpfBiState`, and every mark, part and step behind a reserve
   is applied through one copy of `KpfBiApplyWithdrawBehind` or `KpfBiApplyWithdrawLegsBehind`.
7. **The participant's loop does not dispute an execution of its own ticket that is merely unproven** (IR22-7, low;
   tool). Since BAND a stranger's price is RIGHT only within `2s - (hi - lo)`; the loop disputes a price "proved
   neither way", so it lapses its own stop's execution for P_PRICE.

None asks a script change. Two notes (IR22-8, IR22-9) correct the paper.

## Summary

| | Severity | One line |
|---|---|---|
| IR22-1 | medium | `liquidate` refuses a 183 position of several markets and `liquidation_due` passes it over (`bwatch.rs` 1739-1741, 2951-2953); `merges_of` merges marked positions of two markets by nobody's signature (`bilateral_build.rs` 1170-1196, `bilateral.rs` 2854-2886). P183 merged with A long 5 of M1 at 20 (10 KAS each): A's line falls from 9.4240 to 8.8481, B's loop states nothing below it, A's margin is gone at 8.0000, and at 7.50 B is 5 KAS short of its due (c) |
| IR22-2 | medium | `ocmds::funding` takes the four largest coins from `getUtxosByAddresses` (`ocmds.rs` 291-297) and the builder spends every one (`oracle_build.rs` 409-416); the loop's own sends take the largest by `coin_of` (`bwatch.rs` 2576-2587) and the commands record nothing in `w.rt.spent` (only `send_with`, 903-906). One command-job transaction a round at most, none after a send of the loop's own on the largest coin; `--withdraw-first` stops at its second withdrawal (`state_cmd(...)?`, 3028); an answer may take a coin a waiting job spends |
| IR22-3 | low | `exits` executes the participant's ticket by the funder's key (`bwatch.rs` 3326); where that is the side's key a part writes the side's time (`KpfBiState.sil` 204, 258-267) and the renewed ticket waits it: no stop on what stays for 260.1 s, and no close of the side's own (c) |
| IR22-4 | low | `mark_given_back(on, tk.side, t0)` at `bwatch_either.rs` 389, 510 and 868, where the script writes the stater's time (`KpfBiApplyWithdrawBehind.sil` 117-136) and the model has `mark_given_back_by` (`either.rs` 2716): a counterparty's ticket part of one leg given back is rebuilt by nobody |
| IR22-5 | low | `liquidation_due` shades one price by `x.legs[0]` and states it on every leg (`bwatch.rs` 1748-1750); `exits` puts its shaded price on every leg of the ticket's market (`exit_cmds::prices_at`). The answers judge each row by its own leg's direction (`thin.rs` 1736-1745): the opposite leg's row is 12 bp in the stater's favour, WRONG against posts within 2 bp of the stater's reading (c); its bond, 2 KAS on P183, lost |
| IR22-6 | low | `EXIT_COPIES` holds `KpfBiStateBehind`, `KpfBiStateLegsBehind` and `KpfOfferPlaceBilateral` (`bilateral_build.rs` 157); `KpfBiState` and the applies have the genesis' one copy. Steps, ticket parts and closes by anyone, the sort's withdrawals, all 183 statements: one a block library-wide; a 249 step not applied within its grid step is given back by anyone |
| IR22-7 | low | `judged` disputes a stranger's price that the committee's price held does not prove RIGHT (`bwatch.rs` 1052-1060); a stranger is RIGHT only within `[hi - s, lo + s]`; the loop's executor states the line once its reading is within 5 bp of it (`exit_cmds.rs` `executed_at`). Members 12 bp apart: the line 1 bp below `hi - s`, a lapse at P_PRICE (1,800 DAA), the side's own stop undone, and its counterparty's dispute free (both bonds back) (c) |
| IR22-8 | note | STEP 2.5's "a shade within the tolerance cannot be disputed" (B at 9.4227 against 9.47) predates BAND: in the stater's favour only the spread is RIGHT, 50 bp is WRONG. The line's minus g is wider than the shade now needs |
| IR22-9 | note | A 249 step against a called reserve of the stater is given back (`KpfBiApplyWithdrawBehind.sil` 293) while the whole is answered WRONG where a step restores: L below its line is ended by anyone's close of the called side, at its price and with no fee. Holds |

---

## IR22-1 (medium): the 183 loop never liquidates a position of several markets

**Path.** `KpfBiMerge` merges two positions of one pair of keys across markets where both carry the mark
(`KpfBiMerge.sil` 152-170: "Without the mark, each of the second's legs is of the first's last leg's market"), and an
order carries the mark by default. It needs no signature where all four side times are even and two max delays have
passed since each landed (201-241). The tool's merge (`merges_of`, `bilateral_build.rs` 1170-1196) takes every pair
`merge_refusal` lets through, and that refuses two markets only without the mark (`bilateral.rs` 2854-2886). So both
participants' loops, with the job `merge`, merge their marked positions of two markets as soon as they may. The job
`liquidate` of the 183 form then refuses the position: `liquidate` returns "a position of several markets is liquidated
at a price a market: by hand" before it asks whether a liquidation is due (`bwatch.rs` 2951-2953), and
`liquidation_due` returns nothing for it (1739-1741). The scripts take a step or a whole of several markets on this form
(STEP-LEGS, gap A at the engine), the watch judges each row at its own market (1046-1078), the job `exits` states one
price a market (3281-3285), and the job `liquidate` of the 249 form does too (`bwatch_either.rs` 1533,
`legs_liq_or_step`). The 183 liquidation alone is of one market.

**Sequence (c).** P1: A long 10 of M0 at 10 against B, 10 KAS each. P2: A long 5 of M1 at 20 against B, 10 KAS each.
Both marked (the default). Neither side has stated; two max delays after the later landing, B's loop (job `merge`), A's
loop or a stranger merges them, by nobody's signature (0.011 KAS). The merged position: legs 10 of M0 at 10 and 5 of
M1 at 20, A 20 KAS, B 20 KAS, a notional of 200 KAS. M1 stays at 20.

| M0 | A's due | A's line (4.5 % of the notional) | B's loop |
|---|---|---|---|
| 9.4240 (P1's line, unmerged) | 14.24 | 8.74 | would have stepped P1 (fee 0.098) |
| 8.8481 | 8.481 | 8.482 | A below its line from here; B's loop alarms and states nothing |
| 8.0000 | 0 | 8.10 | A's margin gone |
| 7.5000 | 0 (raw -5.00) | 7.88 | B due 45, the position holds 40: **5 KAS short** |

The merge itself is right (principle 8: one pair, one pot), and it moves A's line by pooling A's margins. What is
wrong is that below the merged line nothing happens: B's own loop made the position its own job will not liquidate. A
that sinks rides a free option on B: its loss past its margin is B's. A may send the merge itself, as anyone, for that
purpose. B's loop says it every round, for every such position, whether a liquidation is due or not, so the alarm
says nothing about urgency.

**Correction (recommended; tool).** `liquidation_due` and `liquidate` take one price a market at one grid time, each
leg's market's newest reading of that time, every row shaded against the stater by its own leg's direction (IR22-5),
and ask `liq_or_step` of them; `position liquidate --prices` states it, as the 249 job asks `legs_liq_or_step`. Until
then, the job `merge` of the 183 form keeps to one market where the loop's job `liquidate` is on, and the alarm is said
only where a liquidation is due. A test: two marked positions of two markets merged by the loop, the price of one
market past the merged line, the loop's step stated at both markets' readings and answered RIGHT.

**As built (10 December 2026).** `liquidation_due` and `liquidate` (`bwatch.rs`) take a price a market at one grid
time (`readings_at`: the newest grid reading of leg 1's market and each other leg's market's reading of that time; a
market with no reading of it holds the position back a round, said, not alarmed), each row shaded against the stater by
its own leg (IR22-5), and state it by `position liquidate --t0 T --prices X,Y,... --force`: the 183 statements take
`--prices`, a price a leg held to nothing, as several `--price` are. The refusal "by hand" and its alarm every round
are gone. The job `exits` reads each leg's market at the ticket's time as well (it read each market's newest, of any
time), and a side's own close through it states a price a leg. **The merge job's one-market restriction stays**: the
loop now liquidates, steps, watches, applies, executes and closes a position of several markets, but it keeps a side's
exit ticket on leg 1 at that leg's market's levels (`docs/DESIGN-LAYOUT-W3.md` 4.1), so a merge of two markets would
leave the second market's leg with no stop where each position had its own; the sort and `--withdraw-first` take
positions of one leg, as before. It can go once the loop keeps a ticket a market. *Gone since*
(`docs/DESIGN-LAYOUT-W3.md`, "As built, a ticket a market"): the job `exits` keeps one ticket a market, each on its
market's leg at that market's levels, and places again on a merged position those the merge ended; the merge job
merges positions of any markets, and makes none, of any markets, that would end a ticket of the loop's keys it would
not place again, nor one across markets where a stop or a take on either input keeps nothing (it closes the whole
position, and merged would close the other market's legs too). Test:
`auditIR22_cli::ir22_1_the_loop_steps_a_position_of_two_markets_at_a_price_a_market` (P183 and a second position of
5 at 10 in another market, merged by A; at 8.5 and 10 B's loop steps it at 8.5102 and 10.012, and A's loop at the same
readings finds nothing wrong).

## IR22-2 (medium): the jobs run as commands take the same coins

**Path.** The loop's own sends (applies, voids, lapses, disputes, answers, posts) take a coin of the round's pool and
record what they spent and their change (`send_with`, `bwatch.rs` 903-906; `coin_of` 2576-2587, the largest coin not
spent; `coin_for` 2591-2607, the smallest that holds a dispute's need). The jobs from 6 on run commands:
`position liquidate` (2949-2974), `watch_dir`'s merge or net (2359-2375), `position out` and `position withdraw`
(2992-3080), the offers, `position exit` and `move_tickets` (3244-3497), the close by both. Each command funds itself
by `ocmds::funding` (`ocmds.rs` 281-305): the funder's coins from `getUtxosByAddresses`, the four largest, all of them
inputs (`oracle_build.rs` 409-416). The node lists a coin until its spender is in a block (`node.rs` 703-706, live run
28), and nothing the commands spend reaches `w.rt.spent`. `waiting_spends` is asked for copies (823-868), never for the
funder's coins.

**Sequence (e).** The funder holds 50, 20, 10, 5 and 1 KAS. In one round:

1. The job `keep` applies a statement that stood: `coin_of` takes the 50.
2. The job `liquidate` states a step: `funding` gives 50, 20, 10 and 5; the node refuses it ("already spent by
   transaction ... in the mempool"). A second liquidation due that round is refused the same way.
3. The merge, the out, the offers, a ticket's execution and the tickets' renewal: each refused.

In a round where no send of the loop's own went first, the first command (a step) takes all four coins and every later
job of the round is refused. So a round carries at most one transaction of the jobs 6 to 8c, and none after any apply,
void, answer or post of the round that took the largest coin. In a fast market, where statements stand and are applied
every round, the steps, the stops the loop executes for their fee and the outs wait for a round with nothing else to do.

Three more paths of the same cause:

- **`--withdraw-first` is not at one grid time.** The job states each withdrawal with `state_cmd(...)?` (3028): the
  second is refused for the first's coins and the job returns at it. The second goes a round later, at the market's
  newest reading then; past a grid step the two positions are entered at two prices and K's two side times differ, so
  the outs wait the later. The test (`sort_cli.rs` 188-192) runs with a funding file and no node, where both are built
  on one coin.
- **An answer may take a coin a job's transaction spends.** `answer` takes `coin_of`, the largest coin not in
  `w.rt.spent`; a command of the round before that still waits (an out held by the node, IR21-3's case) spends it, and
  the answer is refused until that lands. The answer's bound is the point's lapse, so it is a delay, not a loss.
- **A dispute replaces the loop's own transaction.** `point_sent` takes "already spent" for a copy taken and, on its
  last try, sends the dispute as the replacement of the waiting transaction (974-1013): where the conflict is the
  funder's coin, that transaction is the loop's own step or out, which the dispute evicts. A dispute first is right;
  it is said nowhere.

**Correction (recommended; tool).** The commands the loop runs fund from the loop's round: `funding` given the round's
spent outpoints and change (a thread-local the loop sets, as `picks_anew` does for prices), one coin, chained on the
change of the send before (review IR3-2's way), and each command's inputs and change recorded back into `w.rt.spent`
and `w.rt.change` (`sent` can do it where the loop set the thread-local). Then a round sends every job it has, each on
a coin of its own or chained. A test against a node of a script that refuses a double spend: a round with an apply,
two steps due, a merge and a ticket to execute sends all five; `--withdraw-first` states both withdrawals at one `t0`.

**As built (10 December 2026).** The round's record of coins, `ocmds::Ledger` (a thread-local the loop opens at its
duties and closes when the round ends): the funder's coins of the round that no send of the loop's own spends (as listed,
and the change of its sends not yet listed), every outpoint its waiting sends spend (coins, copies, positions), and what
the commands sent. Inside it `ocmds::funding` gives a command one coin, the loop's choice where it made one (the merge's:
the smallest that landed late enough) else the largest not spent, so a command goes on a coin of its own or chained on
the change of the send before; `tcmds::found` takes no copy or object a send of the loop spends; `finish_signed`
records each transaction sent (or written dry). The loop takes the commands' sends into its own record (`bwatch::took`:
inputs spent, change offered, each followed by `reconcile` until it lands or leaves the node), before every choice of a
coin or a copy of its own, so its applies, answers and disputes and the commands never take one output twice, in a round
or across rounds; what its statements and outs kept in its state spend is held so at each round's start, a loop started
again among them. With `--scripts DIR` a command is given the file of a copy no waiting send of the loop spends. The
three paths of the same cause: `--withdraw-first` sends every withdrawal of its round at one grid time (a failure is
said, the others sent); an answer no longer takes a coin a job's waiting transaction spends; a dispute goes on a coin
of its own (`coin_for`) and no longer meets the loop's own step or out on the funder's coin. db8f690's partial fix is
replaced: the merge or net is still the last duty, but sends beside the others, on the round's coin, never on a position
a waiting send of the loop's or an out of the sort holds; its own last merge, kept in the loop's state (`merged`), still
holds back the next for `MERGE_WAIT`; `DIR/merge-coin.json` is gone. Statements every job sent and did not wait for
are kept and looked at the next rounds (only a liquidation's were). Tests, against a node of a script that refuses a
double spend: `auditIR22_cli::ir22_2_every_job_of_a_round_goes_on_its_own_coin` (an apply, two steps, another key's
ticket executed and a merge: five sends in one round, none refused, no output twice) and
`ir22_2_withdraw_first_states_every_withdrawal_at_one_time` (two withdrawals of one coin, the second on the first's
change, both of 31,300); `merge_default_cli::the_merge_goes_beside_every_other_send_on_a_coin_of_its_own`.

## IR22-3 (low): the loop's own key ends the side's stop for 2,601 DAA

**Path.** `exits` executes a crossed ticket of the participant's own through its note by the funder's key
(`bwatch.rs` 3326: `if w.funder == n.key { ... own ... }`, then `execute_other`, whose stater is the funder). Where the
loop's funder is the side's own key (one key funding and trading: `sort_cli.rs` runs `--funder k --keys k`), the
statement is the side's own: `KpfBiState` writes the side's time (`wAt = timeAt`, 258-267) at `t0 + 2,601`, and any
execution of a ticket asks `t0` at or after the side's time (204). The ticket of the part is dead (its `h` binds the
old time); the loop renews it, and the renewal cannot be executed before `t0 + 2,601`. L's second writing (4.1) and
STEP (2.1) keep the side's stop through everything others do for this reason; executed by any other key, a part writes
no time and the ticket stands with no gap.

**Sequence (c).** 4.5's book: A long 10 at 10, A 10 KAS, B 20; A's ticket "stop all at 9.60, keep 5 at 10.50". The
take fires at 10.53. Executed by A's own key at grid time `t0`: A keeps 15.10 KAS on 5 units entered at 10.53, and its
time is `t0 + 2,601`. Until then (260.1 s) neither A's stop (it fires at 9.5760) nor A's own close is stated; each 1 %
the price falls below the stop meanwhile costs A about 0.48 KAS on the 5 units. Executed by a stranger, the same part
leaves the stop live at once (4.1, "the ticket survives the part").

The same gap follows every statement the loop makes in the side's name: `--withdraw-first`'s withdrawals (the middle's
stops, on two hedged positions) and the 249 fee mark of the side in the position (a side whose gain nears its leg's
floor). Each is said nowhere at the command line.

**Correction (recommended; tool).** The loop executes its participant's own ticket through the note by a key that is no
side's: a key of the loop's own (drawn once and kept in the folder), signing the statement while the funder's coins
pay the bond and the fee; the ticket's fee comes back to it at the apply, and the loop moves it to the funder. Where no
such key is given, the part waits for any other Executor rather than the side's own key, and the loop says why.
`--withdraw-first` and the fee mark say the gap of the side's stops in their lines.

**As built (10 December 2026), decision 3.** The job `exits` states an execution by a key of no side of the position:
the funder where it is none, else the loop's own key of no side, `DIR/executor.key.json`, drawn once when the loop
starts with the job (refused in a folder inside a git working tree, where such a ticket is left to another Executor and
the loop says so). That key signs (`position exit --execute --stater FILE`, new, on both forms), the funder's coins pay
its bond and fee; the bond and the fee come back to it at the apply, and while one of its executions may be applied
(`executorUntil` in the loop's state) the loop lists its coins each round and moves each to the funder. The
participant's own ticket is stated at the line, as another key's (a key of no side is held to the spread both ways);
the side's own close, where a crossed level keeps nothing, stays its own. A statement of the loop's own key or of its
funder is the loop's own: not judged, applied at once. The same holds for another key's ticket where the funder is a side's
key of that position (a participant's loop executing its counterparty's ticket wrote its own time). `--withdraw-first`
and the 249 fee mark (job `settle`) say the gap in their lines. Test: `auditIR22_cli::ir22_3_the_loop_executes_its_own_ticket_by_a_key_of_no_side`.

## IR22-4 (low): a mark's give-back rebuilt at the side said, not at the stater

**Path.** `KpfBiApplyWithdrawBehind.givenBack` writes `t0 + max delay + dispute period + 1`, made odd, at the side whose
key is the stater's and whose time is the statement's, and none for a stranger (117-136). Since build L a statement
through a side's ticket may be the counterparty's (its own time written: `KpfBiStateBehind.sil` 259-266) or a
stranger's (none). The model's `mark_given_back_by(bound, stater, t0)` (`either.rs` 2716-2721) says it, and the
builders and `statement apply` use it (`either.rs` 2905, 3030; `either_build.rs` 722; `either_cmds.rs` 1509). Three
places of the tool use `mark_given_back(on, tk.side, t0)`, which writes the time at the side said:

- `bwatch_either.rs` 389, the Indexer's candidate for a statement of one leg and no step;
- `bwatch_either.rs` 510, the same from the apply's arguments (`mark_applied_of`);
- `bwatch_either.rs` 868, the loop's own file of a give-back with both sides behind (`apply_mark_both`).

The several-leg path (381) and the step's (386, 506) use `mark_given_back_by`. `either_cmds.rs` 1507 tells the side
said's time.

**Sequence.** Cell a: A in the position, B behind its reserve R_B. B's ticket keeps units; A's loop executes it through
B's note with A's key at `t0` (A's time `t0 + 2,601` in the bound position; the fee is B's, out of R_B). At the apply R_B
fails its floors and the position is given back: A's time `t0 + 701`, B's as it was. The Indexer's candidates are B's
time `t0 + 701` with A's `t0 + 2,601`, and the bound position (A's `t0 + 2,601`): neither hashes to the output, so the
registry reads the spender and rebuilds no position. In cell c, a stranger's part through B's ticket given back by the
loop's `apply_mark_both` is written to the folder with B's time `t0 + 701` where the chain holds B's time as it was: a
file that hashes to no output, which a statement built from it before the walk reads the output does not pass.

**Correction (recommended; tool).** `mark_given_back_by(on, &st.stater_key, st.t0)` at 389 and 868, and with the
apply's argument 11 (the stater) at 510; the told line at `either_cmds.rs` 1507 the same. A test of `indexer_cli`: a part
through a side's ticket by the counterparty's key, given back, rebuilt; and the same by a stranger in cell c.

**As built (10 December 2026).** `mark_given_back_by` at the three places (with argument 11 at the apply's), and the
told line of `statement apply --give-back` says the stater's side's time, or none for a key of no side. Test: a unit test
of the Indexer's reader, `bwatch_either::tests::ir22_4_a_ticket_part_given_back_is_read_at_the_staters_place` (cell a:
the counterparty's part through B's ticket and a stranger's, each given back and read from its statement by `made_of`,
which `indexer_cli`'s rebuild runs).

## IR22-5 (low): one price shaded for one leg, stated on opposite legs

**Path.** A price answer judges each row for its own leg: a higher price favours side A where A is long on that leg
(`thin::stater_favours_up`, `thin.rs` 1736-1745), RIGHT within the spread in the stater's favour and within g against
it. The loop moves its own statements against their stater by the most spread a citation carries, 12 bp (`shade`,
`bwatch.rs` 1108-1124), but by the first leg's direction alone: `liquidation_due` states `shade(p, ..., &x.legs[0], g)`
on every leg (1748-1750), and `exits` states its shaded price on every leg of the ticket's market (`prices_at`). A 183
position holds legs of one market in opposite directions between a merge (by anyone, or the job `merge`) and its net
(the job `net`, which waits the position's cooldown, two max delays).

**Sequence (c).** A long 10 and short 5 of M0 against B, merged, not yet netted; A below its line. B's loop reads 9.30
and states its step at 9.31116 on both rows (12 bp against B on the long leg). On the short leg B is long, so 9.31116 is
12 bp in B's favour: RIGHT only within the 10 bp spread of the posts, WRONG where the posts are within 2 bp of B's
reading. A's loop disputes row 2 where it holds the posts of that time; by hand otherwise. B's bond, 2 KAS on P183, is
lost and its step undone; it states again after `t0 + 2,601`. The same of A's own close through its ticket on such a
position.

**Correction (recommended; tool).** Shade each row by its own leg's direction (two rows of one market may say two
prices, each within g: R12, as built). A test: a step of a position with opposite legs of one market, its rows shaded
each against the stater, RIGHT against posts at the reading.

**As built (10 December 2026).** `liquidation_due` shades each row by its own leg (above); `exits` states leg k and
every leg of its market and direction at the line, and each other row at its own market's reading moved against the
stater by its own leg (none for a key of no side); a side's own close through the job states each row shaded by its
own leg (on the 249 form by `--shade`, which already did). `exit_cmds::prices_at` is gone. Test:
`auditIR22_cli::ir22_5_a_step_shades_each_row_by_its_own_leg` (A long 10 and short 5 of one market, merged; at 6.5 B's
step states 6.5078 on the long leg and 6.4922 on the short).

## IR22-6 (low): one copy of the 183 statement and of the 249 applies

**Path.** An output is spent once a block (`KpfLibCopy.sil` 3-7). `library create` writes three more copies of
`KpfBiStateBehind`, `KpfBiStateLegsBehind` and `KpfOfferPlaceBilateral` (`EXIT_COPIES`, `bilateral_build.rs` 157) and of
`KpfBiOut`; the genesis writes one copy of every other script, `KpfBiState`, `KpfStmtApply`,
`KpfBiApplyWithdrawBehind` and `KpfBiApplyWithdrawLegsBehind` among them. W3 routes through those: on the 183 form every
step, every ticket's close or part by any Executor, every withdrawal of `--withdraw-first` and every close goes through
the one `KpfBiState`, and every application through the one `KpfStmtApply`; behind a reserve every mark, part and
step is applied through the one apply of its form, and its stater applies it within one grid step or anyone gives it
back for 0.1 KAS of its bond (IR11-1).

**What it gives (e).** At ten blocks a second, 183 statements of the whole library go about ten a second; one stated
at the newest grid reading must land within its max delay (ten seconds), so beyond about a hundred a grid time they
pass to the next reading. Where a move fires many stops and steps at once, they queue in the order the node takes
them, and a 249 step past its grid step is given back. Nothing is taken from anyone; the stop or step is late. Run W3
alone will not show it.

**Correction (recommended; `library create`, no script).** `EXIT_COPIES` gains `KpfBiState`, `KpfStmtApply`,
`KpfBiApplyWithdrawBehind` and `KpfBiApplyWithdrawLegsBehind`: three more copies each at the least copy, 18 KAS a
script, 72 KAS put away in all (c); `library status` and the loop's alarm count them as they count the others.

**As built (10 December 2026), decision 4, corrected.** `KpfBiState` already has four copies: the genesis writes three
more of it and of `KpfStmtDisputePoint` since review IR3-4 (`FOUR_COPIES`); the finding's "one copy of `KpfBiState`"
is wrong. `EXIT_COPIES` gains the other three, `KpfStmtApply`, `KpfBiApplyWithdrawBehind` and
`KpfBiApplyWithdrawLegsBehind`: `library create` runs six `library copy` transactions after the registry (seven with the
sort's out), 54 KAS put away at the least copy (3 x 3 x 6 KAS). `library status` counts all six; the loop's alarm
counts them from `--scripts DIR`, and with a node those its one call lists (`KpfStmtApply`; the two applies of a mark
are not walked: `library status` says them). A library written before takes them by `library copy --copy NAME --count
3`; one without the apply of several legs is not alarmed for it. No compiled byte moves and no pin moves (`kpf-artifacts
check`: the genesis is unchanged). Test: `exit_rest_cli::library_create_runs_the_three_copies_unless_told_not_to`
(nine transactions, five files of each of the seven, the alarm of `--no-copies` naming the six).

## IR22-7 (low): the loop lapses its own stop where the band proves nothing

**Path.** BAND holds a stater that is neither side's key to the spread on both sides: RIGHT within `[hi - s, lo + s]`,
WRONG outside `[lo - s, hi + s]` (`docs/DESIGN-PRICE-BAND.md` 2.3). The RIGHT window is `2s - (hi - lo)` wide. The loop
states another key's ticket at its line once its reading is within `s - 5` bp of it (`executed_at`,
`EXECUTE_MARGIN_BPS` 5). Since IR13-11, `judged` disputes a price that the committee's price it holds does not prove
RIGHT, a price proved neither way among them (`bwatch.rs` 1052-1060), and the watch judges every statement of a key that
is not the loop's (2068-2071), a stranger's execution of the participant's own ticket included. A dispute proved
neither way lapses at P_PRICE, both bonds back, the position as it was bound.

**Sequence (c).** s 10 bp. The members sign 12 bp apart (between the measured 99th part, 7.27, and the most, 15.54);
their middle is 5 bp above the stop's line, where the Executor's reading is. `hi - s` is the middle less 4 bp; the line
is the middle less 5: proved neither way. Where a dispute of the same grid time posted the members' prices, both loops
hold them. A's loop disputes the execution of A's own stop; so does B's, for nothing (both bonds back). The stop lapses 1,800
DAA later; the stranger, who writes no time, executes it again at the grid time after. A's 3 minutes past its stop are
A's loss and, while A's margin covers it, B's gain. Where the members sign one price, or are within 10 bp, the window
holds the line and nothing lapses.

**Correction (recommended; tool).** The participant's loop disputes an execution of its own ticket only where it is
provably WRONG (its own level is its consent); the counterparty's loop as built. `executed_at`'s margin may be widened
by what the members' prices held say of `hi - lo`, where the loop holds them.

**As built (10 December 2026), decision 5.** `judged` (both forms) disputes a price that the committee's price held
proves neither way only where the statement is not an execution of the participant's own ticket: a close or a part of a
side of the loop's stated by another key (only that side's ticket lets it; on the 249 form anyone's close of a side behind
a called reserve counts with it), the other side not the loop's (`own_ticket`); such an execution is disputed where
proved WRONG. The counterparty's loop disputes as built. `executed_at`'s room is the spread less the width of the band
the loop holds of that time (`band_width_bps`), so that its own line is proved RIGHT where it holds the members' prices.
Test: `auditIR22_cli::ir22_7_an_unproven_execution_of_ones_own_ticket_is_not_disputed` (C's execution of A's stop at
9.576 against a price note of 9.57 to 9.588: A's loop leaves it, B's disputes it).

## IR22-8 (note): STEP 2.5's shade, after BAND

2.5 says "A shade within the tolerance cannot be disputed: B at 9.4227 against a truth of 9.47 ... gains 0.19 KAS on
100 KAS" and "The line's minus g is there for that". Since BAND a price in the stater's favour is RIGHT only within the
spread (10 bp at testnet, 12 at the most a citation carries) of the band's narrow end; 9.4227 against 9.47 (50 bp in
B's favour) is WRONG. The shade a stepper keeps is s, plus the members' disagreement where a price is proved neither
way. The line at the maintenance less g is then wider than a shade needs, which errs toward L. Correct the sentence;
the arithmetic of 2.1 and the scripts do not move.

**As built (10 December 2026).** The sentence of `docs/DESIGN-LAYOUT-W3.md` 2.5 is corrected in place.

## IR22-9 (note): a step against the stater's called reserve

A step behind a reserve is applied with the stater's reserve, which receives L's loss; where that reserve is called
the apply gives the position back (`KpfBiApplyWithdrawBehind.sil` 293), while `KpfBiAnswerCloseBehind` (and the several
legs' answer) answer a whole liquidation WRONG wherever a step restores. So W, whose reserve is called, neither steps
nor liquidates L below its line. The position is still ended: once called, anyone closes the called side's positions at
their prices (the loops of the owner, the counterparties and the claimants do), L is paid its due and W no fee. A
receiving apply raises the reserve's held by L's loss and lowers `F` by the piece's floor, so a step is given back for
its stater's reserve's own state (called, or short of its floors after it), never for L's. The fee forgone is W's,
whose reserve failed; holds.

**As built (10 December 2026).** Said in `docs/DESIGN-LAYOUT-W3.md` 2.4 (a called reserve of the stater).

---

## Checked, no finding

- **A step, then an out, then a merge (183).** K steps X on P: K's time `t0 + 701`, odd, X's as it was; X's tickets fit
  the position after (`h` binds X's time and birth, not units or entries). K's out waits K's side times (IR21-2), and
  600 DAA after P's new landing; R takes P's re-entered leg (inside its bound), X's margin, ask, birth and time, and Y's
  from Q; the pot rule is on the margins after the step. R's count is `1 + 1000 m` from the marks; a merged P (two legs
  or more) is no input. A merge of R with another X-Y position takes each side's birth from the input of the later
  time; X's ticket of P covers the merged position where P's is the later (BIRTH rule 3), the other ticket is dead and
  the job `exits` spends it at once. Times never fall: the merge writes the later, odd where either was.
- **An out against a ticket's part.** Both spend P; the first to land stands, the other is not taken (no bond moves).
  A part executed by a stranger re-lands P, and the out waits 600 DAA more (as IR21-6's addition). After the out, X's
  and Y's tickets follow R (and Q'), one ticket a position (IR21-4 as built). A keep sized for Q fits each twin by its
  own units: the folder's keeps are per position, as the job places them.
- **A price band and a step at once.** Each row of a step is judged at its own market's note; the cut is the least at
  the stated prices, so a stepper's shade is the spread (IR22-8). A price proved neither way lapses the step: W's time
  `t0 + 2,601`, no gain. The loop's steps are moved 12 bp against W on each leg it shades right (IR22-5 aside), inside g.
- **A step racing a sort or a merge.** Each spends the position; the loser lands nothing. A merge by nobody needs all
  four times even, so after a step (W odd) only L alone or both merge: L may cure its line by its own merge, which
  principle 8 accepts. K's loop signs no out where its own line is below at its reading (IR18-8); a stayer's step of K
  races it.
- **Holding fees.** The out refuses a fee leg by its length and a count with the fee flag. A step of a fee leg moves its
  clock to `t0` in the row (the fee to `t0` in the gain), on both forms; behind a reserve the cut's fee bound leaves
  `F` (`bu`). Merges of fee positions ask both signatures.
- **Times and rests across features.** The only time a script lowers is the 249 give-back's `t0 + 701` for the stater,
  above every time the stater held before (it stated at `t0` or later). A stranger writes no time (statement, void,
  give-back). L's time is not raised by a step, so a step never ends L's stop; the side's own statements do (IR22-3).
  The position cooldown is carried by statements and outs and only raised by merges, nets and additions. A hold of a
  position by repeated statements costs each stater its own time (2,601 DAA; 701 after a step that stood or a mark given
  back), so no key holds a position for ever; a stranger holds it only by a ticket whose trigger holds at a price in the
  band.
- **Fee floors and least pieces.** A step has no piece least and its fee is at least `FEE_MIN` and at most the whole's;
  the whole is refused only where a step the apply takes restores (SL.2), so no position is left neither stepped nor
  liquidated by dust (IR22-9 aside, where a close ends it). A ticket's level whose cut is below the least is refused by
  the state script, not answered: no Executor loses a bond on it, and the stop of the whole stands. Every position keeps
  `NOTE_MIN` (0.2 KAS); a step's fee below a payment goes into W's margin; the out's pieces hold 1 KAS of Y's margin.
- **A reserve behind legs of several features.** Marks, parts, steps and a side behind's ticket fees each spend the
  reserve once, re-enter their legs in its rows (each leg its own share of a row's entries) and move `F` by each leg's
  floor; a called reserve gives every flag-3 apply back; its positions are closed by anyone. A take's gate reads the
  rows as these writes leave them.
- **The Indexer.** It keeps a candidate only where its hash is an output's, so a wrong candidate costs a rebuild, never
  a false position. Births of matches (by landing) and merges (by signer), steps of one leg and of several on both
  forms, ticket parts, outs, and the applies of several legs are rebuilt; IR22-4 is the one gap found.

## Economics across a sequence

Who pays what, at the reference terms (the costs as the designs measured them):

| Operation | Pays | Is paid | Amounts |
|---|---|---|---|
| A step (183) | W: the statement, apply and copies, 0.0196 KAS | W: the fee from L's margin, at least 0.0196 (`FEE_MIN`), and its own margin on the cut | at the line 0.1 % of the notional |
| A step (249) | W: 0.0368 | W: the fee from L's margin, at least 0.0368 | |
| A ticket's part | the Executor: about 0.045 and the apply | the Executor: the ticket's fee (0.2 by default) at the apply alone; the other side its margin on the cut | the side pays the fee |
| An out | K: about 0.0104 and the copy's 0.002 | nobody | a renewal of Y's ticket on a split, 0.0834 and 1 KAS of coins, Y's |
| A merge or net | its sender: about 0.011 | nobody | a merge ends one input's tickets: their renewal, the side's |
| Every operation | its sender: 0.002 KAS into the copy it uses | nobody on the live library (no fee pool, `fees sweep` not built) | it stays in the copies; `library copy` of a grown copy writes each new copy at its value |

- **Extraction by ordering.** None found in the scripts. W cannot step twice without a true move (L at its floor
  after each), cannot take the whole where a step restores, and gains only the fee on top of its due; K's out pays K
  its straight worth after any step of its own; an Executor fires a level once (a part-level on two legs of one
  identity fires once a leg, on the 183 form between a merge and its net, two max delays at the least: each firing a
  fee the side agreed to). The ways found are the tool's: L escaping W's loop by a merge of two markets (IR22-1), and a
  free delay of a stop by a dispute proved neither way (IR22-7).
- **Due less at some price.** No stayer or counterparty is due less by a script at any price: the sort's guarantee holds
  through a step (the pot rule reads the margins after it); a step leaves W no position L's own withdrawal could not
  leave it (2.1); a part pays the other side its margin on the cut. W is due less only past L's margin, where no loop
  steps L (IR22-1).

## Fixes recommended

**Script changes:** none. **Paper:** IR22-8's sentence in `docs/DESIGN-LAYOUT-W3.md` 2.5.

**Tool changes:**

- IR22-1: `liquidation_due` and `liquidate` (`bwatch.rs`) at one price a market, each row shaded by its leg; until
  built, `merges_of`'s use in the 183 job kept to one market where `liquidate` runs, and the alarm said only where due.
- IR22-2: the commands the loop runs fund from the round's coins (one coin, chained on the change) and record what they
  spent into the loop's set; `--withdraw-first` then states every withdrawal at one `t0`.
- IR22-3: the participant's own ticket executed by a key that is no side's; the stop gap said by `--withdraw-first` and
  the fee mark.
- IR22-4: `mark_given_back_by` at `bwatch_either.rs` 389, 510 and 868, and `either_cmds.rs` 1507.
- IR22-5: each row shaded by its own leg's direction in `liquidation_due` and `exit_cmds::prices_at`.
- IR22-6: `EXIT_COPIES` gains `KpfBiState`, `KpfStmtApply`, `KpfBiApplyWithdrawBehind` and
  `KpfBiApplyWithdrawLegsBehind` (`library create`; no compiled byte moves).
- IR22-7: the participant's loop disputes an execution of its own ticket only where provably WRONG.

Each with a test that fails before it: a node of a script that refuses a double spend for IR22-2, the Indexer's
rebuild for IR22-4, the others at the command line.

## Decisions for the founder (each with a recommendation)

1. **Does the 183 loop liquidate a position of several markets at a price a market?** (IR22-1) Recommended: yes, as the
   249 loop does, before W3's positions are merged across markets; until then the 183 merge job keeps to one market.
   The other way, refusing marked merges of two markets on the 183 form, gives up principle 8's consolidation.
2. **Do the loop's jobs fund from the round's coins, each on its own coin?** (IR22-2) Recommended: yes. As built a round
   sends one job's transaction at most, and none after an apply.
3. **Does the loop execute its participant's own ticket by a key that is no side's?** (IR22-3) Recommended: yes, so that
   a take-profit's part never leaves what stays without a stop for 260 s. Cost: one key more in the folder, and the fee
   moved back to the funder after the apply.
4. **Four copies of the 183 statement, its apply and the two 249 applies?** (IR22-6) Recommended: yes, at the next
   `library create` (72 KAS put away); a library written before takes them by `library copy`.
5. **Does the participant's loop leave an unproven execution of its own ticket undisputed?** (IR22-7) Recommended: yes;
   it disputes one provably WRONG, and the counterparty's loop disputes as built.
6. **IR22-4, IR22-5 and IR22-8** are corrections with no choice in them. Recommended: make them with the others, before
   run W3.

## As built, the corrections (10 December 2026)

Built on branch `par/ir22fix` from `18fe703`, every recommendation of "Decisions for the founder" taken. No script
changed and no compiled byte moved; each finding's "As built" above says what was built and its test.

### Decisions taken beyond the founder's (each with its recommendation, taken)

1. **The merge job keeps to one market** (IR22-1's "lift it where the loop then handles every case"). The loop now
   liquidates, steps, watches, applies, executes and closes a position of several markets, but keeps a side's exit
   ticket on leg 1 at that leg's market's levels: a merge of two markets would leave the second market's leg with no
   stop where each position had one. Recommended: keep it until the loop keeps a ticket a market.

   *As built* (10 December 2026, `docs/DESIGN-LAYOUT-W3.md`, "As built, a ticket a market"): lifted, in the tool alone
   (the scripts bind a ticket to leg k's identity and read row k's price; no script or pin moved). The job `exits` keeps
   one ticket a market on each position side, each on its market's leg at that market's levels kept in `exits.json`
   (`position exit ... --market MARKET | --leg K --dir DIR`), and places again on a merged position those the merge
   ended (a side keeps one input's birth and time: the ticket of that input stands on its market's leg, and as built
   the loop saw the side covered by it and placed none on the other market's leg); a part through one leaves the side's
   others standing. The merge job merges positions of any markets, by default and where named, and keeps a guard of
   any markets: no merge is made that would end a ticket of the loop's keys that the loop would not place again
   (placed without `--dir`, with a time, or the job `exits` off), since its leg would have no stop. A second guard: no
   merge across markets where a stop or a take on either input keeps nothing (a ticket of either side in the folder, or
   the participant's levels kept), since a close is of the whole position and the merged stop would close the other
   market's legs too: the loop does not change what a stop does on its own. A part cannot take a leg to nothing at the
   scripts (`KpfStmtAnswerRow`, `KpfBiState`, `KpfBiAnswerWithdraw`), so such a stop is not turned into a part of its
   own leg. In practice the loop merges across markets where the participant's stops and takes keep units, or none are
   set. Tests: `auditIR22_cli`'s `ir22_1_a_merge_across_markets_keeps_a_stop_a_market`,
   `ir22_1_a_part_on_one_markets_leg_of_a_merged_position`, `ir22_1_tickets_a_market_by_hand_and_the_merges_guard` and
   `ir22_1_a_stop_that_keeps_nothing_holds_a_merge_across_markets`;
   `merge_default_cli::the_loop_merges_across_markets`.

   *As built, build OUT* (11 December 2026, `docs/DESIGN-LEG-OUT.md`, "As built"): the second guard is lifted for the
   positions of a library that holds the leg out. A withdrawal that names leg k (said's 16..24) of a position of two legs
   or more takes it out whole (`KpfBiState`, `KpfBiAnswerWithdraw`; behind a reserve `KpfBiStateLegsBehind`,
   `KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawLegsBehind`), and a ticket is of its leg: on several legs a level that
   keeps nothing, and its time, take the ticket's leg out, and a close through a ticket is refused there (on one leg, with
   both sides behind or on five or six legs it closes the whole, as before). So no merge, by the loop or by anyone,
   changes what a stop does on those forms, and the loop merges across markets with any stops. The guard stays for a
   position of a library written before (no copy of this tool's `KpfBiState` found under it, in `--scripts DIR` or at
   the node: `bwatch::lib_takes_out`), whose scripts keep a close of the whole. The first guard (a ticket the loop would
   not place again) stays.
2. **`KpfBiState` is not added to `EXIT_COPIES`**: it has four from the genesis since IR3-4. Recommended: as built; the
   three others added (54 KAS put away at the least copy, not 72).
3. **`--prices X,Y,...` on the 183 statements is held to nothing and asks `--force`**, as several `--price` (once a
   market) did; the loop passes it with its own readings. Recommended: as built; the guard against a price typed wrong
   stays where a log cannot hold it.
4. **The loop's own key of no side is drawn by default into the folder** (`DIR/executor.key.json`), with no flag; a
   folder inside a git working tree is refused a key file, and the ticket is then left to another Executor, said. It
   states another key's ticket too where the funder is a side's key of that position (a participant's loop executing its
   counterparty's ticket wrote the participant's time). Its coins are moved to the funder while one of its executions
   may be applied (four dispute periods after its time), at one call to the node a round then and none otherwise.
   Recommended: as built.
5. **A statement of the loop's funder or of its own key of no side is the loop's own**: not judged, applied at once,
   defended where disputed (the funder's, where it was no watched key, was judged as a stranger's: since IR13-11 a price
   of it proved neither way would have been disputed by its own loop). Recommended: as built.
6. **IR22-7's own-ticket rule counts anyone's close of a side behind a called reserve with a ticket's execution** on the
   249 form: by the statement alone the two are not told apart. Its price proved neither way is not disputed by the
   called side's own loop; a dispute of it would only lapse. Recommended: as built.
7. **IR22-7's widened margin is taken**: where the loop holds the members' prices of a time, the room past a level is
   the spread less their band's width. Recommended: as built.
8. **The loop's last merge is kept in its state** (`watch-state.json`'s `merged`), since the merge no longer waits for
   a quiet round and a loop started again would otherwise send a second. Recommended: as built.
9. **With a node, the loop's alarm of copies counts those its one call lists** (`KpfStmtApply` among them); the two
   applies of a mark behind a reserve are not walked and are counted by `library status` (adding their addresses to the
   call would make it two in some tests' fixed counts and walk nothing more). Recommended: as built.
10. **IR22-4's test is a unit test of the Indexer's reader** (`made_of`, which `registry sync` and the loop's chain
    reading run), not an `indexer_cli` run. Recommended: as built; the reader is the place that was wrong.

### Tests

New: `crates/kpf-cli/tests/auditIR22_cli.rs`, six tests (IR22-1, IR22-2 twice against a node of a script that refuses a
double spend, IR22-3, IR22-5, IR22-7); `bwatch_either`'s unit test of IR22-4; `merge_default_cli`'s
`the_merge_goes_beside_every_other_send_on_a_coin_of_its_own` in place of `the_merge_yields_to_every_other_send`.
Changed: `exit_rest_cli`'s library test and the library harness of `bilateral_cli`, `bilateral2_cli` and `either_cli`
(nine transactions of `library create`, not six); `merge_default_cli`'s coin test reads the coin from the output, not
from `DIR/merge-coin.json`. Each new or changed test was run against the sources of `18fe703` and fails there: the six of `auditIR22_cli`, the unit
test of IR22-4, the library test of `exit_rest_cli` and the two of `merge_default_cli`, each at the line its finding
names ("by hand"; a double spend refused; no key drawn; one price on both rows; the owner's loop disputing; four copies;
the merge yielding; the give-back read by nobody).
Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR22_cli`.

**Totals.** Every test of the default build (`--no-fail-fast`, `--test-threads=2`): kpf-cli 54 targets, 301 tests, all
pass (seven new); kpf-protocol 98 targets, 896 tests, all pass. `kpf-artifacts check`: the pinned artifacts match a
fresh compile (no pin moved: `EXIT_COPIES` is written by `library copy` after the genesis, which is unchanged).
