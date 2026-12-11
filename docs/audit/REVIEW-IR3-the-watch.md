# Review IR3: the watch as the target (7 December 2026)

**Scope.** The loop and its readers at `b47a42d` plus this branch's review commits: `crates/kpf-cli/src/bwatch.rs`,
`bwatch_either.rs`, `listen.rs`, `follow.rs`, `node.rs`, `bsync.rs`, `fees.rs`; the dispute windows of
`KpfStmtDisputePoint.sil` and `KpfBiState.sil`; the library's copies (`KpfLibCopy.sil`, `KpfFeeSweep.sil`,
`library create --form bilateral`); live runs 27, 35 and 36. Every form: both sides in the position (183 bytes), a side
behind a reserve (171 and 249 bytes). The acceptance measure assumes a watch catches a lie with probability 0.99
(`docs/ACCEPTANCE-BREAK-EVEN.md`, `docs/ECONOMICS-AS-BUILT.md` line 160); this review attacks that number. IR1-4 (a loop
misses positions it is not a side of) is not repeated. No script, model, builder, tool code or existing test was changed.

## Summary

| | Severity | One line | Shown by |
|---|---|---|---|
| IR3-1 | **high** | A loop without `--sync-dir` never reads a lie on the 249 form: its walk follows only the 183 form's nineteen scripts | tool test |
| IR3-2 | **high** | One coin disputes one lie a round: K lies landed together, n of them disputed (n about 12 to 19 listening, 2 to 4 polling), the rest stand; the liar pays fees only | tool test |
| IR3-3 | medium | A dispute that lands late is dismissed into the very object a right answer writes; the loop reads it as "answered right" and stops watching the position for good | engine and tool test |
| IR3-4 | medium | The library's one copy of `KpfStmtDisputePoint`, taken by an attacker's own waiting dispute, holds every duty of the round up to 180 s a lie (LIVE-36 says a minute); no replacement is sent | engine and tool test |
| IR3-5 | medium | After a gap (a restart, or a polling loop between rounds) the walk reads every newer copy spend before the lie, two answers each, with no bound: about 50 spends of 0.0095 KAS push the dispute out | tool test |
| IR3-6 | medium | Anyone merges two positions of the same two keys by nobody's signature: the bond doubles past the watch's `--bond-max`, and the next lie is not disputed | engine test |
| IR3-7 | medium | The loop applies the other side's statement at the end of its period: a free probe that shows, within a period, whether the watch is up | reading |
| IR3-8 | low | A price lie that lapses costs the watch two transactions to the liar's one: 6.4 KAS a day a position against 3.2 | reading |

## IR3-1 (high): the 249 form's lie is not read by the loop's own reading

**The attack.** A side in a position with the other side behind its reserve states a false close (the test: B closes 10
units at 7 KAS while the market is at 10, asking A's reserve for 30 KAS it does not owe). A's delegate runs as the
runbook gives the loop first (`RUNBOOK.md` 236-246, where `--sync-dir` is an addition): from its own folder, listening. The lie lands; the position's output
notification wakes the loop; the loop reads the chain, finds the position gone and walks the library's copies back to its
spender. The walk follows only the copies of `WALKED`, nineteen scripts of the 183 form (`KpfBiState`,
`KpfStmtDisputePoint`, ...; `bwatch.rs` 84, used at 2182 and 2261). The lie spends a copy of `KpfBiStateBehind`, which is
not among them, and nothing else the walk follows. So every round says "is spent ... and its spender was not found ...
the object is unread until its file is given" (2126), and nothing is disputed through the window. The test ran to 31,750
(the last time to dispute is 31,700): 22 readings of the chain, no transaction sent. The same lie on a 183 position is
read and disputed in the round it lands (`listen_cli.rs`,
`a_reorganization_undoes_the_lie_and_the_loops_dispute_and_reads_them_again`). The 249 form's own text says the opposite:
"A lie on a position with a side behind is disputed by the watch as on any position" (`DESIGN-RESERVE-EITHER-SIDE.md`,
"The loop, the watch and the Indexer follow this form"); its test begins the delegate from the Indexer's folder
(`either_watch_cli.rs` 230, `--begin-from`), which had already rebuilt the lie.

The same lists leave the 249 form out elsewhere: `shortest_period` (`bwatch.rs` 435-445) counts only 183 objects, so a
folder of 249 positions gets a slow round every 600 DAA where review T37-1 asks a third of the period (the test's first
line: "no position is watched yet").

**Cost and gain.** The liar pays a statement's fee (about 0.0095 KAS with the copy's 0.002) and its bond comes back at
the apply (1 KAS at the reference position F249-1). It takes what it states from the reserve behind the other side, up to
all that reserve holds (ECONOMICS-AS-BUILT rows 2 and 8, F249: break-even 0.99989 at 100 KAS, "free to probe"). One try every
2,601 DAA a position.

