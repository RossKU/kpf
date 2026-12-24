# KPF threat model of the whole design (testnet-10; 2 December 2026)

> The 171-byte family this page describes as live (side A always in the position, side B always behind a reserve) moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; nothing of it is live (`docs/PRINCIPLES.md`).

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Written from the documents and the scripts at commit `450982b`. Nothing was built, run or changed for it, and
nothing is designed here: where an answer depends on a choice not yet made, the row says "depends on" and names
the choice. `THREAT_MODEL.md` stays the model of the thin position family (the frozen `legacy` build); this one covers
the default library of 75 scripts (reserve-backed positions, reserves, the book), the bilateral position (the feature `bilateral`,
ten `*2.sil`), the committee and its judge, the library, the tools and the chain. The synthesis of the design,
`DESIGN-WHOLE.md`, was written beside this one and was not read for it.

**Read first.** As built, any reserve of a registry on the testnet can be emptied by anyone, at no risk, whatever
its owner watches (`ARCHITECTURE.md` open row X15, critical; shown at the engine by
`crates/kpf-protocol/tests/auditT30_statements.rs`). Nothing of worth belongs in a reserve until section 6 (a) is
closed.

Conventions. Each row names its source: a document and section or line ("ARCH" is `ARCHITECTURE.md`,
"HARD" `DESIGN-STATEMENT-HARDENING.md`, "LIMITS" `DESIGN-COMMITTEE-LIMITS.md`, "REST" `DESIGN-BILATERAL-REST.md`,
"SERV" `DESIGN-SHARD-SERVICES.md`, "RESERVE" `DESIGN-RESERVE-BEHIND-PAIRS.md`, "STEP1"/"STEP2"
`DESIGN-BILATERAL-STEP1.md`/`-STEP2.md`, "COMM" `DESIGN-COMMITTEE.md`, "BIL" `DESIGN-BILATERAL.md`, "SILENCE"
`DESIGN-SILENCE.md`, read for the rows TW15 and CJ4 on 20 December 2026, "STAKE-CAP" `DESIGN-STAKE-CAP.md`, "PQ"
`DESIGN-PQ.md`, for the rows CJ18 to CJ20 on 23 December 2026), a finding
number, a script and line, a test's function name, or a live run (`LIVE-n.md`). "Unverified" marks what this
writer did not check against a script or a run. Where documents disagree, section 7 says so and nothing is chosen.

| State | Meaning |
|---|---|
| PREVENTED | a script refuses it (named), or, marked "tool", the command line alone refuses it |
| DETERRED | allowed; a bond is lost at the rate named |
| WATCHED | stopped only if somebody disputes within the dispute period; nobody is paid to keep watch |
| DETECTED | the tool shows it to whoever checks; no script refuses it (a form of "watched" that needs no period) |
| OPEN-BUILT | possible against what is built: the finding and its severity are named |
| OPEN-DESIGN | a limit the design states and keeps |
| PAPER | a finding of a design that is not built: it threatens nothing on chain today and blocks building as written (a sixth tag, beside the five asked) |

## 1. What is protected, and from whom

| Asset | Where it lives | Who can move it without its holder's signature, as built |
|---|---|---|
| A user's margin in a reserve-backed position | a position of 171 bytes under a reserve (`KpfBackedOpen`, `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerRow`) | any key's statement nobody disputes (X13, X15 iv); a liquidation at the committee's price; a call close (`KpfResCallClose`) |
| A reserve's coins | `KpfResOpen`; paid out by `KpfResApplyLeft*`, `KpfResApplyMark*`, `KpfResPayIou`, `KpfResCallPay`, `KpfBackedExpireLeg` (HARD 2.5) | any ledger note under the registry (X15 i); a withdrawal by any key nobody disputes (X15 ii); honest winners' ledger notes |
| Both margins of a bilateral position | a position of 183 bytes (`KpfOrderMatch`, `KpfBiState`) | the other side's statement nobody disputes (T29-9); the other side's liquidation; a lying quorum (LIMITS 2.2) |
| An order's coins | an offer of a reserve-backed position (`KpfOfferPlace`), a bid (`KpfBidPlace`), a bilateral order (`KpfOrderPlace`) | anyone fills or matches it at its limit until its key cancels it (ARCH 15.24a; STEP1 S9); a bilateral order past its expiry is refunded by anyone for one min fill's share of its tip (S7) |
| A bond | inside a statement or a dispute (`KpfStmtState`, `KpfBiState`, `KpfStmtDisputePoint`) | lost by the rule; on a reserve-backed position lost even when right if no citation comes (X14) |
| A member's stake | `contracts/committee/KpfCommittee.sil`, `KpfExit.sil`, `KpfCharge.sil`; `KpfCommitteeStruck.sil` and its three | anyone with two signed prices for one grid time (forfeit); a refuted charge's slash (COMM 5a) |
| Judge stake | the oracle family's `KpfStake` (`contracts/legacy/`) | the losing side of a judge's dispute |
| The library's copies | outputs under one covenant id, about 5 to 8 KAS each (ARCH 15.21; 7 KAS in LIVE-34) | nobody takes a copy's value; each operation leaves 0.002 KAS in it (`ORACLE_FEE`) |
| The fee pool | `KpfFeePool`, swept by `KpfFeeSweep`, paid by `KpfFeePay` | anyone sweeps or pays (a twentieth to the sender); paid to members by weight; receives half a lapsed bond on a reserve-backed position (K1) |
| IOUs, claims | objects under the registry | applied by anyone; a forged ledger note struck an honest user's leg in T30's test (i) |
| Liveness | every exit | disputes under a silence; additions (T29-8); one operation a copy a block (ARCH 15.20) |

| Actor | What it can do with no rule broken |
|---|---|
| A user of a reserve-backed position | state kinds 7, 8, 12 to 14 on its position; choose a close's time and price within the tolerance (X12); hold off its own liquidation for about half a bond a round (X11); add coins (`KpfBackedDeposit` 125-131) |
| A counterparty (bilateral position) | state a withdrawal or a close alone from its own side cooldown; liquidate the other below the maintenance less the tolerance (U2 iii); add to its own margin; hold a hand-over by additions (T29-8); dispute anything |
| A reserve's holder | sign entries (`KpfBackedOpenLeg` 135); withdraw by a statement; price X12 by fees and spread; leave its loop off; walk away (SERV review) |
| A stranger with coins | open a position or a reserve through any anchor with its own seed (`KpfBackedOpen` 113-120); state withdraws, liquidations, sales and calls on anyone's objects (HARD 1); dispute, apply, lapse, void, dismiss; fill or match orders at their limits |
| Whoever funds a transaction | is the sender: keeps a keeper's fee, a twentieth of a sweep, a tenth of a forfeit proof (COMM 5a); picks a match's price within both limits (S9) |
| A watcher or Executor | disputes posting the stater's bond; answers a wrong end for half the stater's bond, a race (N4); applies what stood its period; liquidates losers for the fee |
| A committee member | signs or does not sign any time; refusing cannot be charged (K2); one signature is no price note (LIMITS 3a) |
| A quorum (67 % of weight) | makes any price a price note; within the tolerance it is never charged (D11) |
| A third of the weight | stops every price (COMM 7) |
| A judge's staker | contests and answers charges; the majority of aged stake decides (COMM 7) |
| A miner | orders and includes transactions; takes the tenth of a forfeit proof it sees (COMM 5a) |
| The feed's venues | Binance and Hyperliquid perpetuals read by `tools/feed/xag_kas.py` (34-44): the price the tool and the members read |

## 2. The trust the design asks

**Enforced by a script alone** (no watcher needed): the signatures each script asks (a bilateral position states
only by its own two keys, `KpfBiState` 168-179, and a liquidation only by the other side, U2 iii); the forms kept apart
by length (183, 171, 138: STEP1 S1, T28); a bilateral registry whose anchors (tag 28) only `KpfOrderPlace` spends
(STEP2 1); hand-overs signed whole by both and refused under a statement (`KpfBackedHandOver`, `KpfBiHandOver`); a bilateral statement's
bond bounded by twice the greater of the lesser margin and the lesser counter margin (T29-1, T29-7); a bilateral withdrawal
held when stated (T29-6); a forfeit for two signed prices for one grid time (COMM 5a); payments to the sompi of what an applied
statement says. **Not enforced by any script: that a statement is true.** Whatever nobody disputes in time is
applied as it says (`KpfStmtApply` 107-117, 163-177).

**Resting on somebody disputing in time.**

