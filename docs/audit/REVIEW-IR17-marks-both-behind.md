# Review IR17: marks with both sides behind (step 3, cell c), as built (8 December 2026)

**Scope.** `b564d75..83eae03` (branch `par/mark3`, merged at `2f25aec`): `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`
and `KpfBiApplyWithdrawBehind` (its new argument `t` and the companion's address `SETTLE_SPK`), the new companion
`KpfResSettleBilateral`, their artifacts, manifest and pins; the model and builders (`either.rs`: `mark_both`,
`mark_parties`, `mark_payer`, `mark_gain`, `mark_settle_fee`, `mark_applied_both`, `settle_at`; `either_build.rs`:
`apply_mark_both`, `apply_mark_both_as`); the tool (`position mark` with two reserves and `--settle-script`, `statement
apply`), the loop (`apply_mark_both`, the job `settle`) and its reader (`mark_both_of`, `mark_settled_of`); the tests
`auditM3_both_behind.rs` and `auditM3_both_behind_cli.rs`; and `docs/DESIGN-MARK-LIVE.md` 3.5, 3.9, IR11-4 and "As
built, step 3: both sides behind" with its five decisions. Also read: `KpfObject`, every script that counts the inputs of
an id (`OpCovInputCount`), `KpfResOpenBilateral`'s id, `KpfResTakeLeg`'s side and owner, `KpfBiHandOverBehind`,
`KpfResWithdrawBilateral`'s keep, `KpfStmtDisputePoint`, the library check of `bilateral_build.rs`, reviews IR11 and
IR15, and `docs/DESIGN-RESERVE-EITHER-SIDE.md` 5.4. Nothing sent to a node. No script, model, builder, tool code or
existing test changed. `docs/PRINCIPLES.md` holds over this page.

Marks: **(m)** measured by the test named; **(c)** computed here with `node`; **(e)** estimated. The book is the page's:
A long 10 at 10 behind RA, B short behind RB, a scale of 10^8, the maintenance 5 %, the tolerance 0.5 %, the bond rate
10 %, the dispute period 600 DAA and the max delay 100. Words: J the statement, K the paying reserve (shown to the
apply), W the receiving one (named by the companion), `gq` a reserve's side's whole gain, `gp` its gain by the price.

**What holds.** The page's three claims about the companion hold, and no transaction this review built made the two
scripts disagree:

1. **Only the apply spends a statement beside the companion.** An object is spent only where a copy of its own library
   names it at a place (`KpfObject.go`, 25-51). Every script that reads a statement of this form asks its id to have one
   input (`KpfStmtDispute` 71, `KpfStmtDisputePoint` 98, `KpfStmtApply` 69 and 126, `KpfStmtVoid` 124,
   `KpfStmtVoidWrongKind` 69, every answer, and `KpfBiApplyWithdrawBehind.back` 416); the scripts that count more name
   positions, reserves, notes, orders or offers, each held to a state hash of another preimage (a statement's is 195
   bytes, a reserve's 204, a position's 282). The companion asks three (`KpfResSettleBilateral` 133-136), so the
   statement is named by `apply` with both sides behind, and that entry asks the companion's input `t` to name the id's
   third input, neither the statement nor the paying reserve (203-210). `KpfFeeSweep` and `KpfLibCopy` name only inputs
   under the library's own id.
2. **The two position states always differ.** Applied: the other side's time raised to its old time or `t0`, its parity
   kept, and 2 more (`KpfBiStateBehind` 345-351), the stater's `t0 + 2 (maxDelay + 2 disputePeriod) + 1`. Given back:
   the other side's time as it was, the stater's `t0 + maxDelay + disputePeriod + 1`, made odd (`givenBack`, 126-133).
   The other side's time differs in every case, the stater's wherever the max delay or the dispute period is above
   nothing.
3. **So the branches match**, and what the one reserve's state pays is what the other's is paid: both scripts count
   `we`, `wp`, the ticks and `gf` by the same lines from the same leg, price and `t0` (apply 233-270, companion 165-185),
   and K and W are the position's two reserves, which are different objects (a reserve's id is the hash of the outpoint
   it was opened from: `KpfResOpenBilateral` 16-18, 144), so the companion's side is the other side and its `gq` the
   apply's negated.

