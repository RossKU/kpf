# Step 1 of the whole design, as built

> The library of 75 and the reserve-backed positions this page builds on are the 171-byte family's, which moved to
> `contracts/legacy/` on 7 December 2026 by the founder's decision; the statement scripts it changed stay live.

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

`docs/DESIGN-WHOLE.md`, Part 5 and its last two sections (the last reading's corrected first step; the founder's
decisions 1, 3 and 5). The library of 75 with **three** scripts changed (`KpfStmtState`, `KpfStmtDisputePoint`,
`KpfResOpen`), the model and builders beside them, the tool. Read at the engine: `auditT30_statements.rs`.

**A library made before this step is worth nothing.** Its scripts take a statement on a position of a dispute
period of nothing (X15 i), a stranger's withdrawal and liquidation, and pay a lapse's half to the fee pool. Its reserves and
positions are the testnet's coins: close them; open nothing in it. A new library and registry are needed.

## What was built

| Script | Lines (new) | Bytes before, after | What |
|---|---|---|---|
| `KpfStmtState` | 120; 173-186; 217-222; 350 | 1,907, 2,014 | the least dispute period, who states, a call's floor |
| `KpfStmtDisputePoint` | 50; 188-207 | 2,667, 2,716 | a lapse's half burned |
| `KpfResOpen` | 44; 150-152 | 789, 801 | the least dispute period |

`KpfStmtState`'s stack at its deepest of the runs of `x_who_states_each_kind` (every kind, a withdrawal's and a call's
trace, a reserve-backed close with rows): **101 items of 244**, measured for the first time.