| Quantity | Value | Source |
|---|---|---|
| A dispute must land by | `t0` + max delay + dispute period | `KpfStmtDisputePoint.sil` 132-138 |
| Default period of the tool | 600 DAA (60 s) for `reserve open` and `order place` | `reserve_cmds.rs` 2868; `bilateral_cmds.rs` HELP |
| Least period a script holds | none: a position's opener sets it, nothing for some | T30 H1; X15 (i) |
| Max delay, testnet terms | 100 DAA (10 s) | ARCH 15.18 |
| A watch's round | 17.4 to 37.0 s, with 10 s kept for the dispute to land | LIVE-27 |
| A dispute lands | 3.9 to 4.5 s | LIVE-26, LIVE-34 |
| A citation answers | about 40 s after the dispute (signatures 4.7 s, the price note 20 s, the answer 11.5 s) | LIVE-26 |
| One running watcher disputes in time (model) | 0.28 at 20 s; 0.68 at 30; 0.94 at 40; 1.00 at 50 and 60 | HARD 2.4 (`a_watcher_against_the_dispute_period`) |
| Lies disputed in time, on a node | 1 of 3 at 200 DAA; 3 of 3 at 600 and 1,200 | LIVE-27 |
| Spare at 600 DAA against the worst watch measured (51 s) | 9 s | T30 H12 |
| Period used on the bilateral position's run | 50 DAA (5 s): below a round and a citation | LIVE-34 |
| A statement's life; two lives | 130 s; 260 s at 600 and 100 | LIMITS 4.1 |
| A template's longest period | a day (`DISPUTE_PERIOD_MAX`) | REST 5.2 |

Who watches: nobody is paid for keeping watch, only for a catch (HARD 5; REST 5.2: "the bounty is a deterrent,
not an income"). The owner's loop disputes only statements on positions of its own reserve, of futures legs of the
round's market, whose price is beyond `--watch-bps` (default 50) of the round's (`reserve_cmds.rs` 575-577, 588, 634),
and answers no dispute (578; K1). `executor run` is one pass over one position or one statement, with no loop
(`bilateral_cmds.rs` 1088-1092).

**Resting on the committee.** Every price point is answered by a citation of the committee's price note for the
statement's own `t0` and nothing else (`KpfStmtAnswerPrice.sil` 232-275; LIMITS 0). A quorum that lies takes what an
position can lose; a third of the weight that is silent holds every exit that asks a price; a verdict comes 13 h
after a charge at the earliest and has no upper bound (LIMITS 2.3, 5).

**Resting on the tool.** Prices typed by hand held to the feed's reading (T29-4); the reserve the loop follows
(Z5); the genesis read before a library is used (`library check`, F4); mainnet refused; the bounds `--take-max`,
`--bond-max`, `--pay-max`; the key files. A floor on dispute periods is not in the tool either (HARD 7, step 1:
not built).

## 3. The threats, a table a family

### 3.1 Reserve-backed positions and reserves

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| CS1 | Open a position with one's own seed and a dispute period of nothing; state a withdrawal whose ledger note names reserve S; apply it at once | anyone | all S holds (100 KAS and 50 owed in the test; an honest user's leg struck); bond 0.2 given back | OPEN-BUILT X15 (i) critical; no watch can stop it (`KpfBackedOpen` 113-120 asks no reserve to exist) | `KpfStmtState` refuses a period below 600 DAA (T30 H1) | engine `i_a_lie_on_an_account_of_the_attackers_own_writes_a_note_that_another_shard_pays`; node never |
| CS2 | A withdrawal (kind 5) stated by a stranger, undisputed | anyone | the reserve's 100 KAS, or the reserve written with the stranger as owner; bond a tenth, 1 KAS at least, back | WATCHED; OPEN-BUILT X15 (ii) high (`KpfResAnswerWithdraw` 184-188 checks the owner only when disputed) | kind 5 by the owner (HARD 2.1) | engine `ii_a_draw_by_any_key_undisputed_takes_the_shard`; `thin_draw` disputes one |
| CS3 | A withdrawal writes a leg nobody entered; a later close, right by the rule, takes it out | any position holder | 89 KAS of a reserve of 100; bonds 0.2 then 5.2 | WATCHED (the first statement only); OPEN-BUILT X15 (iii) critical | the twin `KpfTChangeC` folds the position from its legs (HARD 2.2) | engine `iii_a_lie_that_asks_nothing_writes_a_leg_and_a_right_leaving_takes_it_out` |
| CS4 | A stranger's liquidation (kind 9) pays itself the user's coins and writes a ledger note of the user's leg asking all the reserve holds | anyone | the user's 2 KAS and the reserve's 100, for 0.2 | WATCHED; OPEN-BUILT X15 (iv) critical | outputs held when stated (HARD (b)); bond a fifth of T (T30 H2) | engine `iv_a_strangers_step_takes_the_users_coins_and_its_shard` |
| CS5 | A mark whose ledger note asks below nothing moves the leg's entry; a right close then takes it | a user | 89 KAS of 100 | WATCHED; OPEN-BUILT T30 H3 high | the twin refuses a mark that asks nothing | engine `v_a_mark_below_nothing_fits_the_papers_shape_and_a_right_leaving_launders_it` |
| CS6 | A false close on a position (its ledger note paid by the reserve) | the user; any key | a reserve of 60 for a bond of 0.5: pays unless disputed in more than 99.17 % of cases (600: 99.967 %) | WATCHED (the loop, as in section 2); OPEN-BUILT X13 high | HARD (c)(b)(a)(e)(d) with T30 H1 to H8 | node LIVE-27 (2 of 3 stood at 200 DAA, none at 600); model `the_readers_sum_and_the_cheapest_lie_today` |
| CS7 | A ledger note written on a position of reserve S1 is applied at S2; S2's loop follows S2 alone | any key | what S2 pays | OPEN-BUILT (HARD 1, H1; part of X15) | the loop disputes over the whole registry (HARD 7, step 2); ledger notes held to their own reserve (b) | engine test (i) |
| CS8 | Dispute the price point of a RIGHT statement; no citation of its `t0` comes in the period | a liquidated loser, an owner against closes, anyone | the stater's whole bond, 0.21 KAS a 75-s round at the least, 10.01 at 10 KAS: half to the disputer, half via the copy to the pool | OPEN-BUILT X14 / K1 high (`KpfStmtDisputePoint` 182) | b4 for kinds 7, 8, 12 to 14; the copy's half never to the pool (K1, K3) | no engine test found (unverified); node: lapses of false statements only (LIVE-27) |
| CS9 | Five members of fifteen refuse chosen `t0`s while an accomplice disputes them | a third of the weight | as CS8, aimed; refusing is not chargeable | OPEN-BUILT K2 high | as CS8 | never |
| CS10 | A user holds off its own liquidation: states, is answered wrong or lapses, states again | a user | about half a bond a round: 240 KAS a day on 5 KAS, 1,440 on 30 | DETERRED; OPEN-BUILT X11 medium | the time written when stated (HARD 4) | model `a_user_that_holds_off_its_own_liquidation` |
| CS11 | A leg closed only a little below its entry, at the tolerance's best price | a user | about 24 bp a leg (8 at a hundred times); the reserve about 19 at a spread of 5 | OPEN-BUILT X12 / W1 high for an owner | a losing close checked on one side (HARD 3); until then `--fee-bps` and the spread of `--jobs take` | feed log replayed; model `x12_a_price_checked_on_one_side` |
| CS12 | A false withdrawal, tokens out, or an understated loss: what leaves passes no payer | a user | the margin that covers its losses | WATCHED; OPEN-BUILT K8 medium, T30 H4 high | the bound said of payouts only; a token's worth in T (H4) | read, not run |
| CS13 | A false call (kind 11) closes every position at its prices | anyone | losses into the reserve, gains as claims at a share; bond at most 100 keeper's fees (10 KAS here) | WATCHED; OPEN-BUILT T30 H4 high | a call's bond a hundredth of the reserve at least | read, not run |
| CS14 | A stranger's sale (kind 15) at a false price | anyone | a token leg, for 0.2 KAS | WATCHED; OPEN-BUILT T30 H5 medium | a sale held to a price in clear | read |
| CS15 | The owner's false withdrawal by its own key | the owner | the users' cover | WATCHED; DETERRED (bond at the rate, 1 KAS least, half to the disputer: `KpfStmtState` 206-208, `KpfStmtDisputePoint` 178-200) | a payout limit with withdraws inside (T30 H6) | engine `thin_draw` |
| CS16 | A false liquidation by the user's other key, answered wrong, to keep a position young | a user | 0.1287 KAS a round | DETERRED (F100, F104: a bond of a note's least) | | engine (ARCH 15.10-15.12; names unverified) |
| CS17 | Additions or ledger notes every max delay keep a reserve from entries and withdraws | anyone | fees; a lock | DETERRED (an addition is 0.2 KAS or more and asks an age: F98, F101, F103); OPEN-DESIGN one entry a max delay (W3) | quiet dispute periods (SERV 2.3) | engine (names unverified) |
| CS18 | Under a call a user closes at a later price by its own statement nobody liquidates over | a user | the move since the call | WATCHED; OPEN-DESIGN F95 ("open by decision", ARCH 1777) | | |
| CS19 | A position with an ended option leg is held off its day's end by statements, a bond a round | anyone | a bond a round | OPEN-BUILT X4 (narrowed by `executor run --jobs expire`) | | engine `an_ended_option_leg_leaves_its_position_at_its_days_price` |
| CS20 | Two legs that gained wait on a reserve short of coins and not called | nobody's act | a wait | OPEN-BUILT Z4 low (an addition lands the position again: T27) | | engine `t27_z4_...` (`auditT27_open.rs`) |
| CS21 | A jump beyond the reserve: winners paid as claims at a share after a call | the market | at a 10 % jump 1,800 to 2,680 KAS beyond what losers bring (worked case) | OPEN-DESIGN (the requirement; S1 closes at 3.13 %, not 2.75: ARCH 17.8f) | | model `reserve.rs`; SERV review |
| CS22 | An owner walks away: nobody answers its disputes or prices X12 | the owner | users' time; gains of half a reserve wait about 20 h under the payout limit | OPEN-DESIGN (SERV review) | users sell on the book or leave | |
| CS23 | An undisputed statement on a position that is owed (owed below nothing) is ended by scripts not read for it | anyone | unverified | OPEN-BUILT (ARCH 7389-7391) | | |
| CS24 | A cover's seller liquidates only below nothing: bilateral positions of one owner leave losers unliquidated | cover buyers | a premium of 0.611 % a side a week against 0.163 % priced | PAPER N1 high | the seller liquidates at the ordinary threshold | reviewer's numbers (no file) |
| CS25 | A cover's end bond of a share of the cap prices the other side out (4 KAS on margins of 10) | one side | the other's exits | PAPER N2 high | both sign the withdrawal | |
| CS26 | A fill checked on both sides gives the filler the tolerance less the safety | a filler | the spread must exceed 34 bp | PAPER N5 medium to high | checked on one side | |
| CS27 | A reserve by rule: choosers fill their own requests; entries a max delay apart lock out withdraws | a chooser | 0.436 bp a look; every withdrawal | PAPER W2, W3 high | quiet dispute periods; the next feed reading (SERV 2.3) | model `research_passive_reserve.rs` (not corrected to its review) |