The money holds where the page says: no reserve leaves a mark below its floors (K by `free' >= 0` and its test, W by the
companion's floors), a mark calls no reserve, and a position closes after any number of marks (M3's telescoping). The
findings are small. A side behind may state a mark it *lost*, which moves its own reserve's coins at the position's
bond: the class of a false close between two reserves of one holder, which closes already have. And "libraries written
before are read" holds of no library that a genesis wrote.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR17-1 | low | engine | `KpfBiStateBehind` takes a mark a side behind lost (`asked` is nothing then, and the ask of the stater's own reserve is not staked); its end is WRONG, and, undisputed, it is applied: the stater's own reserve pays the other side. B at 20 where the market is at 10: RB pays RA 100 KAS at a bond of 1 KAS (break-even 0.990), where A's own mark of the same move stakes 20 (0.833). B's close at the same lie stakes the same 1 KAS: the class of `docs/DESIGN-RESERVE-EITHER-SIDE.md` 5.4 (a false close between two reserves of one holder), not named by the page's 4.1 table or its row M2 |
| IR17-2 | low | reading | "Libraries written before are read" (decision 5) holds of a 59 or a 124 compiled with today's bytes, which no genesis wrote. The 59 written on 8 December 2026 holds the older bytes of the three scripts this branch changed; the tool knows one code a name (`bilateral_build.rs` 44-47, 215-216), so it refuses that genesis as "not one of the family's scripts" and builds no transaction its copies take. A position there does not "close instead" with this tool |
| IR17-3 | low | CLI | Where the settle's bond is above `--bond-max`, the loop says "settle it by hand (`position withdraw --amount 0`)", a command the tool refuses on a position with both sides behind (`position mark --side a|b` is the one) |
| IR17-4 | low | reading | Decision 1 calls the receiving reserve's owner "most often the stater". Where the end is right it is always the stater's own reserve (a side behind's key is its reserve's owner, and no hand-over leaves another's reserve behind a side), so a refused apply costs the stater alone, and the other side waits no longer than the grid step IR11-1 already allows |
| IR17-5 | low | reading | The tests: "every combination of output scripts an applier could write" is 36 chosen scripts, with RB always shown to the apply and RA to the companion, the builder's order of inputs and outputs, `t` and `j` as built, and one mark by A on a leg with no fee. No test states a mark of a loss (IR17-1) or runs the settle under a low `--bond-max` (IR17-3). This review adds the rest; all hold |

---

## IR17-1 (low): a side behind's mark of its own loss moves its own reserve at the position's bond

**Path.**

1. **The statement.** Of a mark with both sides behind, `KpfBiStateBehind` asks the stater to be a side behind
   (`side == o`), taking nothing out, and `asked` to be the stater's gain where it won and nothing otherwise (313-334).
   No line asks that gain to be above nothing. The same holds of a side behind's mark in cells (a) and (b) since step 1
   (there `asked` is the other side's gain).
2. **The bond.** The larger of the lesser margin and the counter margin the other side asked of the stater, and the
   ask where the reserve asked is not the stater's own (397-411). A mark of a loss asks nothing of the other side's
   reserve, and its payer is the stater's own: the bond is the position's own bound, twice 5 KAS at 10 %, 1 KAS.
3. **The end.** `KpfBiAnswerWithdrawBehind` answers it WRONG (`mine < least`), and its price too where it is a lie.
   Anyone may dispute ("with a bond as large as the stater's", `KpfStmtDisputePoint` 12), for half of a bond of 1 KAS;
   the loop disputes only on the positions of its own keys, and the other side is the stater's colluder, or its own
   second key.
4. **The apply.** The reserve shown is the one that pays, here the stater's own (`KpfBiApplyWithdrawBehind` 282-284).
   Its test bounds what it pays (its floors kept, the same move free for every other row it keeps), not its owner's
   withdrawal keep (its basis and a short's units at the market's limit, `KpfResWithdrawBilateral` 104-134).

**Numbers** (m, `auditIR17_both_behind.rs`, `ir17_1_a_loss_mark_moves_the_staters_own_reserve_at_the_base_bond`; c).
RA and RB of 200 KAS each, the market at 10.

| Who states what | Moves | Bond | Break-even catch probability |
|---|---|---|---|
| B, a mark at 20 (B lost 100 by its own statement), undisputed and applied | 100 KAS from RB into RA | 1 KAS | 100 / 101 = 0.990 |
| A, its own mark of the same move (RB shown) | the same | 20 KAS | 100 / 120 = 0.833 |
| B, a close at 20, its note asking B's own reserve | the same, and the position ends | 1 KAS | 0.990 |

**Who is hurt.** RB's other counterparties, as in 5.4: RB keeps their floors and the same move free for their rows, not
the coins its owner could not withdraw. The mark re-enters the leg at 20, so a true close of it later takes the 100
back from RA; to keep it, the pair closes at a lie too, at another 1 KAS. So a mark adds a path to 5.4's class, not a
larger one.

**Proposed correction.** Say it: in 4.1's table and row M2 (a side behind lying against itself into its colluder's
reserve, at the position's bond), and in decision 3. If the founder wants the path gone for marks, refuse it at the
statement: with both sides behind, `require(gain > 0)` beside `asked` (`KpfBiStateBehind` 330-334), and, where a side
behind states with the other in the position, the other side's stated gain below nothing; about +20 bytes and no item of
stack (e). The end keeps its least. A close cannot be held so (a side that lost must be able to close), so the class
stays with closes until 5.4 is answered for them.

## IR17-2 (low): "libraries written before are read" holds of no library a genesis wrote

The page (decision 5, and "The live library, its genesis and its pins"): "Libraries written before are read
(`bilateral_lib_check`): the 59 of 8 December 2026 (no companion: `lib_has_settle` false, `lib_has_either` true), the 124
written before that and the 122 before the marks ... In such a library a mark with both sides behind is refused by the
tool ... and a position there closes instead."

- This branch changed the bytes of `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind` and `KpfBiApplyWithdrawBehind`
  (`contracts/artifacts/either/SHA256SUMS`: `535bd398` to `e49725b7`, `077285bd` to `7dae97a6`, `90a0a496` to
  `382ff91e`; the page's own pin of all 59, `f64dab83`, moved). A library written on 8 December 2026 holds copies of the
  older bytes.
- The tool knows one code a name, "the same in every library" (`bilateral_build.rs` 44-47). `bilateral_lib_check` names
  a copy by today's address alone (215-216) and refuses any other output under the id: "output i under the library's id
  is not one of the family's scripts" (247). `script_in_as` refuses a copy whose bytes are not today's (`bilateral_cmds.rs`
  542-544), and every builder writes today's redeem script (`copy_in`), whose address is not the old copy's.
- So that library is refused when read, and no statement, close or apply of a position of 249 bytes in it is built by
  this tool. The 59 and 124 the tests read (`bilateral_lib_names_before`, `lib_has_settle`) are today's bytes under fewer
  names: no genesis wrote one, and this tool's `library create` writes the 60.

The same has held since the first branch that changed a live script after a library was written; it matters here
because decision 5 rests on it. **Proposed correction.** Say what holds: a library is operated by the tool of its own
bytes (the tool of `b564d75` for the 59 of 8 December 2026), and a position moves to the 60 by a close there and a new
entry here. Or keep each released library's artifacts known to the reader and the builders (a pinned table of codes by
library, consulted by `bilateral_lib_check`, `script_in_as` and `copy_in`); then decision 5 holds as written, and the
loop's settle on such a library should check `lib_has_settle` before it prints that it marks.

## IR17-3 (low): the settle's `--bond-max` line names a command refused in cell (c)

Where the settle's bond is above `--bond-max`, the job says: "not stated: the settle's bond is ... KAS, above --bond-max
... (E2: ...); settle it by hand (`position withdraw --amount 0`), or raise --bond-max" (`bwatch_either.rs` 1553). With
both sides behind, the job itself states by `position mark --side` (1565-1587), and `position withdraw` is refused: "both
sides of this position are behind their own reserves: a side marks by `position mark --side a|b`" (`either_cmds.rs`
1204).

**Numbers** (m, `auditIR17_cli.rs`, `ir17_3_the_settles_bond_max_line_names_a_command_refused_in_cell_c`). The book of
`the_loop_settles_a_fee_from_the_other_sides_reserve` under `--bond-max 0.5`: the settle's bond is 1.22456 KAS (c:
twice 6.1228 at 10 %), nothing is stated, the alarm names `position withdraw --amount 0`, and that command is refused.