**A.1 The least dispute period.** `DISPUTE_MIN = 600`; `require(window >= DISPUTE_MIN)` on the object's 102..111,
of every form (the dispute period read once, also bound into the change's hash).

**A.2 Who states.** For kinds 5 and up but 11: the stater is the object's first key (1..33), or, for a liquidation (9)
and a sale (15) only, its second (34..66). On a reserve the first key is its owner: a withdrawal is the owner's. On a
reserve-backed position the first key is its user (kinds 7, 8, 12, 13, 14 its alone) and the second the reserve's holder.
`KpfStmtState` is not shown the reserve of a position, so "the shard's owner" of decision 5 is the key the position
names as its second: `KpfBackedOpenLeg` holds it equal to the reserve's first key at every entry of a leg
(`mv[33..66] == sm[0..33]`), and `KpfBackedOpen` makes both keys sign an opening. **A judgment, not a STOP**, with two
limits said: a position with no leg names whatever second key its opening's two signers chose (its user signed
it; a false liquidation by that key takes the position's coins until step 4, as the owner's does); and a reserve whose
owner a withdrawal writes anew (the owner's own withdraw) leaves its positions' second key as it was. The alternatives were: liquidations and sales by the user alone (decision 5 not
taken), or the reserve shown beside the position (a new argument and a larger script).

**A.3 A call's floor.** After the cap of a hundred keeper's fees, `bond = max(bond, held / 100)`, then the old
floor of 0.2 KAS. **The floor wins over the cap**: below 1,000 KAS (the testnet's fee of 0.1 KAS) the cap and the
rate decide as before; above it the call stakes a hundredth of what it can take, which is H4's aim. The cap was
there so that anyone calls a reserve that cannot pay; a hundredth keeps that within reach of a creditor of a
hundredth. The model: `Reserve::call_bond`, `CALL_HELD_DIV`.

**A.4 The members' grid: STOPPED.** The grid is `member run --grid DAA` (default 100, at least 10), a parameter of
the members' tool, not a constant of any script, market or committee (`ccmds.rs` 847; `TESTNET.md` 10.4a). No
script holds a statement's time to it. Options: (a) a constant grid of 100 in `KpfStmtState` and `KpfBiState`
(`t0 % 100 == 0`, a few bytes) with `member run` held to a grid that divides 100 (built in the tool, below);
(b) the grid a term of the market, read from the form (a layout change); (c) Z2's other branch: where a point
lapses off the grid, the stater's loss kept. **I would take (a)**, which the tool already assumes.

**B. The lapse.** Of kinds 5 and up but 10, `KpfStmtDisputePoint.lapse` asks: at `m` the disputer, its bond and half of the
stater's; at `m - 1` the burn script (`P2SH(OP_RETURN)`, `BURN` as in `KpfCommittee`), the other half; at `m - 2`
the stater, what a ledger note would have held (kinds 8, 13). The copy gains the operation's fee alone. The half burned
is 0.1 KAS at least (these kinds' bonds are 0.2 KAS at least), so no dust rule. Builder: `point_lapse`,
`lapse_burned`.

**C. `KpfResOpen`** refuses a period below 600 (102..111 of the moving part). **`KpfBackedOpen` was not changed**:
its sid binds the position's periods, so a position below 600 names no reserve that can now be opened; it takes no
leg and no statement, and its user ends it at will (`KpfBackedCloseEmpty`): nothing is frozen. A third script, not a
fourth.

## The tool (D)

- `reserve open`, `position open`, `leg open` and every statement (`position withdraw|close|liquidate|mark|split`, `leg token-*`,
  `reserve withdraw`, `reserve call`) refuse an object of a period below 600 (`period_holds`), and the builders refuse it
  too (`stated_by`).
- Every statement is of a time of the members' grid (`GRID_DAA = 100`, `on_grid`): a `--t0` off it is refused,
  with the two grid times beside it; `--feed-log` takes the feed's last reading on the grid (`grid_tick_pick`; a
  live feed is waited for twelve seconds at the most); with a node alone, the last grid time that leaves sixty DAA
  of the max delay, or the next, waited for. `member run` refuses a `--grid` that does not divide 100. An entry
  (`KpfBackedOpenLeg`, kind 10) is **not** held to the grid: its time is its funder's coin's; how the two meet is a
  design choice (a coin sent at a grid time), left.
- Who states: `position` commands refuse a stater the kind does not allow; `reserve withdraw` a funder that is not the owner.
- `executor run`: `dispute` now watches **every statement in its folder** (any reserve's position, any reserve), not
  its own reserve's alone: one whose end or a row is wrong whatever the committee's prices are is disputed at that
  point (`rebuilt_wrong`: the model's `wrong_point` with the statement's own prices; a trace the model would read
  past its rows is not read), also one that stands again (Z7's shield answered right); by price, as before, the
  positions of the round's market. `answer` (new) answers at once **any disputed end or row** in the folder, the
  funder's own (K1) or another's (Z7: the shield's right point answered while the lie can still be disputed;
  the next round disputes the lie). `liquidate` liquidates only positions whose user or owner the funder is, at a grid time.
  Not built: answering a disputed **price** (it asks a citation of the statement's own time: members' signed
  prices, `price write`, `statement answer --price-note --seed --node`); the loop prints the commands and the deadline for
  its own statement. That is more than a day's work and needs the members' prices delivered (no command does).

## What T30's attacks do now (engine; bonds at the fixtures' terms)

| | Before | Now | Bond | Time for a watch |
|---|---|---|---|---|
| (i) a position of period 0, a ledger note to another reserve | taken at once | **refused when stated** at 0, 1, 599; at 600 taken | 0.2 KAS | 700 DAA after t0 |
| (ii) a stranger's withdrawal | taken undisputed | **refused when stated** (both lies) | 10 KAS | none needed |
| (iii) a withdrawal that writes a leg nobody entered | taken | **still taken** if undisputed (step 4) | 0.2, then 5.2 | 700 DAA |
| (iv) a stranger's liquidation | taken | **refused when stated**; the owner's or user's own false liquidation still stands | 0.2 KAS | 700 DAA |
| (v) a mark below nothing | taken | **still taken** if undisputed (step 4) | 5.5 KAS | 700 DAA |
| a stranger's call with false outputs (Z1) | 10 KAS at most | **narrowed**: taken undisputed; stakes 10, 10, 50, 200 KAS on 100, 1,000, 5,000, 20,000 KAS | 1 % of the reserve | 700 DAA |
| a statement off the grid (Z2) | taken | **still taken by the script**; refused by the tool | | |
| a lapsed price point | half to the pool | **half burned**; a sompi less at the burn refused; the half to the sender refused | | |

Each new refusal at its edge (`ix_`, `x_`): 599 refused and 600 taken, of a position's statement, a reserve's withdrawal
and `KpfResOpen`; each kind by the user, the owner and a stranger (withdraw: owner; 7, 8, 12, 13, 14: user; 9, 15:
user and owner; 11: all).

## What is not closed

X15 (iii), the mark below nothing, a false call's outputs and an owner's or a user's own false statement:
**step 4** (the twin that holds a statement's outputs when stated, the bond of a fifth). A reserve is as safe as a
watch of its whole registry with no gap of 700 DAA (2.7 b); a liar risks 0.2 KAS a try. Z2 (the grid in the
script): the STOP above. K1's price half and Z7's price half (a shield of a right price): the loop's citation, not
built. "Nothing of worth in a shard before step 5."

## The tests

The five of `auditT30_statements.rs` turned round where step 1 closes them ((i), (ii), (iv)) and kept asserting the
defect, each with the step that closes it ((iii), (v)); five added (vi to x). Fixtures of the default build
migrated from 50 to 600 DAA in 27 protocol test files and 6 CLI test files. Arithmetic redone where it was of the
period (the user's side cooldown t0 + 2 max delays + 4 periods: 6,900 to 9,100; a reserve's time after an entry 6,700 to 7,800; the
last time to dispute 6,650 to 7,200; T of the young rule 300 to 1,400; the claims' time; a sale's life 150 to 700;
the CLI rounds' times). Meaning changed: every test whose liquidation or sale was a keeper's (a third key) is now the
reserve's holder's; tests that answered a stranger's withdrawal, a split, a mark or tokens out by another key "wrong at its
end" now assert it **refused when stated**; F69 and T5's lapse assert the burn where the copy kept the half; R39's
reserve of a period of one block is refused, where it was opened; R54's bond of a call on 5,000 KAS is 50, where it
was 10; F104's round is the owner's, a third key's refused; the source lint of `auditT1_tests.rs` (A3) counts
`ORACLE_FEE` three times in `KpfStmtDisputePoint`, where it was four (the lapse keeps nothing in the copy). Feature `bilateral`:
one line (`bilateral_step2.rs`: a reserve it opens through `KpfResOpen` at 600, where it was 50). Totals: the default
build 914 tests (909 and the five added), the build with `bilateral` 1,004; none failed.

## Not verified

Nothing was run on a node. The tool's grid waits (`--feed-log`, a node alone) were not run against a live feed or
node. Whether the burn output's 0.1 KAS at the least fits every lapse within a block's storage mass beside other
outputs (the engine took every lapse the tests built). The loop's `answer` of a row and of a reserve's end was run
only through `statement answer`'s own tests; at the command line, the end of a reserve-backed close.

## Read at the engine (review T31; 3 December 2026; one reviewer; its eleven tests in `auditT31_step1.rs`)

**Verdict: sound as a first step. It does not stop anyone emptying a shard.** Every new refusal holds at the
engine, and the model matched the engine on 4,000 statements (kinds 1 to 15, periods from nothing to 100,000,
every key, bonds a sompi off refused) and 320 lapses (every output exact; the copy gains its operation's fee
alone; the burn moved or redirected is refused; the burn's script is `KpfCommittee`'s and nothing spends it).
The period is bound into the change's hash when stated, so no object shows one period to the statement and
another to what follows; an account of a period below 600 under a shard of 600 is not frozen (its coins leave
by `KpfTAcctEnd`), takes no entry and no statement.

| | | What happens | To do |
|---|---|---|---|
| **T31-1** | high; kept for step 4 | **An attacker opens its OWN account under the registry with both keys its own and a period of 600, states a step as that account's second key, and writes a note that names another's shard.** Nobody disputes for 600 DAA: it settles and `KpfTLeft` pays all 100 KAS of that shard, 50 more owed; its bond of 0.2 KAS comes back. "Who states" never applies (it holds both keys), and no script ties a note's shard or an account's second key to that shard's owner. The lie pays unless disputed more than 0.998 of the time | Step 4's twin (outputs held when stated). Until then: a watch of the WHOLE registry with no gap of 700 DAA |
| T31-2 | medium, new with the floor | A right call's price point disputed by the owner and not cited in time costs the caller a hundredth of the shard (200 KAS on 20,000, where it was 10); whoever disputes a false call posts as much; a creditor owed less than a hundredth cannot call | The grid in the script (below), and the loop answering its own price points from the members' published prices; owners told |
| T31-3 | medium, the tool | The tick path takes a grid tick up to 70 DAA old; with 30 to 50 DAA of acceptance a statement lands late about one time in ten, and a late statement loses its bond | A tick no older than the lateness less 60, else the next grid tick, as the node's path does |
| T31-4 | medium, older and now plain | Entries are stated at the coin's time, off the grid; members sign the grid alone, so an entry's price point is never cited: a stranger vetoes every entry for fees | An entry stated at the last grid time no later than its coin (the script takes any time up to the coin's landing): the tool alone |
| T31-5 | low | Half of a late statement's bond and half of a late disputer's still go to the fee pool (`KpfTChangeLate` 140-150; `KpfTPoint.dismiss` 277-281) | The same burn output in both |
| T31-6 | low | The migration turned "a stranger's statement is wrong at its end" into "refused when stated": the end scripts' own check of the claimer is tested nowhere (the reviewer's test shows `KpfTCEnd` still answers it wrong) | One test an end script on an object made by hand |
| T31-7 | low | The model's `c_wrong_point` panics on bytes the script accepts (kinds 14 and 15 with no row and a leg: 29 of 600 random statements); the loop is safe, `acct-show --prices` and `stated-dispute` crash | `rows.get(i)` |
| T31-8 to T31-10 | low | A draw that rewrites the owner's key leaves the old key stepping and selling every account (no script hands a shard on); with the feature `two` statements are still made off the grid; a sale has one buyer now, the owner | Said; `on_grid` in `twocmds.rs` |

**The stop is settled: a constant of 100 in the scripts.** `require(t0 % 100 == 0)` in `KpfTChange` (2,014 to
2,023 bytes) and `KpfTChange2` (1,952 to 1,960). Members run a grid of 100, 50, 20 or 10; every multiple of
100 is then signed and published before anyone disputes, so a silence cannot be aimed at a chosen time. Not
20: the node's path fits 100 already (none of 300 cases late; a wait of 2 s at the mean and 10 at the most),
and a grid of 20 makes every member sign five times as often. Not a term of the market (35 bytes and the
terms' layout in every script that reads them); not the claimer's loss kept off the grid (it refuses nothing).

## T31's findings corrected

Four scripts changed: `KpfTChange`, `KpfTChange2` (the feature `two`), `KpfTChangeLate`, `KpfTPoint`. `KpfTEnterS`
was not changed: it takes an entry of any time up to the landing of an input of its transaction (163-167:
`OpTxInputDaaScore(f) >= t0`), which T31-4 asks of it, verified at the engine below. Both builds' artifacts
regenerated (`kpf-artifacts write --features two`); `check` passes with and without the feature.

| Script | Code lines changed (the new file) | Bytes before, after | What |
|---|---|---|---|
| `KpfTChange` | 124; 170 | 2,014, 2,023 | `GRID = 100`; `require(t0 % GRID == 0)` after the lock time's threshold |
| `KpfTChange2` | 49; 147 | 1,952, 1,960 | the same |
| `KpfTChangeLate` | 35; 129-131; 139, 142-143; 148 | 795, 855 | `BURN` (as `KpfTPoint`'s); the note's 5 KAS back at `m - 2`, the burn at `m - 1`, the ender at `m`; the copy by `goesOn()`, its fee alone |
| `KpfTPoint` | 262, 264, 266, 268-270; 279-280 | 2,716, 2,763 | `dismiss`: the claimer at `m`, the burn at `m - 1`, whoever dismissed it at `m - 2`; the copy its fee alone |

`python tools/check-sil-comments.py` passes but for rule 7 on these code lines.

1. **The grid in the scripts** (the stop, settled as a constant of 100). The model: `thin::GRID` and
   `thin::statable_time`, held wherever a statement is made: `Position::take` (kind 1), `Account::step_any` and
   `take_by` (2 to 4), the covered `Account::c_state` (7 to 15), `Shard::draw`, `Shard::call`,
   `thin_build::shard_call_with`, and `two::change_refusal` (`KpfTChange2`). The tool's `GRID_DAA` is `thin::GRID`.
   An entry (`KpfTEnterS`, `KpfTEnterSD`) is not held to it. Test: `thin_draw` `t31_grid_...` (a take and a draw a
   DAA off, half a grid off and a DAA short of the next refused at the engine, by the model and by the builder; at
   the grid's times taken); `auditT30` (vii) and `auditT31` `t31_3` turned round.
2. **T31-4, an entry's time** (the tool alone). `acmds::entry_t0`: the last time of the grid no later than ten DAA
   before the funder's first coin; refused where the entry would be built more than its lateness less 40 DAA after
   it. With `--submit`, a node and no `--t0`, the coin the funder sends itself is sent where the chain is 10 to 20 DAA
   past a time of the grid (`after_grid`, twelve seconds at the most), so that it lands after that time. A `--t0`
   said is taken as it is (the script takes any time up to the coin; the fixtures of 33,150 stand). Tests: the
   engine (`thin_draw` `t31_4_...`: of 6,500 with the coin landed at 6,555, taken; of 6,555, taken; of 6,556 and
   6,600 refused by the builder, and, built with a coin of that time and shown the coin as it landed, by the
   script); the command line (`clearing_cli`: of 33,100 with the coin of 33,155 taken, of 33,200 refused); the rule
   (`acmds::tests`).
3. **T31-3, the tick path.** `grid_tick_pick(a, node, late)`: the feed's last tick of the grid where it is no older
   than the lateness less 60 DAA (by the node's time; with no node, by when the feed read it, ten DAA a second:
   `grid_tick_of`), else the next tick of the grid, waited for in the log twelve seconds at the most, as the node's
   path waits for the chain; none fresh enough, REFUSED, nothing stated late. The prices of the statement are the
   same tick's. Tests: `acmds::tests` (the rule at its edges); `clearing_cli` (a tick 50 DAA old passed over and the
   next, written while the command waits, taken; with none written, refused after twelve seconds); `auditT31`
   `t31_3` computes the new rule: none of 300 cases lands late.
4. **T31-5, the late halves burned.** `KpfTChangeLate` and `KpfTPoint.dismiss` as in the table; builders
   `stated_void`, `stmt_void`, `point_dismiss`, and `void_burned`, `dismiss_burned`. A burn below 0.025 KAS (a
   bond of a few sompi, which no script asks) is topped up by the funder, as a payment is. Tests at the edge
   (`thin_draw` `t31_5_...`, by hand, at the least bond and above it, kinds 7, 8, 5 and 10, sent by the ender,
   the claimer or another): every output to the sompi, a sompi less at the burn refused, the burned half paid to the
   sender refused, the burn and the ender swapped refused, the half put back in the copy refused.
5. **T31-6, the ends' own check.** One test an end script, on an object made by hand, the user's (or owner's)
   statement made as a stranger's: refused when stated, and answered wrong at its end by the end's own check, at the
   model's verdict; the user's made the same way answered right (`thin_draw` `t31_6_...`): `KpfTCEnd` (a take, a
   leaving), `KpfTCSplit`, `KpfTCMark`, `KpfTCTok` (tokens out), `KpfTShardEnd` (a draw), `KpfTCEnter` (an entry,
   whose claimer `KpfTEnterS` writes as the user whoever sends it). `KpfTCallEnd` holds no claimer (a call is
   anyone's). `auditT31` `r8` kept.
6. **T31-7.** `covered::Account::c_rows_wrong_point_by` and its sibling `thin::Account::rows_wrong_point_by` read
   `rows.get(i)`: a trace of fewer rows than legs is wrong at the first row it does not have (point `2i + 1`;
   nobody shows that row, and it lapses at the claimer's cost). Test: `thin_draw` `t31_7_...` (kinds 14 and 15, no
   row, a leg, the leg named or not: the end where the end is wrong, else row 1); `auditT31` `r9` turned round
   (600 hostile statements, no panic). `acct-show --prices` and `stated-dispute` run the same function.
7. **T31-9.** `two-take`, `two-leave` and `two-liq` take their time from `acmds::stated_t0` (a `--t0` off the grid
   refused; `--tick-log` by the rule of item 3; a node alone, the last time of the grid that leaves 60 DAA of the
   lateness, or the next); a `--price` is held to the reading of the tick the statement is of (of the last tick
   where `--t0` is said, as before). Test: `two2_cli` (a `--t0` off the grid refused; of a log whose last tick is
   off the grid, the statement is of the tick of the grid before it).

**The tests migrated** (to a time of the grid; nothing asserted less). The default build: `auditT1_builders` (F82's
draws before the shard's time of 6,500 and 7,700 where they were 6,510 and 7,799; F101's draw of 6,700; R50's times
before the account's of 6,500 and 9,000, and its step of 6,500; R56's take before the account's time of 7,200;
R57's call of 6,500; the size pins of eight tests); `auditT3_legtime` (B3's call of 6,400 landed at 6,500 and
6,501, and of 6,600 landed at 6,599, the same edges; L1's leaving of 7,800, the first time of the grid at or after
the account's 7,701, refused at 7,700; R2's call of 6,700); `auditT18_option_entry` (U3: before the day at the last
time of the grid, after it at the grid's times); `thin_draw` (a take after a call of 6,600; four refusals before a
time at the time of the grid before it, where they were a DAA before); `auditT5_trace` (a size pin);
`kpf-tests` `auditT1_tests` (A3's count of `ORACLE_FEE`: two in `KpfTPoint` and `KpfTChangeLate`, the copy keeping
nothing); `clearing_cli` (a take refused of 33,100, where it was 33,150). The feature `two`: `two_step2` (2.6's
times before A's of T0 + 300, at it T0 + 400; B at once of T0; U2's of T0 + 300; the random state's times of the
grid; a size pin), `auditT29_two` (T0 for "at once", T0 + 300 for "before its time", the random state's times of
the grid about the stater's), `two2_cli` (a take before A's time of 31,300). `two_step1`, `auditT28_two` and
`two_cli` state nothing off the grid.

**Whose meaning changed.** `auditT1_builders` F105: the copy's half is now burned; bonds of 2 and 3 sompi (made by
hand) are no transaction a block takes (a burn and a payment of dust), and the builder refuses them; the rounding of
an odd bond is shown at 20,000,001 and 20,000,003. R50's dismissal: the rest of the bond burned at the output before
the last, where the copy kept it. `auditT31` `r7`: the model holds the grid; 6,000 statements where there were
4,000, a third of a time off the grid, so that as many are taken (583). `auditT30` (vii) and `auditT31` `t31_3` and
`r9` turned round. `auditT29_two`'s random state takes 154 of 932 (the floor is 150).

**Still open.** T31-1 (an attacker's own account writes a note another's shard pays: step 4's twin; until then a
watch of the whole registry with no gap of 700 DAA). T31-2's floor, a cost to say to owners and callers: a right
call whose price point the owner disputes and nobody cites costs the caller a hundredth of the shard. T31-8 (a draw
that writes the owner's key anew leaves the old key stepping and selling). T31-10 (a sale has one buyer, the owner).

**Totals.** The default build 947 tests, none failed (934 before: 13 added); with the feature `two`
1,037, none failed.

**Not verified.** Nothing was run on a node. The tick path's wait and the entry's coin sent after a time of the grid
(`after_grid`) were not run against a live feed or node; the age of a tick with no node is the feed's reading time,
which a slow venue makes younger than it is. `acct-show --prices` and `stated-dispute` were not run at the command
line on a trace of fewer rows than legs (the model's function they call was).

## The corrections read at the engine (review T31, second round; 3 December 2026; `auditT31_step1.rs` of fourteen tests)

**Verdict: with one correction of the tool (T31-11, made the same day) step 1 stands as the base of the next
steps. T31-1 stays open for step 4.**

**The grid in the scripts.** 1,500 statements with times on and off the grid: the engine as the model in each
(487 taken, all on the grid; 981 refused for being off it). No right act is made impossible: a time a script
writes for what follows (a user's time, a side's time, a shard's) is a lower bound, and where it falls off the
grid the next statement waits 99 DAA at the most; with the testnet's 100 and 600 those times stay on it. At a
lateness of 100 and an acceptance of 30 to 50 DAA the node's path states at once where the chain is no more
than 40 DAA past a grid time (about three moments in ten) and otherwise waits 2 s at the mean and 6.4 at the
most; none of 300 lands late. An entry made by hand off the grid can never be cited: anyone disputes it, it
lapses with both bonds back and is undone, for fees; the owner co-signs every entry, so a false entry's price
is the owner's own consent.

**The burns.** 260 late ends and 260 dismissals of every kind, sent by the claimer, the ender or a third
party: every output exact to the sompi; the copy gains its fee alone; the burn paid to the sender, or swapped
with the last output, refused. Storage mass 204,000 to 213,000 of a block's 500,000 at the least bond. Both
scripts read the change's hash alone, so an object of 183 bytes is the same to them. Every bond the default
library asks (0.2 KAS and more) is ended late and dismissed.

| | | What | Done |
|---|---|---|---|
| T31-11 | medium, the tool | An entry's coin was sent 10 to 20 DAA after a grid time and the entry built up to 60 DAA past it: two acceptances in one lateness. In the reviewer's model 41 % were refused and **16 % landed late and lost the entry's whole bond** | **Corrected** (by the author; read by no reviewer): the coin is sent 15 to 25 DAA BEFORE a grid time, looked for four times a second, and an entry is built no later than the lateness less 60 DAA after its time: one refused costs a coin sent to oneself, one late cost a bond |
| T31-12 | low, the tool | `acct-enter --t0` off the grid is taken as given | A warning says what it is worth (it is undone by anyone, for fees); not refused: the script takes it |
| T31-13 | low | A late end or a dismissal of a bond between 2 sompi and about 0.05 KAS cannot be built (objects of 138 bytes alone, which the default library opens none of) | Nothing now |
| T31-14 | low, the tool | A market's lateness was warned of below 30 alone; below about 60 the tick's path never states | A warning below 100 |

