# Step 1 of the whole design, as built

`docs/DESIGN-WHOLE.md`, Part 5 and its last two sections (the last reading's corrected first step; the founder's
decisions 1, 3 and 5). The library of 75 with **three** scripts changed (`KpfTChange`, `KpfTPoint`,
`KpfTShardOpen`), the model and builders beside them, the tool. Read at the engine: `auditT30_statements.rs`.

**A library made before this step is worth nothing.** Its scripts take a statement on an account of a dispute
period of nothing (X15 i), a stranger's draw and step, and pay a lapse's half to the fee pool. Its shards and
accounts are the testnet's coins: close them; open nothing in it. A new library and registry are needed.

## What was built

| Script | Lines (new) | Bytes before, after | What |
|---|---|---|---|
| `KpfTChange` | 120; 173-186; 217-222; 350 | 1,907, 2,014 | the least dispute period, who states, a call's floor |
| `KpfTPoint` | 50; 188-207 | 2,667, 2,716 | a lapse's half burned |
| `KpfTShardOpen` | 44; 150-152 | 789, 801 | the least dispute period |

`KpfTChange`'s stack at its deepest of the runs of `x_who_states_each_kind` (every kind, a draw's and a call's
trace, a covered leaving with rows): **101 items of 244**, measured for the first time.

