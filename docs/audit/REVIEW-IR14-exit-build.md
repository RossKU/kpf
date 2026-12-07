# Review IR14: one exit, as built (8 December 2026)

**Scope.** `55d45a1..b34ddc2` (branch `par/exitb` merged into `push/clean`), the five build commits `5d57681..6963f65`:
the sixteen scripts (`KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`; the three close answers; the two 183
price answers; `KpfStmtVoid`; the two withdrawal answers; the four matches; `KpfOfferPlaceBilateral`), the model and
builders (`exit.rs`, `bilateral.rs`, `either.rs`, `bilateral_build.rs`, `either_build.rs`), the tool (`exit_cmds.rs`,
the loop's job `exits` in `bwatch.rs`), the tests `auditX1_exit.rs` and `exit_cli.rs`, and `docs/DESIGN-EXIT-ONE.md`
(second writing and "As built") against `docs/audit/REVIEW-IR12-exit-design.md`. Also read: `KpfStmtApply`,
`KpfBiApplyWithdrawBehind`, `KpfLibCopy`, `KpfFeeSweep`, the attest's spread rule (`committee.rs`), and rusty-kaspa
v2.1.0's mempool ranking (`mining/src/mempool/model/frontier/feerate_key.rs`, `consensus/core/src/mass/mod.rs`). Nothing
sent to a node. `docs/PRINCIPLES.md` holds over this page.

Marks: **(m)** measured by the test named; **(c)** computed here with `node -e`; **(e)** estimated. Ten DAA a second.
Words as the design's: the user, the counterparty, an Executor; R the bond of the side's close; F the coins a ticket
holds; s a citation's spread; x a price members signed, c the price a note says; q the room past a level (g/2).

**What holds.** Of the three Highs of review IR12, two are closed outright and the third wherever the bond is 0.9 KAS or
more. No statement lands before its time; a stranger writes no time, and the counterparty only its own (m:
`auditX1_exit`, `ir14_6_a_strangers_late_exit_on_249_holds_nothing`). F is out of every stake, and the late cut at R = 2
is 0.475. And half the tolerance proves the crossing at the engine, with the lowest note a quorum allows
(`ir14_3_half_the_tolerance_proves_the_crossing`: members at 9.5952 let a stop at 9.60 stand at its line, members at
9.60 do not). The ticket's binding does what the founder asked (Checked 5). The findings concern small positions, the
tool's loop around the ticket, and what a ticket of 0.2 KAS weighs.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR14-1 | high | engine, CLI | Where R is below 0.9 KAS, a failed execution costs its stater less than the ticket, and the loop renews the ticket without end. A stranger's exit dated two grid times back loses the late cut, 0.1 KAS at R = 0.4; the ticket's 0.2 stays in the position; the counterparty's own close takes it with one more entry to itself, answered RIGHT. Per round: the user -0.221 KAS, the stranger -0.120, the counterparty +0.2. The design's limit (three renewals in a row) is not built, and the tool says the bound is 0.2 |
| IR14-2 | low | engine | A match stamps the later landing made even, and neither the fixed part nor `hu` binds the counterparty: A's orders landed at 7,001 and 7,002, matched with B's and with C's, give two positions stamped 7,002 whose tickets fit each other |
| IR14-3 | low | CLI | The loop calls a live ticket dead while the counterparty's statement stands on its position, spends it, and places one again when the statement comes back |
| IR14-4 | low | reading | A rebuild of the close by both without `--previous` or `--dir` leaves the previous partial valid (IR12-7 closed only with the flags) |
| IR14-5 | medium | engine | A ticket of 0.2 KAS weighs 200,000 grams of storage; its transactions pay the relay floor on compute alone, so the mempool ranks them at 4 to 9 sompi a gram against the floor's 100. Two tickets fill a block's storage. Ranked as others are, a placement pays 0.243 KAS, more than the ticket |
| IR14-6 | low | reading | Until `library copy` runs, the library holds one copy of the offer script and of the two 249 state scripts, and nothing tells its creator. Anyone holds the offer script's one copy by spinning a note of its own through `replace` |
| IR14-7 | low | reading | Defaults: without `--epoch-table` the loop disputes another key's exit only beyond 28 bp (IR12-3's loop half open); a delegate's loop runs no `exits` unless told; the job's bonds are counted a round |

