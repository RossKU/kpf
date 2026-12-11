# Review IR1: the call of a reserve of the position with a switch a side, written again (at the engine)

Scope. The piece built at `b47a42d` (on paper at `5753585`): docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written
again" on paper and as built, read with section 9, "A reserve that cannot pay in full" and reviews T39 to T42; the
scripts `KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral`, `KpfBiStateBehind`,
`KpfBiStateLegsBehind`, `KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind`, `KpfResCallPayBilateral`,
`KpfResWithdrawBilateral` (`back`, and `forgo` beside it) and what they are spent with (`KpfObject`,
`KpfStmtDisputePoint`, `KpfStmtApply`, `KpfStmtVoid`, `KpfBackedDeposit`, the takes); the model and builders
(`either.rs`, `either_build.rs`, `either_artifacts.rs`); the loop and the commands (`bwatch_either.rs`,
`either_cmds.rs`, and `bwatch.rs` where the loop learns and follows objects); the pages of `docs/spec/scripts/` for these
scripts; `git show 5753585` and `git show b47a42d`. No node, no network. Nothing changed but one new test file and its
`[[test]]` entry (and an untracked link `vendor/kob` to the main checkout's ignored vendor folder, so that the worktree
builds). Nothing committed. Words as docs/PRINCIPLES.md asks: a side in the position, a side behind a reserve, side A,
side B, the reserve's owner, a claimant (a key or reserve a claim of the called reserve pays).

## Summary

The call by a fact holds where the paper says it must: no statement says prices for a whole reserve, a payer that
can pay a note is refused the call, a claim is paid one share of one sum whatever the order, nobody is paid twice or
above a share, a stranger closes only a side behind a called reserve, at a price of that position, and writes the
reserve again as it was. To correct: **the sweep's "nothing is owed to the reserve" is a number the reserve's owner
writes off by its signature alone, under a call too (IR1-1, high)**: the owner of a called reserve that is owed by
another called reserve writes it off, its claimants are swept at what they were paid, the call ends, and what the
other reserve pays in afterwards is the owner's to withdraw. **The claimants' loops that the paper names as the guard
of a called reserve whose owner does not watch hold none of its other positions (IR1-4, high, by reading)**: they
neither close them nor judge their closes, so a counterparty's own close at a false price is disputed by nobody. And
anyone's close, the new door, is held off for nothing by an unanswered dispute (IR1-2, medium) or frozen by one late
statement that no tool of this form ends (IR1-3, medium).