**What it does to 0.99.** For a loop without `--sync-dir`, the catch probability of its own reading on the 249 form is
**0**, not 0.99. With `--sync-dir` the Indexer on the loop's connection reads the lie (it walks every copy of the library),
but after the round's duties, a round's budget at a time (`follow::ROUND`), and the loop watches what it learns from the
next round (`bwatch.rs` 1256-1263): later, and under IR3-5's traffic later still.

**Correction (tool).** Derive the walked list from the library's names: every script that spends an object `is_watched`
covers (the 249 form's `KpfBiStateBehind`, `KpfBiStateLegsBehind`, the `...Behind` answers, deposits, merges, nets,
hand-overs and closes by both, `KpfOfferTakeBehind`, and the reserve's own scripts). One `getUtxosByAddresses` of 50
addresses still holds them. Count 249 objects in `shortest_period`. Until then, refuse `executor run` on a folder that
holds a 249 object without `--sync-dir`, in one line. No byte of any script.

**As corrected (7 December 2026).** `WALKED` holds the nineteen of 183 bytes and the twenty-eight scripts of the 249
form that spend an object the loop watches (`KpfBiStateBehind` and its twin, the answers, additions, merges, nets,
hand-overs, takings and closes by both, the takes, matches and cancels, the payers, the pay, the withdrawal and the
owner's `KpfBackedDeposit`): forty-seven addresses, one request. `shortest_period` and the listening plan count the
249 form's objects (its reserves and notes too). No refusal was needed. `auditIR3_watch_cli::ir3_1_..._refused`: the
lie is disputed in the round it lands, with no `--sync-dir`.

## IR3-2 (high): one coin, one lie a round

**The attack.** The liar holds K positions with the watched participant (any participant, a large one more so: size is
not a role, principle 4) and states a price lie on each at one grid time. Each dispute of a round goes on a coin of its
own (`one_coin`, `bwatch.rs` 1340-1345, taken first in `dispute_and_answer` 1363). The tool's test: two lies, a funder of
one coin of 1,000 KAS (enough for a hundred bonds): "dispute: the point 2, a bond of 8 KAS" once, then "the dispute of
close2.json was not sent: no coin of the funder is left this round". A dispute that fails also spends the round's coin
(IR3-4's test: the first lie's refused tries took one of two coins). The next coin is the dispute's change once it is in a
block: a listening loop runs a round when the funder's coins change, or retries at +5, +10, +20 and then every 40 DAA
(449-460); live run 34 measured landings of 3.3 to 5.2 s. From a landing to the last time to dispute less the 60 DAA kept
for landing there are about 640 DAA.

**Numbers (computed).** Disputes a window, one coin: a listening loop **12 to 19** (one a landing, or one a retry, whichever
first); a polling loop (rounds 17 to 35 s apart, LIVE-27) **2 to 4**. Every bond at once: K x b (b = 2 KAS at P183, 8 KAS in
the test), held a dispute period before a lapse gives it back. The liar's price lies lapse with both bonds back (kinds 2 to
4; IR2-1 at the engine), and its undisputed ones apply with the bond back: fees alone, about 0.0095 KAS a lie. Gain: (K - n)
lies of up to the other side's margin each (10 KAS at P183), or the reserve behind it (F249).

**What it does to 0.99.** Lies are not independent trials: the liar chooses K. p per lie is at most n/K: with K = 40, 0.3 to 0.47
against a listening loop and 0.05 to 0.1 against a polling one. `--coins N` (912-930) splits coins only when told, and nothing ties N
or the funder's total to the watched positions.

**Correction (tool).** Chain each dispute of a round on the previous send's change, as the answer is already chained on its
dispute's (1399-1402): a node takes a chain of waiting transactions, so one coin serves every lie of a round. Give a send
that failed its coin back. Alarm at the start and each round where the funder holds less than the sum of the watched
positions' bonds (each within `--bond-max`). Dispute the largest take first. No script changes.

**As corrected (7 December 2026).** Each send of a round goes on the largest coin left, the change of the loop's own
sends counted first and a coin one of them spent never taken again while the node lists it (`coin_of`, `send_with`), and
on the copy the round's last send wrote (`script`): one coin serves every lie judged wrong in a round. K per round is
every such lie, as far as the funder's coins hold their bonds and about 0.03 KAS of fees each (`DISPUTE_FEES`); the
largest bond first. A send that fails leaves its coin. Each round alarms where the funder holds less than a lie on every
watched position at once would ask. Not measured: how long a chain of waiting transactions testnet-10's node takes.
`auditIR3_watch_cli::ir3_2_..._refused`: one coin, both lies disputed in the round, the second chained on the first.

## IR3-3 (medium): a dismissal is read as a lost answer, and the position is watched no more

**The attack.** The loop records each dispute by the hash of the statement as it would stand again (`st.again()`,
`bwatch.rs` 1392). Where such a statement appears in its folder it concludes "its dispute of point k was answered right: a
bond lost, the committee's price and the loop's feed part by more than the margin" and stops the position (934-945): every
later statement on it is "not disputed: the position is stopped" until a human gives `--resume`. But
`KpfStmtDisputePoint.dismiss` writes exactly that object (`.sil` 224-285, `again = LATE_AGAIN + maxDelay` at 247): a
dispute that landed after the last time to dispute leaves the statement standing again, as a right answer does. The
engine test shows the dismissal and a right answer write one object (`1f8b7a84...`), that no dispute of it can land again
(refused at the copy's script, `.sil` 143), and that of the watch's bond of 4 KAS the liar, stater and dismisser, is paid 2
KAS and 2 KAS are burned. The tool test dismisses the loop's late dispute (landed 31,701 against 31,700) and the next round
prints the stop, keeps it in `watch-state.json`, and refuses to dispute.

How the loop's dispute lands late: the T37-6 resend (847-866) sends a dispute the node no longer holds again, unchanged,
while `now <= deadline`; a resend in the last 10 to 50 DAA cannot land in time. A busy copy is rebuilt with 60 DAA left
(1379). A congestion spike after the fee was priced on the estimate. A reorganization that moves the dispute's block past
the last time (LIVE-36's third point reads it again from the new block).

**Cost and gain.** The liar needs one of these once. It gains the lie (the other side's margin, 10 KAS at P183), half the
watch's bond (1 KAS at a bond of 2), and every later lie on that position, one every 2,601 DAA, until a human acts.

**What it does to 0.99.** After one late landing, p = 0 on that position for good. The 0.99 counts each lie alone; this
couples them.

**Correction (tool).** Stop only where the disputed object's spender is an answer script (`spender_of` names it when the
walk reads it); a dismissal is an alarm ("your dispute landed late; its bond is lost") and never a stop. The T37-6 resend
asks the same landing bound as the first send (`sign_bound`, `Bound::Land`), and kills the dispute where it cannot land.

**As corrected (7 December 2026).** Every file the tool writes of an object says the copies its transaction spent
(`by`); the loop also keeps the landing of each of its disputes. A statement it disputed that stands again stops the
position only where an answer wrote it; a dismissal (`KpfStmtDisputePoint`, or a dispute seen landed late) is an alarm
and the position is watched on; where neither is known it says so and watches on. A dispute the node no longer holds is
sent again only where the node's estimate lands it by its last time at its fee, and is killed otherwise.
`auditIR3_watch_cli::ir3_3_..._refused`.

## IR3-4 (medium): one copy holds every duty of the round

**The attack.** `library create --form bilateral` writes one copy of each script (`bilateral_cmds.rs` 615,
`bilateral_lib_genesis(1, ...)`; live runs 35 and 36 had one). An operation spends the copy; a node refuses a second
spend of it while the first waits. The attacker takes it with an operation of its own that touches nothing of the
victim's: the engine test runs the watch's dispute of B's lie and the attacker's own dispute of a right statement on a
position of its own two keys; each is valid, they share only the copy, and the attacker's point lapses with both bonds
back. Its cost: fees of 0.00751 and 0.00772 KAS and 0.002 KAS to the copy an operation. On a congested node that
transaction waits at the relay floor (LIVE-35: 802 DAA at 100 sompi a gram while the estimate stood at 115 to 700); on a
quiet one it is in the next block, so a sustained hold needs a statement of its own each block.

The loop meets the refusal by waiting for the spender, `min(60 s, (last - 60 - now) / 10 s)` a try, and building the
dispute again, three times (`bwatch.rs` 1377-1387; `node.rs` 647, 731-743): **up to 180 s for one lie**, and the round's
every later duty (other lies, applies, the 249 form's duties, liquidations, the registry) waits behind it. LIVE-36 says
"up to a minute". The tool test: four tries of the first lie, 2-s waits, and the second lie's dispute sent 6.0 s after the
first try, in the same round. The tool sends no replacement of the waiting transaction; the one-copy alarm is said once a
process (2013-2015).

**What it does to 0.99.** Under congestion, every dispute of the library fails for as long as one floor-fee transaction
waits; two watchers share the copy, so their misses are one event, not two independent tenths.

**Correction (tool).** On "already spent by transaction X in the mempool" for a copy, send the dispute as a replacement of
X (the node's replace-by-fee submission, to be confirmed on testnet-10) at the estimate it already computes: it outbids a
hold at the floor. Never wait inside the round: go on to the next duty and retry in a round soon. Write four copies of
`KpfStmtDisputePoint` and `KpfBiState` at `library create --form bilateral` (one `KpfLibCopy` transaction makes up to 8,
`.sil` 36); `tcmds::found` already takes a free one.

**As corrected (7 December 2026).** No wait inside the round (`point_sent`): on a copy held by a waiting transaction
the dispute goes on the copy the loop's own transaction wrote, else on another copy (`--scripts`, or one at the node no
waiting transaction spends), else it is sent as the replacement of the transaction that holds the copy
(`submitTransactionReplacement`, at the node's estimate; to be confirmed on testnet-10); what is refused after that is
tried in a round soon. A dispute of the loop's own that waits at a fee the estimate no longer lands in time is built again
at the estimate and sent as its replacement (`replace_stuck`). Not done: four copies of `KpfStmtDisputePoint` and
`KpfBiState` at `library create` (it changes the genesis and its pins; `library copy` writes more).
`auditIR3_watch_cli::ir3_4_..._refused`.

**As corrected (7 December 2026, rebuild C).** `library create --form bilateral` writes four copies of
`KpfStmtDisputePoint` and of `KpfBiState` (`bilateral_build::FOUR_COPIES`; a genesis of one copy each, 132 outputs),
within a block's storage mass at the tool's least of 12 KAS a copy (docs/DESIGN-IR-CORRECTIONS.md, "As built, rebuild
C"). A dispute spends no other copy.

## IR3-5 (medium): newer traffic is walked before the lie, with no bound

**The attack.** The walk takes the copies' transactions the newest first by the chain's order, and while a watched
object's spender is unread no bound stops it (`bwatch.rs` 2209-2272, the cap at 2232). Each transaction costs a
`getBlock` of its accepting chain block and one of the merged block holding it. The test: the delegate read the chain at
31,000 and stopped; the lie landed at 31,010, then 60 spends of the copy of `KpfBiDeposit`, one a chain block; back at
31,200 the first round asked **122 `getBlock`** before its dispute. Review T35-3 made the walk find the lie; it did not
bound its time.

**Cost and gain.** An attacker's spend of a walked copy (its own deposit, merge or statement) costs 0.002 KAS to the copy
and a fee, about 0.0095 KAS. At 0.63 s an answer (LIVE-36's Indexer: 118 answers in 74 s), the 640 DAA left after a landing
hold about 100 answers: **about 50 spends, 0.5 KAS,** push the dispute out of its window. A polling loop reads 170 to 350
blocks of traffic each round (17 to 35 s apart): one spend a block costs 1.6 to 3.3 KAS and 214 to 441 s of walking. A loop
that restarts after a gap of G seconds walks the library's own traffic of G before a lie that landed early in it. A
listening loop woken within a second of the lie meets about ten blocks: about 20 answers, which it survives.

**What it does to 0.99.** For a polling loop, and for any loop just restarted, the attacker buys a miss for about 0.5 KAS a
window; the gain is IR3-1's or the other side's margin.

**Correction (tool).** Walk first the copies of the scripts that can spend the gone object (a position: the state, deposit,
merge, net, hand-over, offer-take and close-by-both scripts and twins; a statement: the dispute, apply and void scripts),
then the rest. Read the accepted transactions' inputs in the chain answers themselves where the node gives them (the
reference reads every transaction), which finds a watched outpoint's spender in one pass. Keep the walk under a time
bound, owing the rest to a round soon as the registry's reading does.

**As corrected (7 December 2026).** The walk takes the copies of `WALKED_FIRST` (`KpfBiState`, `KpfBiStateBehind`,
`KpfBiStateLegsBehind`, `KpfStmtDisputePoint`: a spend whose window closes) before every other, the newest first; while a
spender is unread it reads 32 outpoints a round at the most (`WALK_UNREAD_MAX`), the rest owed to a round soon from where
it stopped; once every spender is read it reads no other traffic that round. Not done: reading the accepted
transactions' inputs from the chain answers (the node's answer shows ids alone). `auditIR3_watch_cli::ir3_5_..._refused`:
2 answers before the dispute, where there were 122.

## IR3-6 (medium): a merge by nobody raises the bond past `--bond-max`

**The attack.** A loop disputes no statement whose bond passes `--bond-max` (`bwatch.rs` 1006-1010; `bwatch_either.rs`
581-583). The bond is twice the lesser margin (or the counter margin asked of the stater) at the position's rate
(`KpfBiState.sil` 214-226). Two positions of the same two keys are merged by nobody's signature (`KpfBiMerge`, anyone
paying), and the merged margins are the sums. The engine test: two positions of bond 4 KAS, merged by a third key for a fee
of 0.008744 KAS and 0.002 to the copy; B's close of the one position states a bond of 8 KAS. A watch run with
`--bond-max 4`, each position's bond when entered, alarms and does not dispute.

**Cost and gain.** About 0.011 KAS. The gain is the lie on the merged position. p = 0 there unless a human reads the alarm
and disputes by hand within 60 to 70 s.

**Correction (tool).** Bound by `--bond-max` the price points alone, where the committee's citation could answer the loop's
dispute right. An end or a row is judged exactly: its dispute is answered wrong whatever the committee says, and the bond
comes back with half the liar's. Alarm where a watched position's bond passes `--bond-max` when the position is learnt,
before any statement.

**As corrected (7 December 2026).** `--bond-max` bounds a price point's dispute alone (`over_bond_max`); an end or a
row is disputed whatever its bond. A watched position whose statement could carry a bond above it is said each round,
before any statement. Without `--bond-max` the bound is the largest bond a statement on what the loop watches can carry,
counted each round. `bwatch::tests::ir3_6_bond_max_bounds_a_price_point_alone`,
`auditIR3_watch_cli::ir3_6_a_bond_above_bond_max_is_said_before_any_statement`.

## IR3-7 (medium): the loop's applies show whether it is up

**The attack (reading).** Duty 5 applies a statement of the other side's that stood its period, "a statement left unapplied
freezes the position" (`bwatch.rs` 1141-1154; `bwatch_either.rs` 618-628), from the watch's funder key, in the round its
period ends. The other side states a RIGHT statement and does not apply it: if the watch's key applies it within a round
of the period's end, the watch is up; if not, it is down. Its cost: a statement's fee (about 0.0095 KAS), its bond back at
the apply, the watch paying the apply. One probe every 2,601 DAA a side a position, with an answer within about 65 s. The
next statement is the lie, timed to the gap: ACCEPTANCE's own row, "the loop's own transactions must not show when it is
down", and Z9's +25 KAS a day against a reserve of 100 KAS with a daily gap of five minutes.

**What it does to 0.99.** The two watchers "each up nine tenths" become two watchers whose gaps the liar sees and waits
for: p becomes the chance that a watch comes back before the lie's window ends, not 0.99.

**Correction (tool).** Apply the other side's statement only when the watched side needs the position (its own statement,
liquidation, addition or close, chained before it), or at a random time well after the period. Nothing the loop sends at
a fixed delay from an event the other side controls.

**As corrected (7 December 2026).** The other side's statement that stood is applied at a time of the loop's own
drawing, below one dispute period after its period's end (`apply_delay`: a hash of a number the loop draws once and
keeps in its state, and of the statement); its own at once. Not done: an apply held until the watched side needs the
position. `bwatch::tests::ir3_7_an_apply_is_at_a_drawn_time`.

## IR3-8 (low): a price lie that lapses costs the watch twice the liar's fees

**The attack (reading, with the engine's fees).** Each price lie on a bilateral position is disputed (0.00751 KAS) and,
unanswered, lapsed (0.00772 KAS), each with 0.002 KAS to the copy: 0.0192 KAS for the watch against about 0.0095 for the
liar, whose bonds come back. At 332 tries a day a position: **6.4 KAS a day for the watch, 3.2 for the liar**; 255 KAS a day
for a delegate of 40 positions.

**Correction (tool).** Lapse only when the watched side needs the position: the point stays disputed and frozen meanwhile,
and nothing the liar can do with it pays (a citation answers its wrong price wrong).

## Checked, no finding

- **Hostile chain data** (`bwatch.rs` 1640-1940, `node.rs` `chain_tx`): every index into a spender's arguments stands behind
  a length check, `num` refuses more than 8 bytes, the walk recomputes each fetched transaction's id, and a round's error
  is an alarm with the next round to follow (373-376, 418-425). No panic found on the paths read. What reaches the loop
  passed consensus.
- **A right statement disputed by the loop.** That needs the loop's feed more than the tolerance and 16 basis points (66) from
  the committee's at the stated time. LIVE-27's feed moved 10 basis points in 30 s at the 99th percentile, and its two
  venues differed by 19.1 at most. Only a jump, or a gap in the loop's log at t0 (then t0 +/- 100 is read, `bwatch.rs` 741),
  gives it. Its consequence is the stop of IR3-3, keyed rightly there.
- **Fee priority.** The loop's dispute pays the estimate to land by its last time and is refused where it cannot
  (`fees.rs` 156-188). Pushing it out means full blocks: at the 100-sompi floor, 10 blocks a second of 500,000 grams cost 5
  KAS a second (about 350 KAS for a 70-s window), and 5,000,000 x X sompi a second outbid a `--fee-max` of X. Organic
  congestion is IR3-4's case.
- **Reorganizations** (LIVE-36, third point): followed as the reference follows them. The one new effect is IR3-3, a
  dispute accepted again after its last time.
- **A delegate's funds.** A delegate holds no key of the participant's (`bwatch.rs` 285-292): a lie draws on it only the
  bonds and fees of IR3-2 and IR3-8.
- **Restart past the node's retention.** The reading stops (`follow.rs`, `gap`), the loop alarms every round and reads
  nothing until `--from-now` or `--begin-from`; after `--from-now`, an object spent before is unread (IR3-1's alarm). Said,
  and not silent.
- **Z7's price half** (a liar's shield of its own right price): still not answered by the loop (`bwatch.rs` 1091,
  `bwatch_either.rs` 664-668). Known since step 1 (`DESIGN-STEP1-HARDENING.md`); listed below and not counted again.

## What the catch probability rests on

| Component | Measured or computed | Source |
|---|---|---|
| The window | 700 DAA from t0; about 640 left at a landing, less the 60 kept to land | `KpfStmtDisputePoint.sil` 143; `bwatch.rs` 1379 |
| Round time, listening | 3.6 to 4.9 s from a landing to the dispute | LIVE-36 |
| Round time, polling | 17 to 35 s a round; 48 s the first | LIVE-27 |
| The walk | at least 2 answers a newer copy spend, no bound while a spender is unread: 122 for 60 | IR3-5 test |
| A busy copy | up to 180 s a lie, every duty behind it | IR3-4 test |
| Copies | one of each script a library; up to 8 more a `library copy` | `bilateral_cmds.rs` 615; `KpfLibCopy.sil` 36 |
| Coins | one dispute a coin a round: 12 to 19 a window listening, 2 to 4 polling | IR3-2 test and arithmetic |
| Bonds | K x b at once, back after a period | `KpfStmtDisputePoint.sil` 153-221 |
| `--bond-max` | raised past by anyone's merge for about 0.011 KAS | IR3-6 test |
| Fee priority | dispute priced to land; full blocks cost 5 KAS a second at the floor | `fees.rs`; arithmetic |
| Form coverage | 0 on the 249 form without `--sync-dir` | IR3-1 test |
| Uptime | **not measured**; 0.9 a watcher is assumed | ACCEPTANCE |
| Independence of two watchers | **does not hold**: one copy, one library's traffic and one probe serve both | IR3-4, IR3-5, IR3-7 |
| Detection of downtime | one dispute period and a round (about 65 s), for a statement's fee | IR3-7 |
| After a gap | a lie whose window passed stands (alarmed, never applied by the loop); the first round walks the gap's traffic | IR3-5 |
| A stop | one late landing stops a position for good | IR3-3 |
| Price shields | the loop alarms and does not answer | Z7, known |

Read together: in ordinary times, with one lie at a time, a listening loop with `--sync-dir`, several copies and coins
can come near the assumed 0.99. An attacker who chooses the time and the number of lies does not face that number. It
faces 0 on the 249 form's own reading (IR3-1), n/K for K lies at once (IR3-2), 0 under congestion (IR3-4), 0 after a late
landing (IR3-3) or a merge (IR3-6), and about 0.5 KAS a window against a polling or restarted loop (IR3-5), with the
watch's downtime visible to it for free (IR3-7). Every correction above is the tool's alone.

## Tests added

- `crates/kpf-protocol/tests/auditIR3_watch.rs` (three tests, `[[test]] auditIR3_watch` at the end of the crate's
  `Cargo.toml`):
  `ir3_3_a_dismissal_writes_what_a_right_answer_writes_and_nothing_disputes_it_again`,
  `ir3_6_a_merge_nobody_signs_raises_the_bond_past_a_watchs_bond_max`,
  `ir3_4_the_one_copy_is_taken_by_an_attackers_own_dispute`.
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR3_watch`:
  3 passed.
- `crates/kpf-cli/tests/auditIR3_watch_cli.rs` (five tests, `[[test]] auditIR3_watch_cli` at the end of the crate's
  `Cargo.toml`; the harness copied from `listen_cli.rs` and `either_watch_cli.rs`):
  `ir3_1_a_loop_without_the_registrys_folder_never_reads_a_lie_on_the_249_form`,
  `ir3_2_one_coin_disputes_one_lie_a_round`, `ir3_3_a_dismissed_dispute_stops_the_watch_of_the_position`,
  `ir3_4_a_busy_copy_holds_every_duty_of_the_round` (6 s of real waits),
  `ir3_5_newer_copy_traffic_is_walked_before_the_lie`.
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR3_watch_cli`:
  5 passed (10.3 s).

Each test passes when its attack succeeds. Each is to be turned round when its correction is built.

Turned (7 December 2026, docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool"): the five of `auditIR3_watch_cli` are now
`ir3_1_..._refused` to `ir3_5_..._refused`, each keeping its attack and showing it fail, beside two new
(`ir3_6_a_bond_above_bond_max_is_said_before_any_statement`, `ir4_6_...`); the three of `auditIR3_watch` stay as they
are, facts of the scripts the tool now meets.
