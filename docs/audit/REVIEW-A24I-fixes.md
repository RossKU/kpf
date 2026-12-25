# Review A24I: the fixes of 24 and 25 December 2026, attacked (decisions 370 to 389, 430 to 436)

**Scope.** `git diff 18d4d0c9..9ed059d0`: the scripts, builders, commands and loops, by a reviewer who wrote none of them. No script
and no tool code is changed. **(e)** at the script engine, **(l)** the loop or the command as it runs, on a test's node that replaces
as rusty-kaspa does and runs no scripts, **(r)** by reading. Tests: `crates/kpf-cli/tests/auditA24I_ladder_cli.rs`,
`crates/kpf-protocol/tests/a24i/walk.rs` (run by `auditA24C_reserves.rs`). Options' and tokens' arithmetic is another review's.

## Verdict

**No hole was found in the changed scripts.** The four findings are in the tool: two in the ladder, two in the purchase checks. None
needs a byte in a script.

| # | Severity | Shown | Who | It costs them | The loss |
|---|---|---|---|---|---|
| **A24I-1** | medium | l | a stater who lied, able to displace the loop's waiting dispute 16 times on a quiet node, 8 on a busy one | under 3 KAS (below) | no dispute of the lie is sent any more: what the lie takes, up to the whole margin |
| **A24I-2** | medium | l; the rest r | a seller of a side; two keys and a committee of its own | fees | what the buyer pays for a side whose committee is the seller's |
| **A24I-3** | low | l, worst case | the maker of the two holds of an option's end | nothing while its holds are replaced | the answer kept out while it wins every race; fees of the loop's, 8 a round |
| **A24I-4** | low | l | whoever hands a participant a folder | nothing | the bond a side posts on a forged object |

## A24I-1 (medium): a dispute that lost its place is sent at twice the rate until `--fee-max` refuses it, and then never

**Where.** Decision 379. `ladder::sent` takes twice the rate that was lost (`Runtime::lost`) as `want`; `fees::sign_over` says it pays
`want` "where `--fee-max` lets it". That holds for `Bound::Before` and `Race` (`within_cap`). A dispute is `Land` or `LandFirst`: its rate
becomes `want`, and `capped` then **refuses the transaction**. The statement's outpoint stays in `lost`, so every later round is
refused too. The node's estimate may ask a hundredth of it.