Of the 249 form (reviews A24B and A24C, 24 December 2026; decisions A24C-F1 to F6 in `docs/audit/REVIEW-A24C-reserves.md`):

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| CS28 | An owner's ticket pays its fee out of its reserve, or out of what its reserve won at a close | a reserve's owner | every gain beyond its floor of every side facing the reserve | PREVENTED (`KpfBiStateBehind` and its twin, the three applies, the two answers: the fee is the ticket's own coins; F1) |  | engine `a24c_4_...` |
| CS29 | A reserve opened with a false count of what it is owed, or an odd push byte | whoever opens it | a claimant's rest, while the reserve is still owed | PREVENTED (`KpfResOpenBilateral` holds the moving part byte for byte; F2) |  | engine `a24c_2_...` |
| CS30 | A claimant takes one part and keeps a solvent reserve called | a side with a claim | the owner's withdrawal and entries; other claimants' time | PREVENTED (`KpfResWithdrawBilateral.back` counts every claim whole after a part too; F4) |  | engine `a24c_3_...` |
| CS31 | Two reserves of one owner, one hedging the other, closed by both with a friend at nothing | an owner and its friend | the gain that would have come to the reserve; the sides facing it keep their floors and what it holds | OPEN-DESIGN (no gain of a reserve is counted for anyone: DESIGN-RESERVE-SOUND 4.3) |  | read |

### 3.2 The bilateral position

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| TW1 | A false withdrawal, close or liquidation nobody disputes in the period | the other side | all the other side's margin (39.8 of 40); the leg struck again | WATCHED; OPEN-DESIGN T29-9 (low, as designed) | a watcher or a delegate (REST 5) | engine `t29_unwatched_false_statements`; node never |
| TW2 | Swell one's own margin so the bond prices the other side out | a side | the other's exits and disputes | PREVENTED (`KpfBiState`: twice the lesser margin, T29-1) | | engine `t29_1_bond_follows_a_pot_either_side_raises` |
| TW3 | The winner's withdrawal writes the loser's margin down so every bond falls to 0.2 KAS | either side | 39.6 KAS for 0.2 | PREVENTED (floor of the lesser counter margin; T29-7, read in T29's third round: STEP2 16) | | engine `t29_7_the_bond_after_a_winners_take`, `t29_12_bond_script_against_model` |
| TW4 | The lesser counter margin sets the floor for both: false statements stake 1 KAS, not 4 | the side asked less | a cheaper lie | OPEN-BUILT T29-12 low | the floor of the counter margin asked of the stater | engine `t29_12_counter_margins_fixed_and_the_losers_exits` |
| TW5 | Additions every half max delay hold a hand-over | the side that stays | about 98 KAS of fees a day, 3,456 parked; the leaver's exit | OPEN-BUILT T29-8 medium | a hand-over in two steps (`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`: REST 2) | engine `t29_8_additions_every_half_lateness`; node not run |
| TW6 | `executor run` judges at the feed's last reading, not the statement's | the tool's own user; a counterparty timing a move | the dispute's bond | OPEN-BUILT T29-10 low to medium (tool) | the line of the feed log at `t0` (REST 5.1) | read only |
| TW7 | No test fails for the count of outputs under the id alone | | | OPEN-BUILT T29-11 low | a test | |
| TW8 | A liquidation over the other's statement cancels a right one | the other side | a right close, for a bond | PREVENTED (no liquidation over a statement: U1) | | engine (`bilateral_step2.rs`; names unverified) |
| TW9 | Hold the other by one's own statements | a side | its close: one life in two at most | DETERRED (fees and its bond; the side cooldown written when stated: U2 i) | | engine `t29_time_a_side`, `t29_longest_hold` |
| TW10 | An undisputed kind 3 or 4 with a first flag of 0 writes any state; entries above the position lock it | a side | any object under the registry; a lock | PREVENTED (U3; a withdrawal's outputs held, T29-6) | | engine `t29_unwatched_false_statements` |
| TW11 | An order or bilateral position written under the registry with no placement | anyone | a counterparty's coins | PREVENTED (registry of tag 28: S2, S3, STEP2 1) | | engine `two_forms_apart` (sharpened after T28-1), `t29_twins_and_patterns` |
| TW12 | A price typed wrong states or disputes at a loss | the tool's user | the bond; two lives | PREVENTED (tool: held to the feed reading unless `--force`, T29-4) | | `bilateral2_cli.rs` |
| TW13 | A partly signed hand-over pays the leaver less than agreed | the newcomer | the price | PREVENTED (tool only: `key sign --price`, T29-5); no script holds a price | | `bilateral2_cli.rs`; node LIVE-34 |
| TW14 | A lying quorum's price note: the accomplice side withdraws, closes or liquidates at a false price | a side with a quorum | the pot | OPEN-DESIGN (LIMITS 2.2; BIL 13 decision 4) | none on paper (BIL 11.3) | never |
| TW15 | Under a silence anyone disputes each statement for fees | anyone | the stater: two lives and fees a round while the silence lasts, then its exit at the last strike; the attacker about 0.02 KAS a round (6.6 a day) | OPEN-DESIGN, bounded by a2 as built (both bonds back: `KpfStmtDisputePoint` 201-212) | a2 built (SILENCE, decisions 146 to 187): the stater's loop keeps a close or liquidation whose disputed price lapsed as an exit that waits and, `--no-price-after` (an hour) with no price of its market seen, states "no price since S" (`KpfBiStateNoPrice`, `KpfBiStateNoPriceBehind`, `KpfBiStateNoPriceOptionBehind`; never while its side is below its line, decision 183); unanswered for Q (a day at the least) anyone applies the fallback close at the last strike (`KpfStmtApply`); a price shown before Q ends it (`KpfBiAnswerNoPrice`), the note written by the loop from the members' posts (181) | engine `auditS1_no_price.rs`; `no_price_exits_cli.rs`; node never (SILENCE 7.5 waits) |
| TW16 | A period below a citation (50 DAA): no price point can be answered; the counterparty blocks every withdrawal | a counterparty | takes, for fees (P6) | OPEN-BUILT (the tool takes any `--dispute-period`) | depends on who owns a template's least period (SERV review: nobody yet) | node LIVE-34 ran at 50 DAA |
| TW17 | Half the liar's bond goes to whoever answers: a race; a counterparty farms an escrowed bounty | anyone | 0.081 KAS a right dispute at the least bond | OPEN-BUILT N4 medium (`KpfBiAnswerWithdraw` 107, 126) | the half to the disputer | read |
| TW18 | A winner away is not liquidated for: only the other side liquidates | nobody's act | a winner's gain left to a standing loser | OPEN-DESIGN (U2 iii) | a delegate, `on` (REST 4) | |
| TW19 | `on` keeps the winner's side cooldown two lives; the loser cures and repeats; a stranger's `on` takes the fee | a loser; a stranger | about 200 s to 3 days of the winner's | PAPER R1 high | `on` writes its landing; the stater says if it may be handed on | reviewer's model (no file) |
| TW20 | One false withdrawal nobody disputed poisons a key: later positions merged into it and liquidated | a counterparty | every later position of that key with it | PAPER R2 high | merge only positions never stated on; a new key after a lapse | |
| TW21 | Merges across markets, a time spread by a merge, going out of the middle paying K above X | anyone | R3 to R7, medium | PAPER (R4 is the founder's to say) | as the R review | reviewer's model, 79,272 moves |
| TW22 | A reserve behind bilateral positions moves jump risk onto counterparties | a user running the tool of form 1 | at a 10 % jump counterparties paid 65 % (separate margins 99.6 %) | PAPER P1 high | the book shows the counter margin | model `research_reserve_behind.rs` (changed by the reviewer, no file) |
| TW23 | The reserve's cure loses a race to `KpfStmtApply` | a liquidator | the cure | PAPER P2 high | only "pays what the pot did not" | |
| TW24 | The loop's real round (0 to 35 s) misses its target; honest winners wait hours to days; one pot beats one reserve | | | PAPER P3, P4, P5 high | the trigger from the round; the founder decides the wait | |
| TW25 | A part of an ended option of more units than the other legs' notional writes a bond's base below nothing: no statement of either side is taken on the position again | either side's key | both sides' coins, until both sign a close | PREVENTED (`KpfBiStateOption`, `KpfBiAnswerRowOption`; review SP-4, decision 279 of `docs/DESIGN-SPLIT.md`); OPEN in a library written before | | engine `sp4_...` (`auditSP_split.rs`) |
| TW26 | A stop placed on one leg closes every leg after a merge nobody signs | anyone | the legs its owner did not name; the fee | PREVENTED (review SP-2, decision 277: the leg out alone). A merge into a position of a later time still ends the ticket, on futures and options alike | the loop places a futures one again | engine `sp2_...` |
| TW27 | A stater shields its own lie: it disputes a right point of it as it lands and answers it RIGHT, so that nobody disputes the lie any more (review A24A-1, critical) | either side; with an exit note any key | the other side's margin, or what the note asks of its reserve, for 0.725 of a bond | PREVENTED (STAKE-CAP 352 to 354, a new library; BUILT, NOT RUN): a RIGHT waits 1,200 DAA and a WRONG nothing; a price nobody answered is disputed once more and lapses. **Open**: a position priced from two places (two markets, a token leg, an ended option beside a live leg), one of them silent at that time while the other is not | a mark a price; `--market-only` | engine `auditA24A_statements.rs`; the loops `posts_cli.rs` `a_lie_shielded_*` |
| TW28 | A stater freezes its own statement with a bond that comes back to it, again and again (review A24A-2, high) | either side | the other side's margin and gain held thirty days a round without end | PREVENTED (STAKE-CAP 354 to 356; BUILT, NOT RUN): F burned at the thaw, one freeze a statement, none while its price is open. Left: thirty days once a statement, for about 2.45 bonds | | engine `a24a_2_a_stater_holds_the_position_once_and_burns_its_bond` |
| TW29 | A stater says a cut near -(2^63 - 1), which no answer can compute with: no point of its lie is answered (review A24A-3, critical) | either side; with an exit note any key | the whole pot by a close; the leg of the position after by a part of a token position | PREVENTED (STAKE-CAP 360 to 363, a new library; BUILT, NOT RUN); OPEN in every library written before | | engine `a24a_3_*` (`auditA24A_statements.rs`, `auditTK3_token.rs`, `auditL_layout.rs`, `auditO1_statements.rs`, `auditO3_options_249.rs`) |
| TW30 | One output of tokens pays a vault note and another debt: a second vault note, or a KOB bid of the same key | anyone | the tokens the note gives back, or their price | PREVENTED (`KpfBiPayVaultNote`: each payment at its object's place, five inputs, the fifth a plain coin; F3) |  | engine `a24c_1_...`, `a24b_1_...` |
| TW31 | One output of coins pays a KPF payment counted from the last output and a foreign script's (a KOB bid's refund) | anyone | the lesser of the two, from whoever is owed both | PREVENTED (the 44 sources of `split::ALONE` take no input but their id's objects, the library's copies and up to four plain coins; F5). An order's or an offer's refund is at its own input's index, which a script of another project could ask too: none of KOB's does (read) |  | engine `a24b_3_...`; `refused_beside_a_stranger` on all 44 |
| TW32 | A ticket of one leg closes every leg of a token position | anyone, its trigger holding | legs their owner did not name | PREVENTED (`KpfBiStateToken`: one futures leg; F6) |  | engine `a24b_2_...` |

### 3.3 The book and orders

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| BO1 | A reserve-backed offer or bid stands until its key cancels it, and is filled stale | anyone | the maker's edge | OPEN-DESIGN (ARCH 15.24a: no expiry) | a bid's expiry after `upto` (15.24a, not built) | |
| BO2 | A bilateral order with a stale limit is matched at any price within both limits the sender picks | whoever sends a match | the band between the limits | OPEN-DESIGN (S9; STEP1 3.4) | `order cancel`; refunded by anyone after its expiry | node LIVE-33 |
| BO3 | A position of 20 KAS by its state and 0.2 in its output is paid 40 by a bid | anyone | the bidder's coins | PREVENTED (`fill`, `part` hold the input to its coins: Z1; the fix not read again) | | engine `t21_z1_...` |
| BO4 | A bid of 0.4 KAS at a better price stops `sell` | anyone | the way out (no coin) | PREVENTED (tool: passed over, Z2) | | `clearing_cli.rs` (T21) |
| BO5 | Bids no fill meets stand first on the book | anyone | a book row | OPEN-BUILT Z3 low (the script as it was; `bid place` refuses) | | engine `t21_z3_...` |
| BO6 | `buy` takes an offer of one unit that holds 5,000 KAS | a maker | the buyer's coins, held behind a statement | PREVENTED (tool: `--pay-max`, Z6) | | read |
| BO7 | A sale at the market goes on to a bid at half the best | | the seller | PREVENTED (tool: T26 B) | | `auditT26_orders.rs` |
| BO8 | A command run again whole buys twice | | the funder | PREVENTED (tool: again only where nothing was sent, T26 A) | | `auditT26_orders.rs` |
| BO9 | A match's sender takes more than a keeper's fee; parts pay more in all | a sender | the user | PREVENTED (`KpfBidMatch`, `KpfBidMatchPart`; T24, T25) | | `auditT24_match.rs`, `auditT25_matchpart.rs` |
| BO10 | An offer taken after its position changed | anyone | | PREVENTED (the note hashes the position's state: 15.24a) | | engine (T20) |
| BO11 | Offers, bids or positions under the reserve-backed registry written by an undisputed statement | anyone | a taker's coins into a forged row | OPEN-BUILT (STEP1 S2 of the reserve-backed registry: `KpfStmtApply` 163-177; part of X15) | HARD (b) | read |
| BO12 | A trade read from a payload; a chart's markup | anyone | the index (no coin) | PREVENTED (tool: T22 A4, A10) | | T22 tests |
| BO13 | A loop that began later does not see older orders | | a match | OPEN-DESIGN (15.24a; a node keeps about 1.5 days) | `registry sync --begin-from` | node (15.24a) |
| BO14 | Two orders spend one copy of a script; one is refused | anyone | liveness | OPEN-DESIGN (one operation a copy a block: 15.20) | `library copy`; the tool tries again | node LIVE-27 |

### 3.4 The committee and the judge

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| CJ1 | A quorum signs a false price; accomplices state or answer with it | 67 % of weight | the other side's margin (183) or the reserve behind it (249), had by a statement that stands again; an option leg dropped by a false day note (closed: decision 216) | BUILT, NOT RUN (STAKE-CAP "As built" and "As built, the committee's side and the tool"): a statement that stands again is applied a dispute period after it stood again and is not disputed again (but once at its price, where none was answered: STAKE-CAP 354); the side's loop freezes a lie that stood again, charges the members that signed it with `--judge-stake`, decides and settles; every refuted charge of a committee of `committee create --struck` writes the record, which voids every frozen statement of its market and span (rows CJ18 to CJ20: before 23 December 2026 a liar could leave none). Only on that committee's markets (the present committees write no record: a frozen lie there waits thirty days); options and tokens frozen by hand alone; testnet run 10.5 waits for judge stake aged a week | the hold until the judge (STAKE-CAP 5, decisions 200 to 216) | never |
| CJ2 | A lie within the tolerance (up to about twice it from the feed) | a quorum | the band | OPEN-DESIGN D11 (never charged) | | |
| CJ3 | A verdict held off: each change of lead (1.25 times) restarts a 12-h round; more than eight later charges hold a slash | a liar with stake | time: 13 h at least, about 10.5 days for 100 to 10,000 KAS | OPEN-DESIGN D8 (`judge.rs` 91, 107-109). That later charges hold a slash is of the plain and the day committee alone: on a committee of `--struck` each is settled beside its seal in any order (PQ 330) | the seal | engine `charges_of_the_liars_own_hold_nothing_off`; never |
| CJ4 | A third of the weight stops signing | a third | every priced exit for Q (a day) and the loop's hour; then, by the fallback close, the move since the last strike to whoever lost since it (K6, nobody can charge it) | OPEN-DESIGN, bounded (SILENCE 6.1: said at every order, match and position) | a2 built (SILENCE, decisions 146 to 187): either side states "no price since S" (`KpfBiStateNoPrice`, `KpfBiStateNoPriceBehind`, `KpfBiStateNoPriceOptionBehind`), answered by any price of its leg's committee and market from S (`KpfBiAnswerNoPrice`), else applied after Q (`KpfStmtApply`); the members post for it (K7, decision 158), the loops write the note (181) and D's day note (182) and state for an exit that waits (183); the committee's answers on chain counted at an order, a match and `show` (185) | engine `auditS1_no_price.rs`; never deliberately on a node (SILENCE 7.5 waits) |
| CJ5 | Aimed silence at chosen `t0`s | five members of fifteen | staters' bonds on reserve-backed positions | OPEN-BUILT K2 high | as K1 | never |
| CJ6 | Fees pay members for points nobody answers | members | half of each lapsed bond on a reserve-backed position, via the pool | OPEN-BUILT K1 high | the copy's half never to the pool | never |
| CJ7 | A member signs two prices for one grid time | a member | nine tenths burned, a tenth to whoever lands the proof | PREVENTED as a profit; DETERRED (`member forfeit`; COMM 5a, C4-N1) | | engine (`roster_tests`, unverified); LIVE-3 |
| CJ8 | Charges to silence a committee | anyone | a 10 KAS bond a charge | PREVENTED (a charge does not suspend: COMM 5a); bond burned on a lapse | | reviews C5 to C7 |
| CJ9 | An unanswered contest empties an honest member | a judge staker | the member must answer with aged stake of 1.25 times the contest (125 KAS at the least) | DETERRED (a verdict takes no more than NO risked: C5-F1) | | REVIEW-C5 |
| CJ10 | The majority of a judge block's aged stake decides falsely | judge stakers | any verdict | OPEN-DESIGN (COMM 7) | | |
| CJ11 | A slashed member signs until its epoch ends | the member | five minutes of tickets | OPEN-DESIGN (COMM 5a); on a committee of `--struck` its exit is still charged for what it signs then (PQ 333) | | |
| CJ12 | A member charges itself and takes the tenth | a member with aged judge stake | the reward moves; the stake is still burned | OPEN-DESIGN (C6-F2, C6-F3, C7-N3) | | REVIEW-C6, -C7 |
| CJ13 | A committee of three equal members: one refusal is a silence | either party | every priced exit | OPEN-DESIGN (LIMITS 3e) | `market risk` prints stake and quorum (15.27) | |
| CJ14 | A price of a time is attested within one or two epochs or never; only the statement's own `t0` answers | | a point unanswerable for good | OPEN-DESIGN (17.8g D4; K2) | depends on a citation at a named time (SERV N3) | |
| CJ15 | Tickets respent every block to block attestations | anyone | about 224 KAS for a 5-minute epoch | OPEN-DESIGN (COMM 7; whether it reaches the position family's price notes is unverified) | more tickets | review C1 |
| CJ16 | Nothing caps the gross a committee prices against its stake | | | DECIDED NOT TO CAP (STAKE-CAP decision 200: by time, not by size); the hold BUILT, its statement side and its committee's record (STAKE-CAP "As built" and "As built, the committee's side and the tool"), not run | the hold until the judge; `market risk` rebuilt for the live forms (decision 209, built: decision 235) | |
| CJ17 | In a record's window, an honest statement that stands again is undone: the side it is against disputes it, its stater answers RIGHT, that side freezes and voids it beside the record | the side a statement is against | the stater's statement (a close, a liquidation, a mark) undone and stated again, its position frozen meanwhile; a liquidation's delay is its counterparty's market risk beyond its margin. Its cost: the answerer's 0.1 KAS and about 0.03 KAS of fees (the kept bond and F come back to it at the void) | AS DESIGNED (STAKE-CAP 9.9, decision 261): no script tells it from a lie's void; the window is held to the time the slashed stake's signature counted, the rest of the last roll's epoch after the slash at the most (built: `KpfCommitteeStruck`, decision 261); an exit's record ends there too (PQ 336) | the window to the last time the member's signature counts (decision 261) | engine `decision_261_the_window_ends_where_the_members_signature_counts_no_more` |
| CJ18 | A lying member leaves no record, so a frozen lie thaws after thirty days and is paid: it forfeits itself, before or after a charge; two charges of it are refuted (no liar needed); it keeps a charge of its own pending, or files nine after the victim's; it contests its charge first with the least judge stake; it empties itself on another market before the lie; it tops its stake up after the lie beyond every judge stake there is; it lies about a day thirty days old | any quorum of liars | everything the hold was to give back, for at most the stake a slash would have taken | PREVENTED on a committee of `committee create --struck` made from 23 December 2026 (PQ 3.7, decisions 330 to 340); OPEN-BUILT on every committee before it, those of `--struck` included, each run at the engine (`auditSC_struck.rs` at `e0e3eea8`) | a new committee; none of the present ones is safe from it | engine, `auditSC_struck.rs`; `record_cli.rs`; never |
| CJ19 | A record bought by a member that burns itself: it signs a false price of any time of its membership and charges itself; every honest statement frozen in the window is undone | a member | the honest stater's delay (CJ17), on every market it does this for. Its price: eight to nine tenths of what it joined with, the least stake at the least, then 1 KAS and the fees for each further market | OPEN-DESIGN (PQ 3.7): a time before the epoch that begins next at the join, as the committee was last rolled, is refused (335; a stranger that joins between an epoch's begin and its roll can buy one of that gap: a member's loop rolls at the boundary, STAKE-CAP 351), a standing member is not. On another's exit it asks what that member joined with at risk (STAKE-CAP 342). The committee's least stake is the price | a record of a refuted note alone would ask a quorum (PQ 340, not taken); `market risk` says the price | engine `no_record_of_a_time_before_the_join` |
| CJ20 | A member that joined with more than any aged judge stake there is cannot be charged with effect: no contest of its charge opens | a member of a large stake | a lie signed by such members alone is paid after thirty days | OPEN-DESIGN (PQ 334): the bar is what the member joined with, in one judge stake; a stake at most doubles after the join, so the bar is known before a position is opened | `market risk --judge-stake` warns of it | engine `a_top_up_does_not_raise_the_bar`; `record_cli.rs` |
| CJ21 | A contest of a charge whose dispute is dust: no block takes the answer or the verdict, which write it again | whoever contests first | a liar's charges get no verdict and no record; an honest member's charge cannot be answered | PREVENTED (STAKE-CAP 341, review SC2-1): the struck family's contest asks 0.5 KAS; of the other families the builders add it | | engine `a_contest_of_dust_is_refused`, `an_ordinary_dispute_of_dust_is_answered_decided_and_paid` |
| CJ22 | An exit held past its release by charges on it: contested and answered by the griefer itself, 1.3 KAS an hour on the testnet's judge (31 a day, and 450 of aged judge stake that comes back but for a tenth of 200) | anyone | the time of an exit | OPEN-DESIGN (PQ 3.7; review SC2-6: 11 KAS an hour was said) | | engine `an_exit_is_held_past_its_release_at_the_price_said` |
| CJ23 | A day table nobody retired: a quorum whose stakes are all withdrawn writes a note of its day | the members of that table | an option position still open thirty days after its day | BUILT, NOT RUN (STAKE-CAP 345, review SC2-4): every loop that follows the committee retires each table it knows; a table no loop knows stays | | engine `a_day_table_retired_at_its_time_is_nobodys_word_after`; `auditSC2_loop_cli.rs` |
| CJ24 | A charge nobody answers: an honest member contested by a griefer, or a liar that answers its own charge last | a griefer; a liar | the member's stake and a record against honest statements; the frozen lie paid | BUILT, NOT RUN (STAKE-CAP 349): a member's loop answers on YES, the loop that charged raises NO, each at its own feed and up to `--answer-max` KAS (500); an alarm where that stops it. A judge the other side outweighs stays CJ10 | `member run --answer --judge-stake --feed-log`; `executor run --judge-stake` | `auditSC2_loop_cli.rs` |

### 3.5 The library, the registry and the anchors

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| LR1 | A genesis writes one output more under the library's id | the library's maker | every object in it is anybody's | PREVENTED by the tool alone (`library check`, F4); DETECTED where checked | | T1b tests; T27 (A9) |
| LR2 | One registry for every reserve: any position's ledger note names any reserve | anyone | as CS1, CS7 | OPEN-BUILT X15 critical | a new library (its count: section 7) | engine test (i) |
| LR3 | An anchor spent for a position of one's own seed with no reserve behind it | anyone | as CS1 | OPEN-BUILT X15 (i) (`KpfBackedOpen` 113-120) | the period's floor in `KpfStmtState` | engine test (i) |
| LR4 | A second reserve under the registry stops the owner's loop | anyone (a reserve of 1 KAS) | the loop's rounds | PREVENTED (tool: `--reserve` required, Z5) | | `t21_z5_...` |
| LR5 | The half of a lapsed bond on a reserve-backed position swept and paid to members | anyone (`fees sweep`, `fees pay`) | as CJ6 | OPEN-BUILT K1 | | |
| LR6 | The sender of a sweep or a pay keeps a twentieth | whoever sends | a twentieth | OPEN-DESIGN (HELP of `fees sweep`, `fees pay`) | | unverified on a node |
| LR7 | A genesis at a block's storage mass: 85 scripts at 7 KAS is 98 %; 87 at most | | a larger library may not fit one transaction | OPEN-DESIGN (LIVE-34; REST 6.2) | a library of its own for the bilateral family | node LIVE-34 |
| LR8 | Objects of an old library are stranded by a new one | | users' positions | OPEN-DESIGN (HARD 7: no object of the 75 carried over) | owners close, users leave first | |
| LR9 | The reserve-backed and the bilateral families share one library of 85 and its pool | | not a lie (anchors apart) but one pool and copies | OPEN-DESIGN (STEP2 1.4) | a library of its own (REST 6.2) | node LIVE-34 |
| LR10 | A look-alike object file handed to a user | anyone | the user's coins | DETECTED by the tool (files held to the node; `registry sync` holds states to outputs: T21 "Read") | | read |
| LR11 | Every copy of the match of a side behind kept young, so that no take lands on a stale order | a reserve's owner; anyone | the takers' edge while it lasts; no coin | DETERRED (a `stand` only at 40 DAA leaves each match 20: review SP-1, decision 276 of `docs/DESIGN-SPLIT.md`); by one's own matches 0.021 KAS a spend; by the reserve's own output, its owner's additions, OPEN-BUILT (IR9-1) | `library copy` | engine `sp1_...` |
| LR12 | The one copy of an option answer's companion spent each block until a right liquidation's dispute lapses | the side liquidated; anyone | a liquidation a minute later | PREVENTED (a companion, and `KpfPriceCite`, run beside their answer alone: review SP-3 and SP-5, decisions 280 and 281). The note a price's answer cites is still written through the one copy of `KpfPriceWrite`, 0.014 KAS a spend: OPEN-BUILT | `library copy --copy KpfPriceWrite` | engine `sp3_...`, `sp5_...` |

### 3.6 The tools and the keys

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| TK1 | The loop answers no dispute: an owner's right statement lapses | the loop's absence | its bonds (X14) | OPEN-BUILT K1 (`reserve_cmds.rs` 578) | the loop answers (SERV review) | |
| TK2 | The loop passes strangers' withdraws, other reserves' ledger notes, withdrawals, marks and tokens | | what CS2 to CS7 take | OPEN-BUILT (HARD 1, H1; `reserve_cmds.rs` 575-577, 588) | the whole registry watched (HARD 7, step 2) | LIVE-27 (at 200 bp then) |
| TK3 | `reserve open` and `position open --dispute-period` accept any period | an opener | as CS1, TW16 | OPEN-BUILT (`reserve_cmds.rs` 2868, 3187: no floor) | refuse below 600 DAA (HARD 7, step 1) | |
| TK4 | The loop states liquidations at a stale time; a late liquidation loses its bond | | the Executor's bonds | PREVENTED (tool: T22 A1; `--bond-max` required, `reserve_cmds.rs` 879) | | LIVE-26 |
| TK5 | A late dispute neither lapsed nor answered froze a position | | | PREVENTED (`statement dismiss`: T22 A2) | | LIVE-26 |
| TK6 | One venue at zero halves the price; a stopped feed leaves a price standing | a venue | wrong liquidations and disputes | PREVENTED (tool: nothing written where venues are 3 % apart; `--price-age`: T22 A6, B3) | | T22 tests |
| TK7 | Both venues move together, falsely, within 3 % | the venues | the watch's verdicts; members' prices | OPEN-DESIGN (the feed is trusted) | | |
| TK8 | A key file is read from the disk | whoever reads the machine | all the key holds | OPEN-DESIGN (plain JSON, `keys.rs` 3; owner-only permissions 72-101; refused in a git tree 42-46; never on the command line 4) | | |
| TK9 | A command is sent to mainnet | a user | | PREVENTED (tool: HELP line 22; `bilateral_cmds.rs` 118-122); whether scripts know a network is unverified | | |
| TK10 | `executor run --jobs take` buys offers | the loop's own funder | up to `--take-max` | PREVENTED (required: `reserve_cmds.rs` 876) | | LIVE-24 |
| TK11 | The watch disputes a statement that stood again, or the loop's own liquidation | | bonds | PREVENTED (tool: T22 B1, B2) | | `review_t22b.rs` |
| TK12 | A folder begun from another's believes its files | another index | | PREVENTED (held to the node: 15.24a; T26 F) | | node (15.24a) |
| TK13 | A side that sleeps runs nothing: `executor run` has no loop | | as TW1 | OPEN-BUILT (REST 5.1 not built) | `executor run --loop` | |

### 3.7 The node and the chain

| # | The act | Who | What it takes, from whom | State | Answer proposed | Exercised |
|---|---|---|---|---|---|---|
| NC1 | A transaction waits more than a minute at the node | the node or network | a statement voided (half its bond); a dispute dismissed (its bond split) | OPEN-DESIGN (cause not understood: LIVE-34) | | node LIVE-34 |
| NC2 | Congestion longer than a period's spare | the network | a dispute misses its dispute period | OPEN-DESIGN (T30 H12: 9 s at 600 DAA) | | |
| NC3 | A miner withholds or reorders a dispute | a miner | the disputed statement is applied | OPEN-DESIGN (unverified: no document measures it) | a longer period | |
| NC4 | A miner takes the sender's tenth of a forfeit proof | a miner | a tenth | OPEN-DESIGN (COMM 5a) | | |
| NC5 | A node keeps about a day and a half of accepted transactions | | a loop away two days misses objects | OPEN-DESIGN (15.24a) | `--from-now`, `--begin-from` | node |
| NC6 | Storage mass: an end at the least is 355,000 of 500,000 (one a block); a call close 323,526 to 483,526 | | liquidations queue in a jump | OPEN-DESIGN (U4; F113) | | engine |
| NC7 | The stack's 244 places: a match asked 245; the twin's stack is unknown | | a correction may not fit | OPEN-DESIGN (STEP1 11; HARD 2.2) | the twin measured first | engine |
| NC8 | Transactions of 3.5 to 4.5 kB against a measure of 1 kB | | fees; block room | OPEN-DESIGN (matter H: DESIGN-OPEN) | the last phase | node LIVE-33, -34 |
| NC9 | An orphan, or an output another transaction spent | | a retry | PREVENTED (tool: three tries, `lib.rs` 472-512) | | LIVE-27 |

## 4. Attacks that cross families

| # | The attack | How it crosses | State | Source |
|---|---|---|---|---|
| X-1 | A lie in one form paid by another | a reserve-backed position's ledger note is paid by any reserve of the registry; a statement on a reserve-backed position writes orders or bids under the reserve-backed registry. The bilateral registry is apart (tag 28) | OPEN-BUILT X15 critical | HARD 1 (H1); STEP1 S2, S3 |
| X-2 | A key that is a counterparty and a delegate | a delegate that is also the other side tops up its own position and never disputes its own false close; with the other side it may take more than half a bond and the side's cooldown | PAPER P9 medium; REST question 10 | RESERVE review; REST 7 |
| X-3 | An owner that hedges outside its books | the sides of bilateral positions held outside the reserve offset its net for the owner while the shortfall stays inside; a side inside would save 78.7 KAS a 1,000 of notional | PAPER N8 medium; depends on whether services 1.2 and 1.5 are built | SERV review |
| X-4 | A registry shared by all reserves | one lie on one position reaches every reserve; one stray reserve stopped every loop (closed in the tool) | OPEN-BUILT X15; Z5 PREVENTED (tool) | T30; ARCH 2300 |
| X-5 | A committee shared by all positions | one quorum's lie reaches every position and reserve its accomplices face, the bonds of every statement anyone disputes, and (closed by decision 216) the option legs of merged positions; held against no stake, by design (STAKE-CAP 200) | BUILT, NOT RUN: what a lie decides is held until the judge by a freeze where a side watches, and given back by the record every refuted charge writes, on the markets of a committee of `committee create --struck` (decisions 227 to 235; PQ 3.7, 330 to 340: CJ18) | STAKE-CAP 1.2, 5, "As built", "As built, the committee's side and the tool" |
| X-6 | Fees that pay the committee for silence | half of each bond lost on a reserve-backed position to an unanswered point reaches the pool and the members by weight | OPEN-BUILT K1 high | LIMITS review |
| X-7 | A user that is both a bilateral position's side and a user of a reserve-backed position | "everything netted" hands the user's sides to the owner; the counterparties see only a new key; the hand-over's holds (T29-8) and waits (260 s) apply | PAPER N7 medium | SERV 1.5 and review |
| X-8 | Two positions hedged against each other | close the winner, keep the loser: the payout limit spent for spreads | PAPER T30 H7 medium | HARD review |
| X-9 | A reserve as a side behind bilateral positions | "moved along the dial" shares the position's layer alone; three forms during a move; no script converts a reserve-backed position | PAPER P10 medium | RESERVE review |
| X-10 | A lie answered with a false price note in either form | a right statement answered wrong pays half its bond to the answerer in both forms | OPEN-DESIGN (as CJ1) | LIMITS 2.1, 2.2 |
| X-11 | The book over both forms | `KpfTFill2` and a reserve filling orders nobody matched need a transaction of two ids | PAPER (REST 3; SERV "Assumed of D") | |
| X-12 | Your counterparties run the reserve tool | "the same is true of you when your counterparties do this": a jump of 5 % at a hundred times pays 42 % | PAPER P1 high | RESERVE review |

## 5. What was never checked

### 5.1 Corrections, and whether a reviewer read them after they were made

| Correction | Made in | Read after? | Source |
|---|---|---|---|
| Y12 (a leg owes its premium too, called or not) | T20's third round, `s587` | **Yes, by T21**: its test turned round, "closed" | `docs/audit/REVIEW-T21-board.md` 23-26; ARCH 2289. ARCH 7510, `DESIGN-OPEN.md` row I and `THREAT_MODEL.md` 523 still say "not read" |
| Y13 (two gained legs wait a max delay) | the same | **Yes, by T21**: "closed for an account that landed a lateness after the day"; what is left is Z4 | REVIEW-T21 27-29 |
| Z1 to Z6, T21's fixes | `s619` to `s622` | **No** ("the reviewer has not read the fixes"); Z4 run by T27 | ARCH 2293-2301 |
| A1 to A10, T22's fixes | `s649` to `s652` | Yes, by T22's second round (another reviewer) | REVIEW-T22 28-33 |
| B1 to B8, T22's second round | | unverified whether any reviewer read them | REVIEW-T22 37-44 |
| L1 to L6 of T23; T24's five lows; T25's two mediums | ARCH 5770-5778; 15.24 | not read again (no record of a reading) | ARCH 5763, 3374, 3413 |
| A to K of T26 | 15.28 | **No**: run by hand on the testnet before and after | ARCH 3712-3737 |
| T28-1 to T28-7 | STEP1 13 | **No**; run on a node (LIVE-33) | STEP1 13 |
| T29-1 to T29-6 | STEP2 13 | Yes, T29's second round | STEP2 14 |
| T29-7 | STEP2 14 | **Yes, T29's third round** ("built as section 14 says"); `DESIGN-OPEN.md` row I and `THREAT_MODEL.md` 523 still list it as unread | STEP2 16 |
| T29-12; the tool's refusal of a withdrawal that leaves the other to be liquidated | STEP2 16 | not made yet | STEP2 16 |
| X9, X10 | ARCH 7372 | yes, closed by T20 ("closed as stated by review T20", ARCH 7367-7368) | ARCH 7367 |

### 5.2 Reviews with no file under `docs/audit/`

| Review | Where it is recorded | Its tests | Commit |
|---|---|---|---|
| T23 (the last phase: rate on the gross, `KpfTCStep1`) | ARCH 17.8f, line 5763 | `auditT23_rate`, `auditT23_step1`, `auditT23_notes` | `4e3c6b0` |
| T24 (`KpfTMeet`) | ARCH 15.24, line 3374 | `auditT24_meet` | `613b9f7` |
| T25 (`KpfTMeetPart`) | ARCH 15.24, line 3413 | `auditT25_meetpart` | `d855f23` |
| T26 (the day's orders, coin, gathering) | ARCH 15.28, line 3712 | `kpf-cli/tests/auditT26_orders.rs` | `a58b368` |
| T27 | **no section of its own**: rows A9 (ARCH 2413), L6 (5778), Z4 (2299); whether it was a reviewer's or the author's is unverified | `auditT27_open.rs`, `kpf-cli/tests/auditT27_cli.rs` | `95798bb` |
| T28 (step 1 at the engine) | STEP1 12, line 563 | `auditT28_two.rs` | `c9a05f4` |
| T29, three rounds | STEP2 12, 14, 16 (lines 727, 859, 898) | `auditT29_two.rs` (20) | `dbeb1d0`, `ce5fe35`, `67f4bd5` |
| T30 | HARD, last section (line 354) | `auditT30_statements.rs` (5) | `e3af816` |
| S, U (steps 1 and 2 on paper) | STEP1 10; STEP2 10 | | |
| V, W (cover; passive shard) | `RESEARCH-COVER.md` 304; `RESEARCH-PASSIVE-SHARD.md` 318 | models not corrected to them | `b62b002`, `2f011c6` |
| K, R, N, P | LIMITS 347; REST 752; SERV 597; RESERVE 492 | reviewers' numbers kept in no file | `03ab263`, `6fda261`, `3ab902f`, `450982b` |
| D1 to D14 and the rounds of BIL | BIL 8, 9.8, 10.5, 11 | `research_round3.rs`, `research_round4.rs` | |

### 5.3 "Not checked", merged from the reviews of 2 December

- Sizes, the stack's 244 places for a match's arguments, storage mass beyond what tests print (S; T28).
- An Executor or an index over a registry that holds objects of tag 26 (T28).
- A node, for everything of step 2 at first; the commands read and not run (T29, first round).
- On a node still: a liquidation disputed; a price answered with a citation in the bilateral form; a statement voided, a point
  lapsed, a dispute dismissed in the bilateral form; `executor run`; T29-8 (LIVE-34; STEP2 15); a bilateral order ended
  before its time (LIVE-33).
- The twin `KpfTChangeC`: its size and stack; a statement's bytes (HARD "Not measured"; T30).
- A day of news: every model ran on 56.7 calm hours of one feed; honest flow assumed the worst; attackers assumed
  rational; the watch's p of 0.99 is assumed, not measured (HARD; T30).
- Model checks that cannot fail: none of nine in `research_statement_stakes.rs` (T30 H10); five in
  `research_cover2.rs` (V9); three in `research_passive_reserve.rs` (W9); four in `research_reserve_behind.rs` (P12).
- Reviewers' variants kept in no file: V, W, R, N, P (each review's first lines).
- Whether 5 % in 4 h 20 min, or 15.29's bucket, lets honest flow through: "not shown" (K, question 7); 15.29's
  honest numbers are of 40 calm hours and one path.
- Whether `KpfResApplyLeftManyOption` (11,922 bytes), `KpfResApplyLeftManyOptionCalled` (12,629) and `KpfBackedOpenLeg` take a payout limit (T30 H9).
- Whether T29-1 is true of the 138 and 171 forms: read for the 171 form only (STEP2 13 "Left").
- The cover: a seller's load, the law of jumps, what it costs to build (V review).

### 5.4 Headings that say "not built" (or the like) of what is built

Verified against `contracts/`, `crates/` and `docs/audit/`. None is edited here.

| File, line | The heading says | What is there | It should say |
|---|---|---|---|
| ARCH 854 (12) | "on paper and in numbers, nothing built" | `KpfResOpen.sil`, `KpfBackedOpenLeg.sil`; 13's "Built so far" (1102) | built in 13's form |
| ARCH 987 (13) | "on paper, after review 43" | "Built so far" at 1102 | on paper, then built at the engine |
| ARCH 1256 (14) | "nothing of it built" | 14.10 "Built of it"; `KpfStmtState`, `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerRow`, `KpfResCallClose`, `KpfResAnswerCall`, `KpfResCallPay` | built (14.10) |
| ARCH 2048 (15.13) | "read by no reviewer yet" | REVIEW-T20-offer-and-step-E.md | read by T20 |
| ARCH 2100 (15.14) | "read by no reviewer" | REVIEW-T21-board.md (`KpfTBid`, now `KpfBidPlace/Fill/Off/Part`) | read by T21 |
| ARCH 2162 (15.15) | "read by no reviewer" | REVIEW-T21 (`KpfBackedNet`) | read by T21 |
| ARCH 2214 (15.16) | "the loop's reading of a node not run" | LIVE-19 line 15, LIVE-23 to -27 | run on a node from live run 19 |
| ARCH 2889 (15.22) | "read by no reviewer; nothing built" | `shell` (`lib.rs` 459-463 cites 15.22); `KpfResCallCloseOneLeg.sil` (T23 read it "of 15.22") | parts built and read (T23) |
| ARCH 3439 (15.24a) | "on paper; not built" | its own subsection "A folder that begins from another's (built; on a node)" | the end not built; `--begin-from` built |
| ARCH 3738 (15.29) | "read by no reviewer" | BIL 10.5 (D12) read "15.29's correction"; LIMITS and its review used it | read in part (BIL 10.5) |
| ARCH 3862 (16) | "16.2 to 16.5 on paper, nothing of them built" | `KpfBackedAnswerSplit` (16.7), `KpfBackedAnswerMark` (16.9), spot and vault (16.14, 16.23), options (17) | built |
| ARCH 4149 (16.12) | "the whole of it on paper; nothing built" | `KpfBackedDepositToken`, `KpfBackedPayVaultNote`, `KpfBackedAnswerTokenOut`; 16.14, 16.19, 16.23 | built in steps 1 to 5 |
| ARCH 4381 (16.17) | "Step 4 on paper ... nothing built" | `KpfBackedPayOwed.sil`; 16.19 | built (16.19) |
| ARCH 4697 (17) | "on paper; a model in numbers, no script" | `KpfPriceWriteExpiry`, `KpfResWriteExpiry`, `KpfBackedExpireLeg`, `KpfResAnswerRow`, `-RowD`, `KpfResPutRowOption/Out`; T19 | built |
| ARCH 5226 (17.8b) | "on paper, reviewed" | REVIEW-T5 "at the script engine"; `KpfResAnswerWithdraw`, `KpfResAnswerCall` | built, read at the engine (T5) |
| ARCH 5297 (17.8c) | "on paper, reviewed" | REVIEW-T6 "at the script engine"; `KpfResCallPay`; the gate in `KpfBackedOpenLeg`, `KpfBackedOpenLegOption`, `KpfResVoidWithdrawByNote` | built (T6) |
| ARCH 5394 (17.8d) | "on paper, for review" | REVIEW-T9 (stage 1), REVIEW-T10 (stage 2), both at the engine | built (T9, T10) |
| ARCH 5625 (17.8e) | "on paper" | its own table says "built: below"; `KpfResApplyLeftCalled`, `-DC`, `KpfResApplyLeftManyCalled`, `-DC` | decided and partly built |
| ARCH 5786 (17.8g) | "on paper" | `KpfPriceWriteExpiry`, `KpfResWriteExpiry`, `KpfBackedExpireLeg`; LIVE-25 | built and run |
| ARCH 5992 (17.8h) | "on paper, for review" | REVIEW-T12; commit `1f89ec0` named by REVIEW-T14 | built |
| ARCH 6271 (17.8i) | "on paper, for review" | REVIEW-T14, T15, T18; `leg open --kind --day --strike --premium` | built |
| ARCH 6493 (17.8j) | "nothing of it built" | REVIEW-T19 "17.8j as built"; `KpfResCallClose`, `KpfResApplyLeftOptionCalled` | built (T19) |
| COMM 505 (8a) | "measured, not built" | the thin position family it designs is in `contracts/legacy/positions/` (26 scripts, e.g. `KpfTLiqProve.sil`) | built, now legacy and frozen |

Not headings, the same kind: COMM line 9 and line 445 ("Pools and fees are designed, not built"; "the rest of
this section is designed, not built"), while `KpfFeePool.sil`, `KpfFeeSweep.sil`, `KpfFeePay.sil`, `fees sweep` and
`fees pay` exist (pools of a member are not built); COMM 625 and 657 ("not built: the proof"; "`KpfTLiqProve` is not
built") while `contracts/legacy/positions/KpfTLiqProve.sil` exists; COMM 1324 ("not built yet: the member's
tool ... publishes its signed price") while `price write --statement` writes the price note on chain (LIVE-26; a
member's tool that watches disputes is still not built); and the HELP of `crates/kpf-cli/src/lib.rs` line 184
("The committee's fee is not built"), against its own lines 86-92.

## 6. Severity by today's state

**(a) Before anything of worth is put into a reserve**
1. X15, critical (CS1 to CS5): `KpfStmtState` refuses a period below 600 DAA (H1); kind 5 by its owner and the
   reserve-backed kinds by their user (c); the twin with every object held when stated, a mark that asks nothing refused
   (b, H3, H5); a bond of a fifth of T with the answer's half to the disputer (H2). One new library; nothing of
   the 75 carried over (HARD 7).
2. X13's rest and T30 H4: the payout limit on payouts with withdraws inside and a refill by coins received (H6); a call's
   bond of a hundredth of the reserve. Depends on one model of HARD and LIMITS together (K4: the payout limit's size).
3. X14, K1, K2, high: a right statement on a reserve-backed position must not lose its bond to a silence, and no lapse may feed the
   pool; b4 only for kinds 7, 8, 12 to 14 (K3).
4. The tool first (HARD 7): periods below 600 refused; the loop watching the whole registry and answering
   disputes on its owner's own statements (K1).
5. X12 high for the owner (priced by `--fee-bps` until checked on one side); X11 medium.

**(b) Before a bilateral position is opened with a counterparty one does not control** (STEP2 14, 15)
1. T29-8: a hand-over in two steps (REST 2; `KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`); until then the other side holds it.
2. T29-10 and TK13: `executor run` at the statement's own feed reading, and as a loop (REST 5.1, its step 0).
3. A period no shorter than a citation and a round (about 60 s): the tool takes 50 DAA today (TW16, P6).
4. A watch that runs for every period (T29-9: an undisputed false statement takes the whole margin).
5. The committee chosen with this known: a lie takes the pot; a silence holds every priced exit for Q (a day) and the
   loop's hour, then pays whoever lost since the last strike the move since it (a2 built: SILENCE 6.1, CJ4).
6. Done already: T29-7's correction read (STEP2 16). Left low: T29-11, T29-12, N4.

**(c) Before a mainnet is thought of**
1. All of (a) and (b), and every PAPER finding of a design chosen to be built (R1, R2, N1, N2, N5, P1 to P5).
2. The committee: a lie bounded neither in time (D8) nor in bilateral positions, "no answer on paper" (BIL 11.3); silence
   (a2 built with K6's limit said and K7's posts, SILENCE; not run on a node); aimed silence (K2; SILENCE decision 184
   rests the loop a day on a market after one); the judge as a vote of another stake.
3. The watch as something somebody is paid to do (HARD 5, N4) and congestion against the period (H12, NC3).
4. One reading of the whole by a reviewer that has read none of it (`DESIGN-OPEN.md`, the order, 6).
5. Matter H: transaction sizes, the S1 rate, a genesis at a block's limit.
6. Section 5: the corrections no reviewer read, the reviews with no file, the stale headings.
7. Keys in plain files; a feed of two venues trusted; the network refused by the tool alone (scripts unverified).

## 7. Where the documents contradict each other (nothing chosen here)

- **Y12, Y13**: "not read by a reviewer" (`DESIGN-OPEN.md` row I; `THREAT_MODEL.md` 523; ARCH 7510) against
  "closed" by T21 (REVIEW-T21 23-29; ARCH 2289).
- **T29-7**: listed as unread in `DESIGN-OPEN.md` row I and `THREAT_MODEL.md` 523; read in T29's third round (STEP2 16).
- **What a lapse costs on a reserve-backed position**: "half a bond" (STEP2 10; open row X11) against the whole bond (`KpfStmtDisputePoint` 182;
  LIMITS 1.1; K1); ARCH 15.26 (3590-3592) says both bonds back (LIMITS question 2).
- **The payout limit**: 10 % at once and 2 % an hour, refilled by time, withdraws inside (HARD; T30) against 5 % a period
  of 4 h 20 min (LIMITS 3d, 4.3) and a refill by season (SERV 2.6) (K4).
- **Who is paid the answer's half**: "anyone, a race" (`KpfBackedAnswerWithdrawClose` 123-133; `KpfBiAnswerWithdraw` 107, 126; HARD 5)
  against the disputer (T30 H2; N4).
- **The dispute period of a bilateral position**: 600 DAA (REST; HARD) against 50 DAA (RESERVE's model; LIVE-34); nobody owns a
  template's least (SERV review).
- **The library's count**: 76 (HARD 6), 78 (LIMITS 3a), 79 (T30; K10); a library of its own for the bilateral form (REST 6.2).
- **The merge**: REST says it follows BIL 13 and contradicts "not in it: several legs by nobody's signature" (R4).
- **SERV against REST**: who liquidates a sleeping counterparty's loser; who fills an order into a reserve-backed position (R8).
- **REST 1.7** ("any object behind two counterparties is the pool the goal refuses") is struck by its review.
- **LIMITS 2.1** ("a take takes nothing of another's") is wrong by its own review (K8); ARCH 15.29's table repeats it.
- **The loop**: `reserve_cmds.rs` 578 says it does not dispute, against 575-577 and `--jobs dispute`; its comment says
  `--watch-bps` 200, the code 50 (634); HELP lists `--jobs` without `match`, which `KEEP_DO` (562) has.
- **COMM 5a** names `seat-forfeit` and `tick-sign`; the commands are `member forfeit` and `price sign`.
- **The HELP** said `c-position`; the command dispatched was `c-account` (`lib.rs` 397 against 648); both are `legacy c-position` now.