**A.1 The least dispute period.** `DISPUTE_MIN = 600`; `require(window >= DISPUTE_MIN)` on the object's 102..111,
of every form (the window read once, also bound into the change's hash).

**A.2 Who states.** For kinds 5 and up but 11: the claimer is the object's first key (1..33), or, for a step (9)
and a sale (15) only, its second (34..66). On a shard the first key is its owner: a draw is the owner's. On a
covered account the first key is its user (kinds 7, 8, 12, 13, 14 its alone) and the second its clearing party.
`KpfTChange` is not shown the shard of an account, so "the shard's owner" of decision 5 is the key the account
names as its second: `KpfTEnterS` holds it equal to the shard's first key at every entry of a leg
(`mv[33..66] == sm[0..33]`), and `KpfTOpenC` makes both keys sign an opening. **A judgment, not a STOP**, with two
limits said: an account with no leg names whatever second key its opening's two signers chose (its user signed
it; a false step by that key takes the account's coins until step 4, as the owner's does); and a shard whose
owner a draw writes anew (the owner's own draw) leaves its accounts' second key as it was. The alternatives were: steps and sales by the user alone (decision 5 not
taken), or the shard shown beside the account (a new argument and a larger script).

**A.3 A call's floor.** After the cap of a hundred keeper's fees, `bond = max(bond, held / 100)`, then the old
floor of 0.2 KAS. **The floor wins over the cap**: below 1,000 KAS (the testnet's fee of 0.1 KAS) the cap and the
rate decide as before; above it the call stakes a hundredth of what it can take, which is H4's aim. The cap was
there so that anyone calls a shard that cannot pay; a hundredth keeps that within reach of a creditor of a
hundredth. The model: `Shard::call_bond`, `CALL_HELD_DIV`.

**A.4 The members' grid: STOPPED.** The grid is `member-run --grid DAA` (default 100, at least 10), a parameter of
the members' tool, not a constant of any script, market or committee (`ccmds.rs` 847; `TESTNET.md` 10.4a). No
script holds a statement's time to it. Options: (a) a constant grid of 100 in `KpfTChange` and `KpfTChange2`
(`t0 % 100 == 0`, a few bytes) with `member-run` held to a grid that divides 100 (built in the tool, below);
(b) the grid a term of the market, read from the form (a layout change); (c) Z2's other branch: where a point
lapses off the grid, the claimer's loss kept. **I would take (a)**, which the tool already assumes.

**B. The lapse.** Of kinds 5 and up but 10, `KpfTPoint.lapse` asks: at `m` the disputer, its bond and half of the
claimer's; at `m - 1` the burn script (`P2SH(OP_RETURN)`, `BURN` as in `KpfCommittee`), the other half; at `m - 2`
the claimer, what a note would have held (kinds 8, 13). The copy gains the operation's fee alone. The half burned
is 0.1 KAS at least (these kinds' bonds are 0.2 KAS at least), so no dust rule. Builder: `point_lapse`,
`lapse_burned`.

**C. `KpfTShardOpen`** refuses a period below 600 (102..111 of the moving part). **`KpfTOpenC` was not changed**:
its sid binds the account's periods, so an account below 600 names no shard that can now be opened; it takes no
leg and no statement, and its user ends it at will (`KpfTAcctEnd`): nothing is frozen. A third script, not a
fourth.

## The tool (D)

- `shard-open`, `acct-open`, `acct-enter` and every statement (`acct-take|leave|liq|mark|split|token-*`,
  `shard-draw`, `shard-call`) refuse an object of a period below 600 (`period_holds`), and the builders refuse it
  too (`stated_by`).
- Every statement is of a time of the members' grid (`GRID_DAA = 100`, `on_grid`): a `--t0` off it is refused,
  with the two grid times beside it; `--tick-log` takes the feed's last tick on the grid (`grid_tick_pick`; a
  live feed is waited for twelve seconds at the most); with a node alone, the last grid time that leaves sixty DAA
  of the lateness, or the next, waited for. `member-run` refuses a `--grid` that does not divide 100. An entry
  (`KpfTEnterS`, kind 10) is **not** held to the grid: its time is its funder's coin's; how the two meet is a
  design choice (a coin sent at a grid time), left.
- Who states: `acct-*` refuse a claimer the kind does not allow; `shard-draw` a funder that is not the owner.
- `exec-accounts`: `dispute` now watches **every statement in its folder** (any shard's account, any shard), not
  its own shard's alone: one whose end or a row is wrong whatever the committee's prices are is disputed at that
  point (`rebuilt_wrong`: the model's `wrong_point` with the statement's own prices; a trace the model would read
  past its rows is not read), also one that stands again (Z7's shield answered right); by price, as before, the
  accounts of the round's market. `answer` (new) answers at once **any disputed end or row** in the folder, the
  funder's own (K1) or another's (Z7: the shield's right point answered while the lie can still be disputed;
  the next round disputes the lie). `liq` steps only accounts whose user or owner the funder is, at a grid time.
  Not built: answering a disputed **price** (it asks a citation of the statement's own time: members' signed
  prices, `note-write`, `stated-answer --note --seed --node`); the loop prints the commands and the deadline for
  its own statement. That is more than a day's work and needs the members' prices delivered (no command does).

## What T30's attacks do now (engine; bonds at the fixtures' terms)

| | Before | Now | Bond | Time for a watch |
|---|---|---|---|---|
| (i) an account of period 0, a note to another shard | taken at once | **refused when stated** at 0, 1, 599; at 600 taken | 0.2 KAS | 700 DAA after t0 |
| (ii) a stranger's draw | taken undisputed | **refused when stated** (both lies) | 10 KAS | none needed |
| (iii) a take that writes a leg nobody entered | taken | **still taken** if undisputed (step 4) | 0.2, then 5.2 | 700 DAA |
| (iv) a stranger's step | taken | **refused when stated**; the owner's or user's own false step still stands | 0.2 KAS | 700 DAA |
| (v) a mark below nothing | taken | **still taken** if undisputed (step 4) | 5.5 KAS | 700 DAA |
| a stranger's call with false outputs (Z1) | 10 KAS at most | **narrowed**: taken undisputed; stakes 10, 10, 50, 200 KAS on 100, 1,000, 5,000, 20,000 KAS | 1 % of the shard | 700 DAA |
| a statement off the grid (Z2) | taken | **still taken by the script**; refused by the tool | | |
| a lapsed price point | half to the pool | **half burned**; a sompi less at the burn refused; the half to the sender refused | | |

Each new refusal at its edge (`ix_`, `x_`): 599 refused and 600 taken, of an account's statement, a shard's draw
and `KpfTShardOpen`; each kind by the user, the owner and a stranger (draw: owner; 7, 8, 12, 13, 14: user; 9, 15:
user and owner; 11: all).

## What is not closed

X15 (iii), the mark below nothing, a false call's outputs and an owner's or a user's own false statement:
**step 4** (the twin that holds a statement's outputs when stated, the bond of a fifth). A shard is as safe as a
watch of its whole registry with no gap of 700 DAA (2.7 b); a liar risks 0.2 KAS a try. Z2 (the grid in the
script): the STOP above. K1's price half and Z7's price half (a shield of a right price): the loop's citation, not
built. "Nothing of worth in a shard before step 5."

## The tests

The five of `auditT30_statements.rs` turned round where step 1 closes them ((i), (ii), (iv)) and kept asserting the
defect, each with the step that closes it ((iii), (v)); five added (vi to x). Fixtures of the default build
migrated from 50 to 600 DAA in 27 protocol test files and 6 CLI test files. Arithmetic redone where it was of the
period (the user's time t0 + 2 late + 4 periods: 6,900 to 9,100; a shard's time after an entry 6,700 to 7,800; the
last time to dispute 6,650 to 7,200; T of the young rule 300 to 1,400; the claims' time; a sale's life 150 to 700;
the CLI rounds' times). Meaning changed: every test whose step or sale was a keeper's (a third key) is now the
shard's owner's; tests that answered a stranger's draw, a split, a mark or tokens out by another key "wrong at its
end" now assert it **refused when stated**; F69 and T5's lapse assert the burn where the copy kept the half; R39's
shard of a period of one block is refused, where it was opened; R54's bond of a call on 5,000 KAS is 50, where it
was 10; F104's round is the owner's, a third key's refused; the source lint of `auditT1_tests.rs` (A3) counts
`ORACLE_FEE` three times in `KpfTPoint`, where it was four (the lapse keeps nothing in the copy). Feature `two`:
one line (`two_step2.rs`: a shard it opens through `KpfTShardOpen` at 600, where it was 50). Totals: the default
build 914 tests (909 and the five added), the build with `two` 1,004; none failed.

## Not verified

Nothing was run on a node. The tool's grid waits (`--tick-log`, a node alone) were not run against a live feed or
node. Whether the burn output's 0.1 KAS at the least fits every lapse within a block's storage mass beside other
outputs (the engine took every lapse the tests built). The loop's `answer` of a row and of a shard's end was run
only through `stated-answer`'s own tests; at the command line, the end of a covered leaving.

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

