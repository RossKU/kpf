# What is open, and the order of design (2 December 2026)

This page is of 2 December 2026 and stays as that day's record: its rows and figures are not brought up to date, and
"nothing more is built" below no longer holds. Much of what it lists as open has been built since: step 1's hardening of
statements (`5ab9acb`, `docs/DESIGN-STEP1-HARDENING.md`: a least dispute period of 600 DAA, a stranger's withdrawal and
liquidation refused), the offered side and the late statement's void (step 3, `dee617d` to `4bb1ccd`,
`docs/DESIGN-STEP3-OFFERED.md`), one entrance for both forms and the holding fee (`54fce3f`, `796ee2d`,
`docs/DESIGN-SWITCHES.md`), and the position with a switch a side (`20fc917` to `b47a42d`,
`docs/DESIGN-RESERVE-EITHER-SIDE.md`), so that a bilateral registry's library is now 123 names. Matters C to G have
their papers (`DESIGN-COMMITTEE-LIMITS.md`, `DESIGN-BILATERAL-REST.md`, `DESIGN-SHARD-SERVICES.md`,
`DESIGN-WHOLE.md`). The current state is kept in `docs/PRINCIPLES.md` (what the founder decided, and where the code is not yet
so), `docs/ECONOMICS-AS-BUILT.md` (what the code does with money) and `docs/DESIGN-IR-CORRECTIONS.md` (the
corrections decided on 7 December 2026).

The founder's word of this day: where the engine's tests and the testnet say the same numbers, **the design is
finished on paper first, the whole of it, before more is built or run**. This page is the list of what is open
across the whole design and the order the papers are written in. It changes nothing by itself; each row names
where its matter is written.

## Why paper first: the engine and the node said the same

| | at the engine | on testnet-10 (live runs 33, 34) |
|---|---|---|
| Taken and refused | every case as the model | every transaction as the engine had it; none refused by the node that the engine took |
| A match of two orders | 4,483 bytes (the paper's) | 4,404 and 4,491 (by the funding's inputs) |
| An addition, a close by both | 1,580; 1,593 | 1,580; 1,593 |
| A withdrawal stated; applied | about 3,517; 2,691 | 3,519; 2,696 |
| An end answered; a close alone applied; a liquidation applied | 3,582; 2,656; 2,749 | 3,583; 2,657; 2,750 |

What only a node showed, and is already measured: the time to acceptance (3 to 5 s an operation); a watch's
round against a dispute period (live run 27: 17 to 35 s, so a period of 20 s does not hold); the chain's score
going 7 to 13 a second; a library's genesis at a block's storage mass (85 scripts at 7 KAS a copy: 98 %); once,
a transaction that waited a minute. None of these is a reason to run again before the design is whole.

**So, until the papers below are read and decided: nothing more is built of scripts, and nothing more is run
on the testnet.** What is built stays as it is (the default library of 75; behind the feature `bilateral`, steps 1 and
2 of the bilateral position, with their open findings).

## What is open

