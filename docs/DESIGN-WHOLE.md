# The whole design, for a decision (on paper; one model; 2 December 2026)

> The 171-byte family this page describes as live (side A always in the position, side B always behind a reserve) moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; nothing of it is live (`docs/PRINCIPLES.md`).

Status: a synthesis of the six papers of `DESIGN-OPEN.md` and of their reviews, written after all six were read.
Nothing of scripts is built by it and nothing is run. Read by no reviewer. Where a paper and its review differ,
the review is what is used here, and it is cited by its finding (H, K, R, N, P and a number). Its model is
`crates/kpf-protocol/tests/research_whole.rs` (standard library alone; nine tests, all pass:
`rustc --edition 2021 --test -O FILE -o OUT.exe`, then `OUT.exe --nocapture`). A choice that no paper or review
made is marked **DECIDED HERE** with its reason. The threat model is written beside this paper
(`docs/THREAT_MODEL-WHOLE.md`); 2.10 names the threats these choices leave, for it to carry.

**What holds, first.**
- The bilateral position as built (steps 1 and 2) does what its papers say, at the engine and on a node, and a false
  statement on it reaches its own pot and nothing else (`DESIGN-BILATERAL-STEP2.md` 13, 14, 16; `LIVE-34.md`).
- "One to one, each with several legs: can the margin behind be one?" **Yes**, and it is the cheapest form on the
  table: 6.0 % of the notional where separate margins ask 11.4 % (1.9 % against 7.4 % at a hundred times; P5).
- A reserve can be made safe to fund by somebody who watches without a gap: with five changes (H1 to H8) no lie made
  blind pays where ten statements in eleven are disputed in time and the committee answers, and with nobody
  watching at all its own coins leave at 11.6 % in an hour and 44 % in a day, not all at once (2.7).
- The six papers do not contradict each other in any way that cannot be resolved: Part 2 resolves twenty-one
  conflicts, and one model now carries one set of numbers.

**What does not hold.**
- **As built, any reserve of a registry is emptied by anyone at no risk** (X15, critical, shown at the engine). The
  smallest change that ends "no watch stops it" is two scripts of the 75 (Part 5, step 1); the change that makes
  lies lose is a twin of the stating script (step 4).
- "Capital behind", "a lie takes little" and "a winner is paid at once and in full" are not had together in any
  form. Each form gives two and a degree of the third (Part 3). After a jump of 10 % a hardened reserve at its
  requirement pays its middle winner after 16 to 30 hours and never pays the last (2.7).
- The payout limit bounds what a reserve's own coins lose. It does not bound what its users lose to a lying quorum:
  a liquidation is anyone's on a reserve-backed position, and what false liquidations pay in passes through (2.7; new here).
- A watch's "p" is of lies made blind. A liar that probes for a gap in the watch gains against a reserve of more
  than about 700 KAS if the watch is down ten minutes a day, and against any reserve under a silence (2.7; new here).

## Part 1. Where things stand, on one page

### 1.1 Built and sound

| What | Where | Tests, runs |
|---|---|---|
| The default library of 75: reserve-backed positions (171 bytes, up to six legs, futures, options, tokens), reserves with a ledger, the gate, the call, ledger notes, the book (offers, bids, matches), the committee's price note and citation | `ARCHITECTURE.md` 12 to 17; `thin_artifacts.rs` `SCRIPTS` | 879 tests in the default build; testnet-10, live runs 19 to 32 |
| Behind the feature `bilateral`: the bilateral position, steps 1 and 2 (ten scripts; an order, a match, an addition, a close by both, a withdrawal, a liquidation, a close alone, a hand-over) | `DESIGN-BILATERAL-STEP1.md`; `-STEP2.md` 10 to 16 | 964 tests with `bilateral` when step 2 was corrected (`-STEP2.md` 13); review T29 in three rounds (twenty tests); `LIVE-33.md`, `LIVE-34.md` |
| The engine and the node say the same numbers: every transaction as the engine had it, sizes within a few bytes | `DESIGN-OPEN.md`, "Why paper first" | live runs 33, 34 |
| On a bilateral position: the bond no side can price the other out of (T29-1, T29-7); a hand-over that never shortens the side cooldown (T29-2); a withdrawal whose outputs are held when stated (T29-6); one statement a side in two lives (U2) | `-STEP2.md` 13, 14, 16 | at the engine; a withdrawal, a dispute answered, a hand-over, a close alone and a liquidation on a node |

### 1.2 Built and broken