---

## IR14-1 (high): a failed execution costs less than the ticket on a small side, and the loop renews without end

**Path.** Four facts, each as built.

1. **A late statement is judged by nobody.** A stranger states the user's close through the ticket at a price past the
   line and a `t0` two grid times back. `KpfBiState` checks the trigger against the price the stater writes (218-229),
   not the market's. The statement lands late and anyone voids it at once (`KpfStmtVoid.sil` 159).
2. **The cut a stranger loses is 0.1 KAS below R = 0.5.** The void pays the ender `ENDER_PAY` (0.1) and burns a quarter
   of the rest, raised to `ENDER_PAY` (235-253). As its own ender the stranger loses `max((R - 0.1)/4, 0.1)`. The tool
   bounds F by `exit::fee_cap(R) = max((R - 0.1)/4, 0.2)` (`exit.rs` 220) and writes 0.2 at the least (`fee_of`,
   `exit_cmds.rs` 353). It says "at most the late void's cut of your side's close, 0.2 KAS" (344), where the cut is 0.1.
3. **The ticket's coins stay in the position, for whoever ends it.** This is review IR12-2's correction: on a void, a
   wrong answer or a lapse, F stays in the position. Since this build, a side's own close may hold one more entry to
   itself (`KpfBiAnswerClose.sil` 374-383; `KpfBiState` bounds it by what the position holds, 278). So the
   counterparty's own close takes every F that failed executions left there. Otherwise whoever applies the end takes it.
   The user's own close, as the tool builds it, leaves F to the applier (`bilateral_cmds.rs` 1775).
4. **The loop renews without limit.** The job `exits` gives every live side with no ticket a new one at the folder's
   levels (`bwatch.rs` 2968-2990). Nothing counts tickets spent by statements that did not stand. The design's
   mitigation for exactly this case is not built: "the tool says so, and renews a note after a failed execution three
   times in a row at the most, and not while a dispute lapses" (2.7).