**Proposed correction.** Name the command of the form: `position mark --side a|b` where both sides are behind.

## IR17-4 (low): the receiving reserve is the stater's own wherever the end is right

Decision 1 and "Why the receiving reserve is not read by the apply" say its owner is "most often the stater". A side
behind's key is its reserve's owner: a take writes the side's key as the reserve's owner key (`KpfResTakeLeg` 131-136),
and a hand-over makes the side's reserve nothing, a newcomer behind entering by a match instead (`KpfBiHandOverBehind`
5-10). A mark's end is right only where the stater won, and the stater's gain goes into the stater's side's reserve. So
the receiving reserve is the stater's own wherever the end is right; it is another's only where the stater lost (IR17-1).
The stater's tool refuses before it signs where its own reserve would not take the mark (`mark_settle_fee`), so the
refusal comes only from what changes in its own reserve before the apply (another position's close calling it, its own
takes or withdrawals). Then the cost of decision 1 is the stater's alone, one apply's fee and 0.1 KAS its own loop pays
itself, and the other side's statements wait at most the one grid step IR11-1 already allows a stood mark.

**Proposed correction.** Say "always the stater's own where the end is right"; decision 1 then rests on firmer ground.

## IR17-5 (low): what the tests do not show

- `the_companion_and_the_apply_never_disagree` builds 4 positions times 3 states of each reserve (as it was, applied, a
  sompi more), always RB to the apply and RA to the companion, the builder's order of inputs and outputs, `t` and `j` as
  built, one mark by A on a leg with no fee. The page calls it "every combination of output scripts an applier could
  write". It is 36 chosen ones, and the right ones (m: 1 of 36 passes each time, as said). This review adds the
  reserves swapped, a reserve named by both scripts, the inputs swapped, the outputs reordered, `t` and `j` at other
  inputs, and a whole gain of nothing (Checked 3 to 5).