| | The matter | Where it is written | Its state |
|---|---|---|---|
| **A** | **Statements that nobody disputes** (the largest): on a reserve-backed position a false statement is applied as it says and the reserve pays its ledger notes; any key states; the bond is of the position's pot whatever is asked; no least dispute period (X13). With it: a user chooses a close's time and price (X12), and holds off its own liquidation (X11) | `ARCHITECTURE.md` open rows X11 to X15 | `DESIGN-STATEMENT-HARDENING.md` and its review T30: **critical as built** (any reserve of a registry emptied by anyone at no risk: shown at the engine); the design stands with H1 to H8 changed |
| **B** | **The watch**: both forms rest on somebody disputing in time. Who watches for a user that sleeps, what it is paid, whether the pay covers its cost at the least bond; a reserve that watches and disputes for a bilateral position | `RESEARCH-COVER.md` (the review's V11); `DESIGN-BILATERAL-STEP2.md` 14 (T29-9) | in A's paper (its part 4); then with D |
| **C** | **The committee**: a quorum that lies is unbounded in both forms; a silent one ends right statements that are disputed and holds every exit that asks a price. A payout limit a period (15.29) is research with a stake of a fifth of the gross; a verdict's time is not bounded | `DESIGN-BILATERAL.md` 11.3; `ARCHITECTURE.md` 15.29; `DESIGN-COMMITTEE.md` | no paper yet: what each form does under a lie and under silence, exit by exit, and what a payout limit for ledger notes (A) already gives against it |
| **D** | **The bilateral position, the rest**: a hand-over in two steps (T29-8); the watch's feed reading (T29-10); the book over both forms and a reserve taking an order nobody matched (step 3); going out of the middle (4); a liquidation that hands the loser's side on, which also gives a third party's liquidation back (5); a leg added by both (2b); a least dispute period for a template | `DESIGN-BILATERAL.md` 13; `-STEP2.md` 10, 14 | steps 1 and 2 built and run; a paper for the rest to be written |
| **E** | **A reserve on call**: the services a bilateral position calls a reserve for, in the order that supports bilateral positions: the watch; the liquidator and the taker of a side; a cover of the position (worth having on its coins: half the cost of a shallower stop; the rule counted from a price stated after the cover is live); an order nobody matched; netting across counterparties | `RESEARCH-COVER.md` and its review | research read by a reviewer; a paper after D (it rests on D's registry and statements) |
| **F** | **A reserve that asks little of its owner**: entry by rule, a lean against its own net (stands), who fills requests, who closes entries; one entry a max delay a reserve, so many reserves and not one large | `RESEARCH-PASSIVE-SHARD.md` and its review (W1 to W10) | research read by a reviewer: not yet a form; after A (W1 is X12) |
| **G** | **The goal's rows**: everything netted for whoever wants it is a reserve's; bilateral positions net within a position and a market at a time. Whether F and E together give the first row back to a user of bilateral positions | `GOAL.md` (the amendment); `DESIGN-BILATERAL.md` 11 | to be said again once D, E, F are on paper |
| **H** | **Rates and sizes**: the maintenance and the tolerance (the founder: "18 % of the margin lost" is too strict); the S1 rate; a match of 4.4 kB and statements of 3.5 kB against the measure of 1 kB; a library's genesis at a block's limit | `kpf-s1-rate`; `ARCHITECTURE.md` 15.23, 17.8 | last, as decided (optimise at the end), but the papers above say what each adds |
| **I** | **What keeps the design honest**: the threat model does not cover the position family, the bilateral position or the committee; no runbook; reviews T23 and later have no file under `docs/audit/`; headings that say "not built" of what is built | `THREAT_MODEL-WHOLE.md`, `RUNBOOK.md` | written 2 December 2026 (a threat model of the whole, by family and state; a runbook of the testnet; 23 stale headings marked with their state; Y12, Y13 and T29-7's correction were read after all: T21 and T29's third round); to be read by the last reader with `DESIGN-WHOLE.md` |

## The order

1. **A with B's first part** (the paper under way), read by a reviewer.
2. **C**: the committee under a lie and under silence, exit by exit, in both forms. It is read with A, because
   A's payout limit and bonds are what bound a lie's take.
3. **D**: the rest of the bilateral position, in one paper.
4. **E and F**: the reserve's services to bilateral positions, and the reserve that asks little; then **G** said again.
5. **I**: the threat model and a runbook over the whole; the stale headings; the reviews' files.
6. One reading of the whole by a reviewer that has read none of it. Then the founder decides what is built, and
   in what order; **H** with the last phase.

## Where it stands (the end of 2 December 2026)

Every matter above has its paper and its reviewer's section, and the whole has been read once by a reader that
had read none of it: `DESIGN-WHOLE.md`, whose last section holds, with `THREAT_MODEL-WHOLE.md` and
`RUNBOOK.md`. Nothing of scripts was built from them and nothing run on a node. What waits is the founder:
the decisions of `DESIGN-WHOLE.md` Part 6 as its last section corrects them.