R is below 0.9 KAS where the lesser margin is below 4.5 KAS at the 10 % bond rate. That happens through `--small`
orders, through the counterparty's own withdrawal of its margin toward its maintenance (positions under about 90 KAS of
notional at 5 %), or after a net that scales the counter margins down (review T32-5: "a false close stakes as little as
0.2 KAS").

**Numbers** (m, `auditIR14_exit.rs`, `ir14_1_late_exits_drain_a_small_positions_tickets`). A long 2 units at 10 against
B, 2 KAS each: R = 0.4 KAS, `fee_cap` 0.2.

| Round | What happens | The position holds beyond its margins |
|---|---|---|
| 1 to 3 | the user's ticket of 0.2; D states it at the line with `t0` = 6,500, landing at 6,800; D voids it, paid back 0.3 of 0.4 | 0.2, 0.4, 0.6 |
| then | B's own close at the market, the dues and 0.6 KAS more to B: `KpfBiState` takes it; point 0 disputed, `KpfBiAnswerClose` answers RIGHT and refuses WRONG; applied, B is paid its due, 0.6 and its bond | 0 |

A round's fees (m): the exit 4,883 bytes, 0.00977 KAS; the void 3,000 bytes, 0.00629; 0.002 left in each copy. The
user's placement: 9,308 bytes, 0.0186 KAS, and 0.002.

| R (KAS) | F the tool writes | the stranger's cut | D and B together, a round, before fees (c) |
|---|---|---|---|
| 0.2 to 0.5 | 0.2 | 0.100 | +0.100 |
| 0.6 | 0.2 | 0.125 | +0.075 |
| 0.8 | 0.2 | 0.175 | +0.025 |
| 0.9 and above | the cut | the cut | 0 or less |

At R = 0.4, net of fees, a round costs the user 0.221 KAS (the ticket and its placement) and D 0.120. B gains 0.2 at its
close. D and B as one party net +0.080 a round, at the pace of the user's loop. The counterparty can also execute with
its own key (`ir14_1_the_counterpartys_own_late_exit_pays_it`): its cut is credited to the user's margin with no least,
0.075 at R = 0.4, and it nets +0.125 a round. It writes its own time, though, so it can do this once per 2,601 DAA. On
249 bytes, the in-position side's own close may hold the extra entry only where its due is nil. There the applier takes
the coins, and the counterparty must win that race.

**Proposed correction.**

1. **The loop counts.** Per side, count the tickets spent by statements that did not stand (voided, answered wrong,
   lapsed). Renew at most three in a row, and say why the side has no ticket. Renew nothing while a point of its
   position lapses. (The design's own 2.7.)
2. **The bound is the true cut.** `fee_cap` uses the void's cut of a stranger, `max((R - 0.1)/4, 0.1)`. Below R = 0.9,
   where no ticket of 0.2 is within it, the tool says so before it signs, and the loop gives such a side no ticket
   unless the participant asks.
3. **For the script.** In the next rebuild, the void, the wrong answer and the lapse credit the note's coins to the
   margin of the side the note was of. These are the coins the statement held beyond the position, read from `outs`
   shown, as the close answers read it. Then no failed execution feeds anyone's close or apply. This is IR12-2's "for
   more bytes" option, and it also frees the note's value from the cut (IR14-5).

## IR14-2 (low): one stamp, two positions

**Path.** (E) writes each side's time as the later landing of the two orders, `ts + ts % 2` (`KpfOrderMatch.sil` 283 and
its three siblings). The fixed part binds the terms and the legs, and `hu` adds the user's time, and on 249 bytes its
reserve. No key of the counterparty is bound, by design (IR12-6). So two positions of the user's side have one `hu`
wherever their terms, units and entry are alike and their later landings round to one even number: equal, or d and d + 1
with d odd. A user's two orders that land in one block or in two consecutive ones, each matched with an earlier order of
a different counterparty, do so. The design counts only "the same DAA score, which nobody controls"; the rounding makes
it two, and the user's own quick orders make it common.

**Numbers** (m, `ir14_2_one_ticket_fits_two_positions_of_one_stamp`, at `KpfOrderMatch`). A's orders landed at 7,001 and
7,002; B's at 6,900 and C's at 6,950; both positions are stamped 7,002. A's ticket of the position against B is executed
by a stranger on the position against C. A ticket at 9.30 of the second is live on the first.

**What it changes.** Tickets at the panel's levels are interchangeable, so the harm is small. It shows where levels are
set per position by hand: `position exit --position P2 --stop 9.30` may close P1 at 9.30, and `--replace` on one
position spends the other's ticket (`tickets_of` takes any ticket live on the position). A dead ticket of a closed
position stays live on its twin, and the loop keeps it there.

**Proposed correction.** Tool only: refuse a ticket whose `hu` another position of the folder shares unless the levels
are the market's, and say so. A script fix would have to bind something of the birth that two matches never share, such
as the later order's outpoint in the moving part. The design weighed that and declined it for its cost (2.2's table,
last row: all 33 scripts that read the layouts). Not recommended.

## IR14-3 (low): the loop spends a live ticket under the counterparty's statement

**Path.** The job takes as positions only the objects that are positions (`pos_of`, `exit_cmds.rs` 112-118; `bwatch.rs`
2828). While a statement of the counterparty's stands, the position's file is that statement. The user's ticket "is dead
(of no live position side of the folder ...)" (2953) and is spent by a `replace` with nothing out. If the statement
comes back (voided, wrong, lapsed), the side has no ticket, and the next round places one by `placeMany`. The design's
table, and the tool's own text, say the counterparty's statement that comes back leaves the ticket standing (2.2).

**Numbers** (m, `auditIR14_cli.rs`, `ir14_3_the_loop_spends_a_live_ticket_under_the_counterpartys_statement`). B's own
close stands on the position. A's ticket fits the position that statement binds (B writes B's time alone). A's loop says
"is dead" and spends it in one `replace`. The cost of each of the counterparty's statements: two transactions (about
0.019 KAS each at the floor, and 200,000 grams of storage: c, from IR14-5's measures), plus the stop down from the
statement's end until the placement lands, a loop round and a block, and IR14-5's wait under load.

**Proposed correction.** A ticket is dead only where neither a position of the folder nor the position a standing
statement or disputed point binds (`on`) holds it. Such a ticket is kept, and only said.

## IR14-4 (low): a rebuild of the close by both without the flags leaves the last partial valid