| | Severity | What | Did a node ever run it | Closed by (Part 5) |
|---|---|---|---|---|
| **X15** | **critical** | Anyone opens a reserve-backed position with a dispute period of nothing, states a withdrawal whose ledger note names any reserve of the registry and applies it at once; a stranger's withdrawal; a leg nobody entered taken out by a right close; a stranger's liquidation with a ledger note of all the reserve holds. Bond 0.2 KAS, given back | No. At the engine: `auditT30_statements.rs`, five tests that pass while they assert it | (i), (ii): step 1. The rest: step 4 |
| X13 | high | A statement nobody disputes is applied as it says and the reserve pays it; any key states; the bond is the pot's whatever is asked | Partly: live run 27, a close 5 % over the feed stood two times of three at a period of 20 s | step 4; where nobody watches, step 5 |
| X14 (K1, K2) | high | A RIGHT statement on a reserve-backed position disputed at its price loses its whole bond unless a citation of its own time comes in the period: half to the disputer, half to the fee pool and so to the committee's members. The loop does not answer disputes, so it is the default state | No (read from the scripts; a citation took about 40 s in live run 26) | the tool at once (the loop answers); step 1 (the pool's half); step 4 (the lapse rule) |
| X12 | high for an owner | A user chooses when a leg closes and at what price within the tolerance: 23.8 basis points a leg (8.0 at a hundred times) | No (replayed on the feed's log) | step 4 (a losing close checked on one side) |
| X11 | medium | A user of a reserve-backed position holds off its own liquidation for half a bond a round | No (read) | step 4 (the side cooldown written when stated) |
| K8 | medium | A withdrawal at a false price takes out the margin that covers its losses; the loss leaves by no payer | No (read) | not closed: bounded by the withdrawer's own coins (2.3) |
| T29-8 | medium | Additions respend a bilateral position every half max delay; a hand-over of two signatures never lands. 98 KAS of fees a day | No (at the engine: eight additions) | step 3 (the side offered) |
| T29-9 | low, as designed | A false withdrawal nobody disputes takes all the other side's margin and may strike any leg | No | not closed: a bilateral position is watched (Part 7) |
| T29-10, T29-4 | low to medium | `executor run` judges at the last feed reading, not the statement's own | No | the tool at once |
| T29-12; of T29-7 | low | The lesser counter margin floors the bond for both sides; a withdrawal that leaves the other side to be liquidated only bars the withdrawer | No | step 2 |
| A template's leasts | medium | `KpfOrderMatch` takes a dispute period of 1 DAA and a bond rate of 1 basis point (`DESIGN-BILATERAL-REST.md` 3.4). Live run 34 ran at 50 DAA | Yes, at 50 DAA, by the founder's keys alone | the tool at once; step 2 (two constants) |
| X4, X5 | narrower; low | A position with an ended option leg states nothing until the leg is ended; nothing reads the reserve's price note of a day | No | the last phase |
| Sizes (H) | | A match 4.4 kB, a statement 3.4 to 3.9 kB, a price answered 8.0 kB; twenty of the 75 scripts are above 3 kB; a genesis of 85 at 98 % of a block | Yes (measured) | the last phase; Part 4 says what each step adds |
| Honesty (I) | | No threat model of the position family, of the bilateral position, of the committee; no runbook; reviews T23 and later have no file under `docs/audit/` | | beside this paper |

### 1.3 What the six papers concluded, after their reviews

| Paper | In three lines |
|---|---|
| **A** `DESIGN-STATEMENT-HARDENING.md`, review T30 (H1 to H12) | What is built is critical (X15). The design stands with H1 to H8: `KpfStmtState` refuses a period below 600 DAA; the object's own key states; a twin holds every output when stated; a bond of a fifth of what is withdrawn with the answer's half to the disputer; a payout limit of 10 % at once and 2 % an hour on payouts. The bound is of payouts alone (H4), and honest winners wait on bad days (H8) |
| **C** `DESIGN-COMMITTEE-LIMITS.md` (K1 to K10) | The facts stand and are worse than said: a silence, a slow committee or five members of fifteen refusing chosen times pay whoever disputes right statements (K1, K2). A lapse on a user's own kinds gives both bonds back and writes the user's side cooldown (b4 as K3 narrowed it); "no price since S" is built again, the owner may state it too, and it lets a third of the weight move value (K6). A lie lasts thirteen hours at the least and has no upper bound |
| **D** `DESIGN-BILATERAL-REST.md` (R1 to R12) | Not yet as written. Part 1 alone is sound in a narrower form: anyone merges only positions never stated on (R2, R3); across markets is the founder's (R4). The offer of a side stands and answers T29-8. A liquidation handed on must not write the winner's side cooldown two lives out (R1); going out of the middle can leave the stayer facing a side with nothing (R5) |
| **E, F, G** `DESIGN-SHARD-SERVICES.md` (N1 to N10) | Not yet as written. A cover's seller must liquidate at the ordinary threshold and the cover is priced at its bound: 0.24 to 0.61 % a side a week, not 0.163 % (N1); both sides sign its withdrawal (N2). A fill checked on both sides gives its filler the tolerance (N5). One reserve for forty users stands as worked; the goal's third row is given by neither form |
| **Reserve** `DESIGN-RESERVE-BEHIND-PAIRS.md` (P1 to P12) | The saving is real and is jump risk moved onto counterparties (P1). One pot beats one reserve wherever one counterparty or a reserve holds both legs (P5). The tool first, with a farther trigger (P3); the object's cure loses a race and is not worth scripts (P2); the dial makes honest winners wait hours to days and is a new decision (P4) |
| `DESIGN-OPEN.md` | The engine and the node agree, so the design is finished on paper first. Nine matters, A to I. Nothing more is built or run until the papers are read and decided |

## Part 2. The conflicts between the papers, resolved

### 2.1 Every conflict, the two positions, and the one that holds

| | The matter | One position | The other | Holds, and why |
|---|---|---|---|---|
| 1 | Who loses a bond where no citation comes | A 2.3, 5: the stater; "T/20 to the watcher when a lie lapses" | C 3b: b4, by the kind | **b4 as K3 narrowed it** (2.2). A silence must not pay disputers (K1); A's larger bond would else be what an honest user loses (the model: 20 KAS a try for a gain of 100) |
| 2 | What a watcher's "p" is | A: a dispute lands in time | K4: a watcher is paid only where an answer comes in time | **Two numbers**: a dispute in time, and an answer in time. A lie of sums is answered by a script; a lie of a price by a citation alone. The model carries both |
| 3 | `KpfStmtDisputePoint` | A 6: not changed | C b4, K1: its lapse changes | **Changed** (line 182's kinds; the copy's half never to the pool) |
| 4 | Who is paid for catching a lie | A 5, as built: whoever answers, a race (`KpfBackedAnswerWithdrawClose` 119-133; `KpfBiAnswerWithdraw` 107, 126) | H2, N4: the disputer | **The disputer, half the bond**, in both forms: a liar else has half back by answering its own lie. The other half: to the other side's key on a bilateral position; burned (left to the miners) on a reserve-backed position, where no reserve is spent at an answer (**DECIDED HERE**); never to the fee pool (K1) |
| 5 | The bond's share | A 2.3: a tenth of what is withdrawn | H2: a fifth | **A fifth**, so that the half that may come back to a liar that is its own disputer still leaves a tenth. A call's bond no less than a hundredth of what the reserve holds (H4). 2.4 for a bilateral position |
| 6 | The payout limit | A 2.5: 10 % at once and 2 % an hour of what the reserve holds, filled by time and by what is paid in; withdraws outside | C 4.3: 5 % a period of 4 h 20 min, sized to a stake of a fifth of the gross; withdraws inside. N 2.6: renewed each season | **A's size and base, filled by time and by coins received (H6), withdraws inside (H6), no season** (2.3). C's size makes honest payouts wait in 51 to 91 % of epochs (H's last section); the stake is recomputed on this base (2.7) |
| 7 | What the payout limit bounds | A: "with nobody disputing a shard loses no more than 10 % at once and 2 % an hour" | H4, K8: withdrawals, tokens out and understated losses leave by no payer | **Payouts alone**, and it is said so. What leaves by no payer is bounded by the bond's base (a withdrawal's amount and a token's worth are in T) and by the liar's own coins |
| 8 | The least dispute period | A 2.4: in `KpfResOpen` | H1: in `KpfStmtState`, for every object. R 3.4: two constants for bilateral terms. P: ran at 50 DAA. N: "nobody owns a template's" | **600 DAA everywhere** (2.4). A reserve's opening never reaches a position its attacker opens (H1). At 50 DAA nothing is disputed and nothing cited (the model) |
| 9 | "No price since S" | C 3a: the user's alone on a reserve-backed position; refuted by a citation | K6, K7: the owner must have it too; members sign for refutations; a third of the weight moves value by it. H: a kind of the twin | **Built in both forms, either party states it, as K6 and K7 correct it** (2.5), if the founder says so (Part 6, 5) |
| 10 | A hand-over that additions do not hold | N (assumed of D): two steps, an intent that only a completion or a lapse spends | R 2: a side offered by a note; the taking is one signature | **The side offered** (R's review: nothing but an addition leaves its hash; it holds nobody). `KpfBiHandOver` stays |
| 11 | The 216 bytes | N 1.3: the 183 and a cover's serial | P 8: the 183 and a reserve's id, "to be made one with it" | **Neither is built now.** The length is kept for one name of what stands behind a position. Seven built scripts and the ten new ones of D would have to take it (R8) |
| 12 | A third party's liquidation on a bilateral position | N 1.2: "nobody calls: the stepper acts on any account" | R 4.1, U2: only the other side states a liquidation | **No stranger states a liquidation.** A key liquidates where it is the other side, or the other side named it (a delegation, R 4.2), or it completes a liquidation that stood (`KpfTStepOn2`, with R1). A cover's seller, if a cover is built, is named by the withdrawal both sign (N1, N2) |
| 13 | An order nobody matched, filled into which form | N 1.4: into a reserve-backed position, a transaction of two ids | R 3.2: a bilateral order becomes a bilateral position; a reserve's holder fills as a user | **A bilateral position, always.** No transaction of two ids exists or is asked. The reserve then does nothing in that service: its owner is a rich user (N8) |
| 14 | The watch | A 5: an owner's two watchers. R 5: `executor run --loop`. N 1.1: a reserve watches for a bilateral position. P: `two-keep` | K1: the loop must ANSWER; P11: one loop | **One loop, by scope** (2.6). No standing reward in any script (A, R, N agree) |
| 15 | A liquidation cured or handed on against its application | R 4.1: `on` races the application. P 3.3: the cure races it | R1, P2: whoever lands first decides | **The statement says whether it may be handed on**, and the application waits that dispute period. The cure is the loser's own key through `on`. P's object is not built |
| 16 | An auto top-up or one pot | P 0 to 6: one reserve behind bilateral positions | P5: one pot beats it | **One pot first** (the merge, or a reserve); the auto top-up where the two counterparties must stay apart |
| 17 | One position form or two | P 8: the reserve-backed form "moved along the dial" to one layout | P10: only the position's layer is shared; three forms during the move | **Two forms, one layer of rules** (Part 3) |
| 18 | How many scripts, how many libraries | A: 76. C: 78. H, K9: 79. R 6.2: a library of its own for the bilateral positions | | **Two libraries: 78 and 31** (Part 4) |
| 19 | A citation of which time | K2: only the statement's own t0 | C 3a, N3: any time at or after S; a cover's P0 | **The statement's own for a price point; any time at or after S for the statement of no price.** A cover's P0 waits with the cover |
| 20 | A merge after a false withdrawal | R 1.3: "one account more" | R2: one lapse poisons a key for good | **R2**: anyone merges only positions never stated on, with a coin that landed after all four times (R3) |
| 21 | Tags and names | P: tag 31 for a reserve; a mark by both | R: tag 31 the offered side, 32 the delegation; `KpfTAgree2` | **R's** (P11). The mark by both is `KpfTAgree2` |

### 2.2 Who loses a bond where no citation comes, by kind

A price point is answered by a citation of the statement's own time and by nothing else
(`DESIGN-COMMITTEE-LIMITS.md` 0). The disputed object a period old with no answer lapses (`KpfStmtDisputePoint` 161-162).

| The form, the kinds | As built | Resolved | What it leaves |
|---|---|---|---|
| A reserve-backed position's own kinds: a withdrawal (7), a close (8), made two (12), a mark (13), tokens out (14) | the stater's whole bond: half to the disputer, half to the pool (`KpfStmtDisputePoint` 178-200) | **both bonds back; the statement ended; the user's side cooldown written when it stated** (b4; X11's rule) | under a silence a lie of a price costs its maker fees alone (2.7) |
| A liquidation (9) and a sale (15), anyone's | the same | **the stater's whole bond: half to the disputer, half burned** (K3), since no time holds a stranger's statement | a loser disputes its liquidations under a silence and is paid half: it is liquidated by a call close or by the statement of no price of 2.5 |
| A reserve's: a withdrawal (5), a call (11) | the same | **the same as today but the pool's half burned** (the reasons of reviews 38 and 45 stand) | under a silence nothing is called and nothing withdrawn (K6) |
| An entry (10) | both back; the marked position undone | as built | |
| A bilateral position: a withdrawal (2), a liquidation (3), a close alone (4) | both back; the stater's side cooldown written (`KpfBiState` 224-228) | as built | a liar states for fees; a disputer holds for fees: one life in two |

Where an answer comes and says WRONG, the stater loses its bond in every row: half to the disputer, half as 2.1,
row 4. Where it says RIGHT, as built (a quarter of the disputer's bond to the stater).

### 2.3 The payout limit

| | Resolved | From |
|---|---|---|
| Its base | what the reserve holds, counted when a payer runs | A 2.5 |
| Its size | **10 % at once and 2 % an hour**, library constants | A 2.5; H's last section; the model's last test |
| Filled again | by time, and by every coin a payer receives, up to the burst | A 2.5; H6. No season, no renewal by anyone (so an owner that walks away does not stop payouts: against N 3.1 (c)) |
| Where it is | two numbers in the ledger beside the claims' three; 27 bytes become 45 | A 2.5 |
| Covers | every payout of the thirteen payers (ledger notes of legs and of a mark, IOUs, a called reserve's pay, an ended option's gain); **withdraws** | A 2.5; H6 |
| Does not cover | a withdrawal's amount, a token leaving, a loss understated: they leave by no payer (K8, H4); what users lose to a false liquidation (it is paid IN); anything of a bilateral position | H4 |
| What bounds those | T is in the bond (a withdrawal's amount, a token's worth: H4); the liar's own coins and collateral; for a user asleep, its own margin | |
| What it costs | honest winners wait: at the requirement, on the path's worst day with users short, in 61 % of epochs, up to 11.3 h; at twice the requirement 10 % and 2.8 h (H8; reproduced) | 2.7 |
| The committee's stake against it | a lie of 13 h takes 30.5 % of a reserve's own coins: 1.6 % of the gross at the runs' terms, 0.2 % at a hundred times. A stake of a fifth of the gross (15.29) is three times that and all the users' margins together | 2.7 |

### 2.4 The least dispute period and the bond, in each place

| | Dispute period | Bond | Held where |
|---|---|---|---|
| A reserve (a withdrawal, a call) | 600 DAA | a withdrawal: what it holds at the rate, 1 KAS at the least (as built); a call: no less than a hundredth of what it holds (H4) | `KpfStmtState` refuses an object below 600 DAA (H1); `KpfResOpen` the same, so that no reserve is born that cannot be stated on (**DECIDED HERE**) |
| A reserve-backed position | 600 DAA | the larger of the pot at the position's rate (0.2 KAS at the least) and **a fifth of T**: what its ledger note asks above nothing, what it lowers the debt by, a withdrawal's amount, a token's worth | `KpfStmtState` now (one line), the twin `KpfTChangeC` after |
| Bilateral terms | 600 DAA | as built: twice the greater of the lesser margin and the counter margin asked OF THE STATER (T29-7, T29-12), at the template's rate; **the rate 1,000 basis points at the least** | two constants in `KpfOrderMatch`, `KpfTFill2`, `KpfTAgree2` (R 3.4) |

**DECIDED HERE: the template's least rate is 1,000 basis points, not R 3.4's 100**, because at 1,000 a balanced
bilateral position stakes exactly a fifth of what a false close takes (4 KAS on 20 a side; 1.2 on 6 in live run 34),
so one number holds in both forms and one sentence tells a user what a lie risks (asserted in the model). What it
costs: an honest stater posts a fifth of the lesser margin for a statement's life. What it leaves: a side at its
withdrawal floor stakes 5.5 % (T29-1's residue); "a bond of a fifth of what the statement moves from the other
side" would close it and is for the last reader.

600 DAA holds a watcher that runs (rounds of 17 to 35 s: 1.000 in the model) and a citation (about 40 s); it
leaves nine seconds against the worst round measured (H12; 0.995 in the model with rounds up to 51 s). The tool
measures its own round and refuses to rely on a period it does not beat by a third.

### 2.5 "No price since S"

| | Resolved |
|---|---|
| Who states it | either side of a bilateral position; on a reserve-backed position the user, and the owner on its own positions (K6) |
| How | a kind of the stating twin (`KpfTChangeC`, `KpfBiState`) that `KpfStmtDisputePoint` does not take; a bond; the stater's side cooldown written |
| Ended by | anyone, with a citation of the position's committee and market for ANY time at or after S (members sign for these too: K7); a statement of no price that lands before its own S is ended. Half the bond to whoever ends it |
| Unended for Q | Q is a term, a day (864,000 DAA) at the least, held by the scripts (the reviewer's answer 4) |
| Settles at | the last strike. A bilateral position: each side its margin as it stands. A reserve-backed position: every leg closes at its entry, an option's premium as the day's "none" |
| For whom | whoever lost since the last strike gains what the price moved since: on the path a day moved 2.2 % at the middle and 5.4 % at the most, which is 22 % and 54 % of a margin of a tenth (2.7). On a reserve-backed position the reserve pays it, by no payer |
| A cover | none is built; where one is, the fallback close frees it and pays nothing (**DECIDED HERE**: at the entries nobody is short) |
| What a side does | strikes often: a withdrawal, a mark by both (`KpfTAgree2`), which asks no committee |

### 2.6 The three watches as one loop

| Duty | Reserve-backed form | Bilateral position | From |
|---|---|---|---|
| Judge every statement at its OWN feed reading; dispute beyond the tolerance and a safety; dispute what it cannot rebuild | every object of the registry, not its reserve's alone, until the twin is built; then its own reserve's | every position of its keys, or of the keys it watches for | A 7; T29-10; R 5.1 |
| **Answer** disputes of its own statements and of the parties it serves: ends, rows, and a price by fetching the price note and citing it | `statement answer`, in the loop | `statement answer`, in the loop | K1 |
| Apply, lapse, void | `--jobs apply,lapse,void` | the same | 15.17 |
| Apply ledger notes, those that pay in and those that pay out in turn | `--jobs notes` | none | 2.7 (the order after a jump) |
| Keep: add to a losing position, withdraw from a winning one, liquidate before a withdrawal | none (the reserve's one pot) | `two-keep` | P 2 |
| Merge, net, sell a gain by a hand-over | `KpfBackedMerge`, `KpfBackedNet` by the user | `KpfBiMerge`, `KpfBiNet`; an offer in place of a withdrawal that is disputed (P6) | R 1.7; P6 |
| Liquidate | anyone's (kind 9); `--jobs liquidate` | the other side, or its delegate | U2; R 4.2 |
| Paid | half the liar's bond a catch; nothing for being there | the same | 2.1, row 4 |

`executor run`, `exec-two`, `executor run --loop` and `two-keep` are this one loop with a scope (own keys; the
keys of others; a reserve; a registry) and a list of duties.

### 2.7 The model: one set of numbers

`research_whole.rs`, nine tests. Its assumptions are its header's: the feed's 680 epochs of 300 s (56.7 hours, no
day of news); the worst honest flow (every gain out in its epoch); a rational liar that lies of a price; the
testnet's measures of a round, a landing and a citation. What is asserted can fail; the rest is printed.

**(a) A liar that lies blind, with a watch that disputes a share of its lies in time** (ten positions of 5 KAS,
one lie a position every 260 s; the attacker's net a day / the reserve's loss a day, in KAS):

| Reserve, watch | As built | Resolved, a committee that speaks: the liar its own disputer / never | Resolved, under a silence |
|---|---|---|---|
| 600, nobody | 600 / 600 | 263 / 265 | 263 / 265 |
| 600, 0.8 | 599 / 600 | 90 / 265; 39 / 264 | 252 / 265 |
| 600, 0.9 | 597 / 600 | 17 / 264; 0 / 0 | 240 / 265 |
| 600, 0.95 | 595 / 600 | 0 / 0 | 236 / 264 |
| 600, 0.99 | 575 / 600 | 0 / 0 | 230 / 259 |
| 2,132, 0.99 | 2,108 / 2,132 | 0 / 0 | 887 / 917 |

A lie is worth nothing where a dispute lands with a probability above 0.9959 as built (a reserve of 60), above
0.833 resolved, above 0.909 where the liar is always the disputer of its own lie (asserted: 5/6 and 10/11).
**Under a silence the watch stops deterring**: a disputed lie of a price lapses at no cost (2.2, row 1), so it is
tried at every chance and the reserve loses the payout limit's pace at any watch below certainty (asserted as the
limit it is). A silence is five members of fifteen refusing chosen times, which nobody can charge (K2).

**(b) A liar that probes.** One position states a wrong statement of the least bond every two lives; a probe that
stands shows a gap in the watch, and the lie follows. A gap of ten minutes; a prober's net a day (reserves of 60
/ 600 / 2,132 KAS):

| The gap comes | As built | Resolved, a committee that speaks (none of a probe's bond back) | Resolved, under a silence |
|---|---|---|---|
| once a day | 24 / 564 / 2,096 | -63 / -8 / 148 | 3 / 58 / 214 |
| once a week | -28 / 50 / 268 | -69 / -61 / -38 | -2 / 6 / 28 |
| once a month | -34 / -16 / 35 | -69 / -67 / -62 | -3 / -1 / 4 |

Probing pays above a reserve of 682 KAS for a gap a day, 4,774 a week, 20,461 a month (a least bond of 0.2 KAS;
about five times those at a least bond of 1 KAS). So the papers' "at 0.99 nothing" is of lies made blind; **what a
reserve needs is a watch with no gap as long as two dispute periods**, and its size says how rare a gap must be.

**(c) A quorum that lies.** What leaves a reserve's own coins through its payers, the accomplice asking everything:

| Payout limit | 1 h | 8 h | 13 h, the earliest verdict | 24 h | 72 h | 252 h |
|---|---|---|---|---|---|---|
| 5 % and 1 % an hour | 5.9 | 12.2 | 16.5 % | 25.2 | 53.7 | 92.4 |
| **10 % and 2 %** | 11.6 | 23.2 | **30.5 %** | 44.2 | 78.7 | 99.4 |
| 15 % and 3 % | 17.3 | 33.0 | 42.3 % | 58.6 | 90.2 | 100 |
| the committee paper's 5 % a period of 4 h 20 min | | | 20 % | | | |
| none (as built) | 100 | | | | | |

So K4's "36 % against 20 %" is 30.5 % against 20 % (the refill is of what is left). Forty users of 1,000 KAS, 28
long and 12 short, the runs' terms, the reserve at its requirement of 2,132 KAS, a lie of 13 hours: the reserve's own
coins lose at the most 650 KAS; **the users' margins, 2,200 KAS, are liquidated in at the false price and pass
through**; the accomplice takes out up to 2,850 KAS (asserted: the payout limit bounds the reserve's loss whatever
is liquidated in and when, and does not bound the users'). A liquidation is anyone's on a reserve-backed position, so the
accomplice need be nobody's counterparty; on a bilateral position it must be a side. By no payer, an accomplice
holding a quarter to a half of the gross on the losing side avoids 94 to 865 KAS more (4 to 41 % of the
requirement; the path moved 0.94 % at the middle and 4.32 % at the most in 13 h). A bilateral position of 20 KAS a
side loses its 20 KAS and 4 KAS for each statement of its own answered wrong, whatever the hours.

**(d) Honest winners.** On the path (its worst day: 5.4 %), every gain out in its epoch, a reserve all one way with
its users short: the share of epochs in which a payment waits, and the longest wait:

| Payout limit | at the requirement | at 1.5 times | at twice |
|---|---|---|---|
| 5 %, 1 % | 92 %, 42.3 h | 85 %, 15.0 h | 57 %, 6.8 h |
| **10 %, 2 %** | **61 %, 11.3 h** | 34 %, 4.2 h | **10 %, 2.8 h** |
| 15 %, 3 % | 35 %, 5.3 h | 7 %, 2.6 h | 1 %, 0.2 h |

The middle rows are H8's numbers to the digit (asserted), so this model and the hardening paper's are one. The
middle size is the only one of the three at which, at twice the requirement, the worst day's winner waits under
three hours AND a lie of 13 hours takes under a third (asserted): that is why it is the chosen.

**A jump** in one feed reading, forty users of 1,000 KAS at the entry's counter margin, the payout limit of 10 % and 2 %. The two
numbers are the order of ledger notes: the losers' and the winners' applied in turn (what losers pay in passes through),
or all the losers' first (the payout limit then holds one burst):

| The book, the jump, the reserve | Asks of the reserve's own coins | Half of what is due is paid after | All of it |
|---|---|---|---|
| balanced, 5 %, the requirement (1,252 KAS) | nothing | at once / 7.3 h | at once / 24.1 h |
| balanced, 10 %, the requirement | 72 % | at once / 22.4 h | 58.2 h / 89.7 h |
| balanced, 10 %, twice | 36 % | at once / 11.0 h | 17.0 h / 35.2 h |
| 70 % one way, 5 %, the requirement (2,132 KAS) | 38 % | at once / 9.6 h | 18.2 h / 30.7 h |
| 70 % one way, 5 %, twice | 19 % | at once / 2.5 h | 5.2 h / 11.8 h |
| 70 % one way, 10 %, the requirement | all | 16.1 h / 29.6 h | never |
| 70 % one way, 10 %, twice | 50 % | 4.3 h / 11.5 h | 29.6 h / 36.8 h |
| a hundred times, either book, 5 % or 10 %, the requirement or twice | 2.5 to 18 times all | never | 54 to 86 % is never paid: the reserve does not hold it |

In one line: a jump that asks a share x of the reserve is paid after `ln(0.9 / (1 - x)) / 0.02` hours: 6 h at
20 %, 13 h at 30 %, 29 h at 50 %, 55 h at 70 %, and never where it asks all. P4's "26 to 54 hours" is this.
A balanced book whose losers cover every gain still waits a day where the losers' ledger notes all land first: the
loop applies ledger notes in turn (2.6).

**(e) A silence.** A round of a right withdrawal on a reserve-backed position that somebody disputes while no citation comes: as built the
user loses 0.51 KAS on a position of 5 and the disputer earns 0.23 (241 KAS a day at the least bond); with the
hardening paper's bond and the built lapse it would lose 20 KAS a try for a gain of 100; resolved it loses 0.009
KAS and 260 s a try and the disputer pays 0.018. The larger bond is therefore not built without the lapse rule
(asserted).

**(f) A bilateral position under the same rules.** A balanced position at a rate of 10 % stakes a fifth of what a
false close takes: the same 0.833 and 0.909 as a statement on a reserve-backed position. A side at its withdrawal floor (5.5 against 20) stakes
5.5 %: 0.948 and 0.973. At a rate of 1 % every case is 0.97 to 0.99. At a period of 600 DAA a gain of one position
is in a losing one 690 to 770 DAA after it was seen, and the next withdrawal of that position 2,600 DAA after the first
(P 2.2); at 50 DAA nothing is disputed and nothing cited (asserted).

### 2.8 What a bilateral position calls a reserve for, with the scripts as resolved (R8's one table of D and E)

| The service (N, Part 1) | E assumed of D | As resolved | Scripts |
|---|---|---|---|
| The watch (N 1.1) | nothing | the one loop, with another's keys in its scope; it disputes and answers, and is paid half a liar's bond or off chain | none |
| The taker of a side (N 1.2 i) | a hand-over in two steps | the leaver offers once; the owner's key takes by its signature alone, as any newcomer; it holds the side outside its ledger (N8) | `KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral` |
| The liquidator (N 1.2 ii) | a liquidation stated by a key that is neither side, "nobody calls" | the side that sleeps names the owner's key its delegate beforehand; the delegate states the liquidation on the side's cooldown; whoever completes it takes the loser's side | `KpfTDelegate2`, `KpfTChangeBy2`, `KpfTStepOn2` |
| A cover of the position (N 1.3) | a transaction of two ids; a citation at a named time | not now (Part 6, 6); its premium is priced at its bound (N1) and both sides sign its withdrawal (N2) | none now |
| An order nobody matched (N 1.4) | a fill into a reserve-backed position | the owner's loop fills the bilateral order at its limit as a user, with `--take-max`; the price is checked on one side against whoever did not sign (N5) | `KpfTFill2` |
| Everything netted (N 1.5) | stock and hand-over in one transaction of two ids | the entry first, then each side offered and taken; the leg is held twice for 45 to 90 s and a second leg waits 260 s (N7); it saves by one pot alone where the markets differ | `KpfBackedOpenLeg`, `KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`, `KpfBackedMerge` |
| A reserve by rule; shares behind it (N, Part 2) | X12 answered on one side | later: a fill at the next feed reading checked on one side (N5), quiet dispute periods, a lean a close pays too (W4); shares only behind a rule reserve | later, by a decision |

### 2.9 What replaces the papers' three sets

| The number | A said | C said | Now |
|---|---|---|---|
| A lie loses where the watch is above | 10 in 11, at a tenth | | 5 in 6 to 10 in 11, at a fifth; and only with a committee that speaks, and only of lies made blind |
| A lie of 13 h takes of a reserve | "some 30 %" | 20 % (36 % by K4's reading of A) | 30.5 % of its own coins, and its users' margins beside |
| With nobody disputing | 11.6 / 23.2 / 44.2 % in 1 / 8 / 24 h | | the same, of payouts; what leaves by no payer beside (H4) |
| An honest winner waits | 61 %, 11 h at the requirement | "would rarely wait (not modelled)" | 61 %, 11.3 h; 10 %, 2.8 h at twice; days after a jump of 10 % |
| A silent round costs a user of a reserve-backed position | half a bond (X11's row) | its whole bond; 0.21 to 10.01 KAS | fees and two lives |
| The stake that covers a lie's payouts | "held against no quorum's stake" | a fifth of the gross | a fifth of the gross is 3 times a 13-hour lie's payouts and the users' margins at the runs' terms, 17 times at a hundred times |

### 2.10 Threats these choices leave (for `THREAT_MODEL-WHOLE.md` to carry)

1. A liar that probes for a gap in the watch (2.7 b); a loop whose keeping shows when it is down.
2. Under a silence, or members refusing chosen times, a lie of a price is tried for fees (2.2, row 1; 2.7 a).
3. A lying quorum's accomplice liquidates every position backed by a reserve under that committee; the payout limit does
   not bound it (2.7 c). An owner that is the accomplice keeps what is liquidated in.
4. A liar that is the disputer of its own lie has half its bond back (2.1, row 5).
5. The statement of no price moves a day's move to whoever lost since the last strike, by a third of the weight (K6).
6. After a jump, the order of ledger notes decides whether a balanced reserve pays at once or in a day (2.7 d); two
   positions hedged against each other spend the payout limit (H7).
7. What leaves a reserve by no payer: a false withdrawal, a token out, a loss understated (K8, H4).
8. After step 1 and before step 4, a reserve is as safe as a watch of its whole registry (Part 5).
9. A bilateral position: an undisputed false withdrawal takes the pot and strikes any leg (T29-9); merged, all that key
   holds with the liar's (R2, narrowed to positions never stated on); a side at its withdrawal floor stakes 5.5 % (2.4).
10. An auto top-up behind bilateral positions pays counterparties the promised least alone (P1); a delegate that is also a counterparty
    (P9); a liquidation handed on that races its application (R1); going out of the middle past a pot (R5).
11. 600 DAA's nine seconds under congestion (H12); a transaction that waited a minute (`LIVE-34.md`).
12. Few reserves: an owner that walks away, is called, or fails at a gap (N 3.1 c).

## Part 3. The capital question, answered straight

Three things are wanted at once: **(i) behind**: coins held behind, not locked in each position; **(ii) bounded**: a
false statement nobody disputes, or a lying committee, takes little; **(iii) prompt**: a winner is paid at once and
in full. The book in the user's column is P 5.1's: two markets, long one and short the other, tied at 0.9,
liquidated once a week over all positions. The column of the reserve's holder is N 3.1's: forty users of 1,000 KAS, balanced / 70 %
one way, the runs' terms. "100x" is the terms for a hundred times.

| The form | Coins a user holds: testnet / 100x | Coins a reserve's holder holds for forty users | An undisputed lie takes | A lying quorum takes in 13 h | A winner at a jump of 5 % / 10 %: paid, and its wait | Who must run what |
|---|---|---|---|---|---|---|
| **1. Separate margins in each bilateral position** (built) | 11.4 % / 7.4 % (13.7 / 9.6 at a monthly target: P7) | 4,560 at 11.4 % in each; 2,200 at the counter margin alone | the pot of that position (T29-9) | the pot of every bilateral position the liar is a side of, and bonds (C 2.2) | all / 99.6 % (100x: 99.6 % / 73 %); a statement's life, 70 to 130 s, or at once where both sign | each side a watch, or a delegate |
| **2. Several legs merged between the same two** (D part 1, as R2 to R7 narrowed it) | **6.0 % / 1.9 %** (P5) | as form 1: a pot a user | all the side holds with that key in positions merged; never a position stated on (R2) | the merged pot | one market: all / all (100x: 76 % / 38 %); both markets at 10 %: 60 % (100x: 19 %) (this paper's arithmetic, in the model); wait as form 1 | as form 1, and the merge and the net in the loop |
| **3. One reserve behind bilateral positions, by the tool** (P form 1) | 8.5 % / 3.5 % with a loop of 5 s; **9.5 % / 5.5 %** with a real loop, against 13.7 / 9.6 apart (P3, P7) | 2,200 / 3,080 on paper; about 2,800 to 3,000 (P4) | the pot; the auto top-up is plain coins | the pot | all / 65 % (100x: 42 % / 26 %): the promised least alone (P1); wait as form 1; a gain reaches a losing position in 690 to 770 DAA | a loop that beats the price: the trigger 1 % from the liquidation (P3). It stops: liquidated while solvent, about daily (P 5.2) |
| **4. The reserve as an object** (P form 2, as P2 left it) | as form 3: the cure saves no coin | as form 3 | the pot, and `most` a statement's life a position (P 3.5) | `most` a cure for as long as it lies: the reserve | all / all (100x: 99 % / 57 %) where the owner leaves the reserve AND the cure lands before the application; else form 3's | three scripts, an object, a delegate |
| **5. A reserve-backed position, as built** | one pot: 5.5 % / 1.0 % asked at entry; about 6.0 / 1.9 for the same frequency (P5) | **1,252 / 2,132** (100x: 100 / 260) | **the whole reserve, any reserve of the registry, at once, for 0.2 KAS** (X15) | all it holds, and the users' margins | all, a dispute period, as far as the reserve holds: at 10 % and 70 % one way the jump asks all it holds (100x: 27 to 30 % paid at 5 %, 14 to 15 % at 10 %) | the owner's loop over the whole registry; it is not enough |
| **6. The same, hardened** (A with H1 to H8; 2.2 to 2.4) | as form 5, and a bond of a fifth of each gain taken, back in a statement's life | 1,252 / 2,132; told to hold twice: 2,504 / 4,264 (H8) | of its payouts 11.6 % in an hour, 44 % in a day; a user asleep its own margin; by no payer the liar's own coins (H4) | 30.5 % of its own coins; **the users' margins**; 4 to 41 % by no payer (2.7 c) | the same sums, at a pace: 5 %, 70 % one way: all after 18 to 31 h at the requirement, 5 to 12 h at twice; 10 %: half after 16 to 30 h and never all, or half after 4 to 12 h and all after 30 to 37 h at twice; an ordinary bad day: up to 11.3 h, or 2.8 h at twice | the owner: a watch with no gap, a loop that answers; winners: ledger notes in turn |
| **7. The dial's row 3**: a guard in the position, a named reserve that counts the rest (P 8, P4) | 8.5 % (7.0 across four markets), of it 7.5 behind; 100x not modelled | 2,200 / 3,080, of it 1,800 / 2,680 behind | the other side's margin and a guard; then a guard a period a position, within the reserve's payout limit | the reserve's payout limit: about 30 % | the guard in a dispute period; the counter margin's rest in about ten hours; past the counter margin nothing (P4) | a refill by anyone; the 216 layout in seventeen scripts |
| **8. The dial's row 4**: the named reserve held to a ledger (P 8, P4) | no less where the markets differ; two sides of one market 6.26 % | **1,652 / 2,532** (the guards beside the requirement: P4) | as row 7 | as row 7 | as row 7, and past the counter margin as far as the requirement holds: 26 to 54 h after a jump of 10 % (P4) | the ledger, the gate, the call, and row 7's |
| **9. A user's legs moved into a reserve, as a service** (N 1.5, N7) | as form 6; on the way in, twice the margin for 45 to 90 s and the owner's spread twice a leg | the reserve's requirement, and the bilateral sides' margins outside its ledger (N8) | as form 6 | as form 6 | as form 6 | the owner; the user once |

**Whose numbers these are.** The user's coins and the jump's shares of rows 1, 3 and 4 are P's model as its
reviewer reproduced and corrected it (P1 to P8). Row 2's coins are the reviewer's (P5), kept in no file; its jump
shares are arithmetic of this paper (the pot is 6.0 % or 1.9 % of the notional of BOTH legs, so 12 % or 3.8 % of one;
the model's `one_pot_at_a_jump`). The coins of the reserve's holder are `reserve.rs` as N's reviewer recomputed them, and
P4's corrections for rows 3, 7 and 8. What a lie and a lying quorum take in rows 5 and 6, and every wait of row
6, are this paper's model (2.7). Rows 7 and 8 are P 8's table with P4; no model of a guard exists.

**Two, and a degree of the third:**

| The form | Behind | Bounded | Prompt |
|---|---|---|---|
| 1. Separate margins | no | yes: the pot | yes, as far as fat margins: 99.6 % at 10 % |
| 2. Merged | within the bilateral position: half the coins, by netting | yes: what the side holds with that key | yes; at a hundred times a jump of 5 % pays 76 % |
| 3. The auto top-up | a third of the coins (3.0 of 8.5) | yes: the pot | **to a degree**: the promised least; 65 % at 10 % |
| 5. Reserve-backed, as built | all | **no** | yes |
| 6. Reserve-backed, hardened | all | the reserve's own coins at a pace; **not** the users' margins against a lying quorum | **to a degree**: hours on a bad day, a day and more after a jump |
| 7, 8. The dial | nearly all | yes: a guard a period | **least**: the guard at once, the rest in ten hours to two days |

### 3.1 The founder's words, each answered in three sentences

**"One to one, each with several legs: can the margin behind be one?"** Yes: every position between the same two
keys becomes one position with one margin a side (form 2), by `KpfBiMerge`, `KpfBiNet` and `KpfTAgree2`, and it
asks 6.0 % where separate margins ask 11.4 % (1.9 % against 7.4 % at a hundred times). It is had by anyone's hand
within a market and, across markets, by your word (Part 6, 1). It gives up the choice to default in one position
while being paid in the other (F13), and one false statement you let pass then reaches all you hold with that key.

**"Being the counterparty in every market is hard in practice. I want a pair with Alice in market A and a pair
with Bob in market B, and one margin behind them."** You get one auto top-up behind the two bilateral positions (form 3), by a program
and nothing new on chain: 9.5 % against 13.7 % with a real loop (5.5 % against 9.6 % at a hundred times). It pools
your coins and nets nothing: a gain Alice has not paid is not margin toward Bob. It gives up what your
counterparties are paid at a jump (65 % of what they are due at a jump of 10 %, where fat margins paid 99.6 %),
"and the same is true of you when your counterparties do this" (P's review).

**"Separate boxes lower capital efficiency, so the idea of holding the capital BEHIND is important to me; I would
like it developed so that both are had together."** Both are had together to a degree, in three places: between
the same two by one pot (half the coins), across counterparties by the auto top-up (a quarter to two fifths less), and
under a reserve, where everything is behind already. What is behind is slower or thinner in front: behind a bilateral position it
is not promised to the counterparty, and behind a reserve it leaves at the payout limit's pace. The form that would
have both by rule is the dial's row 4, and it makes honest winners wait one to two days after a jump (P4).

**"With a reserve as the counterparty it was capital at the back and only a handshake? Will there be one position
form that holds both?"** That is what the reserve-backed position is: the user's margin in the position, nothing of the
reserve's, and all its capital behind (the user is paid as far as that reserve holds), which is exactly why a lie
nobody disputes reached the whole reserve (X13).
One LAYOUT for both is not recommended now: it shares only the position's layer, leaves three forms during the
move (P10) and touches seventeen scripts. What is made one is everything a user meets: one set of rules (the
period, the fifth, who is paid, the lapse), one loop, one book.

**"The base is that both put up margin; a shard is brought in when there is no counterparty. About nine to one."
"Replacing the counterparty is a must, shard or not."** The base is form 1 with form 2; a reserve's holder takes the
order nobody matched as a user of a bilateral position and hands the side on (N 1.2, R 3.2). Replacing is one signature
of the newcomer against a side offered once (`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`), which additions cannot hold off; on
a reserve-backed position it is built (`KpfBackedHandOver`, the offers and bids).

### 3.2 The arrangement recommended

1. **The default for every user: bilateral positions, merged.** Margins in the position; between the same two, one
   pot (form 2). The order's counter margin is the maintenance unless it says more (decision 1), and the book shows the COUNTER MARGIN,
   never today's margin (P1).
2. **"Behind" for a user is the auto top-up, by its own choice.** `two-keep` is a command a user turns on, with the
   sentence of P1 printed; it is not what the tool does unasked (Part 6, 2). No object for it (P2).
3. **A reserve is the tenth part, in the form it has, hardened**: where nobody is on the other side, and for the user
   that wants everything netted. Its owner is told to hold twice its requirement, and the book shows the multiple
   and the wait it implies. Nothing of worth enters a reserve before step 4 of Part 5.
4. **Two position forms, one layer.** The 183 bytes and the 171 bytes stay. Shared: the generic statement scripts,
   the rules of 2.2 to 2.5, the loop of 2.6, the book. The 216 bytes are kept for one name behind a position and
   not built.
5. **Not now, and each the founder's to reopen**: the dial (rows 7, 8), the reserve as an object, a cover, a reserve
   by rule with shares.

### 3.3 What could not be made good

The wish that cannot be had in full is "one margin behind everything, netted, safe from a lie and paid at once".
**A gain not yet paid is not coins**: counted toward another counterparty it passes the payer's default on, so
across counterparties only coins can stand behind, and coins that stand behind one position are not in another.
**Coins behind are not in front of a liar's or a jump's clock**: whatever can leave at once for an honest winner
can leave at once for a false statement, so a bound on the one is a wait for the other. What is left is a choice
of where to stand between them, by form and by a number (the counter margin, the payout limit, the multiple of the requirement).

## Part 4. The design, as one list

B: built and kept. C: changed. N: new. Sizes of built scripts are the pinned artifacts'
(`contracts/artifacts/manifest.json`, `two/manifest.json`); the others are their papers' estimates, and no stack
is measured for any of them.

### 4.1 The bilateral positions' family

| Script | | Its one operation | Who signs | Script, bytes | Transaction | Its refusals come from |
|---|---|---|---|---|---|---|
| `KpfOrderPlace` | B | an order enters the bilateral registry | its owner | 842 | 1.9 kB | S2, S3 (step 1, 10) |
| `KpfOrderCancel` | B | an order cancelled, or refunded after its expiry | its owner; nobody | 1,370 | 2.3 kB | S7 |
| `KpfBiDeposit` | B | coins added to a side | nobody | 549 | 1.6 kB | S5; T29-2 |
| `KpfBiCloseBoth` | B | the position ended as both sign | both | 420 | 1.6 kB | step 1 |
| `KpfBiHandOver` | B | a side handed on, both parties at once | the leaver, the newcomer | 678 | 1.9 kB | T29-2; N11 |
| `KpfOrderMatch` | C | two crossing orders become a position | nobody | 2,996 | 4.4 kB | two constants: a period below 600 DAA, a bond rate below 1,000 (2.4) |
| `KpfBiState` | C | a withdrawal, a liquidation, a close stated, of the whole or of a leg; the statement of no price | the side (a liquidation: the other side) | 1,952 to about 2,600 | 3.4 kB and 112 bytes a leg | a leg that closes held when stated (R 1.6, U3); the bond of the counter margin asked of the stater (T29-12); the whole liquidated only where the largest leg does not restore (R6); whether the liquidation may be handed on (R1) |
| `KpfBiAnswerWithdraw` | C | a withdrawal's end answered | nobody | 1,979 | 3.6 kB | the count against the rows (R 1.5); a withdrawal that leaves the other side to be liquidated is wrong (R9); the half to the disputer (2.1) |
| `KpfBiAnswerClose` | C | a liquidation's or a close's end answered | nobody | 2,412 to about 3,000 | 4.0 to 4.6 kB | any leg or all (R 1.5, 1.6); the half to the disputer |
| `KpfBiAnswerPrice` | C | a price answered by a citation | nobody | 1,599 | 8.0 kB | the half to the disputer |
| `KpfTAgree2` | N | the position written again as both sign (a leg added or taken off, a mark, counter margins agreed) | both | 1,500 | 3.0 kB | the form alone: keys, times never lower, six legs, counter margins at the maintenance or more (R 1.2); no option leg |
| `KpfBiMerge` | N | two positions of the same two keys made one | nobody | 2,500 | 4.4 kB | either position ever stated on (R2); the funding coin older than a time (R3); a leg beyond its bound (R2); another market, unless the terms say so (R4; Part 6, 1); F9, N8 |
| `KpfBiNet` | N | two legs of one market netted | nobody | 2,400 | 3.8 kB | a margin below nothing after the move; the counter margins scaled by what cancels (R7) |
| `KpfOfferPlaceBilateral` | N | a side offered; the offer cancelled or refunded | the leaver; nobody | 1,300 | 2.3 kB | as an order's (R 2) |
| `KpfOfferTakeBilateral` | N | an offered side taken | the newcomer | 1,400 | 3.1 kB | another position by its hash; margins below what the note read; the side cooldown (T29-2, T29-8) |
| `KpfTFill2` | N | a resting order taken at its limit | the taker | 2,300 | 3.6 kB | every row of a match for one order; `keep` (S4); the two constants |
| `KpfTOut2` | N | the one between leaves; the two that stay face each other | the one between | 3,000 | 4.6 kB | each stayer's counter margin and price against the margins there (11.1); the pot's clause (R5); one leg each (F16) |
| `KpfTStepOn2` | N | a liquidation that stood applied by handing the side on, or cured by the loser's own key | the newcomer | 2,900 | 4.5 kB | a liquidation that did not say it may be handed on; the winner's side cooldown written as its landing and a max delay (R1); past the loser's margin |
| `KpfTDelegate2` | N | a delegation of a key opened or ended | the side | 1,000 | 2.0 kB | R 4.2 |
| `KpfTChangeBy2` | N | a liquidation stated by a side's delegate | the delegate | 3,100 | 4.6 kB | any kind but a liquidation; outputs other than the end's (R 4.2) |
| `KpfTQuietPay2` | N | a statement of no price that stood Q paid: each side its margin | nobody | about 900 | about 2.5 kB | Q not passed; a statement of no price ended (2.5) |
| Generic, in both libraries: `KpfStmtDisputePoint` | C | a point disputed; a point nobody answers ended | the disputer; nobody | 2,667 | 3.7 kB | the lapse by kind (2.2); the pool never paid (K1) |
| `KpfStmtAnswerRow` | C | a row answered | nobody | 2,694 | | the half to the disputer |
| `KpfTQuietEnd` | N | a statement of no price ended by a citation of a time at or after S | nobody | about 1,800 | about 8 kB | a citation before S; a statement of no price that landed before its S (K7) |
| `KpfStmtApply`, `KpfStmtVoid`, `KpfPriceCite`, `KpfPriceWrite`, `KpfLibCopy`, `KpfFeeSweep`, `KpfFeePay` | B | applied; voided; a price note cited; a price note written; copies; the pool | nobody | 1,579; 795; 3,391; 726; 1,035; 386; 2,075 | | as built |

Five kept, five changed, eleven new of its own; with the generic ten (two changed, one new, seven kept):
**thirty-one scripts**.

### 4.2 The reserve-backed family

| Script | | Its one operation | Who signs | Script, bytes | Its change, and the finding |
|---|---|---|---|---|---|
| `KpfStmtState` | C | a withdrawal, a call and the frozen kinds stated | the reserve's holder (a withdrawal); anyone (a call) | 1,907; less some 300, more some 170 | **step 1**: an object's period below 600 DAA refused (H1); kind 5 by the owner, kinds 7, 8, 12, 13, 14 by the position's user (A 2.1). **Step 4**: no ledger note for kinds 1 to 5, a call's two objects held, a call's bond a hundredth of what the reserve holds (H4); the reserve-backed kinds leave to the twin |
| **`KpfTChangeC`** | N | a reserve-backed position's kinds stated: 7 to 9, 12 to 15, and the statement of no price | the user; anyone for 9 and 15; the owner for a statement of no price | about 2.4 to 2.6 kB; a statement 4.5 to 5 kB | the position folded from its legs shown, the ledger note rebuilt with what it asks in clear (A 2.2); a mark that asks nothing refused (H3); each kind's objects listed, a sale's price in clear (H5); a bond of a fifth of T (H2); the user's side cooldown written (X11) |
| `KpfStmtDisputePoint` | C | a point disputed, or ended unanswered | the disputer; nobody | 2,667 | **step 1**: the copy's half burned, never to the pool (K1). **Step 4**: the lapse by kind (2.2; K3) |
| `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerMark`, `KpfBackedAnswerSplit`, `KpfBackedAnswerTokenOut` | C | the end of a statement, of a mark, of a split, of tokens answered | nobody | 5,871; 2,573; 2,716; 3,847 | the time no longer checked at the end (X11); the half to the disputer (H2) |
| `KpfStmtAnswerPrice` | C | a price answered by a citation | nobody | 1,838; some 60 more | a losing leg of a close checked on one side (X12); the half to the disputer |
| `KpfBackedAnswerRow`, `KpfBackedAnswerOpenLeg`, `KpfStmtAnswerRow`, `KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`, `KpfResAnswerCall` | C | a row, an entry's end, the 138-byte forms' ends, a call's end answered | nobody | 8,061; 2,069; 2,694; 1,955; 2,488; 1,963 | the half to the disputer (one output's key; to be confirmed by reading each) |
| `KpfResAnswerWithdraw` | C | a withdrawal's end answered | nobody | 1,891 | a withdrawal counted in the payout limit (H6); the half to the disputer |
| `KpfResOpen` | C | a reserve opened through an anchor | its owner | 789; some 100 more | a period below 600 DAA refused; the payout limit written full (A 2.5) |
| The thirteen payers: `KpfResApplyLeft`, `C`, `D`, `DC`; `KpfResApplyLeftMany`, `C`, `D`, `DC`; `KpfResApplyMark`, `C`; `KpfResPayIou`; `KpfResCallPay`; `KpfBackedExpireLeg` | C | a ledger note applied to its reserve, or a gain paid out of it | nobody | 1,740; 2,033; 2,761; 3,055; 4,511; 5,218; 11,922; 12,629; 1,216; 1,467; 1,070; 2,461; 5,177; some 80 more each | the payout limit: no more than the level filled again by time and by coins received; the rest an IOU (A 2.5, H6) |
| Seven more that open the ledger: `KpfBackedOpenLeg`, `KpfBackedOpenLegOption`, `KpfResPutRowOption`, `KpfResRemoveRowOption`, `KpfResVoidLeft`, `D`, `KpfResWriteExpiry`; and three answerers that open them: `KpfResAnswerRow`, `D`, `KpfResAnswerPrice` | C | an entry stated; a dated row in or out; a void ledger note spent; a day written; a withdrawal's or a call's rows and prices answered | the owner and the user (an entry); the owner (a row); nobody | 3,152; 4,421; 6,577; 3,131; 2,244; 4,169; 3,838; 2,169; 6,974; 2,367 | the claims' bytes 27 to 45, a constant (A 6); the three answerers also the half to the disputer |
| `KpfTQuietEnd`, `KpfTQuietPayC` | N | a statement of no price ended by a citation; paid after Q: every leg closes at its entry | nobody | about 1,800; about 2,500 | 2.5; K6, K7 |
| Kept, thirty-seven: the committee's `KpfPriceWrite`, `KpfPriceWriteExpiry`, `KpfPriceCite`; `KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDispute`, `KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtVoidWrongKind`; the position's `KpfBackedOpen`, `KpfBackedDeposit`, `KpfBackedHandOver`, `KpfBackedMerge`, `KpfBackedCloseEmpty`, `KpfBackedNet`, `KpfBackedPayOwed`, `KpfBackedDepositToken`, `KpfBackedPayVaultNote`; the call's `KpfResCallClose`, `KpfResCallCloseOneLeg`, `KpfResCallVoidOpenLeg`; `KpfResVoidWithdrawByNote`, `KpfResVoidWithdrawByOpenLeg`, `KpfBackedCancelLeg`; the book's `KpfOfferPlace`, `KpfOfferTake`, `KpfOfferTakePart`, `KpfOfferCancel`, `KpfBidPlace`, `KpfBidHit`, `KpfBidHitPart`, `KpfBidCancel`, `KpfBidMatch`, `KpfBidMatchPart`, `KpfBidHitOffered`; `KpfLibCopy`, `KpfFeeSweep`, `KpfFeePay` | B | as built | as built | 386 to 7,413 | none. `KpfBackedOpen` takes the constant of 600 DAA with step 4 if a place is free; else the tool refuses |

Thirty-eight changed, three new, thirty-seven kept: **seventy-eight scripts**. Of the thirty-eight, ten change a
constant, ten one output's key, thirteen some eighty bytes, five more.

### 4.3 The libraries

| | Scripts | A copy holds (0.08 KAS times the count: R 6.2) | Locked |
|---|---|---|---|
| The reserve-backed library | 78 | 7 KAS (87 is the most at 7) | 546 KAS |
| The bilateral library, of its own (R 6.2) | 31 | 3 KAS | 93 KAS |
| One library of both (109, less the ten shared: 99) | 99 | 8 KAS | 792 KAS, and beyond one genesis at 7 |

**DECIDED HERE: two libraries**, as R 6.2 chose and its review confirmed ("a second library reads the same
notes"): no transaction of this design spends both ids (2.1, row 13), and the cost falls with the square of the
count. The generic scripts are one source compiled into both.

### 4.4 The count, and where the measure of size is broken

**New: fourteen** (eleven bilateral, `KpfTQuietPay2` among them; `KpfTChangeC`, `KpfTQuietEnd`,
`KpfTQuietPayC`). **Changed: forty-three** (thirty-eight of the 75, five of the ten bilateral). The measure (1 kB
good, 3 kB large, `kpf-size-budget`) is broken as follows, and no step of Part 5 mends it:

| Within 2 kB | 2 to 3 kB | Above 3 kB |
|---|---|---|
| an addition, a close by both, a hand-over, an order, a delegation | an offer, an order cancelled, a statement of no price paid, an agreement | a match 4.4; a fill 3.6; a taking of a side 3.1; every statement 3.4 to 5; every end answered 3.6 to 4.6; a price answered 8.0; a merge 4.4; a net 3.8; going out 4.6; a liquidation handed on 4.5; a delegate's liquidation 4.6; every close of several legs with an option (the payers of 11.9 and 12.6 kB) |

The twin adds 1 to 1.5 kB to a statement on a reserve-backed position (A 6), and the payout limit 80 bytes to each payer. If the two
largest payers or `KpfBackedOpenLeg` do not fit, the payout limit is an object of its own (H9).

### 4.5 What is deliberately not in the list

| Not built | What keeps it out | Reopened by |
|---|---|---|
| The reserve as an object (`KpfTReserve2`, `KpfTTop2`, `KpfTCure2`) | its cure loses the race with the application; at a hundred times it reaches the target at no reserve (P2) | the cure through `KpfTStepOn2` by the loser's own key, and the delegation, are what it wanted (R's review, last paragraph) |
| The 216 bytes: a cover's serial or a reserve's id | seventeen scripts take a new length; a cover at 1.5 to 3.7 times the price read (N1); the dial's waits (P4) | Part 6, 3 and 6 |
| A fill of a bilateral order into a reserve-backed position; any transaction of two ids | the order's leave for a named reserve has no place in `KpfOrderMatch`'s stack (R 3.2); nothing needs it | a decision to let a resting order name a reserve |
| A side held by an owner converted into its ledger | the side that stays would have to sign; a twin of `KpfBackedOpenLeg` with no place to spare (N 1.2 b, N8) | |
| A reserve by rule: a request object, `KpfTEnterR`, quiet dispute periods, shares | not yet a form (W1 to W3); a fill checked on both sides gives the filler the tolerance (N5) | after step 4 (X12 answered on one side) |
| Options as legs of a bilateral position | an order's premium, a writer's counter margin and the day's end have no script (R 1.6) | a paper of its own |
| A second committee; a member suspended by a charge | a market is then as safe as the weaker (C 3c); a suspension buys a silence (C 3d, K5) | a miners' price, once what it needs is established |
| A standing reward for watching | no script can tell a watcher that was there (A 5, N 1.1) | |
| A dispute period that grows with a statement's size | the stated size is the liar's (R 5.3); the payout limit bounds a large lie (A 2.4) | |

### 4.6 The tool: commands and loops

| | Commands | B / C / N |
|---|---|---|
| Orders and the book | `order place` (`--apart`, `--counter-margin-bps`, `--marketable`), `order match`, `order cancel`, `order refund`; `two-fill`; `book --form any`, `buy`, `sell` | B; N; C |
| A bilateral position | `position deposit`, `position close --both`, `position withdraw`, `position close`, `position liquidate`, `position hand-over`, `key sign`; `two-agree`, `position merge`, `leg net`, `two-offer`, `two-take-side`, `two-out`, `two-delegate`, `two-quiet`; `two-positions` (one row a counterparty) | B; N |
| Statements | `statement dispute`, `statement answer`, `statement apply`; `statement answer` | B |
| A reserve and a reserve-backed position | `reserve open`, `position open`, `leg open`, `leg expire` and the rest as built; each refuses a period below 600 DAA and says what a reserve can lose in one period where nobody watches | C |
| **The loop** (2.6) | `executor run --jobs take,void,apply,lapse,notes,liquidate,expire` and `executor run`; made one loop with `answer`, `watch` (the statement's own feed reading, the whole registry), `keep`, `merge`, `fill --take-max`, `delegate` | C: **the loop answers disputes** (K1) |
| Libraries | `library create --form bilateral` for a library of the bilateral positions alone | C |

### 4.7 What a user is shown before it signs

| Before | Shown | From |
|---|---|---|
| an order, a fill, a taking of a side | **the counter margin** (what each side is promised) and never the margin as a promise; "a jump of 10 % pays you 65 % where the other side holds its ask alone"; that the position will stand behind all this key holds with whoever fills it, and `--apart` | P1; R 1.7 |
| anything under a committee | its stake against the gross under it; its quorum and spread; how long its citation took against the dispute period; Part 7's sentences | C 3e |
| an entry into a reserve | what it holds as a multiple of its requirement; its payout limit now and the wait: "a gain of G is paid g now and the rest in about h hours"; whether it is called; its fees, with the safety on a losing close (7.4 to 15.5 basis points) | H8; N 3.2; A 3 |
| a statement | the bond it posts (a fifth of what it takes) and when it is back; under a silence: "this may be held; a try costs fees and 260 s" | 2.2, 2.4 |
| `two-keep` | the trigger against the loop's own measured round; "your counterparties are paid the promised least alone" | P3, P1 |
| a statement of no price | what the position settles at, and that a citation ends it | 2.5 |
| a statement the other side made and nobody disputed | "move to a new key" | R2 |

## Part 5. The order of building

Each step is on paper here, read by a reviewer, built at the engine, read at the engine, and then shown on a
node only as far as a node says anything the engine does not.

**At once, in the tool alone** (no script; any library): the loop answers disputes, cites a price by itself and
judges at the statement's own feed reading (K1; T29-10); it disputes over the whole registry any statement it cannot
rebuild, any user's kind not by the user's key and any withdrawal not by the owner's (A 7); every command refuses a
period below 600 DAA and a bond rate below 1,000, and says what a reserve can lose; `position withdraw` refuses a withdrawal that
leaves the other side to be liquidated; the book shows the counter margin; `two-keep` with P3's trigger, turned on by its
user. **What the tool cannot do**: stop a position whose dispute period is nothing (X15, i).

| | Built | Usable after it | At the engine | A node must still show | Leaves open |
|---|---|---|---|---|---|
| **1** | **The library of 75 with two scripts changed.** `KpfStmtState`: an object's dispute period below 600 DAA refused (H1's line); a withdrawal by the owner's key, kinds 7, 8, 12, 13, 14 by the user's (some 20 bytes: A 2.1). `KpfStmtDisputePoint`: the copy's half of a lapsed bond burned | **No reserve is emptied without a watch having had 600 DAA to stop it.** X15 (i) and (ii) are closed; the committee's members are no longer paid for a silence | `auditT30_statements` turned round: (i) and (ii) refused when stated; (iii), (iv) and the mark disputed within the period and answered wrong; `KpfStmtState`'s stack measured for the first time | a genesis of 75; one statement refused, one disputed and answered by the loop | X13 itself: a reserve is as safe as a watch of its whole registry with no gap (2.7 b). Nothing of worth enters a reserve |
| **2** | **Several legs between the same two** (the founder's word 2): `KpfTAgree2`, `KpfBiMerge` and `KpfBiNet` as R2, R3, R6, R7 narrowed them; the changes to `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerPrice` (legs; T29-12; R9; the disputer's half); `KpfOrderMatch`'s two constants; the bilateral library of its own | one margin a counterparty; a leg added, closed or liquidated alone; a close by an opposite order with the same key; a mark by both | R's tests of 1.2 to 1.6 (`gather_due` over random pairs; `gather_false_leg` as the limit; `legs_random`); T29's twenty again | a merge after two fills; a leg closed by a statement | across markets, until the founder's word (Part 6, 1); options as legs |
| **3** | **A counterparty replaced, and the book**: `KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`, `KpfTFill2`; `book`, `buy`, `sell` over both forms; `exec-two` | a side leaves at once whatever the other does (T29-8); an order taken in one transaction at the maker's limit; a reserve's holder fills what nobody matched | `offer_survives_additions`; `fill_is_a_match` | T29-8's run turned round | a part of an offered side |
| **4** | **The reserve-backed form hardened**: the twin `KpfTChangeC` first, compiled and its stack measured; the fifth; the disputer's half in every answerer; the lapse by kind; X11; X12; a call's bond | a reserve whose own watch is enough; no lie made blind pays above ten in eleven; a silence costs a user fees, not bonds | T30's five tests refused when stated; the model's `price_right_at` one-sided; each of H5's kinds with its objects | one library, so the testnet's objects end once (A 7); a close, disputed, cited | where nobody watches: everything, still |
| **5** | **The payout limit**: the thirteen payers, the ledger of ten more, withdraws inside | a reserve that loses 11.6 % in an hour and not all, with nobody watching; a lying quorum bounded as 2.7 (c) says | the payers one by one; the honest path of 2.7 (d) replayed against the scripts' arithmetic | ledger notes in turn after a made jump | the users' margins under a lying quorum; waits |
| **6** | **"No price since S"** in both forms, if decided (Part 6, 5) | an exit that no silence holds beyond a day | the first form's tests (T1b) again | a statement of no price ended by a citation | K6's transfer |
| **7** | `KpfTOut2` with R5's clause; `KpfTStepOn2` with R1; `KpfTDelegate2`, `KpfTChangeBy2` | positions made few a market at a time; a winner's line that goes on; a sleeper liquidated for | R's `out_random`, `on_holds_nothing`, `by_wrong` | little | sizes that differ |
| later, each by a decision | a cover; the dial; a reserve by rule with shares; options as legs of bilateral positions | | | | |

**Step 1, asked straight: can it be a library of the 75 with two scripts changed? Yes, and it closes less than
its name.** X15's ways, one by one:

| X15's way (review T30) | The time the victim has today | After step 1 | Closed by |
|---|---|---|---|
| (i) a position of the attacker's own with a dispute period of nothing, a ledger note that another reserve pays | none | **refused when stated**: no object below 600 DAA is stated on (H1). The same lie on a position of 600 DAA stands a period | step 1 for "no watch stops it"; step 4 for the lie itself (the ledger note held to the position's own reserve) |
| (ii) a stranger's withdrawal | the reserve's period | **refused when stated**: a withdrawal is the owner's | step 1 |
| (iii) a withdrawal that writes a leg nobody entered, then a right close | the first statement's period | the same, and that period is 600 DAA or more | step 4 (the position folded from its legs shown) |
| (iv) a stranger's liquidation with a ledger note of all the reserve holds | the position's period | the same, 600 DAA or more | step 4 (the ledger note rebuilt with what it asks in clear; a bond of a fifth of it) |
| the mark whose ledger note asks below nothing (H3) | the mark's period | the same | step 4 |

So after step 1 every lie stands at least 600 DAA before a watch, and a watch of the WHOLE registry that rebuilds
every statement stops each of them; a liar risks 0.2 KAS a try, so one gap is enough (2.7 b). "Not emptied by
anyone at no risk whatever its owner watches" is closed; "safe to fund by somebody who does not watch every
second" is steps 4 and 5. `KpfStmtDisputePoint`'s line is in step 1 because it is one output's value (to be confirmed at
the engine) and ends the pay that makes a silence worth a member's while (K2).

Steps 2 and 3 are of the bilateral library and steps 4 and 5 of the reserve-backed one: the two lines can be built side by
side once step 1 is in. Step 4 before step 5 because the twin is what makes T a number in clear, and step 5 is the
largest (thirteen payers).

## Part 6. What the founder decides

Decided here and not asked: the conflicts of Part 2; two libraries; the template's rate of 1,000; the pool's half
burned; the object and the cure not built; the hand-over's form; who liquidates. Asked, because each changes what a
user is promised:

**1. May positions of the same two be merged across markets by nobody's signature (R4)?**
- By nobody's signature, as D wrote: one margin a counterparty with no hand; a stranger's merge ends a user's
  exits of one leg, against F15's remedy and `DESIGN-BILATERAL.md` 13.
- By both signatures only: nothing new is risked; no order ends as one position "without either doing anything".
- **By a mark on the order** (in the terms both orders hash), the tool's default being "may be gathered" and
  `--apart` the other: consent once, at the order.
- Recommended: **the mark**; within one market anyone merges either way. Waits on it: step 2's `KpfBiMerge`.

**2. Is the auto top-up (`two-keep`) what the tool does by default (P1)?**
- By default: every user holds 9.5 % for 13.7 %, and every market pays jumps as far as the maintenance and no
  further: 65 % at 10 %, 42 % at 5 % at a hundred times.
- Only where a user turns it on, with the counter margin shown on every row of the book.
- Recommended: **turned on by its user**, never unasked. Waits on it: the tool's defaults.

**3. Is the reserve-backed form hardened as it is, or made again along the dial (P4)?**
- Hardened as it is: thirty-eight scripts changed and three new; everything behind; waits of hours on bad days.
- Along the dial: a guard at once and the rest at a pace, a lie bounded in the position; honest winners wait about
  ten hours for the counter margin's rest and one to two days after a jump of 10 %; seventeen scripts take a new length;
  three forms meanwhile (P10). It is not decision 1's promise: it is a new one.
- Recommended: **hardened as it is; the dial not now.** Waits on it: steps 4 and 5; the 216 bytes.

**4. The payout limit's size, and what an owner is told to hold (H8).**
- 5 % and 1 % an hour: a lie of 13 h takes 16.5 %; the worst day's winner waits 42 h, or 6.8 h at twice.
- **10 % and 2 %**: 30.5 %; 11.3 h, or 2.8 h at twice.
- 15 % and 3 %: 42.3 %; 5.3 h, or 0.2 h at twice.
- Recommended: **10 % and 2 %, and the tool tells an owner to hold twice its requirement** (2,504 to 4,264 KAS for
  forty users, which is about what counter margins in forty bilateral positions cost: 2,200 to 3,000). Waits on it: step 5.

**5. Is "no price since S" built (K6)?**
- Not built: under a silence every exit that asks a price waits for as long as the silence and somebody's disputes
  last; the only ways out ask somebody else's signature.
- Built: after a day the position is paid at its last strike; a third of the weight, which nobody can charge, can
  so move a day's move (2.2 % at the middle, 5.4 % at the most on the path) to whoever lost since.
- Recommended: **built, in both forms, Q a day or more.** A hold with an end is better than one without, and the
  third that can do it can already hold every exit. Waits on it: step 6.

**6. A cover (N1, N2): is it worth building, and when?**
- Now: a fourth length in seventeen scripts, a reserve of covers, both sides signing its withdrawal; a premium of 0.24 to
  0.61 % a side a week where 0.163 % was read.
- Later, with numbers from use; meanwhile a user that wants more behind a gain asks a larger counter margin (`--counter-margin-bps`).
- Recommended: **not now** (decision 5 of 2 December stands). It "looked clean" at a price that did not hold.

**7. Is step 1 built alone, before the rest is decided?**
- Yes: two scripts, a short review, and the testnet's reserves stop being open to anyone with no time to answer.
- No: wait for step 4 and end the testnet's objects once.
- Recommended: **yes.** It is the smallest change that ends a critical state, and it is not undone by step 4.

**8. The goal's rows, as they will read** (for `GOAL.md`, in place of the amendment's three clauses):

> 1. **One position, one risk number.** Everything two users hold with each other is one position and one margin a
>    side. Across counterparties a user holds one auto top-up behind its positions, which pools its coins and nets
>    nothing, and makes its positions few a market at a time. Everything netted across counterparties and markets
>    is a reserve's, called as a service.
> 2. **Any counterparty.** A side is offered once and taken by one signature; the one that stays is not asked.
> 3. **One price.** Every statement says its own price, within a tolerance of the committee's, and the committee
>    signs where a price is disputed. The row as first written is given by neither form.
> 4. **Gains are usable.** By a withdrawal, after a statement's life; at once where the other side signs; under a reserve
>    at once as margin, and paid out within the reserve's payout limit.
> 5. **Default is handled in steps.** A leg at a time where that restores the side, the whole where it does not,
>    and the side handed on where somebody takes it.
>
> What no row gives: a winner is paid no more than the other side's margin, or than its reserve holds and lets out;
> a committee that lies or is silent is bounded as `DESIGN-WHOLE.md` Part 7 says, and no further.

## Part 7. What stays true whatever is built

**A committee that lies.** If two thirds of the weight you chose sign a false price, they take your margin in
any bilateral position where their accomplice is the other side, and under a reserve they take your margin whoever you are,
because anyone may liquidate you there. The reserve's own coins leave at its payout limit's pace (about a third in the
thirteen hours a verdict takes at the least, and a verdict has no latest time), and nobody is made whole.

**A committee that is silent.** If a third of the weight stops signing, or refuses the times it chooses, nothing
that needs a price happens: no gain is taken, nobody is liquidated, and a lie of a price costs its maker only fees.
You leave by somebody else's signature (a taker, the book), or after a day at your position's last struck price.

**Nobody watching.** A false statement that nobody disputes within the dispute period is applied as it says. In
a bilateral position you lose that position's margin; under a hardened reserve you lose your own margin and wait for your gains,
and the reserve loses a tenth at once and 2 % an hour; a watch must have no gap as long as two periods.

**A jump beyond the margins.** A winner is paid from what the other side holds and no further. Fat separate
margins paid 99.6 % of a jump of 10 %; a side that holds its counter margin alone pays 65 %, and at a hundred times a jump
of 5 % pays 42 %; a reserve at its requirement at a hundred times pays under a third.

**One pot or an auto top-up.** One pot with one counterparty nets your legs and is the cheapest way to hold them, and
one false statement you let pass reaches all of it. An auto top-up behind several counterparties nets nothing, must be
run by a program that is faster than the price, and leaves your counterparties the promised least.

**Few reserves.** Anyone can open a reserve and few will, each covering some tens of users. When that owner walks
away you sell your position or leave and wait; when it is called every position is closed at the call's price;
when it fails at a jump its winners are paid at a share.

## Not known

1. No stack is measured for `KpfStmtState`, for the twin or for any new script; `KpfOrderMatch` is at the stack's end.
   Every size of a new script is an estimate.
2. Whether "the half to the disputer" is one output's key in each answerer (fifteen of the 75, three of the
   bilateral ones): read in none of them.
3. Whether the terms have a place for the mark of Part 6, 1; whether `KpfBackedOpen` has a place for a constant.
4. A day of news: the feed's 56.7 hours have none; every wait and every auto top-up number is of that log.
5. What users do: the honest flow is the worst one; the liar is rational; a watch's uptime is assumed, not
   measured; nothing says how often a real loop has a gap of ten minutes.
6. The dial's guard by a model of its own; whether guards count toward the requirement on the gross (P 8).
7. A cover's jump law and its seller's load (N 1.3); the claim period at a season's end.
8. What a miners' price needs (`DESIGN-COMMITTEE.md` 8a); nothing on paper replaces the committee.
9. Whether the committee's members will sign refutations of a statement of no price in a quiet market (K7), and
   what pays them for it.
10. No node ran: a liquidation disputed, a price cited on a bilateral position, a point lapsed, a statement voided, the
    watch, an addition against a hand-over, any of X11 to X15.
11. The reviewers' own models (R's 200,000 pairs, P's variants, N's premiums) are kept in no file.

## For the last reader: the ten places to attack first

1. **Step 1's claim**: with `KpfStmtState`'s two changes, is there still a way to take from a reserve that no watch
   has 600 DAA to stop (a kind `KpfStmtState` does not see; an object written by a script that reads no period)?
2. **The pass-through** (2.7 c): coins received fill the payout limit, so a false liquidation's coins leave at once. Should
   a liquidation's or a call's coins not fill it, at the cost of honest winners' waits after a jump?
3. **The lapse rule under a silence** (2.2, row 1): both bonds back makes a lie of a price free to try. Is a small
   part of each bond burned at a lapse better, given that a prober pays the least bond either way?
4. **The prober** (2.7 b): does a least bond that grows with what the reserve holds close it, and what does that
   cost an honest user of a small position?
5. **The disputer's half**: a liar that disputes its own lie first. Can it also keep an honest disputer out for
   the period by a dispute of a right point that it answers late?
6. **The template's rate of 1,000** against T29-1's reasoning: does a bond of a fifth of what a statement moves
   from the other side price nobody out, and close T29-7's residue?
7. **The merge narrowed** (R2, R3): "never stated on" by four times of nothing; can a hand-over or an agreement
   write those times back to nothing and merge a poisoned position?
8. **The statement of no price on a reserve-backed position**: the reserve pays a stale close by no payer; is it inside the
   payout limit or outside, and can a user and a silent third empty a reserve by it in a day?
9. **Two libraries**: does any operation of Part 4 need a script of one library beside an object of the other
   (the book over both forms; a reserve's holder as a user of a bilateral position)?
10. **Part 3's table**: its row 2 at a jump is arithmetic of this paper, and its row 6 after a jump is one model
    of one book; a second book (several markets, users at twice the counter margin, a jump over several feed readings) may move
    "days" to "hours" or to "never".

## The last reading, and what it changes (2 December 2026; one reader that had read none of it; Z1 to Z13)

**Where this section and the sections above differ, this section holds.** Verdict: **the founder does not
decide from the sections above as they stand.** Decision 7 (build step 1) can be taken now with Z1, Z8 and
Z12 corrected. Decisions 3, 4, 5 and 8 and the arrangement wait for Z2 to Z6: they ask no new research, but
they change what step 4 holds, the order of the steps, and what the founder is told. No high finding of the
six reviews was dropped (the table at the end); the low ones not carried are T29-11, R10 to R12, K9, K10, N9,
N10.

| | | What is wrong | Corrected |
|---|---|---|---|
| **Z1** | high | Step 1 does not close X15 (ii): only a withdrawal (kind 5) becomes the owner's. A stranger's CALL (kind 11, anyone's) carries any outputs as a withdrawal did (`KpfStmtState` 241-270 checks neither the stater nor the outputs; `KpfStmtApply` applies what is stated), for a bond of 10 KAS at the most | (ii) is narrowed, not closed. H4's floor on a call's bond moves into step 1 (the same script, one line) |
| **Z2** | high | Under the bonds-back rule (b4) any liar makes its own price point unanswerable: a point is answered only by a citation of its exact time (K2), members sign on a grid of 100 DAA alone, and no script holds a statement's time to that grid. So the model's "a committee that speaks" is not the testnet's state, and its silence column (a reserve of 600 KAS loses 259 a day at a watch of 0.99) is true of ANY liar, not of a silent third alone | A statement's time held to the grid (a line each in `KpfStmtState` and `KpfBiState`), or the stater's loss kept where a point lapses off the grid; b4 built only with that; Part 7 says what a silence lets out |
| **Z3** | high | "Nothing of worth before step 4" is too early: step 4 brings b4 without the payout limit (under a silence and a watch of 0.99 a reserve of 600 KAS is lost in a day). And pairs with strangers wait for T29-8 and T29-10, which the sections above never say | **Nothing of worth in a reserve before step 5 (the payout limit); pairs with strangers after step 3** |
| **Z4** | high | "Twice the requirement is about what cushions in forty pairs cost": for a book 70 % one way it is 4,264 KAS against 3,080: at the advised multiple the capital saved by a reserve is gone. And twice the reserve doubles what one gap of the watch gives a prober (+365 KAS a day for ten minutes; a daily gap of 200 s already pays) | Both said with decision 4 |
| **Z5** | high | Decision 8 rewrites the amendment's clauses alone. `GOAL.md` still makes "one bond behind many accounts" the hard part and the first item of work, and the arrangement quietly declines it; and its new first row ("everything netted is a shard's service") contradicts N7 and N8 | **The founder is asked, in so many words, to drop or to defer that item**; the row corrected |
| **Z6** | high | "One layer of rules" is not one: pairs bar strangers from stating steps, and on a reserve-backed position a step is still anyone's (why a lying quorum's accomplice steps every covered user, and why X15 (iv) stays open until step 4) | Offered to the founder: steps and sales (kinds 9 and 15) by the user or the owner alone, in step 1 (about 20 bytes). Its cost: Executors no longer compete for covered steps until a delegation exists |
| Z7 | medium to high | A liar shields its lie: it disputes it itself at a RIGHT point as it lands and answers that point right at the deadline; the statement is applied at once. A watch that only cites the price in time wins 0.52 at rounds up to 35 s; one that answers the shield's point itself and then disputes wins 1.00 and 0.95 | A duty of the loop; the model's p corrected |
| Z8 | medium | "Burned, left to the miners" cannot be held: no script bounds a fee, so the half goes to whoever sends the lapse, usually the disputer, which doubles K1. And K2's other channel (an accomplice that disputes) stays open until step 4 | An output to the burn script, as `KpfCommittee` does; K2 said half closed |
| Z9 | medium | After step 1 alone a reserve of 100 KAS already pays a prober where the watch has a daily gap of five minutes; a loop whose own transactions show when it is down makes probing free. The payout limit was chosen without the prober: 5 % at once and 2 % an hour halves what a gap gives (+152 against +365) for waits of 4.4 h instead of 2.8 | The prober added to decision 4 |
| Z10 | medium | "Yes, 6.0 %" is of a book of two markets: it needs decision 1 (a merge across markets), and its shares at a jump take the pot at its average: at its counter margin and a hundred times one pot pays 40 % at a jump of 5 % and 20 % at 10 %, no better than the auto top-up's | "6.0 % where gathered across markets; 40 to 76 %" |
| Z11 | medium | Two things "decided here" are the founder's: a script's floor of 1,000 basis points on a template's bond rate (the tool already refuses below 500: it protects nobody and takes a choice away), and 600 DAA on pairs (a withdrawal's life goes from about 15 s to about 130: the goal's fourth row and "usability first") | Both moved to the founder's decisions |
| Z12 | medium | Step 1 is a new library: reserves of the present one stay open to X15 (i) with no clock; and a reserve opened below 600 DAA would then freeze every statement on it | The present reserves hold nothing of worth (the testnet's coins); `reserve open` refuses below 600 |
| Z13 | low | Seven of the model's nine tests assert identities; at twice the requirement the committee's stake of a fifth is twice what is exposed, not three times; the library is 79 | |

**The first step, as corrected** (the same two scripts of the 75): a dispute period below 600 DAA refused; a
withdraw by the owner alone and the user's kinds by the user alone; **a call's bond no less than a hundredth of
what the reserve holds; a statement's time held to the members' grid; the pool's half of a lapsed bond to a
real burn output; and, if the founder agrees, steps and sales by the user or the owner alone**. The tool the
same day: the loop watches the whole registry, ANSWERS disputes, counters a shield, states at the grid's
times alone; every command refuses a period below 600 DAA. What still passes after it, each with about a
minute for a watch of the whole registry: a leg nobody entered (0.2 KAS), a mark below nothing (0.5), and,
unless Z6 is taken, a stranger's step (0.2). It does not make a reserve safe.

**Ten lines to the founder** (the reader's, kept as written):
1. Today anyone can empty any reserve. (The testnet's reserves hold test coins alone.)
2. Step 1 is worth building: every lie then stands at least a minute. It does not make reserves safe.
3. Keep nothing of worth in a reserve until the payout limit (step 5), not step 4.
4. The safety numbers assume the committee answers any disputed price within a minute. Nothing makes members
   do that, and a liar can pick a moment nobody signed. One line fixes it.
5. A third of the committee going quiet can drain a reserve by about 40 % a day.
6. Pairs, with all your legs against the same counterparty in one margin, are cheapest. The "6 %" assumes you
   allow merging across markets.
7. "One margin behind Alice and Bob" is a program moving your own coins. It nets nothing, and your
   counterparties get less in a jump.
8. A reserve told to hold twice its requirement needs about as much capital as pairs, more if its book is
   one-sided. The goal's first item, "one bond behind many accounts", is not delivered: drop it or defer it,
   openly.
9. Decide yourself: the wait of 600 DAA on pairs (about two minutes a withdrawal), the bond's floor, and whether
   strangers may step on reserves.
10. Decide 1, 2, 5, 6 and 7 as recommended; hold 3, 4 and 8 until the corrections are in.

**The reviews' high and critical findings in this design**: H1 step 1; H2, H3 and X15 (iii), (iv) step 4;
H4 a limit, with the call's bond now in step 1; K1 and X14 by the tool, step 1 and step 4; K2 half closed by
step 1; K3 step 4; R1 step 7, R2 step 2; N1, N2 limits (no cover now); N5 step 3; P1, P4 the founder's
decisions; P2 not built; P3 the tool; P5 the first recommendation; X11, X12 step 4; X13 steps 4 and 5 and a
limit.

**Not checked by the last reader**: nothing was run at the engine or on a node; the two step papers, the live
runs and `DESIGN-COMMITTEE.md` were not read whole; whether the members' grid is published fast enough to
cite; the reviewers' own models, which no file keeps.

## Decided (3 December 2026; the founder's word: "the recommendations, for now")

The ten questions as they were put to the founder after the last reading, each as recommended. "For now":
each may be said again; none is built against.

| | The question | Decided |
|---|---|---|
| 1 | Is the first step built by itself, first | **Yes.** The first step as the last reading corrected it (two scripts of the 75 and the tool). It does not make a reserve safe |
| 2 | Positions of the same two merged across markets by nobody's signature | **Only where the orders carry a mark that says so**; within one market anyone merges positions never stated on (R2, R3) |
| 3 | The dispute period of a bilateral position | **600 DAA at the least** (a withdrawal's life is then about two minutes); to be tuned later with the rates (matter H) |
| 4 | The auto top-up (`two-keep`) as the tool's default | **No**: its user turns it on, and is told that it moves the risk of a jump onto its counterparties and that the same is true of it (P1) |
| 5 | A liquidation and a sale on a reserve-backed position stated by whom | **The position's user or the reserve's holder alone** (Z6). Executors do not compete for liquidations of reserve-backed positions until a delegation exists |
| 6 | "No price since S" | **Built, in both forms**, a day or more; with the limit said (a third of the weight moves value by a silence: K6) |
| 7 | The payout limit on what a reserve pays | **5 % at once and 2 % an hour** of what it holds, refilled by coins received, withdraws inside (Z9: half of what a gap of the watch gives a prober, for waits of 4.4 h in place of 2.8); owners are told what a multiple of the requirement costs and buys (Z4) |
| 8 | A cover | **Not now**; after the bilateral registry and the statements under it |
| 9 | The reserve-backed form | **Hardened as it is**, not made again along the dial |
| 10 | The goal's first item of work, "one bond behind many accounts" | **Deferred, and said so in `GOAL.md`**: this design does not deliver it. What it gives in its place: one margin between the same two; an auto top-up by the tool; a reserve for whoever wants everything netted |

**The order of building, then**: step 1 (below); several legs between the same two (the merge, narrowed);
the hand-over by an offered side and the watch's loop for bilateral positions; the twin that holds a statement's
outputs on a reserve-backed position, with the bond of a fifth and the bonds-back rule on the grid; the payout limit. **Nothing of worth in a
reserve before the payout limit; no bilateral position with a stranger before the offered side and the watch's loop.**

## As built against Part 4 (3 December 2026)

Where what is built differs from the tables of Part 4 (found by the author of `DESIGN-STEP3-OFFERED.md` reading
the code):

| Part 4 says | Built | Why, and when it changes |
|---|---|---|
| 2.4 and 4.2: `KpfOrderMatch` refuses a bond rate below 1,000 basis points | `KpfOrderMatch` takes a rate of 1 to 10,000 | The last reading (Z11) left the floor open and the step of the legs did not build it. It goes with step 4's bond (a share of what a statement pays its stater beyond its margin), which replaces the rate's work |
| 4.3: two libraries (a bilateral one of 31 at 3 KAS) | One library of both families: 87 scripts at 8 KAS a copy | The testnet's expedient of the legs step's review (L4): one registry to read. With step 3 it is 89 scripts and 90 copies, at 9 KAS a copy by the tool's rule (810 KAS locked), 8 KAS where forced (450,023 of a block's 500,000 of storage mass) |