| # | Severity | One line | Shown |
|---|---|---|---|
| IR1-1 | high | `forgo` reads no call, and the sweep's gate is the count `forgo` clears: W, owner of the called reserve Y that is owed 50 KAS by the called reserve X, writes the count off; C's claim on Y is swept at the 16.6 KAS it was paid (27.4 KAS in the honest order); the call ends; X's share of 10.8 KAS comes into Y and W withdraws it | engine |
| IR1-4 | high | A claimant's loop learns and follows only positions its keys are a side of: it closes none of the called reserve's other positions and does not see a close of them while it can be disputed (a counterparty's own close does not spend the reserve), so "its claimants' loops judge the closes of its positions" holds only on a folder of the whole registry, as the loop's test runs it | reading |
| IR1-2 | medium | A dispute of anyone's close that nobody answers costs the disputer nothing (a close lapses with both bonds back) and writes the side behind's time 2,601 DAA past the close's, barring every next close of it; a delegate's loop answers no point of the close its own funder stated. A counterparty keeps its position open for free and closes its own side when it likes: at 20 in place of 13, B's share of 30 KAS falls from 13.3 KAS to 6.14 | engine |
| IR1-3 | medium | `KpfBiStateBehind` reads no landing: anyone's close stated at an old time lands late, is disputed and applied by nobody, and is ended only by `KpfStmtVoid`, which neither the loop nor the command line of this form sends; the called reserve's rows stay, no claim of it is paid; the stater's cost is a bond of 1 KAS, lost only if someone ends it by hand | engine |
| IR1-5 | low | Two called reserves that owe each other, each with other claimants, stay called for good once each claim to the other is below a note's least: the sweep asks nothing owed to the payer, a claim to a reserve is not ended by a key; only an owner's `forgo` (IR1-1's door) ends it | engine |
| IR1-6 | low | A note of legs into a called reserve (the reserve won a position of two sides behind) is applied only by that reserve's owner's loop: while the owner does not watch, its row keeps the leg and no share is paid | reading |
| IR1-7 | low | The words: a lapse of a close "gains half each stater's bond" (it gives both back); the write-off "frees no coin of anyone else" (IR1-1); claimants' loops judge the closes (IR1-4); `back` as "the owner's way to keep its positions"; `reserve open` says "nobody calls it"; a fee beyond thirty days "paid as far as that reserve holds" | reading |

---

## Shown at the engine

### IR1-1 (high): the owner's write-off opens the sweep and takes what comes later

**The attack** (`ir1_1_the_owners_write_off_opens_the_sweep_and_takes_what_comes_later`; it passes when the attack
succeeds). T41-3's chain: X (A's reserve, 10 KAS) short 10 at 10 against Y (W's reserve, 15 KAS), both behind; Y short
10 at 10 against C in the position with 30 KAS. At 15 W closes with X: X's note asks 50 KAS, X holds 10.8 and is
called; the claim (to Y's reserve, key W) is 50 KAS and Y counts 50 KAS owed to it (84..93). C closes with Y: Y's note
asks 50 KAS of the 16.6 it holds and calls Y; C's claim is 50 KAS. Both reserves' rows are empty.

| Step | Numbers |
|---|---|
| Honest order (model): X's share into Y, then C's share; X's and C's sweeps | C paid 27.4 KAS of 50; Y emptied but rounding; the call ends |
| 1. C's share of what Y holds now (C's own loop sends it) | 16.6 KAS; the claim written again, paid 16.6 |
| 2. The sweep of C's claim (part 0) while Y is owed | refused by the model and at the script (`KpfResCallPayBilateral.sil:178`) |
| 3. W signs `forgo` on Y, called | taken: Y still called, the count 0 (`KpfResWithdrawBilateral.sil:153-186` reads no call) |
| 4. The sweep, unsigned (anyone; C's own loop sends it, `bwatch_either.rs:774-787`) | taken: C's claim ended at 16.6 KAS, 33.4 written off; the call ends (owed 0, both counts 0) |
| 5. X's share paid into Y (by W's loop only: the claim's key is W's, `bwatch_either.rs:769`) | 10.8 KAS into Y, not called: the count goes to -10.8 (`KpfResApplyLeftBilateral.sil:209-216`) |
| 6. W withdraws | 10.8 KAS to W's key (`KpfResWithdrawBilateral.sil:98-100`: owes nothing, count at or below nothing, not called) |

C loses 10.8 KAS (27.4 to 16.6) and W, owner of a reserve whose claimants were short, takes exactly that. The same
holds without step 3 under the call: a `forgo` signed while Y was not called (to withdraw, as `forgo` is meant) leaves
the count at nothing when Y is called later, and every sweep of Y's claims is then taken while another reserve still
owes Y.

**Where.** `contracts/KpfResWithdrawBilateral.sil:153-186` (`forgo`: the owner's signature; no read of 130..138; 85..93
written nothing at 183); `contracts/KpfResCallPayBilateral.sil:176-181` (the sweep's gate is that count),
`194-199` (the call ends with the last claim; what comes in after is the owner's); `crates/kpf-protocol/src/either.rs`
`forgone` (840-845, no call read) and `share_of_claim` (939-942). The page `docs/spec/scripts/KpfResWithdrawBilateral.md`
says "neither the block nor its write-off holds or frees a coin of anyone else", which is so of the withdrawal and not of
the sweep.

**Proposed correction.** `forgo` refuses a called reserve (`require(mv.slice(130, 138) == z8)`; `forgone` the same).
And the sweep's gate is not a number the owner clears: `forgo` keeps the count and records what it writes off apart (a
place of the ledger this form keeps nothing in, as the write-off of claims is kept at 28..36), the withdrawal reads the
count less what was written off, and the sweep reads the count alone; a share paid in later lowers the count as now.
IR1-5 then needs its own way out (below).

### IR1-2 (medium): a close of a called reserve's position is held off for free

**The attack** (`ir1_2_a_close_of_a_called_reserves_position_is_held_off_for_free`; it passes when the attack
succeeds). R (A's reserve, 25 KAS) is short 10 at 10 against B and against C, both long in the position with 20 KAS.
At 13 B closes; its note calls R (30 KAS a claim). F, the funder of a claimant's loop, states anyone's close of C's
position at 13, the rule's end. C disputes its end (point 0):

- The built answer would convict C (RIGHT, C's bond lost); the test builds it and the engine takes it. Nobody sends it:
  the loop answers a disputed end RIGHT only where its watched keys stated it (`bwatch_either.rs:672-673`), and the stater of
  anyone's close is the loop's funder (`either_cmds.rs:657`), never a watched key of a delegate (`--watch-for`); of a
  disputed price it does not even alarm (`664-667`). No loop answers a price.
- Past the dispute period the point lapses: of a close (kind 4) **both bonds go back** (`KpfStmtDisputePoint.sil:187-221`):
  C's dispute cost it nothing; the paper's "gains half each stater's bond" is of kinds 5 and up.
- The position written again is the one the close bound (`KpfStmtDisputePoint.sil:180`): anyone's close writes the
  time of the side it closes (`KpfBiStateBehind.sil:167, 247-249`), the slot every stranger and the reserve's owner
  share. With a max delay of 100 and a dispute period of 600 DAA: 9,101 for a close of 6,500. Anyone's close of 9,100
  is refused by the model and at the script (`174`); one of 9,200 is taken, and C disputes it again, for nothing.
- C's own side's time is untouched: C closes when it likes. Had the close stood at 13, C's claim was 30 KAS and B was
  paid 13.3 KAS (model). C closes its own side at 20 instead: its claim is 100 KAS; B is paid **6.14 KAS**
  (613,846,153 sompi) of its 30 and C 20.46 KAS. Any claimant may hold a close off the same way when a later price would
  shrink the counterparty's claim.

**Where.** `contracts/KpfStmtDisputePoint.sil:180, 187-221`; `contracts/KpfBiStateBehind.sil:167, 174, 247-249`;
`crates/kpf-cli/src/bwatch_either.rs:664-673` (keyed on `w.me`, the funder outside it); `crates/kpf-cli/src/either_cmds.rs:657`.

**Proposed correction.** The loop counts the statement its funder made as its own (`ours_stated` and the price's alarm
read `w.me.contains(&st.stater_key) || st.stater_key == w.funder`), so a disputed end or row of its close is answered
RIGHT within the period; and the loop answers a disputed price of its own end with the committee's note (the paper's
"Next"). At the script, anyone's close of a side behind writes no time of that side (its end is the same whoever states
it, and each statement holds its own bond), or a lapse of an end on a called reserve's position costs the disputer half
its bond as for kinds 5 and up. The words: "loses nothing: a close lapses with both bonds back, and the side's time
written 2,601 DAA on".

### IR1-3 (medium): a late close by anyone freezes a called reserve's position

**The attack** (`ir1_3_a_late_close_by_anyone_freezes_a_called_reserves_position`; it passes when the attack
succeeds). R called as above; C's position open. G (any key) states anyone's close of C's position at the time 6,500,
landing at 6,800, three max delays later. `KpfBiStateBehind` takes it: it reads the grid and the side's time
(`KpfBiStateBehind.sil:133-137, 174`) and no landing (the lock time is a floor only).

- Disputed by nobody: `KpfStmtDisputePoint.sil:131-135` asks the landing within the max delay. Applied by nobody:
  `KpfStmtApply.sil:100-104` the same. The test builds each in time (taken) and verifies it again with the statement
  landed at 6,800: refused at the copy alone.
- While it stands, C's leg stays in R's row, so no claim of R is paid (`KpfResCallPayBilateral.sil:115`).
- Only `KpfStmtVoid` ends it (`KpfStmtVoid.sil:129-133`; shown 282 bytes, the general rule: the stake lost, half to
  whoever ends it): the test sends it by hand (`thb::stated_void_shown`) and the position is written again. Neither the
  loop nor the command line of this form sends one: `either_cmds.rs:134` refuses `statement void` ("not built"); the
  loop's duty on a statement that stood tries `KpfStmtApply`, whose builder refuses a late one, and alarms each round
  (`bwatch_either.rs:617-633`); it has no void of this form (the bilateral form's loop has one, `bwatch.rs:1125-1139`).
- G's cost: its bond, 1 KAS here (twice the counter margin asked of the side at the bond rate), lost only where someone
  ends the statement by hand; G may end it itself and keep half. Every position of a called reserve can be frozen so,
  by anyone, since this commit (before it only the position's two sides stated on it).

**Proposed correction.** The loop voids a late statement on a position of this form it holds, and `statement void` of
this form is built (the scripts and `thb::stated_void_shown` already serve it, with the 282 bytes shown); a claimant's
loop does so for the positions of a called reserve it is owed by (with IR1-4's correction). The paper's "every called
reserve ends" then holds for the tools, not only for the scripts.

### IR1-5 (low): two called reserves that owe each other stay called

**The fault** (`ir1_5_two_called_reserves_that_owe_each_other_stay_called`; it passes while the fault is there). Two
reserves with two positions of both sides behind between them, each lost by one, are both called and each owes the
other a claim to a reserve. With other claimants beside, what moves between them is shared out, so each claim to the
other comes down to a part below a note's least while each is still owed by the other. Such a part is paid by no path:
unsigned and not whole, it is the sweep, which asks that nothing be owed to the payer (`KpfResCallPayBilateral.sil:176-181`);
signed, a claim to a reserve is not ended by a key (`172-175`). The state at the engine: R1 owes R2 a claim of 50 KAS,
paid 10; R1 holds 0.1 KAS and is owed 40 KAS; the part is 0.1 KAS. The sweep and the key's end are each refused at the
script; R1's owner's `forgo` (IR1-1's door) is the only way: then the sweep is taken and the call ends. The coins left are
small (below a least a claim), but both calls stay, the owners withdraw nothing, and every other claimant whose part
falls below a least ends its claim by its own key.

**Proposed correction.** A claim to a reserve may be ended by that reserve's owner's signature, as a key ends a claim to
a key (T41-6), its part paid into the payee and the rest written off; with IR1-1's correction `forgo` no longer serves.

---

## By reading

### IR1-4 (high): a claimant's loop holds none of the called reserve's other positions

The paper rests a called reserve whose owner does not watch on its claimants' loops ("The call, written again", as
built, departure 3; "Unsafe as built": "its claimants' loops judge the closes of its positions"; the page
`KpfResCallPayBilateral.md`: "judged by the reserve's claimants' loops"). In a deployed loop they hold none of them:

- A loop learns from the registry's folder only objects `is_watched` (positions of its keys, statements on them, their
  notes and orders) and the reserves those name (`bwatch.rs:1304-1312`, `1940-1945`; `bwatch_either.rs:443-450`). A
  claimant is a side of none of the called reserve's other positions; they are never copied in.
- It follows on the chain only the outputs of watched objects (`bwatch.rs:2007`). A counterparty's own close of its own
  side spends only its position, which the claimant does not watch: the claimant's loop does not see the statement
  while it can be disputed (it reads the reserve only once the note is applied, and cannot rebuild that either, the
  note being none of its folder's: `bwatch_either.rs:144-145`). Anyone's close spends the reserve, which it watches, but
  its statement is rebuilt only on a position the folder holds (`bwatch_either.rs:413-423`): an output not rebuilt, an
  alarm, no judgment.
- `theirs` (`bwatch_either.rs:560-563`) and `call_duties` (`762-768`: "each of its positions the folder holds") act on
  the folder: a claimant's loop judges no close of those positions and closes none.
- The loop's test runs every delegate from the whole chain's folder each round (`either_watch_cli.rs:439`,
  `--begin-from` the folder holding every object), which no participant's loop holds.

So where the owner is away (its residual is nothing, the paper's own case), a counterparty closes its own side at a
false price, nobody disputes, and its claim takes the called reserve's pool from the other claimants: in IR1-2's book
(R called, B owed 30 KAS), C's own close at 100 a unit while the market is at 13 asks 900 KAS, and B is paid 0.86 KAS
(85,806,451 sompi, the model, in `ir1_2_...`) in place of 13.3. The script takes such a close as any end; only a
dispute stops it. The same counterparty also need never close (IR1-2), since no claimant's loop holds its position to
close it.

**Proposed correction.** A loop learns and follows every position and statement that names, as a side's reserve, a
called reserve its keys are owed by or face (`watched` and `learn` reading `NAMED` and the reserve's call), so that
`theirs` and `call_duties` reach them; the loop's test runs each delegate from its own folder and `--sync-dir`. Until
then the paper and the page say that claimants' loops guard such a reserve only on a folder of the whole registry.

### IR1-6 (low): a note of legs into a called reserve waits on its owner's loop

Where the called reserve won a position of two sides behind, the losing reserve's note is applied by that reserve's
owner's loop, which writes the winner's note of legs (no key, the called reserve's id). That note is applied by a loop
only where `w.me.contains(&n.key) || mine_reserve(&n.sid)` (`bwatch_either.rs:681`): the called reserve's owner alone.
While it does not watch, the leg stays in the called reserve's row and no claim of it is paid (anyone may apply it by
hand). **Correction**: a loop owed by a called reserve applies notes into it (`|| called_named.contains(&n.sid)`, with
IR1-4's learning).

### IR1-7 (low): the words

- docs/DESIGN-RESERVE-EITHER-SIDE.md, "Unsafe as built": a side that disputes every close "gains half each stater's
  bond": of a close, both bonds go back and the side behind's time is written 2,601 DAA on (IR1-2).
- Same section and `KpfResCallPayBilateral.md`: claimants' loops judge the closes (IR1-4).
- `docs/spec/scripts/KpfResWithdrawBilateral.md`: the write-off "frees no coin of anyone else" (IR1-1).
- "The call, written again", 4: `back` is "the owner's way to keep its positions": anyone's close stated while the
  reserve is called stands after `back` (`KpfStmtApply` reads no reserve), and a stranger can state it in the
  transaction after the calling note; the owner's way is its addition before that note is applied.
- `either_cmds.rs:336` (`reserve open`): "nobody calls it".
- docs/PRINCIPLES.md (gaps) and `either_cmds.rs:449` (`fee_told`): beyond thirty days a fee "is paid as far as that
  reserve holds": as built, a note asking more than the reserve holds free pays nothing and calls it
  (`KpfResApplyLeftFeeBilateral.sil:231-234`).

---

## Earlier corrections checked

| Correction | Survived? | How checked |
|---|---|---|
| T39 (a reserve of this form takes no statement; the withdrawal counts no gain) | yes | anyone's close is a statement on a position, the reserve written again as it was (`KpfBiStateBehind.sil:181-197`); `withdraw` unchanged (`b47a42d` only adds `back` to `KpfResWithdrawBilateral.sil`) |
| T40 (the side that stays signs where a backing changes; the payers round a short leg up) | yes | `KpfBiHandOverBehind`, `KpfOfferTakeBehind` not changed by `b47a42d`; `KpfResApplyLeftBilateral.sil:165-172` as before; a called reserve takes no newcomer (`KpfResTakeHandOver.sil:128`) |
| T41-1 (the loop answers, lapses and dismisses every point) | moot for calls (no call is stated); for ends, lapses and dismisses hold (`bwatch_either.rs:636-663`), but the loop answers no point of anyone's close its funder stated (IR1-2) | reading |
| T41-2 (readers rebuild from the bytes said) | moot for calls; its lesson holds for anyone's close: `stated` binds `blake2b(said)`, the outputs' bytes and the stater the arguments name (`bwatch_either.rs:104-118`), the reserve again matched by its 171 bytes (`418`) | reading; `bwatch_either::tests::a_call_its_close_and_a_share_are_read` |
| T41-3 (one default calls the next, counted) | listed, unchanged in kind (`auditT41_either::t41_3_...` turned: C paid 27.4 of 50) | engine (IR1-1's book) |
| T41-4 (the earlier of two calls closes) | moot: no call says a price; either side named, one end (`t41_4_...` turned) | engine |
| T41-5 (the count of what claims owe a reserve may go below nothing) | yes (`KpfResApplyLeftBilateral.sil:209-216`, `KpfResWithdrawBilateral.sil:99`; IR1-1 step 5 takes it to -10.8 KAS) | engine |
| T41-6 (a claim's key ends its claim) | yes, widened by the unsigned sweep (`KpfResCallPayBilateral.sil:172-181`); the sweep's gate is IR1-1 | engine |
| T41-8 (a fee order expires a day on by default) | yes (`either_cmds.rs` `place`, "a fee order expires a day after its placement") | reading |
| T42-1 (the loop stops judging at a market with no log) | moot for calls; for a position's legs, `judged` judges every leg whose market has a reading, in any order, and returns `Err` only where nothing judged is wrong (`bwatch_either.rs:474-496`) | reading |
| T42-2 (a dust row keeps a reserve from any call) | moot: the call reads no row (`t42_2_...` turned); the second path (a leg in a market no committee note prices) is listed | engine |
| T42-3 (a right call lapsed by whoever disputes its price) | moot for calls; its form for ends is listed, and IR1-2 corrects the listing (free, not paid; and the time written) | engine |
| T42-4 (the gate reads one row) | listed, unchanged | reading |
| T42-5 (the model nets two markets) | yes (`either.rs:1495`) | `t42_b_...` |
| T42-6 (`show` says a call is not built) | yes (`either_cmds.rs:770`) | reading |
| T42-7 (the words) | in part: stale lines remain (IR1-7) | reading |
| T42-8 (an end at a reading of its one grid time) | yes (`bwatch_either.rs:833-858`; `close_called` and `liquidate` use `prices_at`) | reading |

---

## Checked, no finding

- **A call on a reserve that can pay.** The payers call only where `asked > held - owed`, the note's own coins counted in
  (`KpfResApplyLeftBilateral.sil:231`, `ManyBilateral`, `FeeBilateral:231`); a payer that would call a reserve able to
  pay is refused (`either_engine::a_healthy_reserve_is_never_called`). The rule "a reserve not called holds at least
  what it owes" was traced through every writer of 66..84: the payers (paid only from what is free; a claim's payment
  lowers both), the takes and the take of a hand-over (neither), the owner's addition (held up), the withdrawal
  (refused while owing), the pay and the sweep (only while called; the end writes owed nothing), `back` (only where
  held is at least owed), `forgo` (neither). A hedged reserve whose winning leg's note is applied after a losing leg's
  is called by that order (the paper's "no early warning": no gain of its own counted); anyone's closes then end its legs at
  their prices and `back` uncalls it once it holds what it owes.
- **A claim paid twice or above its share; a share that depends on order.** `W = held + paid` is not moved by a payment
  or a write-off; a claim is written again with what it was paid (`paid < amount`, `p <= e - paid`); the call ends
  exactly when what was paid and written off is what is owed, which per claim is at most its amount
  (`KpfResCallPayBilateral.sil:126-199`). Coins that come in (a note of coins, the owner's addition) raise every unended
  claim alike. Order dependence found only through IR1-1. Arithmetic: below 3,000,000,000 sompi owed the products are
  below 9e18; above it each scale keeps them so; what is left to the owner after the last claim is at most about two of
  the scale's units and a sompi a claim (0.00002 KAS and a sompi a claim below 30,000 KAS owed).
- **Anyone's close.** A stranger's liquidation, and a stranger's close of the side in the position, each refused at the
  script (`ir1_c_doors_that_held`; `KpfBiStateBehind.sil:183-186`); one showing a reserve not called, or the other
  side's, refused (`either_engine`); the reserve written again with its script and no less value (`195-196`); a payer
  or a pay in the same transaction is refused by the id's input count (each asks two inputs of the id). Its end and its
  bond are the side's own close's; the answer takes it whoever states it only where the statement script let a stranger
  state it (no other script writes a kind 4 on a position of 249 bytes).
- **`back`.** Refused while held is below owed (`either_engine`), and after a share was paid even with the reserve made
  whole by 100 KAS (`ir1_c_doors_that_held`); its claims are then paid whole by the payer (`asked <= owed <= held`).
- **The last claim, dust, zero and below.** A part below a least ends the claim only where unsigned and not whole and
  nothing is owed (or by its key); `asked >= 0` at every payer; `paid >= 0`; a part below nothing is nothing.
- **Holding fee legs.** The fee payer's call is the same rule; thirty days' bound leaves the basis with the leg; the
  owner's withdrawal keeps the bound, so a note can find the reserve short through the withdrawal only by a fee held
  beyond thirty days (the paper's line; the words are IR1-7).
- **Legs of several markets.** Anyone's close states one price a leg; `close_called` and `liquidate` price each leg at
  a reading of the one grid time (T42-8).
- **A hand-over or an offered side while called; a withdrawal racing a call.** Listed (RE-5; "first come until the
  fact"); the take of a hand-over refuses a called reserve as a newcomer; the withdrawal refuses while called or owing
  and keeps every leg's most.
- **UTXO contention.** Anyone's close spends and writes the called reserve again, so closes, notes and pays queue on one
  output (listed). A stranger cannot hold the reserve's output for long: its statement is a new output of the position,
  and the reserve is written again in the same transaction.

---

## Tests added

`crates/kpf-protocol/tests/auditIR1_call.rs` (5), registered in `crates/kpf-protocol/Cargo.toml` (`[[test]]`,
`auditIR1_call`, no feature, as `auditT41_either` and `auditT42_either`):

- `ir1_1_the_owners_write_off_opens_the_sweep_and_takes_what_comes_later` (IR1-1; passes when the attack succeeds)
- `ir1_2_a_close_of_a_called_reserves_position_is_held_off_for_free` (IR1-2; passes when the attack succeeds)
- `ir1_3_a_late_close_by_anyone_freezes_a_called_reserves_position` (IR1-3; passes when the attack succeeds)
- `ir1_5_two_called_reserves_that_owe_each_other_stay_called` (IR1-5; passes while the fault is there)
- `ir1_c_doors_that_held` (checked, no finding)

Run: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test
auditIR1_call --test auditT41_either --test auditT42_either`.
Result: `auditIR1_call` 5 passed, 0 failed; `auditT41_either` 9 passed and `auditT42_either` 6 passed, 0 failed (those
two files not changed by this review).