**Path.** `previous_coin` finds the previous partial only through `--previous FILE` or a file kept in `--dir`
(`exit_cmds.rs` 552-569). The partial written to the out folder is not read back. A second `--ask-counterparty` without
either flag funds the new partial with the funder's first coin (626). That coin is either the previous partial's coin,
so the two conflict and the counterparty chooses between them, or another coin, so both stand. The tool says so in words
(703); review IR12-7's correction holds only with the flags.

**Proposed correction.** Read the previous partial of the same position from the out folder as from `--dir`, or refuse a
second ask of a position whose earlier partial's coin is unspent, unless `--force`.

## IR14-5 (medium): a ticket's storage mass, and how the mempool ranks it

**Path.** A ticket is an output under a covenant, so two storage units: `4 x 10^12 / v` grams, 200,000 at 0.2 KAS (m).
The builders pay the relay floor on compute and transient mass (`FeeMode::Relay`; `tx.rs` 15-17), which is 200 sompi a
byte here, and nothing for storage. The mempool ranks a transaction by its fee over the greatest of its normalized
masses, storage among them (`FeerateTransactionKey::from_tx`, `Mass::normalized_max`, storage cofactor 1). Ticket
transactions so rank far below everything that pays the floor.

**Numbers** (m, `ir14_5_storage_mass_and_one_copy`):

| Transaction | Bytes | Storage (grams) | Fee (KAS) | Its rate by the mempool's measure |
|---|---|---|---|---|
| place one ticket of 0.2 | 9,308 | 243,400 | 0.0186 | 7.6 sompi a gram (the floor: 100) |
| `placeMany` of two of 0.2 | 9,530 | 443,400 | 0.0191 | 4.3 |
| `replace` of one into one (0.2) | 9,358 | 203,400 | 0.0187 | 9.2 |
| `placeMany` of three of 0.27 | 9,722 | 487,844 | 0.0194 | 4.0 |

(c) A block's storage takes two tickets of 0.2 KAS, network-wide. Three need 0.27 KAS each, nine 0.79. Paid at the floor
on its storage, a placement costs 0.243 KAS, more than the ticket. A `replace` of three new tickets of 0.2 is beyond a
block (600,000 grams); the loop falls back to fewer (`move_tickets`).

**What it changes.** On an idle chain, nothing. Under load, when blocks fill at the floor, a ticket's placement or
renewal waits behind every transaction that pays it. The design's "the stop down 3 to 5 s" (2.9) holds only on an idle
chain, and the busy moments are the ones in which stops matter.

**Proposed correction.**

1. Separate F from the note's coins: pay the fee from a field (`gift`, now held to 0) and return the rest to the side at
   the close. A ticket can then hold 1 KAS (40,000 grams, eleven a block, about 0.083 KAS at the floor on its storage)
   and pay 0.2. This goes with IR14-1's correction 3, which keeps the larger coins out of any surplus.
2. Until then, use `FeeMode::Priority` for ticket transactions when the mempool is full, and say what it costs.
3. Qualify "3 to 5 s" in the design and the tool's text.

## IR14-6 (low): one copy before `library copy`, and nobody told

**Path.** The genesis holds one copy each of `KpfOfferPlaceBilateral`, `KpfBiStateBehind` and `KpfBiStateLegsBehind`;
`EXIT_COPIES` names them only in `bilateral_build.rs` (96) and a test. `library create` names the copies of review IR10
and not these. The design said "and the tool says so", and the "Not built" list leaves the three transactions to the
creator. Until they run:

- every place, cancel, refund, `replace` and `placeMany` of every offer and ticket of the registry goes through one
  copy, one a block;
- every statement on a 249 position goes through one copy of its state script.

A `replace` of one's own note into one is valid at any time and needs no anchor. It holds the offer script's copy for
0.0187 KAS and 0.002 left in the copy a block (m). A note of 10 KAS weighs 4,000 grams, so it spins at about 148 sompi a
gram (c) and outranks every ticket transaction (IR14-5). `KpfLibCopy.copy` needs no signature: anyone who pays a copy's
value for each breaks such a jam, but nobody is told to.

**Proposed correction.** `library create` writes the three copy transactions, or says that they are to be run; `library
status` reports a script of `EXIT_COPIES` with fewer than four copies.

## IR14-7 (low): the defaults