**Shown** (`auditA24I_1_...`; one round each 20 DAA, the dispute's copy taken from it at a tenth over):

| | Rates sent, sompi a gram | Then |
|---|---|---|
| quiet, the estimate 100 | 100, 100, 200, 200, ... 12,800, 12,800 | from DAA 33,860 refused (25,600: 1.17 KAS); disputable until 34,200 |
| busy, the estimate 2,500 | 2,500, 2,500, ... 20,000, 20,000 | from 33,700 refused, 500 DAA before the end |
| quiet, `--fee-max 1000` | doubles on | sent every round to the end |

**What it takes.** The liar must take the dispute out of the mempool each time before a block does. One miss and the dispute stands. Were
each of its transactions mined at the dispute's 4,600 grams, 2.6 KAS in all; what is replaced costs nothing. Before decision 379
the same liar had to win all of the window's rounds; now half of them on a quiet node, a quarter on a busy one, where a
transaction waits longer. A lost copy carries its rate too: another dispute that spends the same copy starts at
twice it (r). Two loops of one owner that take a copy from each other raise each other the same way (r).

**Fix** (tool): hold `want`, and never `least`, to the cap before it is used, for every bound: `rate = max(estimate, least,
min(want, the cap's rate))`. The estimate and `least` above the cap are refused as today.

## A24I-2 (medium): the buyer of a side of 183 bytes with an option or a token is asked neither committee nor price

**Where.** Decisions 386, 388 and 434 hold whoever buys a side to `--committee` and the market's price: every `offer take`, a hand-over
of futures of both forms, and options and tokens **on 249 bytes**. Left out:

- `position hand-over` of an option position with both margins in it (`side_cmds.rs`, `if p.behind()`), shown;
- the same of a token position (`token_cmds.rs`, `if t.on_249()`; the token leg's committee is held to the first leg's, and nobody
  reads that one), by reading;
- `key sign` of a newcomer who signs last, of every form, futures too (`partial.rs`, `side_sold`): it says "YOU TAKE THE SIDE" and holds
  the registry, the net coins (`--spend`) and a token's committee, by reading.

**Shown** (`auditA24I_4_...`): an option position whose committee is 32 bytes nobody knows. The newcomer signs to pay 50 KAS for side A. The tool asks
for nothing and warns of nothing.

**The path.** The seller holds both sides under a committee it made, sells one by hand-over, and the other side closes at the price that
committee signs. The registry is sound, so that check passes.

**Fix** (tool): drop the two conditions; in `key sign` ask a newcomer for the same two, or refuse and name the command that does.

## A24I-3 (low): a copy let go is taken again before the answer uses it

**Where.** Decision 378 frees a held copy and leaves it spendable by anyone while the answer is signed. Decision 379 does not count this:
the answer was never sent, so nothing is in `lost`, and the next round asks no more than the last.

**Shown** (`auditA24I_2_...`): an option's end, its two copies held at 900 sompi a gram where 1,000 lands. The holders send the
same holds again the moment a copy is free, **with no delay: the worst case**. Each round lets go eight times, pays for each
(0.13 KAS a round, eight payments that land), and never sends the answer. `--fee-max` holds each payment, not the round: at most
eight rungs, two with `KpfLibCopy` held as well. At this rate the 60 rounds of the window cost 7.8 KAS.

**What it takes.** The holder must see the payment and answer within the loop's own next call to its node, some 480 times running. One
miss and the answer is in. So it is low; the fees are the likelier loss.

**Fix** (tool): after the second return in a round, keep the `library copy` and chain the answer on the copy it wrote: nobody can hold
that one before it is known, and one conflict is left. It puts a copy's 13 KAS away, once. And one cap a round over what letting go pays.

## A24I-4 (low): an empty `place.json` stands for a folder of one's own

**Where.** Decision 387. `partial::in_own_folder` asks only that a file named `place.json` or `watch-state.json` lies beside the object's.
It reads neither, and not whose registry it names. **Shown** (`auditA24I_3_...`): `statement dispute` of a side's own key is refused without
`--lib`; with an empty `place.json` beside the file it signs its bond, no registry read. Whoever sends a folder ("your statement is wrong,
dispute it") writes that file too. Where coins are added to a position (`coins_in_checked`) this way round is not open.
**Fix** (tool): read the library and the registry `place.json` names and compare them with the object's; else ask for both flags.

## What held

**`back` in two steps (e, r).**
- *Start, restart, outwait.* Only a payer writes 1, only where 0 stands; the first step writes the landing of the called output, by
  anyone, once a call. Spending the reserve again before that moves the time to a later landing, and stops at the first step that lands.
  A call that ends between the steps and begins again starts at 1. A ledger of the field kept by the walk, apart from the model, saw no other change.
- *An old time.* A call that stands longer than the wait is brought back at once when coins come. Every leg had that wait to close in, no
  leg can enter meanwhile (both takes ask 0), and all claims there are then count whole. A leg nobody closed has its floor.
- *A call ended by the last claim's key* skips the wait. That claim had the level's part of its floor and no more, unless its level covered
  it whole, and then it covers every other claim as well.
- *Readers*: each compares with 0 but `back` itself. The owner's withdrawal, the takes and the marks are shut in the call as before.

**The cut ask and the takes' bound (e).** 2,000,000 random states at the edges of what a take lets in, each sum and product of a payer
counted in 128 bits: none passes 64, and what is owed stays within the bound. The bound cannot be pushed by many rows, or by closes: a leg that
leaves takes eight times its worth out of it and puts at most that into what is owed. Marks leave no claim (paid whole or given back),
so marking again and again adds nothing. No honest ask is cut: every answered price is within the limit, so an entry is too, by a mark or a
merge; the walk found none in 550 asks of called reserves. The two reserves of a position count the same cut, for the note
passed on has the same legs. A gift by a liar raises what an honest reserve is owed (85) by its legs' worth at the limit at the most.
What the bound refuses is as decision 431 says: with a limit ten times the index, some 500 million KAS of legs a reserve.

**`w <= n`, `n > 0`, the form's length (r).** `n` is the sum of the whole legs, the one cut or left out among them, long and short alike and
not netted, so a piece is never above it. A hedge's larger leg can be cut and left out. `KpfBiStateBehind` always read one root.

**The cutting ticket (e, r).** It pays its fee from its own coins; a close still takes the surplus. A ticket with no fee left can be executed by
whoever advances the fee, which comes back at the end that stands: the side's own key needs no ticket at all. A stop is never shut out.

**`KpfBiOut` (r).** Each byte of R was followed with K at either letter and with P, Q or both a liar's. The terms and 93 to 120 are equal in both;
the leg's 0 to 84 are Q's; 84, 93 and 102 are held; size, direction and entry are bounded; X's part has no byte a statement can choose but its margin
(held to R's coins), its ask (held between nothing and the ceiling) and its own time. An entry of a sompi, or at the limit, moves Y's margin by what it
moves Y's gain, and X's margin must hold it. Q' keeps Q's bytes, its key's own.

**The token state's root (r).** Staying or partly paid: the chain before and the own leg with the units left. Leaving: the row's chain is still held with every
unit, and the root is the one before it, whose forged end can name another's token leg. No script then reads it as one: only a deposit marks a root, and it
appends a leg with a vault born there, and the vault's note is of the last leg.

**The ladder (r).** `let_go` signs both before it sends one, spends no coin of the send where the funder has another, and leaves one copy more (13 KAS) where
the first lands. It takes a free copy before anyone's. Where none is free it does replace an honest stranger's transaction, and the participant's own sent
by hand, which it cannot tell from a stranger's: four copies of what everybody uses make it rare. Neither loses a coin, and a loop
sends again.

**The walk (e).** `auditA24I_walk_with_lying_marks_and_the_calls_ledger`: the walk of A24C, F and H, with marks and parts at any price the margin bears and any
notional from the piece's worth up, one side behind and both, undisputed; with `back` at the first moment its wait is over; and with claims
ended by their keys. 60 walks of 250 acts: 1,021 lying
marks applied and 351 given back, 649 lying closes, 233 reserves called, 46 times written, 32 brought back.
After each act every reserve's rows, floors, basis, what it owes and is owed, and coins are what the walk counts itself; every position and note ended.

## Not covered

Nothing was run on a node: how long a displaced dispute or a copy let go really stands is not measured, and A24I-1 and A24I-3 turn on it. `KpfBiOut`, the
token root and the ticket were read and not attacked again at the engine. Marks of several legs were not lied about in the walk. The token hand-over and
`key sign` of A24I-2 were not run. The members' purses (377) were read only.

## Fixed (25 December 2026)

In the tool; no script is changed. Decisions 450 to 453: `docs/DESIGN-STAKE-CAP.md`, "After review A24I". Tests in
`auditA24I_ladder_cli.rs`, the review's own, turned.

| # | What was done | Decision | Test |
|---|---|---|---|
| A24I-1 | the wished rate held to `--fee-max` for every bound, kept by the object alone, and forgotten once a send keeps its place a round or after 300 DAA; two other growing rates stop at `--fee-max` instead of being refused | 450 | `auditA24I_1_a_dispute_outbid_is_sent_to_the_end_of_its_window`, `auditA24I_1_what_was_lost_is_forgotten_once_the_place_is_kept` |
| A24I-2 | one function asks every buyer of a side, of the four families, first or last to sign | 452 | `auditA24I_2_a_newcomer_is_asked_the_committee_whatever_the_form_and_the_command` |
| A24I-3 | after two retakings the copy that takes stays and the answer goes on it; fees of letting go held a round and a send | 451 | `auditA24I_3_a_copy_taken_again_twice_is_left_standing` |
| A24I-4 | `place.json` must name the object's library and registry. Beyond the fix proposed: whoever sends a folder can write the names too, so both genesis files must have been read before with the key at hand | 453 | `auditA24I_4_a_folder_made_for_it_is_not_ones_own` |