- `both_reserves_keep_their_floors_at_random` runs the model against itself (6,000 books: 4,293 applied, 1,338 given
  back, none refused by the receiving reserve, m); the engine is not in it.
- `sizes_and_stacks` pins the stacks from five paths (no companion of side 2 with a fee among them); this review's
  twelve paths reach the same 185 and 151 (Checked 13).
- No test states a mark of a loss (IR17-1), runs the settle under a low `--bond-max` (IR17-3), or IR15's book in cell
  (c) (Checked 9).

**Proposed correction.** Say what the 36 are, and keep this review's tests beside them.

---

## Checked, no finding

1. **The companion beside another main script** (the page's claim 1). Every reader of a statement counts one input of
   the id; the scripts that count two or three (`KpfBiStateBehind` and `KpfBiStateLegsBehind` 1 + nr + ex, the matches
   and takes 2 + nb, `KpfResCallPayBilateral` 2 + nd, `KpfOfferTakeBehind` 2 + lb, `KpfBiHandOverBehind` 1 + lb,
   `KpfOfferPlaceBilateral.replace` k) name positions, reserves, notes, orders or offers, each held to its own state
   hash. A copy of the companion outside the library's id cannot name W (`KpfObject` 35). A second copy naming the paying
   reserve would ask the id's third output to be K's state, where the first asks W's. The companion's `j` is the one
   input of the id that holds the mark's state.
2. **The two states differ** (claim 2): above, "What holds" 2. Where the paying reserve's output would not tell them
   apart (a mark at the entry's price, no fee, a floor that rounds to the sompi), the position's does.
3. **The reserves swapped or named twice** (m, `ir17_checked_the_reserves_swapped_or_named_twice_are_refused`). RA shown
   to the apply as the payer, applied with each reserve's arithmetic swapped: refused at the apply and the companion;
   everything given back: refused at the apply alone, so a reserve that pays cannot be given back by showing the other,
   at 200 KAS (RB pays) and at 25 (RB's test fails). The companion naming the paying reserve: refused at the apply
   (`w != k`), at the companion and at RA's object (named by nobody).
4. **Orders and places** (m, `ir17_checked_orders_and_the_companions_place`, a fee leg the short pays, RB paying 25).
   The reserves' inputs swapped and named there: taken, every output under the id the same script and value. The two
   reserves' outputs swapped, or the position's with either: refused. `t` at the statement, the apply's copy, either
   reserve or a coin: refused at the apply. The companion's `j` at the paying reserve: refused at the companion alone.
5. **A whole gain of nothing** (m, `ir17_checked_a_whole_gain_of_nothing_either_reserve_may_be_shown`). The one case the
   apply's line `require(gq <= 0)` leaves open: A long paying 50 bp a day, ten days owed (5 KAS), marked at 10.5 (5 by the
   price). The end is WRONG (below the least gain); stated by hand and applied, either reserve shown to either script
   writes each reserve the same state (held as it was, basis by its gain by the price, floors to the new entry). No coin
   moves.
6. **Coins stranded or added.** M3's test: the gain left in K's output with W's output short is refused; an applier that
   pays W's gain from its own coins strands only its own (m). Coins an applier adds to any output are its gift; coins in
   the statement beyond `held + bond` go to the applier's change (only the stater's builder puts any there).
7. **A mark never stands for good.** `back` takes any stood mark one grid step after it could first be applied, no
   reserve shown, while the bond is at least 0.2 KAS (`2 x ENDER_PAY`, which `NOTE_MIN` is). The receiving reserve called
   or short: no apply is valid, `back` is (M3, `the_give_back_paths`).
8. **Money.** No mark leaves K below its floors (`free' >= 0` with the leg's new floor, and the test of its other rows)
   or W (the companion's floors, 191-198), none calls a reserve, and three marks and a close pay what a close alone pays,
   futures to the sompi and a fee leg within a sompi a mark (M3). Both fee signs, either stater: M3's
   `each_direction_applied` and this review's stacks cases.
9. **IR15's move in cell (c)** (m, `ir17_checked_ir15s_move_holds_in_cell_c_to_the_sompi`). IR15's book with A behind RA:
   100 days of 50 bp a day that RB pays (50 KAS, the bound 15, the leg's floor 20), RB's other row short 10 at 50. RB of
   95 KAS: given back, both reserves as they were. From IR15's least, 319.99999961 KAS, applied (RB pays 50 into RA); a
   sompi less, given back. The apply's test is cell (a)'s, to the sompi.
10. **The bond (E2).** 4 KAS for A's 20, 6 KAS for B's lie of 30, the paying reserve shown where the ask is above what
    the position holds (M3, m). IR5-3's caveat stands as in cell (a): coins that come into K after the statement may pay
    more than the bond counted.
11. **The loop and the tool.** The stater's loop applies at once with both reserves of its folder; past the grid step
    another's loop gives it back for 0.1 KAS, and so does the stater's own where the apply is refused or a reserve is
    missing, paying its own funder; the settle reads both reserves (M3 CLI, m). `position mark` refuses before signing
    where the paying reserve fails its test or W would not take it.
12. **Races.** While the mark stands nothing else is stated on the position, and nobody is liquidated in it (kind 3 asks
    the side in the position, `KpfBiStateBehind` 199-202). Other positions' closes change K or W before the apply: K
    short or called gives back at once; W called or short waits for `back` (IR17-4). The other side's exit note ends at
    the apply (its time raised), the stater's at the statement. No part on 249 bytes (P2 not built). With `P_PRICE` a
    disputed mark lives to `t0 + 2,500` and, answered late, stands from its landing, as in step 1; the companion reads no
    time, the apply's `stood` does.
13. **Stacks and bytes** (m, `ir17_checked_stacks_on_every_path_of_cell_c`): each stater (the companion of side 1 and of
    side 2), no fee and each side paying it, applied (six) and given back (four), a fee beyond the floor with another row
    counted (by B, the companion of side 2 with a fee), the grid step's give-back: the apply 185 and the companion 151 of
    244, as pinned; 45 and 79 left of the budget of 230. Bytes 3,542, 2,617, 5,554 and 2,149, as pinned; an apply of both
    reserves 12,567 bytes, about 0.019 KAS at 3.9's rate (c).
14. **The reader.** It rebuilds every output under the id from any of the three objects spent (`bwatch_either.rs`, the
    unit test `a_mark_of_both_behind_and_its_apply_are_read`); a forged copy's arguments only propose candidates, kept
    where an output's script is their hash.
15. **Principles.** One rule for every cell (the paying reserve's test is cells (a) and (b)'s); the companion is the
    reserve switch of the receiving side, not a role; nobody is paid for a role (`ENDER_PAY` ends a stale statement, as
    in step 1).

## The founder's five decisions

1. **The receiving reserve that cannot take a mark: the apply refused, `back` after the grid step.** Agree. Its owner is
   the stater wherever the end is right (IR17-4), the stater's tool refuses before it signs, and the other side waits at
   most the grid step IR11-1 allows. Reading W in the apply would put its 750 bytes twice in every apply of the cell for
   that case. Write "always", not "most often".
2. **The companion decides by the position's output.** Agree. Its two states differ in the other side's time in every
   case (and in the stater's wherever the max delay or the dispute period is above nothing); the paying reserve's output does not always.
3. **The bond of a mark with both sides behind is E2's.** Agree for a mark of a gain. A mark of a loss stakes the
   position's own bound only (IR17-1): say it, and refuse it at the statement if the founder wants that path gone for
   marks, knowing the close keeps it.
4. **Job settle with both sides behind, on by default.** Agree, with IR17-3's line corrected. The settle marks the whole
   gain from the other side's reserve; the payee's price part lands under its own keep and the fee part free; each apply
   spends both reserves (their takes wait 20 DAA, IR11-6), and IR15-2's trigger keeps that to when something is at risk.
5. **Libraries written before mark one side behind alone; cell (c) needs the 60.** Agree that cell (c) needs the 60 and
   that no script of an old library changes. "Read" does not hold of the 59 written on 8 December 2026 (IR17-2): its
   positions are operated by the tool of its own bytes, and they move to the 60 by a close there and a new entry here.

## Usability, said plainly

- With both sides behind, your loop's settle above `--bond-max` says `position withdraw --amount 0`; use `position mark
  --side a|b` (IR17-3).
- A position in a library written before this branch is closed with the tool it was written with (IR17-2).
- A reserve's owner and a colluder can move the reserve's coins by a mark of the owner's loss at the position's bond, as
  by a false close; a reserve's other counterparties see neither (IR17-1, 5.4).

## Tests added

- `crates/kpf-protocol/tests/auditIR17_both_behind.rs` (6 tests, engine and model; the world and helpers of
  `auditM3_both_behind.rs` copied):
  - `ir17_1_a_loss_mark_moves_the_staters_own_reserve_at_the_base_bond` (IR17-1, AS BUILT)
  - `ir17_checked_the_reserves_swapped_or_named_twice_are_refused` (Checked 3)
  - `ir17_checked_orders_and_the_companions_place` (Checked 4)
  - `ir17_checked_a_whole_gain_of_nothing_either_reserve_may_be_shown` (Checked 5)
  - `ir17_checked_ir15s_move_holds_in_cell_c_to_the_sompi` (Checked 9)
  - `ir17_checked_stacks_on_every_path_of_cell_c` (Checked 13)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR17_both_behind`: 6 passed.
- `crates/kpf-cli/tests/auditIR17_cli.rs` (1 test, command line; the helpers of `auditM3_both_behind_cli.rs` copied):
  `ir17_3_the_settles_bond_max_line_names_a_command_refused_in_cell_c` (IR17-3, AS BUILT).
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR17_cli`: 1 passed.
- Run again: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditM3_both_behind`: 8 passed (its
  printed numbers as the page gives them); `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test
  auditIR15_fee_mark`: 7 passed; `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditM3_both_behind_cli`: 3
  passed.
- A test that shows a defect passes by asserting the behaviour as built, and says "AS BUILT" where it does. A `[[test]]`
  entry added to each crate's `Cargo.toml`. No script, model, builder, tool code or existing test changed.