- **The loop's band.** Without `--epoch-table` the loop judges another key's exit at the most spread a citation may say
  and its margin, 12 + 16 = 28 bp (`spread_known`, `bwatch.rs` 1377-1388). A stop at 9.60 then stands undisputed with
  the feed 2.9 bp above the level. With the table given it is 26 bp and 0.9 bp. IR12-3's second half is closed only
  where the participant gives the table. Correction: read the committee's table from the registry's folder or the chain,
  as the posts do, and judge at 26 bp by default.
- **A delegate.** Its default jobs are `keep` and `watch` (`bwatch.rs` 370). The design calls the job `exits` "open to a
  delegate", so a delegate's loop executes nobody's ticket unless `--jobs` names it. Said, not changed.
- **The bonds.** `--exit-bonds` (20 KAS) counts a round. Statements stand about 70 s, so at the default up to about 140
  KAS is staked at once (c), as review IR9-6 found for the take job. Correction: one budget over the statements not yet
  applied.

---

## `placeMany`: the limit

Every place, cancel, refund, `replace` and `placeMany` spends a copy of the whole offer script (m: one placement 9,308
bytes). At the relay floor a byte costs 200 sompi. Sizes are measured with `kpf-artifacts size` on copies of the source
whose only change is the bound of `placeMany`'s loop (and of `replace`'s new notes where said).

| `placeMany` at most | Bytes | Against 8,241 | Fee of every offer operation (c) | Tickets a transaction fits |
|---|---|---|---|---|
| 9 (built) | 8,241 | | +0.0129 KAS against 1,789 | 2 at 0.2 KAS; 9 at 0.79 |
| 6 | 7,083 | -1,158 | -0.0023 | |
| 4 | 6,311 | -1,930 | -0.0039 | |
| 3 | 5,925 | -2,316 | -0.0046 | 3 at 0.27 KAS |
| 2 | 5,539 | -2,702 | -0.0054 | 2 at 0.2 KAS |
| 2, `replace` writing at most 2 | 5,152 | -3,089 | -0.0062 | |
| none (`replace` alone) | 4,421 | -3,820 | -0.0076 | |
| before (place, cancel, refund) | 1,789 | -6,452 | -0.0129 | |

**Recommendation.** Two notes a `placeMany` and two written by a `replace`, at 5,152 bytes. That is everything a ticket
of the default 0.2 KAS can use, since a third does not fit a block's storage. It takes 3,089 bytes, and 0.0062 KAS, off
every offer operation of every user. Three only if the fee review raises the default ticket to 0.27 KAS or more (5,925
bytes). Nine only with IR14-5's correction 1, where a ticket holds about 0.8 KAS or more. The growth itself is worth it
at two: `replace` makes moving a stop one transaction, and keeps a dead ticket from standing (IR12-9).

---

## Checked, no finding

1. **IR12-1, a future `t0`.** `require(tx.daa >= t0)` stands in the three state scripts for every kind. A stranger's
   exit dated ahead is refused at the copy alone (m: `auditX1_exit`). A stranger writes no time on either form. The
   counterparty states only at or after its own time and writes it. A stranger's late exit on 249 bytes is voided, and
   the position comes back with its own hash and the ticket's coins; A's own close passes at the next grid time (m:
   `ir14_6`). No path writes the user's time but the user's own statements, (D) and its hand-over. Each is at most t0 +
   2,601 with t0 at most the lock time.
2. **IR12-2, no profit from a late statement, at R of 0.9 KAS or more.** The bond is the rule's (m), and the cut a
   stranger loses (0.475 at R = 2, 0.225 on P249-1: m, `ir14_6`) is at least F. Below 0.9: IR14-1.
3. **IR12-3, half the tolerance.** At the engine, with the testnet's spread of 10 bp and the attest's rule (`|x - p| B
   <= p s`): members at 9.59517116 allow a note at 9.58558558, which answers a stranger's stop at the line (9.576)
   RIGHT; members at 9.60 allow no note below 9.5904096, which answers it WRONG; a note a sompi lower is not written (m:
   `ir14_3`). So a stop that stands at its line proves the quorum signed at least 5.03 bp below the level, and 1.03 bp
   at the largest spread g/4 = 12 (c). The counterparty is held to s in its own favour and so to the same bound; its
   shade is 2s at most (m: `auditX1_exit`, 12 bp answered WRONG).
4. **IR12-5 on 249 bytes.** Both close answers refuse another key's close of a side in the position below its
   maintenance and the tolerance more; the side's own pays the fee there (m: `auditX1_exit`). On 183 bytes every close
   there is wrong, as before. A counterparty stating such a close at a price in the user's favour (within g against
   itself) may pass the line. That costs it up to g of the notional for F, which does not pay.
5. **The binding.** These leave the ticket alive and executable at the engine (m: `ir14_4`): an addition by anyone; the
   counterparty's late own close voided, its time written and the user's margin credited; its hand-over away and back;
   its mark given back (`KpfBiApplyWithdrawBehind.back` writes the stater's time alone). The user's own hand-over away
   and back raises its time and ends the ticket. (D) and (E) keep T rising at every live state. The one way back left
   (besides IR14-2) is the design's own: a merge and a net of positions the user entered that rebuild the old legs with
   the old time, which the tool's clean-up spends first.
6. **The fee entry read from the outputs.** `ob` must hash to the statement's `outs`. The extra entry is accepted only
   for kind 4, only as the last, only to the stater. `KpfBiState` fixes it at exactly F for an exit through a ticket and
   bounds it by what the position holds otherwise. A liquidation's outputs stay exact. No answerer can flip a right
   close or pass a wrong one by the outputs; the dues before the extra entry are the end's. A stranger's exit cannot
   take a leftover (its last entry is F); the extra entry of a side's own close is IR14-1's path.
7. **`replace` and `placeMany`.** The key signs the whole transaction. Every note spent is rebuilt with that key, so no
   other key's note is spent. `OpCovInputCount(id) == k` leaves no other object of the id in the transaction. An offer
   becomes a ticket, or back, only by its own key. No take of a ticket passes (`to` is `EXIT_MARK` and a time). Notes
   placed by `replace` need no anchor; each still holds its coins.
8. **Interplay.** The exit builders write the position's legs in the payload (review IR13). `P_PRICE` lapses at t0 +
   2,500, within t0 + 2,601. The exposure rule takes no exit. A called reserve's side closed by a stranger writes no
   time. The 249 matches' `end` entry and the quiet of review IR10 are untouched by (E). The holding fee's rows keep the
   price at their first eight bytes, which the trigger reads. Several legs: the trigger reads the first row, and the
   tool writes levels only on one market. The state scripts read no expiry: a ticket with an expiry stays executable
   until refunded (the tool writes none).
9. **Racing.** An exit, the user's own close and a liquidation all spend the position; the first to land stands. On both
   forms the close band and the liquidation band do not meet.

## Usability, said plainly

- A ticket's coins leave the user's hands on every failed execution, and the counterparty's close may collect them
  (IR14-1). Below R = 0.9 KAS the tool's own bound does not hold.
- Tickets are the heaviest outputs KPF writes: two fill a block's storage, and under load they wait (IR14-5).
- Each counterparty statement costs the user a ticket's spend and placement, even where it comes back (IR14-3).

## Tests added

- `crates/kpf-protocol/tests/auditIR14_exit.rs` (7 tests, engine):
  - `ir14_1_late_exits_drain_a_small_positions_tickets` (IR14-1, the defect as built)
  - `ir14_1_the_counterpartys_own_late_exit_pays_it` (IR14-1, the defect as built)
  - `ir14_2_one_ticket_fits_two_positions_of_one_stamp` (IR14-2, the defect as built)
  - `ir14_3_half_the_tolerance_proves_the_crossing` (Checked 3)
  - `ir14_4_the_binding_holds` (Checked 5)
  - `ir14_5_storage_mass_and_one_copy` (IR14-5 as built; IR14-6's spin)
  - `ir14_6_a_strangers_late_exit_on_249_holds_nothing` (Checked 1, 2)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR14_exit`: 7 passed.
- `crates/kpf-cli/tests/auditIR14_cli.rs` (2 tests, command line, no node):
  - `ir14_1_a_small_sides_ticket_and_its_renewals` (IR14-1: the bound said, the renewals)
  - `ir14_3_the_loop_spends_a_live_ticket_under_the_counterpartys_statement` (IR14-3)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR14_cli`: 2 passed.
- A test that shows a defect passes by asserting the behaviour as built, and says "AS BUILT" where it does. `[[test]]`
  entries added to both crates' `Cargo.toml`. No script, model, builder, tool code or existing test changed.
