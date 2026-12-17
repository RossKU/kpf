# Architecture: positions of two participants, a side behind a reserve

> This is the design of the 171-byte family (side A always in the position, side B always behind a reserve), which moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; its statements, price notes and fees stay live.

> Written before `docs/PRINCIPLES.md`, which holds where they differ.

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Written 25 November 2026, from `GOAL.md` and the research of `RESEARCH-UNIFIED-MARGIN.md` (R1 to R4). It is the
whole form in one place: what the objects are, which small scripts move them, what holds, and how far each part is
proven. It is a design to build against; the scripts of today (`DESIGN-COMMITTEE.md` 8a) are its first third.

Each statement carries how far it is known:

| Mark | Means |
|---|---|
| **E** | run at the engine (a script, in the repository) |
| **M** | held by a model with property tests |
| **D** | designed and reasoned, not yet modelled |
| **T** | needs testnet to be known |

## 1. What a user gets

The owner's measure: margin behaves as one and moves as one, as a user sees it.

1. One position, one margin, for everything it holds. Margin is asked for the net of its legs.
2. A gain is usable without closing: it is margin for another leg, or it is withdrawn.
3. It enters and leaves at once, whoever is on the other side.
4. If the party on the other side fails, it is paid from that party's reserve.
5. It signs when it places an order or withdraws something, and never to let someone else in or out.

There is no operator and no object that every user touches. A side may keep its margin behind, in a reserve of its
own, and anyone can hold one.

## 2. The parts

```text
            committee (staked members)                       miners (later)
                   | attest, once a market and time                |
                   v                                               v
              price note  <------ cited, never spent ------  block payload
                   ^
                   | citation (a proof against the chain block's commitment)
   +---------------+----------------------------------------------------+
   |                                                                    |
 user U ---- position (U, C): legs, one margin a side --- reserve holder C ---- reserve of C
 user V ---- position (V, C) ---------------------------------- C               (reserve: KAS held,
 user W ---- position (W, D) --- reserve holder D ---- position (C, D) --- C     net by market)
```

| Object | Between | Holds | State |
|---|---|---|---|
| Position | a user and a reserve holder (or two reserve holders, or two users) | both margins | the legs (market, size, direction, entry), the two margins, what each asked of the other, the reserve it is backed by |
| Order | its owner | the owner's margin and a tip | direction, size, limit, min fill, what it asks of its counterparty |
| Price note | nobody | the least an output holds | market, time, price; written under an id only a checked attest writes under |
| Reserve | a reserve holder | its reserve | by market: its net and gross position over the positions the reserve backs |
| Committee, epoch table, fee pool | as today | | |

A position is today's thin position with more legs and a reserve named. Two users may still hold one directly; nothing
of today is removed. The user of a reserve-backed position is paid as far as that reserve holds.

## 3. Small scripts that rely on one another

The engine holds 244 stack items and a script is carried whole by every transaction that uses it. So nothing is one
large script. An operation is a few small ones spent in one transaction; one **serves** a result and the others
**read** it (R1, R3; the core's own proposal for this is `RESEARCH-UNIFIED-MARGIN.md` 11: a result is proposed, then
verified, and the record lies where all can read it).

| Service | Serves | Proof it rests on | Size | Known |
|---|---|---|---|---|
| Price note writer (`KpfPriceWrite`, 726 B; the price note, `KpfPriceNote`, 122 B) | a price note: committee, market, time, price, spread | the committee's epoch table spent by its attest beside it | 5.8 kB with three members, once a market and time; what the price note holds returns to its writer | E |
| Citation (`KpfPriceCite`, 3,391 B) | "this note was accepted by a chain block within the finality depth" | the block's sequencing commitment, recomputed | alone 5.0 kB and 21,766 script units; the price note is not spent, and may be taken back at once | E; the opcode is live on testnet-10 and the proof's form agrees with a real block (T, done); the script itself not yet spent there |
| Valuation, by size (2, 4, 8, 16 legs) | A's gain over the legs and the maintenance, at given prices | arithmetic over the legs it is shown, held to their hash | 0.7, 1.3, 2.4, 4.6 kB; stack 23 for any number of legs | E |

Rules of serving, for every script of the library (the first is a hole to close in what exists):

1. A reader holds the service to a script and an id it knows, **and to the entry that ran**: a script with a second
   entry must not be readable as having served by it.
2. A service verifies everything it is shown; a reader checks that what it reads is about its own object (the legs'
   hash, the market, the time).
3. A record is read in one place a script, so that the place can move from the service's signature script to the
   payload when the convention exists; one record then serves many readers in a transaction.

## 4. The operations

Each row is one small script of the library, with the services it is spent beside. "Signs" is who must sign.

| Operation | What it does | Beside | Signs | Known |
|---|---|---|---|---|
| Place, cancel, expire | an order enters the registry, or returns | | the owner, to place | E (today) |
| Match | two orders become a position | | nobody | E (today) |
| Replace | two orders matched into a position: one party leaves, the other order's owner takes its place | | nobody | E (today's `KpfTReplace`) |
| Net, merge, turn | positions of the same two parties rearranged; legs joined into one position | | as today | E (today) |
| **Mark** | the entries move to the cited prices; the gain since becomes margin; nobody's worth changes | citation, valuation | nobody | M (R2); script D |
| **Withdraw** and **collect** | with a mark, a party states what it withdraws above its floor; collected once the mark is seen to have landed within the price note's time | citation, valuation | the side that withdraws | M (R2); script D |
| **Move** | a withdrawal collected into another position of the same party as an addition, in one transaction | | the party | D |
| Close, dispute, answer | as today; the answer reads the valuation and the citation where it now carries both | citation, valuation | as today | E (today), smaller: D |
| **Partial liquidation** | a side below its maintenance at a cited price hands one leg, or a part, to a liquidator at a discount, until it is above | citation, valuation | the liquidator | D |
| Exit | as today: out at the entries when the committee is gone | | | E (today) |
| **Cover, uncover** | a position is put under a reserve, or taken from it: the reserve's net and gross change. A cover asks what a mark asks: both sides at their maintenance at a cited price | citation, valuation | the reserve holder, to cover | D; why the citation: M (R4) |
| **Sweep to reserve** | at a mark, what side B has above its floor goes to its reserve | citation, valuation | nobody | D; why it must exist: M (R4) |
| **Claim from reserve** | at a settlement, the part of a user's worth the position's pot cannot pay comes from the reserve | | nobody | D; arithmetic M (R4) |
| **Call the reserve** | a reserve that holds less than its requirement at cited prices is in default: its positions may be closed against it | citation | nobody | D |
| Fund, withdraw | the reserve holder adds to a reserve, or withdraws down to its requirement at cited prices | citation, to withdraw | the reserve holder | D |
| Sweep fees, pay members | as today | | | E (today) |

### 4a. The default path: a change is stated, and a citation only answers (25 November 2026)

The table above put a citation beside every mark, withdrawal, liquidation and cover. That is not the default any more,
for two rules the owner set before: the committee signs when asked (a dispute), not for every operation, and a
transaction of a kilobyte or two is the measure. A citation is 3.4 kB of script and 0.5 to 1.3 kB of proof on every
use, and it asks the committee for a signature each time. So:

| | Stated (the default) | Cited at once (whoever is in a hurry) |
|---|---|---|
| What is sent | the statement: what is stated and what the position becomes, shown whole, with a bond; nothing is computed | the statement, then its answer with the committee's price in a citation |
| Final after | the position's dispute period | the answer's transaction |
| Size | 2.1 kB stated, 2.2 kB applied | 2.1 kB and 10.1 kB (one leg), 14.7 kB (two) |
| The committee signs | only if it is disputed | once a market and time, for everyone |
| Who must watch | an executor, as for a close today (`legacy exec-run` does: it disputes, applies, ends) | nobody |

Both are the same scripts (E, `crates/kpf-protocol/tests/thin_statement.rs`): `KpfStmtState` (938 B) states,
`KpfStmtApply` (1,080 B) applies, `KpfStmtDispute` (1,277 B) disputes or lets a dispute lapse,
`KpfStmtVoid` (680 B) ends a statement that did not land near its time, and the kind's answer decides by the
committee's prices, disputed or not: `KpfStmtAnswerWithdrawTwoLegs` (3,898 B) for a withdrawal, beside `KpfPriceCite`. The generic four are shown
the position as two hashes and its moving part: they do not know how many legs it has.

**A statement shows what it states.** The script takes what is stated and what the position becomes as they are,
holds the first to its kind's length, and hashes both itself. Whoever watches reads a statement on the chain and
judges it by a price of its own; given hashes alone (as the script first was, and as live run 17 ran it), a watcher
could only dispute blind, which costs it its bond or makes the committee sign for every statement. The answers are
shown the bytes that were stated and read their numbers there, so that whatever was stated can be opened.

A withdrawal (kind 1) is the table's mark and withdrawal in one: the entries move to the prices stated, the gain since
is the stater's margin, and it withdraws what it then has above its floor. It is within the rule when the stater is
the side's key, each price stated is within the position's tolerance of the committee's (the entries are what an
exit settles at: they are not moved from the truth), no margin falls below zero, and the side keeps its maintenance
at the committee's prices and what the other party asked of it. On 31 random withdrawals the script and the model gave
the same verdict, and the other verdict was refused.

What the default costs, and is not yet measured: a withdrawal, a liquidation and a call wait the dispute period, so the
cover of section 6.1 is the move over that period and not between two marks; and an unanswered dispute returns both
bonds (the limit accepted for a close) for every kind now.

### 4b. A position of any number of legs, answered a point at a time (25 November 2026)

A position is a thin position whose fixed part is the hash of its ten terms and of the root of a chain of legs
(`g_0` = 32 zero bytes, `g_i = blake2b(g_(i-1) + leg_i)`), in place of two legs. Every script that is shown a
position's fixed part as its hash serves it as it is: `KpfTOpen`, `KpfTAdd`, `KpfTBoth`, and the four of 4a.

Nobody computes over all the legs on the chain. A withdrawal on a position (kind 2) is stated with a **trace**, a row of
112 bytes a leg: the price stated; over the legs up to that leg, A's gain, the worth each side is asked the
maintenance of, and what each side keeps whole beside it (the last two differ from one side to the other only by
options: below); the chain of the legs up to it, and the same chain with each entry at its price. A dispute names **one point** of it, and the answer is of that point:

| Point | Says | Script | Shown |
|---|---|---|---|
| 2i - 1 | row i follows from row i - 1 and the leg | `KpfStmtAnswerRow` (2,560 B) | one leg |
| 2i | the price of row i is within the tolerance of the committee's | `KpfStmtAnswerPrice` (1,545 B) | one leg, one citation |
| 0 | the last row is the position's, and the statement keeps its kind's rule | `KpfStmtAnswerWithdraw` (2,078 B), `KpfStmtAnswerClose` (2,561 B) | the terms and the last row |

A point answered right leaves the statement standing (its dispute period begins again) and costs the disputer its
bond; one answered wrong restores the position and costs the stater its bond. A statement is the rule's exactly
when no point of it is wrong: on 40 random positions of 1 to 16 legs, every statement with one thing moved had a
wrong point, the script of that point took the model's verdict, and refused the other (E,
`tests/thin_position.rs`).

| Legs | Stated | Applied | Row answered | Price answered | End answered |
|---|---|---|---|---|---|
| 2 | 2,950 B | 2,567 B | 4,087 B | 7,951 B | 3,697 B |
| 5 | 3,286 B | 2,567 B | 4,423 B | 8,287 B | 4,033 B |
| 16 | 4,518 B | 2,567 B | 5,657 B | 9,521 B | 5,265 B |

(Measured 25 November 2026, with the row of 112 bytes and the scripts as they are after rounds 30 to 32.)
An application does not grow with the legs; a statement and an answer grow by the 112 bytes of a row (the trace is
shown whole, when it is stated so that whoever watches has it, and to the answer; a tree in its place would end the
second). The same position of two legs costs 14.7 kB to answer whole
(4a) and at most 8.0 kB by a point.

**A partial liquidation** (kind 3) is stated the same way by anyone: a side stands below its maintenance at the
prices stated (counted at the maintenance rate less the tolerance, so that it is below at any price within it),
and one leg closes and leaves the position for the liquidation fee of that leg's worth. The legs that stay stand at the prices
stated. Its rows and prices are answered by the scripts of a withdrawal, its end by `KpfStmtAnswerClose`; whoever liquidates
states the next partial liquidation while the side is still below (E: a side of three legs is brought above its
maintenance by one partial liquidation, and no second is stated).

**What nobody could answer could lock an object for nothing**, since a lapse returns both bonds. Five such
statements were found while this was built (and a sixth with the next change), and each now has an answer or cannot
be stated (E):

| Statement | Now |
|---|---|
| kind 2 or 3 on a position of two legs | refused when stated: the statement shows the position's terms and root |
| kind 1 on a position | ended by `KpfStmtVoidWrongKind` (813 B), which shows the position: the stater's bond is lost |
| kind 2 or 3 disputed whole | refused: it is disputed by a point |
| a point beyond the trace | answered right by `KpfStmtAnswerRow`, without a leg: the disputer's bond is lost |
| a trace of no row, or a withdrawal that leaves a leg out | its end is answered wrong |
| what is stated in a form its kind's answer could not open | refused when stated: its length is its kind's, and the answers read the bytes as they were shown |

**Review round 30** (`docs/audit/REVIEW-T1b.md`) found five holes in these scripts, three of them high, and each
is closed in the scripts (the review's verification is round 31):

| Finding | What it was | Now |
|---|---|---|
| F51 | an answer counted from what the object holds now; a disputer that wrote it with a sompi more made a true withdrawal "not within" and took half the stater's bond | the statement's hash carries what the object held when it was stated, and every answer counts from that |
| F52 | rows whose chains are of no leg could be answered by nobody; the end was right by its own last row, so the statement could only lapse, or be applied | a row is opened by a chain and a leg that hash to its own chain, and is wrong where that chain is not the row before's: the row after the last chain of no leg is opened by the position's own chain and is wrong. And a wrong answer of any point ends a point-disputed statement, so a dispute of a point nobody can answer keeps nothing |
| F54 | the settlement took any first flag but 0 for a payment; the reader knew 0 and 1 only, so a statement of flag 2 was applied and seen by nobody | the flags are held when the statement is made, and by the settlement |
| F53 | a point answered right put the statement back to be held to its time again; answered late, a true statement could only be ended as late | a statement that stands again is not held to its time again (it was, when it was disputed) |
| F55 | a library of one copy of each script could not answer a withdrawal on two legs, which takes two citing copies | such a library is written with a second citing copy, and is no library without |

**An option is a leg** (25 November 2026; E, `tests/thin_option.rs`, eight tests; reviewed in rounds 33 to 35, below). The direction's
place of a leg says what it is: 1, A is long; a number from 3 on whose last three bits are 3 to 6, an option on the
leg's market whose strike stands above those bits (3 a call A holds, 4 a call A wrote, 5 a put A holds, 6 a put A
wrote); anything else, A is short. An option's entry is the price it was last counted at. Its row adds:

| To | What | So that |
|---|---|---|
| A's gain | what the option is worth if exercised at the price stated, less what it was worth at its entry (the other way where A wrote it) | a withdrawal moves an option's gain between the margins and its entry to the price, once, as a futures leg's. Nothing is taken twice (3,000 random positions), and a loss on one leg is paid by a gain on another in the same sum |
| the worth of whoever wrote it | its underlying's worth at the price stated | the writer is asked the maintenance of the underlying: an option moves by no more than its underlying |
| what its holder keeps whole | what it is worth if exercised at the price stated | the holder is asked no maintenance for it, and does not withdraw what it was counted at before it exercises: it cannot lose by the option more than that. A holder that keeps nothing else in the position is below no maintenance at any price, and nobody liquidates it |

A futures leg adds its worth to both sides' worth and nothing to what they keep, so a position of futures legs is
counted as it was. A side's floor is the maintenance of its worth and what it keeps whole; a side that stands at
it is not below zero after every price moved by less than the rate (4,000 random positions with options of every
kind).

| What is an option's own | Rule | Why |
|---|---|---|
| Who makes it close | its holder's side alone: by the holder's statement (kind 4: the option was counted at what it is worth exercised, so its close is the exercise; from then the holder withdraws that), or by a partial liquidation of the holder (kind 3). The row of an option that closes by the other side is wrong | whoever wrote an option does not end it for what it is worth exercised: far from its strike that is nothing, and the option is worth something to its holder. A writer below its maintenance loses its futures legs and the options it holds to a liquidation; what it wrote stays until its holder exercises |
| What a reserve counts | a row of its own. A reserve's row is named by the hash of a kind and a market: `blake2b(push8(13) + push(market))` for a market's options, `push8(14)` for its futures legs (section 6a). An option counts with its size whichever way it stands | options are not set against one another, nor against futures legs: a call written and a futures leg bought do not cancel where the price falls. And no leg of one kind is counted in the row of the other, whatever its market is called (review 34, F59) |

Where a leg closes, what a side keeps whole is counted less what of it the pot could not pay (what A is owed
beyond the pot; what A's margin lacks for B): a side is not below its maintenance for what it was not paid (review
34, F57). And a leg that enters a reserve-backed position is held to the bound a position's leg has (its worth at its
market's limit is computed without overflow: review 33, F56).

**Reviews 33 to 35** (`docs/audit/REVIEW-T1b.md`; all at the engine) of the options, the row of 112 bytes, the
handing over of a side and the move of a leg:

| Finding | What it was | Now |
|---|---|---|
| F56 (medium) | a leg whose worth is beyond 64 bits entered a reserve-backed position: nobody could state on it or answer, and the margins stood locked | `KpfTLegAdd` holds a leg to the position's bound (and its scale to the limit); verified closed |
| F59 (medium) | a futures leg whose market was called as the options' row is, was counted in that row and set against the options: the owner drew more than the rule gave | a row is named by the hash of a kind and a market, for futures legs too; `KpfResAnswerPrice` is shown the market and cites it; verified closed |
| F57 (medium) | a holder that kept nothing but its option was liquidated, for a fee, once the option was worth more than the pot | what a side keeps whole is counted less what the pot could not pay it; verified closed |
| F58 (low) | seventeen of the largest legs sum beyond 64 bits: the last row is answered by neither verdict, at the committee's own prices (my claim that a wrong point stays answerable did not hold) | the tool states on no such position and adds or moves no leg into one. Open in the scripts, which have no count of legs: two parties who sign such legs past the tool (9.8 x 10^10 KAS of them) have a position nobody states on truly |

What held under attack: `KpfStmtAnswerRow` against the model on 1,755 answers (every kind and every direction's place
that is no kind, each of the six numbers off by one, leaving by each side in each kind); `KpfStmtAnswerWithdraw` and
`KpfStmtAnswerClose` on 1,262; a holder alone liquidated at none of 19,680 random prices and legs; `KpfTHand` (9
refusals) and `KpfTLegMove` (23). By the rule and not findings: a hand-over to the same key (a margin added), the
payment of a hand-over (held by the two signatures of the whole), margin that leaves in a move of a leg (every
party of both positions signs). Not reached: the commands, anything at a node, notes applied in random order over
four rows, several disputes of one withdraw in one dispute period.

What this costs: 24 bytes a leg in every statement and answer (a row of 112 bytes for 88), and capital for whoever
writes: a written option is asked the margin of a futures leg of its size, far from its strike too. Two forms were
tried before this one and dropped (both in numbers or at the engine, the same day):

| Form | Why it was dropped |
|---|---|
| The strike where the entry stands, and what the option is worth in a number of its own that a withdrawal does not move | a futures loss beyond A's margin was forgiven while the option's worth still stood against the other party (`tests/research_option_spot.rs`, the first test: A up 25 on legs that made it 10) |
| The option counted in the gain (as now), with one worth for both sides | whoever held an option was asked the maintenance of its underlying, and lost the option to a liquidation where it kept less, though it owed nothing |

Not built: a last day (the price of a market that stands still from its last day gives one, with no script; a
written option that is worth nothing then closes only with its holder, or by the two signatures: `KpfTLegOut`,
section 11, which is also how an option is bought back, for the price the two sign). And a holder that stands below its own maintenance by its other legs does not
exercise by its own statement while the other party stands at its own (the rule of any leg that closes): a partial
liquidation of its holder exercises it.

Not built for a position: a close and an exit's refutation (an exit statement on a position can be ended by nobody
today, so a position's parties must not rely on the exit while a committee lives), the match and the replacement
into one, and an answer at once (it would be every point).

## 5. How a user's day goes

- **In.** It places an order. A reserve holder's order, or another user's, is matched with it; if the position
  exists the match adds to it (net) or replaces a party (replace). One transaction, one position.
- **More.** Another market is another leg of the same position (merge). Margin is asked for the whole: a gain on one
  leg is worth as much as margin in the valuation at any time, without any operation.
- **Withdraw a gain.** It marks its position at a cited price and states a withdrawal; one round later it collects, into its
  key or into another position (move).
- **Out.** It places the order the other way and is paid when it is matched. Where no order answers, a reserve
  holder does (`take` of `legacy exec-run` today). The statement at its own price stays as the door nobody can close.
- **The reserve holder fails.** The user's watchtower closes the position at a cited price. What the pot lacks comes
  from the reserve; if the reserve is short, the user's own watchtower first sweeps into it the positions in which the
  reserve holder gained.

## 6. The reserve holder's capital

It is side B of its positions, and it posts margin like anyone. What makes it cheap is two things, and only
the second needs anything new.

1. **Re-marks make the cover small.** Marked often, a position can cost its counterparty only the move since the
   last mark. A user asks that much of its reserve holder, not a position's margin. (M: a mark changes no worth.)
2. **The reserve is on the net.** The reserve holder's positions are backed by a reserve that holds a rate on its net
   position and a much smaller one on the gross. Its gains in some positions pay its losses in others, because
   anyone may sweep them to the reserve. (M, numbers only: with 0.5 % posted in each position and 5 % of the net
   reserved, a balanced book of 200 positions needs 514 KAS where two-party cover needs 2,583, and every user is
   paid in full for moves up to 5 % when gains are swept first. A book all one way needs as much as two parties.)

What the reserve is as objects (M, `tests/research_reserve_objects.rs`: a reserve with a state, positions that name
their reserve, every operation one transaction on the objects it spends):

- **Nothing touches the reserve and a position at once.** A reserve is one output: every position that had to spend it
  would wait for the others. A closing position leaves the reserve ledger notes (what it releases of the net, what side
  B had left, what its user is still owed), and anyone applies them one after another. Over 200 random
  orders of 60 transactions nothing was made or lost.
- **A reserve-backed position pays the reserve's holder nothing directly.** What its side has left goes to the reserve, and it
  withdraws from the reserve what is above the requirement. Paid directly, its gains in positions of its own closed while
  its losses were noted on a reserve that never saw them (a dress at 5 % of margin left users 36 KAS short; routed
  to the reserve, none).
- **A withdrawal is a statement**, ended by any ledger note of the reserve that was not applied when it was stated. Withdrawn at
  once on a net that was stale (ten positions had closed, their ledger notes not applied), 30 KAS left the reserve and the users
  were 36 KAS short after a move of 5 %; stated, nothing was withdrawn.
- **A book is covered along a path.** The reserve holds its requirement after every cover, so ten longs and ten
  shorts covered the longs first need 5 % of 1,000 on the way and covered in turn 5 % of 100.
- With gains closed first every user was paid in full for a move within the rate (200 books); in the order of the
  positions 21 of them left somebody short. A move of 12 % on a book all one way paid 126 of 176 KAS.

What holds the reserve to its word (D):

- **The reserve carries the net.** Covering a position changes the reserve's net and gross by the position's legs, in
  units, by market. The cover is refused unless the reserve then holds its requirement at the position's own prices.
- **Anyone calls it.** With cited prices, anyone shows that a reserve holds less than its requirement. Then it is in
  default: its positions are closed against it at those prices, and it covers no new one.
- **A user's side is always collectable.** A user below its maintenance at a cited price is liquidated by anyone,
  and its position leaves the net. So a reserve holder cannot dress its net with positions of its own that hold no
  margin: they are liquidated at the first mark and the net shows. (M: dressed, a book of 1,000 units asked 100 KAS
  of reserve where 550 were due and left its users 349 KAS short after a move of 5 %; marked before the move, the
  dress was liquidated, the reserve called, and every user paid.) A cover is therefore made beside a citation, and
  the maintenance rate of a user side is at least the reserve's rate on the net.
- **What a user can lose** is what a move beyond the rate takes between two marks, less what the reserve still holds
  when it claims. It is bounded by its own watchtower's speed, and it is the tail a clearing house's members share.

A reserve holder lays off what it took by a replacement (to a user that comes the other way) or by a position with
another reserve holder, itself under the other's reserve. Nothing else joins reserve holders: there is no object
between them but positions.

### 6a. The reserve as scripts: the design (25 November 2026, before any script)

**What this section's cover is, and is not, as of review 41 (26 November 2026).** Against a reserve holder that
keeps to it, the reserve pays what a position's pot could not, beyond the band of the tolerance. Against a reserve
holder that opens positions with keys of its own to take what its reserve holds, **it does not hold yet**: five
reviews (37 to 41) each found a way, and two are open (F66, F67). They are of one kind, and closing them one at a
time has not converged: section 11, at its end, says why and what the choice is. Until that is settled, a user
relies on a reserve holder's reserve as it relies on the reserve holder.

Written whole before anything is compiled, and walked through for each party that reads it. Nothing of this runs
yet (D).

**The objects.**

| Object | State | Who makes and changes it |
|---|---|---|
| Reserve (its output holds 1 KAS beside what it holds) | a position's form with 171 bytes of moving part: the owner's key (A), no second key, what it holds (A's margin), its dispute period, bond rate and max delay, and at the end its own id `sid`; the fixed part is the hash of its terms (the rate on the net, the rate on the gross, the tolerance) and of four market rows (market, committee, scale, price limit, net units, gross units) | `KpfResOpen` from an anchor (`sid` is the hash of the outpoint it spends: no two reserves have one); `KpfBackedDeposit` (the owner funds); `KpfTNoteApply`; a stated withdrawal |
| Reserve-backed position | a position (4b) with 171 bytes of moving part: the same 138, then the `sid` of the reserve that backs it. Side B is the reserve's holder. Every leg of it is backed | `KpfBackedOpen` (both sign, no leg yet); `KpfTLegAdd` (both sign, one leg appended: the root of a chain takes one hash); statements; `KpfBackedCloseEmpty` |
| Ledger note | to a reserve: its `sid`, a kind, a market's four values, units for the net and the gross, a key, an amount | only the scripts below, each beside the change of a position that it is of; spent by `KpfTNoteApply` |

Why the moving part is longer: `KpfTOpen` and `KpfTBoth` take a position's two parts and both parties' signatures and
ask nothing else, and they are typed for 138 bytes. A position of that form could be born with reserve-backed legs, or
ended, without a ledger note; the reserve's net would be whatever two keys of the reserve's holder wished. An object of 171
bytes is opened and ended by the scripts of this section alone, each of which writes the ledger note of what it did.

**The ledger notes, and what makes each.**

| Ledger note | Made by | Applied (`KpfTNoteApply`, anyone, one a transaction) |
|---|---|---|
| Join: a leg entered | `KpfTLegAdd` | the row of the leg's kind and market (named by the hash of the two; an option counts there with its size whichever way it stands): net and gross change by the leg's units (the row is taken if it is empty). Only if the ledger note's key, the position's B, is the reserve's holder: nobody adds to another's net |
| Release: a leg closed | the application of a partial liquidation or of a leg that closes (kinds 3 and 4) | the reverse, under the same condition |
| Deposit: what side B had | a withdrawal stated for side B of a reserve-backed position (by anyone: it pays the reserve, not the stater); `KpfBackedCloseEmpty` | the reserve holds the amount more |
| Owed: what the pot could not pay the user | the application of kind 3 or 4, where the entries standing at the prices stated leave the user more than the pot | the user's key is paid what the reserve holds of it, and the ledger note goes on with the rest |

A reserve-backed position pays its side B nothing by any path: a withdrawal for B is a deposit, the end of a position with no leg
is a deposit, and what the reserve's holder has is withdrawn from the reserve.

**The withdrawal (kind 5).** The owner states an amount and a price a row. Within the rule: the stater is the owner, and
what the reserve then holds is at least the rate on the net of the worth of each row's net and the rate on the gross
of the worth of its gross, each counted with the tolerance more (the prices are only near the committee's). Points:
0, the end (`KpfResAnswerWithdraw`: four rows are computed in the script, there is no trace to follow); 1 to 4, a row's
price against the committee's in a citation (`KpfResAnswerPrice`, which also answers a point beyond the fourth right;
a row is named by the hash of its kind and its market, so the answer shows the market whose name hashes to the
row's, and the citation is of that market: the options of a market are priced as its futures legs are).
And one more way to end it: `KpfResVoidWithdrawByNote`, anyone shows a ledger note to this reserve that landed before the statement and
is not applied (the ledger note goes on as it is): the reserve again, the stater's bond lost. A ledger note counts for this only
where it is of a position whose side B is the owner, and a deposit does not (it only adds). So an owner knows of
every such ledger note before it lands: a leg enters by its own signature, and a leg's close and what is owed are
written by a statement that waited its dispute period, or by the owner's own signature (`KpfTLegOut`, section 11).
An owner applies what is ready, applies the ledger notes, and withdraws.

What whoever watches a reserve does not have since `KpfTLegOut` (review 36, to know): time. A leg's close no
longer waits a dispute period, so an owner can add and remove an equal leg in a position with a key of its own, in
two transactions and with no bond, apply the release alone, and state a withdrawal over rows that count a user's leg no
more. The withdrawal is still ended by the join that is not applied (`KpfResVoidWithdrawByNote`; engine), but whoever watches has
the withdrawal's dispute period to find it, among all the ledger notes to the reserve. That is the work of an executor's loop
for reserves (section 11, item 3), which is not built.

**No call.** The model had one; here it would only set a flag. A reserve's rows and what it holds are public, a withdrawal
is the one transaction that takes value out, and a user's leg closes by its own statement at any time (kind 4). A
reserve that holds less than its requirement is seen by every tool and covers nobody who looks. So the requirement
binds the reserve's holder where it can act (the withdrawal), and nowhere else is a script asked to compute it.

**What changes in the scripts of 4a and 4b** (all to be reviewed again):

| Script | Change |
|---|---|
| `KpfStmtState` | the moving part is 138 or 171 bytes; kind 1 on 138 only; kinds 4 and 5; kind 5 states 40 bytes |
| `KpfStmtApply` | an output may be a ledger note (flag 2: an object under the same id), counted |
| `KpfStmtDisputePoint` | kinds 2 to 5 |
| `KpfStmtAnswerRow` | what is stated begins with the closing leg's market and units too, held to the leg at its row |
| `KpfStmtAnswerPrice` | the moving part is 138 or 171 bytes |
| `KpfStmtAnswerWithdraw` | on a reserve-backed position a withdrawal for side B is by anyone and its amount is a deposit |
| `KpfStmtAnswerClose` | kinds 3 and 4 (a leg closes by its party's own statement: no fee, and the party stands at its maintenance or the other below its own); on a reserve-backed position the release, and the owed where the pot is short |

New: `KpfResOpen`, `KpfBackedOpen`, `KpfTLegAdd`, `KpfBackedDeposit`, `KpfTNoteApply`, `KpfBackedCloseEmpty`, `KpfResAnswerWithdraw`,
`KpfResAnswerPrice`, `KpfResVoidWithdrawByNote`.

**Read by each party.**

| Who | Reads | Where |
|---|---|---|
| A user before it relies on a cover | the reserve's rows and what it holds; that its own leg's join was applied | the reserve's last transaction; `KpfTNoteApply`'s arguments |
| A user's watchtower | every statement on its position (shown whole); ledger notes to its reserve not yet applied | the chain, as `legacy exec-run` reads a withdrawal today |
| An executor | ledger notes to apply (deposits before what is owed); withdrawals to dispute by a price of its own or by an older ledger note | the registry's objects |
| The reserve holder | its reserve above the requirement at its own prices, to withdraw | the same |
| Whoever answers | one row or one leg, and one citation | as in 4b |

**A statement nobody disputed reaches the reserve.** An application writes the ledger notes its statement stated. A false
statement on one reserve-backed position that nobody disputes within the dispute period can therefore state a ledger note
of what is owed, and be paid by the reserve: by every user's cover, not by that position's pot alone. A reserve is as safe as
the watching of every position it backs. Its owner is a party of each of them and loses first, so it watches; where
it is gone, the users' watchtowers and the executors do, as they watch statements today.

**What this does not do.** One reserve is four markets; a book of more is several reserves and nets within each only.
A join is not held to the reserve's requirement (the user's tool looks before it enters). Whoever applies a ledger note
chooses the order: deposits before what is owed is every claimant's interest, and not a rule. A leg is not moved
between positions, and a reserve-backed position is not matched into: those are GOAL's "any counterparty" for positions, and
still to come.

Order of building: the scripts of the position's side and the ledger notes (no withdrawal: a reserve that can be funded and pay,
and nothing else); then the withdrawal. No testnet until both are reviewed.

**The first part is built** (E, `crates/kpf-protocol/tests/thin_reserve.rs`, 25 November 2026; reviewed in round 32): six
scripts, and the seven of 4a and 4b changed as the table above says.

| Script | Bytes | A transaction of it |
|---|---|---|
| `KpfResOpen` | 620 | a reserve opened: 1,850 |
| `KpfBackedOpen` | 602 | a reserve-backed position opened: 1,892 |
| `KpfTLegAdd` | 1,059 | a leg added, with its ledger note: 2,497 (a futures leg or an option) |
| `KpfBackedDeposit` | 535 | a margin added, a reserve funded: 1,620 |
| `KpfTNoteApply` | 1,251 | a ledger note applied: 3,130; what is owed paid: 3,233 |
| `KpfBackedCloseEmpty` | 678 | a position with no leg ended: 1,781 |

What ran: a user goes long ten units against a reserve holder under its reserve, the price rises 30 %, the user's leg
closes by its own statement (2,767 bytes stated, 2,730 applied): the pot pays 2 KAS of its gain, the application
writes the ledger note that the leg closed and a ledger note of 28 KAS owed, and the reserve pays them to the user's key. Side
B's gain in a position is swept to the reserve by anyone's statement. A statement that forges a ledger note (40
KAS owed; no release; a release of more units, or to another reserve, or of another market) has a wrong point, which
the script of that point answers wrong.

Two things the engine showed that the design had not:

- A reserve that pays out everything it holds would leave an output of nothing, which no block takes: a reserve's
  output holds 1 KAS beside what the reserve holds, and no ledger note pays that out.
- A ledger note is an object of 0.2 KAS and of its own transaction to apply (3.1 kB): a leg that enters and closes costs
  its reserve two of them. What a leg costs a reserve holder is these, not the reserve alone.

**The second part, the withdrawal, is built** (E, `crates/kpf-protocol/tests/thin_withdraw.rs`, 25 November 2026; not
reviewed): three scripts, and `KpfStmtState` and `KpfStmtDisputePoint` take kind 5.

| Script | Bytes | A transaction of it |
|---|---|---|
| `KpfStmtState` (kind 5) | 1,317 | a withdrawal stated: 2,681; applied by `KpfStmtApply`: 2,567 |
| `KpfResAnswerWithdraw` | 2,604 | the end answered: 4,384 |
| `KpfResAnswerPrice` | 1,655 | a row's price answered with a citation: 8,056 to 8,108; a row of no market: 3,416 |
| `KpfResVoidWithdrawByNote` | 1,134 | a withdrawal ended by a ledger note: 2,912 |

What ran: a reserve of 50 KAS, 60 units short over 140 of legs in one market and 10 long over 30 in another, at a
price of 10: it is asked 43.7175 KAS, its owner withdraws 6.2825 and not a sompi more. A withdrawal of more, by another key,
with rows of its own making in the reserve that goes on, or with no price for a market: the end is answered wrong.
A price of 8 where the committee says 10 (the requirement looks smaller): the row's price is answered wrong with
one citation. A leg's ledger note or a ledger note of what is owed that is not applied ends a withdrawal; a stranger's, a
deposit, a ledger note to another reserve, or one as young as the statement does not.

**Three holes found while this was built, in what was there before** (all closed, each with a test):

| Hole | What it gave | Closed by |
|---|---|---|
| A note of what is owed was paid by the reserve it named, whoever wrote it. A position anybody opens names any reserve. | Two strangers open a position that names a reserve and one is owed by it: the reserve is drained. Critical. | The note names who owes it (the position's side B, where a leg's market would stand); `KpfTNoteApply` pays only where that is the reserve's holder. |
| A trace could begin with a row of its stater's making whose chain is the seed of every chain (32 zero bytes): its end was right, every row of the position followed from the one before, and the made row could be opened by nobody (review 30's F52 again, by another door). | A gain of the stater's choosing in a statement nobody could answer: a dispute lapsed and returned both bonds. High. | A row that carries the seed is answered wrong with no leg shown (`KpfStmtAnswerRow`). |
| A take, a liquidation step or a leg's leaving could be stated on a reserve (an object of a position's form). | An end computed from rows of the stater's own, none of which anybody could open. High. | `KpfStmtState` states only a withdraw on an object of 171 bytes with no second key, and a withdraw on nothing else. |

**Reviewed** (round 32, `docs/audit/REVIEW-T1b.md`, 25 November 2026): no new finding; the three closures hold
between model and script. What the review did not reach: the order of notes over four rows in full, a random
comparison of the reserve's arithmetic between model, builder and script as the takes had, two rows of one market
in a reserve, edges of `KpfBackedCloseEmpty` and `KpfBackedDeposit`, and anything at a node.

Its one open question, answered after it (E, `thin_withdraw.rs`): the engine's integers are 64 bits and checked, so a
reserve whose rows at the stated prices are worth more than that is computed by no script. `KpfResAnswerWithdraw` then
accepts neither verdict, a dispute of the end lapses, and the withdrawal ends with both bonds returned: nothing is withdrawn
that was disputed, and nothing is over-drawn. Rows are that large only by legs the reserve's holder signed for. The
model follows the script step by step (`Reserve::draw_end_judged`) and the tools state no withdrawal there.

Found when the commands ran the whole story (6b): a row of a reserve kept its market after every leg of it had
closed, so a reserve was full for ever once four markets had been in it. `KpfTNoteApply` (1,284 bytes) now empties a
row that carries no unit again.

Not built: a reserve of more than four markets at one time.

### 6b. The commands of a position and of the reserve (25 November 2026)

`crates/kpf-cli/src/reserve_cmds.rs`; what they keep is `crates/kpf-protocol/src/posobj.rs` (a position, a reserve, a
ledger note, a statement with what it was stated on and the bytes it stated). Every command builds one transaction with one
builder, verifies it, and writes the files of what it made.

| Command | Who | Does |
|---|---|---|
| `reserve open`, `reserve deposit` | the reserve holder | opens a reserve through an anchor; adds to what it holds |
| `reserve withdraw` | the reserve's holder | states a withdrawal (default: all above the requirement at the prices given) |
| `reserve apply-note` | anyone | applies a ledger note that legs closed, whole, or pays an IOU |
| `position open` | the user and the reserve holder | open a reserve-backed position of the user's coins and no leg |
| `position deposit` | the user | adds to its coins |
| `position withdraw`, `leg close`, `position liquidate` | a side; anyone | state a withdrawal, a close, a partial liquidation, on a position no reserve backs (a reserve-backed position is refused: its own kinds have no command yet) |
| `position close` | a side | ends a position with no leg: its coins to its user |
| `statement apply` | anyone | applies a statement after its dispute period, and writes the files of its ledger notes |
| `statement dispute` | anyone | disputes a point: the one named, or the first wrong at the prices given |
| `statement answer` | anyone | answers the point disputed or another that is wrong; a price with a price note's citation |
| `statement lapse` | anyone | ends a dispute nobody answered |
| `statement end-by-note` | anyone | ends a withdrawal by a ledger note (that legs closed, or of the rest) that is not applied |
| `show` | anyone | prints an object; of a statement, the first point wrong at the prices given; of a reserve, what can be withdrawn |

(26 November 2026: the table is of what remains after the old form of a reserve-backed position went, 14.10 (d);
`acct-leg` and `acct-out` are gone, and the story below is the old one, kept as what was run. What runs now: a
reserve of 50 KAS; a reserve-backed position of 20 KAS that takes nothing of a second party's; 3 KAS added by its user and
none by the reserve holder; a withdrawal of the old kind refused; the position ended for its 23 KAS; the reserve withdrawn
whole, applied, the amount and the bond back.)

Ran offline as one story (`crates/kpf-cli/tests/clearing_cli.rs`): a reserve of 50 KAS; a reserve-backed position of 20 and
2; a long leg of 10 units at 10 and its ledger note applied; at 13 the leg closes by statement, is disputed at its end,
answered right, and applied; the reserve pays the 28 KAS the pot could not; the position is ended; the owner withdraws
the 22 KAS the reserve has left; and a withdrawal stated over a ledger note that was not applied is ended by it. And, between
the first leg's ledger note and its close: a second leg enters and closes at once by the two signatures (`acct-out`),
and the reserve counts as before once its two ledger notes are applied.

Not built in the tools:

- What two parties sign (`position open`, `acct-leg`) takes both keys on one machine: no partly signed file, and
  `key sign` does not read these objects.
- `legacy exec-run` watches neither positions nor reserves: nobody disputes, answers, applies a ledger note or a statement
  unless a person runs the command.
- A position that no reserve backs has no opening (no script opens one).
- A price point was answered in the engine only: `statement answer --price-note` needs a node for the citation.
- Nothing of 6a ran on testnet.

## 7. What must hold

| | Invariant | Known |
|---|---|---|
| I1 | An operation that nobody signed changes nobody's worth at any price (mark, replace, net, sweep) | M for mark; E for replace and net today, with F41 open (the one that stays is struck at the orders' price, not a cited one) |
| I2 | What leaves a position is signed for by who withdraws it, and is above its floor at a price cited for a time the operation is seen to have landed near | M (the floor); D (the two steps) |
| I3 | A statement is answered, right or wrong, by the committee's prices and never both | E (today) |
| I4 | A reserve never covers a position that would leave it under its requirement, and holds at least what it has been shown to owe | D |
| I5 | The sum paid out of a reserve and of a position is what they held | M (numbers); D (objects) |
| I6 | Every script of the library goes on unchanged, and a reader knows the entry that served | E for the first; D for the second |

F41 in this form: a replacement or a novation still strikes the one that stays at the price of the two orders. The
mark gives the remedy the review asked for without changing them: a watchtower marks its position to a cited price
after it was struck, and a settlement at the entries then pays what each was worth at the last cited price.

## 8. What is not known, in the order it decides things

1. **Whether the citation's opcode is active: on testnet-10 it is** (run 25 November 2026: a script using it was
   mined, and a real transaction's citation recomputes its block's commitment; `RESEARCH-UNIFIED-MARGIN.md` 12).
   Mainnet is not checked. Were it not there, a price would be read as today (an epoch table spent, 8 to 11 kB, one
   use a block a table): the form stands, marks are dear, and the cover of section 6.1 is larger.
2. **The reserve's requirement in KAS** (M in numbers, D in objects): the net is in units and its worth moves. Cover
   and withdraw are checked at cited prices; between them only a call holds the reserve to it. In numbers a call open to
   anyone, a cover that asks what a mark asks, and a user's maintenance no less than the reserve's rate are enough
   against a reserve holder that opens positions with itself. With objects (a reserve's state, the cover's script, the
   order of transactions) it is not modelled yet.
3. **Who is paid first when a reserve is short** (M: the order decides). Sweeping first is in every claimant's
   interest; whether a shortfall beyond that should be shared instead needs a period and a registration, which this
   form avoids.
4. **Partial liquidation** (D): what discount, and that a liquidator of one leg cannot leave the rest worse.
5. **Fees a user lane costs** (T) if notes get a lane of their own.
6. **The payload convention** for served results (a proposal of the core's, without a number).
7. Spot tokens as margin and options: each is a leg with its own valuation; the form above does not change for
   them (section 10 says how, and what of it is known).

## 9. Order of building

1. The citation on testnet-10, alone (T, item 1). Then the price note writer and the citation as library scripts.
   **Done** (E; `tests/thin_notes.rs`): the opcode is live, the proof's form agrees with a real block, and the
   library has the three scripts. The citing script itself is not yet spent on testnet.
2. Mark, withdraw and collect, with the valuation by size; the answers of today rewritten on the same two services.
   **Done in the form of 4a** (E; `tests/thin_statement.rs`): a withdrawal is stated and applied, or answered by cited
   prices. Today's close and liquidation still read the epoch table.
3. More legs in a position (the valuation exists; the position's state by size).
   **Done in the form of 4b** (E): no size classes; a withdrawal is answered a point at a time.
4. The reserve: reserve, cover, sweep, claim, call. In the model with objects first, with the review's attacks.
   **Done as scripts** (E, section 6a): nine scripts, reviewed once (round 32). There is no call: the requirement
   binds the reserve's holder at the withdrawal.
5. Partial liquidation.
   **Done for a position** (E, 4b): one leg at a time.
6. Tools, then a live run of 1 to 4 together.
   **Done for a position** (`docs/LIVE-4.md`, fifteenth and sixteenth parts): the commands, an executor that watches
   statements, and two runs on testnet-10. **For a position and the reserve the commands are done** (section 6b),
   offline only: no executor watches a position or a reserve, and nothing of them ran at a node.

## 10. The rest of the goal: can it be expressed (25 November 2026)

`GOAL.md` names eight services. Five are scripts (sections 4a, 4b, 6a). This section asks of the other three, and of
the two items of its order of work that were not begun (spot, options), whether the forms above carry them. Each
row says what the form is and what the answer rests on. Three rows are built (the handing over of a side, the move
of a leg, options); each was reviewed (rounds 33 to 35, section 4b).

| Service of the goal | Form here | Rests on |
|---|---|---|
| Any counterparty: a side is handed over without the party that stays | The key of side A in a position's moving part becomes another's, signed by the two (who leaves, who enters). The legs are not touched, so no leg is shown and no price is read. The party that stays is held by what it asked when the position was opened: the margin of whoever enters is at least its counter margin (the two counter margins are in the moving part today). Side B of a reserve-backed position is its reserve's holder and is not handed over. | **E** (`KpfTHand`, 593 bytes; a hand-over is a transaction of 1,827 bytes; `tests/thin_reserve.rs`; reviewed in round 34: nine refusals at the engine): who leaves and who enters sign, side B does not; less margin than there was, or than side B asked, is refused. What the place is worth is paid between the two in the same transaction, held by their signatures of the whole. The same rule runs for a thin position (`KpfTReplace`, E and T). |
| A reserve holder takes the user's side at once | The reserve's holder is side B of every reserve-backed position and signs with a program that is always there. | D; what it signs is the next row. |
| A leg moves between positions in one transaction | Two positions of one reserve holder are spent together: the leg leaves the one (the legs after it are shown, and the chain is hashed again) and is appended to the other, with its entry as it was; margins move by what the three sign (who leaves, who enters, the reserve holder). The reserve's rows do not change where both positions are under one reserve, so no ledger note is written; under two reserves, the ledger note of leaving and the ledger note of entering. | **E** for two positions under one reserve (`KpfTLegMove`, 1,449 bytes; a move is a transaction of 3,529 to 3,752 bytes for a leg with none to two legs after it; `tests/thin_reserve.rs`; reviewed in round 34: 23 refusals at the engine): any of three legs moves, stands last in the other position with its entry, no ledger note is written, and without any one of the three signatures it is no transaction. Up to six legs stand after the leg that moves. D under two reserves (the two ledger notes). |
| ... without the reserve holder's signature | Not as an immediate move. A leg that leaves takes its gain or loss with it: a user who moves its winning leg out leaves a position below its maintenance, and one who moves a losing leg into an empty position of a friend leaves the loss with the reserve holder. Whether either is so is a question of prices. So without the reserve holder it is the stated path: the leg closes by statement (kind 4, E) and enters by the other position's own opening. | D: this is a limit, not a gap. A whole side is handed over without the reserve holder (first row); one leg of several is not. |
| Spot as margin: a token held in the position counts at a discount | Three parts. (1) A leg of a new kind in the position: a token's market and an amount; its row in a trace adds the amount's worth at the stated price, less the discount, to what side A is counted to have, and gives side B nothing. (2) A vault: an object that is a covenant of its own (one id a position), which owns the tokens (a KCC-20 is owned by a key, by a script's hash or by a covenant id; the vault's id is the owner). (3) Tokens enter by a script that raises the leg's amount and holds the token's output to the vault; they leave by a vault note: a statement's application writes an object that names the vault, a key and an amount (as it writes a ledger note to a reserve today), and the vault's script pays the vault note and holds the rest to itself. A partial liquidation of the leg writes the vault note to the liquidator, who pays the discounted worth into the position. | **M** for the counting (`tests/research_option_spot.rs`): what side A's tokens are worth less the discount, taken from what side A keeps whole (the row has that number since options: section 4b), which counts for side A alone (side B's standing does not read it), and which a liquidator's price covers where the token fell by less than the discount less the liquidator's fee (3,000 random cases). D for the vault and the vault note. T, by another project, for what the form needs of the chain: a script that owns KCC-20 tokens under a covenant id of its own, reads the token's state and holds the token's outputs to its rule is how the order book in `vendor/kob` keeps an ask's custody, and its orders ran on testnet-10 (`vendor/kob/docs/reports/TN10-TEST-2026-10-14.md`; `vendor/kob/docs/spec/matcher.md`, custody). Not known: the size of a vault's transaction (the token's own script runs beside ours), and a price note for a token's market (a committee signs it as it signs any). |
| A spot purchase and a futures sale in one transaction | The entering of tokens (above) and `KpfTLegAdd` on the same position in one transaction: two scripts of the library, one object. | D. Today each script of a position takes the object alone: either one script does both, or the two are made to run on one object (a thin position's scripts do: an object names the input of its script). |
| Options | A leg whose direction's place says its kind and its strike, and whose entry is the price it was last counted at (section 4b). Its row adds to A's gain what the option is worth if exercised at the price stated less what it was worth at its entry; a withdrawal moves that as it moves a futures leg's gain. The premium is paid when the leg enters, as margin moves today. It closes by its holder's side alone, for what it is worth exercised. | **E** (`KpfStmtAnswerRow`, 2,560 bytes; `KpfStmtAnswerWithdraw`, 2,078; `KpfStmtAnswerClose`, 2,561; `KpfTLegAdd`, 1,059; `KpfResAnswerPrice`, 1,655; `tests/thin_option.rs`, eight tests; reviewed in rounds 33 to 35, section 4b): a withdrawal on a position of a futures leg, a call held and a put written is stated and applied, and nothing is taken twice; the rows of options are answered right, and wrong where they are miscounted (and on ten random positions); an option ended by whoever wrote it, or by a liquidation of whoever wrote it, has a wrong row; an option enters a reserve-backed position, is counted in a row of its own in the reserve, and closes with the ledger note of that row and what is owed; the price of a row of options is answered with its underlying's citation; a holder that keeps nothing but its option is below no maintenance, withdraws nothing of what the option was counted at before it exercises, and a sompi of it is a wrong end. In numbers: nothing is taken twice (3,000 random positions), and the maintenance of the underlying covers a written option (4,000). Not built: a last day, a price for buying an option back (section 4b). |

What this says, in one line each:

- **Every service of the goal has a form in what exists.** None needs a new kind of object but the vault and its
  vault note, and both follow the reserve and its ledger note.
- **One condition, which is not a wall**: one leg of several moves at once where the reserve holder signs, and
  its program is always there, so for a user this is at once. It is only where that program does not answer that
  the move is not immediate, and the user is not held then either: the whole side is handed over with no
  signature of the reserve holder, or the leg closes by statement after the dispute period. Somebody has to look
  at prices when one leg of several leaves (else the winning leg is taken out and the losing one left behind);
  that somebody is the reserve holder's program, or the chain by a statement.
- **Side B passing to another reserve holder without the user's signature** (D): side B's key and the
  reserve's id in the moving part become another's, signed by the two reserve holders. The user is held by what it
  asked of whoever takes side B's place (its counter margin, in the moving part): the newcomer posts that much in the position
  itself. A user who takes a reserve holder's reserve as its cover asks little of that party and much of any other.
  Every leg is shown, and for each a ledger note that it left the one reserve and a ledger note that it entered the other: two
  ledger notes a leg, so this is a transaction of a position of few legs, or of one leg at a time.
- **What only building answers**: the size of a vault's transaction, with the token's script beside it. The row
  is built for options and has the place of a token's worth (what side A keeps whole, below zero): a row is 112
  bytes, and an option's row is answered in a transaction of 4,089 to 4,425 bytes on positions of one to five legs.

Order, if these are built (the handing over of a side, the move of a leg and the option leg are): spot's vault
and vault note (the vault needs the token's scripts in the test bed; `KpfStmtAnswerRow` learns the token's leg, and the row
is as it is).

## 11. One form: the position (25 November 2026)

Two families stand in this repository. A thin position (two legs at most; `DESIGN-COMMITTEE.md`) has orders, their
match, the replacement of who leaves by who enters, an executor's loop (`legacy exec-run`) and runs on testnet-10. A
position (sections 4b, 6a, 10) has the reserve, the partial liquidation, options, the handing over of a side and the
move of a leg, and has none of the first list. What the goal asks is in the second; what a user trades with is in
the first. The decision of 25 November 2026: **the position is the one form**. What a thin position has is built for
the position; a thin position is then a position of one or two legs, and its scripts go where the three families before
it went.

What an executor does for a user that finds nobody on the other side is not a rule in either family and does not
become one. In the thin position family it is `legacy exec-run --do take`: off unless asked, with a limit on the executor's
own margin that has no default (`--take-max`), at a spread from its own price, by an order of its own that the
next round matches as any two orders; no script knows of it. In a position the other side is a reserve holder
from the first leg, so there is nobody to find; what was missing is the way out at once.

| Way out of a reserve-backed position | Who is needed | When | |
|---|---|---|---|
| The leg closes by the user's statement (kind 4) | nobody | after the dispute period | E, reviewed |
| The side is handed over (`KpfTHand`) | who enters | at once | E, reviewed |
| The leg closes by the two signatures (`KpfTLegOut`) | the reserve holder's program | at once | E, reviewed (round 36: F60, closed in the scripts) |

**`KpfTLegOut`** (1,294 bytes; a leg that closes is a transaction of 2,728 to 2,955 bytes with none to two legs
after it; `tests/thin_option.rs`, the last test; `acct-out`). What `KpfTLegAdd` does, the other way: the chain is
hashed again without the leg (up to six legs after it), the other legs and their entries stay, and the ledger note that
the leg closed is written for the reserve as a statement's application writes it (the row of the leg's kind and
market, side B's units, the size). No price is read: what the leg is worth is what the two sign for (the tool
computes it from a price, or takes the amount: the price of an option bought back).

| Who owes for the leg | How it is paid |
|---|---|
| The user | from its margin to the reserve holder's, inside the position |
| The reserve holder | from its own coins, by an output of the transaction the user signs. Its margin in the position does not fall here, by any amount |

The user may withdraw margin in the same transaction, and the reserve holder may add. Refused at the engine:
either signature missing; the reserve holder's margin falling, to the user's margin or out; a margin below zero;
the position that goes on keeping the leg or losing another; a ledger note of other units, of the other kind's row, of
another reserve or reserve holder, or of a leg that entered.

**Review 37** verified F60 closed in both scripts (400 random amounts, none taken with side B's margin lower; 37
mutations refused, 14 of them at the ends of 64 bits; the same object at both places of a move refused), and found
F61, which is older than this script (the box at the head of section 6a, and the end of this section).

**Review 36** found the first form wrong (F60, medium): it let the two move any amount from the reserve holder's
margin to the user's and the user take it out, so that with a user's signature, which costs the user nothing, a
reserve holder's margin left a position by another way than its reserve; and `KpfTLegMove` let it leave directly by
the three signatures. What a reserve holder has in its positions is what anyone deposits to its reserve by a withdrawal for
side B, for the users the reserve owes: it leaves by the reserve, or to the user by a statement at prices that are
answered for. Now `KpfTLegOut` moves nothing out of side B's margin, and `KpfTLegMove` (1,459 bytes) asks that the
two changes of side B's margin are together not below zero (it moves between the two positions, and not out). The
rest held at the engine: 400 random amounts taken or refused as the model says, 30 changes of a taken transaction
refused, the note of every kind of leg equal to its join and to a settlement's, 20 other notes refused, 13 wrong
chains, an object that carries a statement not opened.

The reserve holder's program signs or does not, as it chooses, with what limits it chooses: that is its tool's,
as `--take-max` is. A user it does not answer is not held: the first two rows of the table need no signature of
it.

Order of what follows, each on paper before it is a script:

1. A request the user signs and the reserve holder's program completes: today both keys sign on one machine
   (`position open`, `acct-leg`, `acct-out`), which no two parties do.
2. An order into a position: what a user rests for any reserve holder to fill (the thin position's order is a margin
   and a tip that wait for the other side; a position's names the position or the terms of one to open).
3. `legacy exec-run` for positions and reserves: ledger notes applied, statements applied, disputed and answered, the
   requests of 1 signed within the program's limits.
4. The thin position's scripts to where the earlier families are, once 1 to 3 ran on testnet-10.

**F61 and what closes it** (on paper, second form, 26 November 2026; not built, not reviewed). Three things, each
as designed, make it: an entry nobody checks, a gain the pot cannot pay written as owed, and an owed ledger note paid
before anything the reserve is asked to hold. Paying an owed ledger note only above the requirement would refuse users
what they are owed, so the ledger note's rule stays. The entry is what is wrong: `KpfTLegAdd` is the one change of a
position that sets a price and is neither stated nor answered for. Everything else of this design is stated, and a
citation only answers (section 4a).

**A leg enters a reserve-backed position by a statement** (kind 6), and `KpfTLegAdd` is withdrawn.

| | |
|---|---|
| Who states | the position's two parties, by two signatures on the statement (a statement is one party's today) |
| What is stated | a trace of the position's legs and of the leg that enters, last, at the prices of the statement's time; and of that leg its row's name in the reserve and side B's units (the 92 bytes a closing leg has today) |
| The entering leg's row (`KpfStmtAnswerRow`) | the leg's entry is its row's price, so it gains nothing as it enters; it is a leg (size within the bound, a kind, a strike within the limit); what the statement says of it is its own |
| Its price (`KpfStmtAnswerPrice`) | within the tolerance of the committee's at the statement's time, as any row's |
| The end (a new script) | the row before the last carries the position's chain; side A stands at its maintenance with the leg (its worth, and what the options it holds are counted at); no margin below zero. Outputs: the position with the leg and every entry at its price, and the ledger note that the leg entered |
| When | stated at once; applied after the dispute period, as any statement. Until then the position carries the statement |

What each part closes:

| | |
|---|---|
| An entry of one's own choosing | the entry is a price of the statement's time that anyone disputes with a bond; a wrong one is answered with one citation and costs the staters their bond |
| Two positions of the owner's own keys with no margin, one long and one short at true entries (owed by the reserve whichever way the price moves, the side that lost having nothing) | the end asks side A's maintenance at the entry. With it this is what any user's default is, and somebody is paid to liquidate it |
| An option struck far in the money, entered for nothing (the same taking by a strike of one's choosing) | an option enters counted at what it is worth exercised at its entry: its holder is paid none of that, and keeps it whole as margin. What a holder pays its writer for the option is beside the position |
| The reserve holder's margin handed to a user who signs (F60, by an entry in place of a payment) | a gain comes from two prices that were answered for, and no other way |

What this costs a user: an entry is final a dispute period after it is stated, and the position carries the
statement until then (no other change of it: the way out at once is at once after that). It is the cost every
priced change has here. What it does not cost: the price is the one both signed, from the moment it is stated; no
citation at an entry; margin asked on the position as a whole, not a leg at a time. A leg enters at the committee's
price and what the reserve holder charges is paid beside it: one price (`GOAL.md`, the third line).

Left as it is, and said: whoever states chooses the statement's time within the max delay the terms allow, so two
parties who agree can enter at the better end of that dispute period (as a withdrawal already chooses its time); and a reserve
whose rows are large and set against one another is asked little, while a default of one side at a gap in the
price takes from it what a margin did not hold. That is the rate on the gross, a number of the terms, and what it
should be is not computed (section 8).

**Review 38 attacked this design on paper** and found that it does not close F61 as written (H1, high), and one
thing older than it (M1, medium). The four takings of the table above it could not break, on a market that is
priced by a committee the reserve's users chose.

| Found | What it is | Decided |
|---|---|---|
| H1: a leg on a market nobody prices, or that the owner's own committee prices | A leg names its own committee, and nothing binds it to one the reserve's users know. A price of a committee of the owner's keys is answered right at any value. A price nobody signs is answered by nobody: a dispute of it lapses, both bonds come back, and what nobody disputed settles. So the owner enters and leaves at prices of its choosing all the same; a watcher is paid nothing for stopping it and must never miss a dispute period | Two rules. (1) **A reserve is of one committee**: its id is the hash of what its anchor gives and of a committee's id, which whoever opens it names; a leg enters a position under it only if the leg's committee is that one (the end of an entry is shown the two and holds the entering leg to it). A user who takes a reserve as its cover reads its committee as it reads its rows. (2) **The price of a leg that enters is the staters' to show**: a dispute of it that nobody answers ends the entry and pays the disputer the staters' bond, where a dispute of any other statement that lapses returns both. An entry on a market nobody prices then costs its staters a bond each time, and whoever watches is paid. No citation where nobody disputes |
| M1: a position that carries a statement takes no other change | One party states a change (a withdrawal of nothing is enough; for side B anyone states it) and the position is closed to the other for a dispute period, and again: the other's way out at once and its own statement wait as long as the first has coins for bonds that come back. A position of n legs built by entries takes n dispute periods | Open. It is as old as section 4a and is not of this design; an entry by statement makes it met more often. To design: whose turn it is after a settlement, or a shorter period for what moves no value |

Also decided for the building: the statement of an entry carries two signatures (`KpfStmtState` takes one today) and
the bond is the stater's, as any statement's; every row of an entry's trace is a point as in a withdrawal, so an old
leg marked at a false price in it is answered wrong; the first leg of a position enters after a row that is
nothing; an entry adds no value (margins are added before it, by `KpfBackedDeposit`).

Left as it is, and said: a committee the users chose that stops signing. Nothing priced is answered then, here as
everywhere in this design; with rule (2) nobody enters under it, and what stands is left by the exit of a market
with no price.

**Built, first stage** (26 November 2026; E, `tests/thin_enter.rs`, six tests; `KpfTLegAdd` is still in the
library, so F61 is still open):

| Script | Bytes | |
|---|---|---|
| `KpfResOpen` | 650 | the id is of the opening, the committee, and the reserve's ten terms, max delay, dispute period and bond rate |
| `KpfTEnter` (new) | 1,326 | the two parties state an entry: three numbers, the leg whole (111 bytes), the seed of the reserve's id, the trace |
| `KpfStmtAnswerRow` | 3,472 | the row the statement names is, in an entry, the leg it shows: a leg, with the row's price for its entry, and it stays |
| `KpfStmtAnswerPrice` | 1,564 | takes an entry's rows |
| `KpfTStepEnter` (new) | 1,955 | the end of an entry |
| `KpfStmtDisputePoint` | 1,487 | a point of an entry that nobody answers costs the staters their bond |
| `KpfTLegMove` | 1,481 | the two positions have the same terms and periods |

An entry is stated in a transaction of 2,908 bytes and applied in one of 2,602 (one leg). `KpfStmtAnswerRow` is now
the largest script of an answer: what it asks of an entering leg belongs in a script of its own.

**Review 39** (at the engine) found that the first build did not close F61, and one more thing:

| Finding | What it was | Now |
|---|---|---|
| F62 (high) | The tolerance, the maintenance rate, the dispute period, the max delay and the bond rate an entry is judged by were the position's own, which its two keys choose when they open it (`KpfBackedOpen` asks nothing of them). A position of the owner's keys with a tolerance of 50 % and no maintenance entered at 5 and left at 15 where the committee said 10, each answered right, and the reserve paid all it held | A reserve's id is of its committee and of the terms and periods the positions under it have, which are its own; the end of an entry holds the position to them, and a leg moves only between positions of the same. Who takes a reserve as its cover reads them in the reserve |
| F63 (medium) | The leg that entered was shown to nobody: the statement carried its row's name (a hash) and units. An option's strike was in nothing shown, so nobody but the two parties could answer that leg's row, then or later | The statement shows the leg whole, 111 bytes for 92, and its row is held to that leg |

What held: 52 statements refused by `KpfTEnter`; 49 entering rows and 36 ends each as the model says; the lapse of
an entry's point to the sompi; a leg of another committee never has a right row and a right end at once. To know,
from rule (2): where the committee does not answer within the dispute period, an honest entry that is disputed
costs its staters half a bond.

**Review 40** (at the engine) verified F63 closed and found F62 closed only where an entry's end is answered,
and two more ways for an owner with only keys of its own to be owed by its reserve:

| Finding | What it was | Now |
|---|---|---|
| F64 (high) | The terms and periods were held in the answer of an entry's end, and an answer is given only where somebody disputes within the dispute period, which was the position's own: a position of a dispute period of one block settled an entry nobody had the time to dispute, then a leaving at twice the price | `KpfBackedOpen` is shown the seed and the committee of the reserve's id and opens a position under it only with the reserve's ten terms, max delay, dispute period and bond rate. The lease and what each party asks of the other stay the position's own |
| F65 (high) | On a position wholly of its reserve's terms: a leg entered at 9.95 and left at 10.05 where the committee said 10, every point answered right. The prices of a statement are only near the committee's; twice the tolerance of a leg's worth is a gain from prices alone, and what the pot could not pay of it was owed by the reserve. Four rounds emptied a reserve | What the reserve is asked to pay is what is owed at any price within the tolerance: `KpfStmtAnswerClose` writes the note of what the pot could not pay less twice the tolerance of the legs' worth. A futures leg is in both sides' worth and is counted twice in it (exact would take a number more in a row) |

**What F65 makes of the cover, to say plainly.** The reserve pays what a position's pot could not, beyond a band:
with a tolerance of 0.5 %, 2 % of the worth of the position's futures legs (1 % were it counted once), and 1 % of
the worth of options. Up to that band a user is covered by what the reserve holder keeps in the position itself,
which the user asks of it when the position is opened (its counter margin). The band is the price of prices that are stated
and answered for within a tolerance, and it is as narrow as the tolerance: a committee whose price a statement can
follow within 0.1 % gives a band a fifth as wide. It is not asked where the pot paid: a user whose reserve holder
holds its counter margin in the position is paid in full.

Left as it is, and said: the same band is what a reserve holder and a user who signs with it can move from the
reserve holder's margin to the user's, a round at a time, by statements that are each answered right (what F60
closed for a payment stands, within the band, for a price).

**Review 41** (at the engine) verified F64 closed and F65 closed for futures legs, and found two more:

| Finding | What it is | |
|---|---|---|
| F67 (high) | The band is counted at the leaving's prices and from the sides' worth, in which an option stands once (its writer's). A put side A holds, struck at its entry so that it is counted at nothing and asks no margin, entered at the upper end of the tolerance and left at the lower, gains 1 % of its underlying at the committee's price; the band is 1 % of it at the lower end. The reserve pays the difference, twice the tolerance squared: 11 KAS on 11,000 units, with a margin of 30 that comes back, eight such legs a position | its form is gone (`docs/audit/REVIEW-T1b.md`, what became of the three open on purpose: a reserve-backed position has no side B's margin, and that reserve's rows were of futures legs; options under a reserve came later, by a design and reviews of their own, 17) |
| F66 (medium) | The end of an entry asks side A's maintenance and nothing of side B. A step of side B's liquidation takes its fee from side B's margin, so where that is nothing nobody is paid to step, and the leg stands while the price moves: 140 units entered at 10 with nothing on side B left at 11, and the reserve was asked 109 KAS and paid its 50. With a second position the other way the owner is owed whichever way the price goes | its form is gone (`docs/audit/REVIEW-T1b.md`, what became of the three open on purpose: a reserve-backed position has no side B's margin, and that reserve's rows were of futures legs; options under a reserve came later, by a design and reviews of their own, 17) |

Also from it: where a leg's worth fell by more than two thirds between its entry and its leaving, the band at the
leaving's worth is less than the entry's half of what prices could make (low: 48.51 KAS on a gain of 9,900). And
what the band costs an honest user grows with its position: owed 20 KAS on a leg worth 140, it is asked 17.2 of the
reserve; with nine other legs of that worth standing beside it, nothing.

**Why this is not closed a finding at a time, and the choice** (not decided). F61, F62, F64, F65, F66 and F67
are one thing seen six times: the reserve pays what a position says it is owed, the position's other side can be the
reserve's holder, and the one rule that holds the owner, the requirement, is asked only when it withdraws. Nothing is
asked of a reserve when it takes a leg, and nothing as the price moves. So an owner takes, through a position of
its own keys, a position its reserve cannot carry; where the position wins, the reserve pays its owner; where it
loses, the owner's own margin goes into its own reserve. Each finding was a way to win surely or cheaply (an entry
of its choosing, terms of its choosing, the tolerance, an option that asks no margin, a side nobody liquidates).
Close them all and what is left is the same at fair odds: an owner with coins outside its reserve turns the reserve's
into its own with a chance as large as its coins are to the reserve's, and the users' cover is what it lost.

A clearing house holds a member to its requirement all the time: a member below it is called, and its positions
are closed by others where it does not answer. That is what is missing here, and it is not one script:

| | What it is | What it costs |
|---|---|---|
| A. The cover is of a reserve holder one trusts | Leave the reserve as it is, with what is closed. Say in every place what it is: capital pooled behind many positions, which pays where a reserve holder that keeps to the rules cannot; no protection from one that turns on its users. A user chooses its reserve holder as it chooses a broker | nothing more to build. The goal's line "no party that must be trusted to stay" is not met for the cover |
| B. No shared cover | A user that does not trust takes a position no reserve backs: the reserve holder's margin stands in the position itself, as between any two parties (section 4b; it exists) | the capital the reserve was to save: this is the bilateral position again |
| C. The requirement held all the time | Three things. A leg enters only against what the reserve holds over what it is asked with the leg. The reserve's rows carry what its legs were entered at, so that what it has lost at given prices is a statement on the reserve as a withdrawal is. A reserve below what it is asked is liquidated by anyone, for a fee the reserve pays: its users' legs close at the prices stated, paid first | a design of its own, on paper first: the entry and every mark of a position then touch the reserve or leave it a ledger note to apply before it is counted, and the order in which a reserve's users are paid when it fails has to be said. Weeks, and reviews of its own |

What is built stands under any of the three: the entry by statement (one price, a leg shown, terms and periods
of the reserve), the band, the committee in the reserve's id.

**Chosen, 26 November 2026: C.** Section 12 is its design, on paper.

## 12. A reserve held to its requirement all the time (26 November 2026; on paper and in numbers, nothing built)

**State, 2 December 2026** (this heading's words are of its day): built in 13's form. (`THREAT_MODEL-WHOLE.md` 5.4)

What section 6a promises and does not keep: a user of a reserve is paid what it is owed whatever the reserve's holder
does. Reviews 37 to 41 are why it does not (section 11, at its end). This section is the form that would, what
was checked of it in numbers, and what is not known. It replaces nothing yet.

**The claim to be built towards.** Whatever the holder of a reserve does, with any number of positions of its own
keys, every user of the reserve is paid in full what it is owed beyond the band, as long as the price moves by less
than the maintenance rate less the tolerance in the time it takes whoever watches to act. A move beyond that is
the gap any margin has.

**Three things, and why each.**

| | What | Why |
|---|---|---|
| Ledger | The reserve knows what its side has gained or lost at given prices: beside each row's net and gross units, one number for all rows, what its legs were entered at (the sum of side B's units times their entries). Its equity at prices is what it holds, and what its net units are worth there, less that number | today a reserve knows what it holds and how many units it has, and not that a leg entered at 10 stands at 14 against it. What a reserve owes is then seen only when a position says so |
| Gate | A leg enters only where the reserve's equity is at least its requirement with the leg | else an owner takes, through a position of its own, a position the reserve cannot carry |
| Call | A reserve whose equity is below its requirement is liquidated by anyone: the legs of the positions under it close at the prices stated, each user paid what it is owed, for a fee the reserve pays. No withdrawal meanwhile | the requirement was asked at a withdrawal alone. A clearing house calls a member below its requirement, and closes its positions where it does not answer |

With the three, what an owner's own position wins is what the reserve owed a counterparty while it was still held to
its requirement for everything else; the requirement, not the owner's good will, is what stands behind the users.
A partial liquidation of side B by a position's own numbers (which F66 found nobody is paid for) goes: side B of a
reserve-backed position stands by its reserve, and is liquidated when its reserve is called.

**In numbers** (`tests/research_solvency.rs`; one market of futures legs, the ledger exact, whoever watches acting
once a tick, the owner knowing the next tick, entering positions of its own as large as the gate lets in, closing
the ones that would lose, and withdrawing all it may; 80 ticks a path):

| Rules | Ticks of | Users unpaid | The owner took, a path | Whoever liquidated was paid |
|---|---|---|---|---|
| ledger, gate, call | 0.5 % | on 0 of 1,000 paths | 37 KAS of 500 | 464 KAS |
| ledger, gate, call | 2 % | 0 of 1,000 | 183 KAS | 323 KAS |
| ledger, gate, call | 4.5 % (the rate less the tolerance) | 0 of 1,000 | 369 KAS | 134 KAS |
| ledger, gate, call | 15 % | 134 of 1,000 | | |
| as built today (the requirement at a withdrawal alone) | 2 % | 995 of 1,000 | | |

The owner still takes from its own reserve, by winning as a counterparty and by its withdrawals, and pays for the liquidations
it causes: that is its own capital, and no user's. The last row is reviews 37 to 41 with no trick of entry or
terms.

**What is not known** (each decides whether this can be scripts; in the order it decides things):

1. **A ledger that is whole.** The model's ledger knows every leg the moment it enters. A script's ledger is told by
   ledger notes, which somebody applies later: a leg whose ledger note of entry is not applied is not in the ledger, and its
   position is owed all the same. Either what is owed is paid only for legs the ledger had (a ledger note of what is owed
   then names what it is of, and the reserve has four rows, not a list of legs), or the entry touches the reserve
   (which the goal says a position does only at a default). Not solved.
2. **What tells the ledger of a mark.** A withdrawal moves entries and moves A's gain into its margin from side B's in
   the position: the reserve's number of what its legs were entered at changes with it, by one amount a statement.
   Every applied statement of a reserve-backed position then leaves a ledger note for the reserve (a close and a deposit do
   today; a withdrawal does not).
3. **Options.** What an option has gained is not units times a price: no sum over legs gives it. The ledger above
   is of futures legs. An option under a reserve is either not there in the first form, or counted at the whole of
   its underlying with what it gained seen only at a mark.
4. **How a position knows its reserve is called.** A statement on a position does not read the reserve. The call
   would leave an object that a call close of side B shows, as a withdrawal is ended by a ledger note today.
5. **Who is paid first when a reserve fails at a gap.** Today whoever applies its ledger note first. Closed in an order
   somebody chooses, the owner's own positions can be first (the model takes that order).
6. **What it costs.** The statements of a call are a trace over the reserve's rows and prices that are answered
   for, with a dispute period: the time whoever watches needs is that period, and the move the requirement must
   hold is the move over it. And the position that carries a statement takes no other change meanwhile (M1).
7. **The band and the gate together**: the gate is asked at prices within the tolerance, as everything is.

**Review 42 attacked this section on paper and in numbers** (`tests/auditT1_solvency.rs`, the reviewer's copy
and extension of the model; `docs/audit/REVIEW-T1b.md`). In the model's own terms the claim held (3,000 paths,
the owner acting again after the price moved and before whoever watches; several positions both ways). It breaks
on what the model took for granted:

| Found | What it is | Decided (on paper) |
|---|---|---|
| H1 (high): the books count a loss the reserve does not have | The bound assumes that whoever watches can step a position that lost. A position that carries a statement takes no other change, and a withdrawal of nothing is right: its owner states one, settles it and states the next in the same breath, for as long as it likes. The owner holds a pair of its own positions so; the price moves; the winner leaves and is paid, the loser stands unstepped with its loss counted as the reserve's equity, and the owner withdraws against it. Users unpaid on 257 of 500 paths at ticks of 2 %. (This is M1, which stood as medium: here it is what the claim stands on.) | A step is stated over a statement that is none: the standing statement ends, its bond back to its stater, and the step stands in its place. A step is right only where the leg that leaves is the position's largest, or the side stands at its maintenance after it (a step that lets a leg of one sompi leave is no step). Nobody but side A states on a reserve-backed position otherwise (the next row), so a stranger holds no user's position |
| H2 (high): books that are whole | With notes as they are: a leg whose entry was never applied wins and is paid; and a leaving rides on another leg's entry, since a row is sums (a leg booked at 20; another of the same market, entered at 10 and never booked, leaves at 20 and is paid 10 a unit) | The rule of the notes, in four parts. The reserve pays nothing for a leg whose entry it has not booked. Booking is the gate, asked at the booking's prices and counting what the leg gained since it entered. What is paid for a leg is counted from the entry booked. And a booked leg is unbooked by its own leaving alone: the booked entry goes on as an object of its own, and the note of a leaving is applied only with it beside. A position never reads the reserve or waits on it; a leg's cover begins when it is booked, and a user is told so |
| H3 (medium): the call at a hair | A reserve withdrawn to its requirement is called rightly after any move, the fees are paid first and take what it holds, and the caller may be the owner | Two levels, as a position has: a withdrawal leaves the equity at the requirement counted the tolerance more, a call is right only below it counted the tolerance less, at any price within the tolerance. The caller posts a bond. Fees after the users, and capped |
| H4 (medium): coins and equity | Equity counts what positions that lost owe, which stands in their margins until a statement brings it in; a withdrawal of equity above the requirement pays coins against it | A withdrawal is the smaller of the coins above what is owed and the equity above the requirement |

And with them, what a reserve-backed position is changes (the reviewer's smallest first form, taken):

- **Side B has no margin in a reserve-backed position.** The position holds its user's margin; the other side is the
  reserve's ledger. What went with side B's margin goes: its floor and its liquidation by the position's own numbers, the
  deposit of a withdrawal for side B, what `KpfTLegOut` and `KpfTLegMove` asked of it, and the band's twin (what a
  reserve holder and a user could move between them).
- **A leg's entry is the entry booked, and does not move with a mark.** What a leg gained counts for its side's
  standing in the position as it does today (a gain of one leg is margin for another); withdrawn, it is paid by
  the reserve from the entry booked, by a ledger note. A mark then tells the ledger nothing.
- **Futures legs only under a reserve in the first form.** An option stands in a position no reserve backs.
- **At a call nothing is paid until every row is empty**; then every ledger note the same share, fees after. Outside a
  call a ledger note is paid in full as it comes.

What this costs: a leg is backed from its booking, a statement on the reserve that takes many ledger notes at once and
has a dispute period; a late top-up closes every user of the reserve at prices within the tolerance, the band taken;
and against two-party margins (5.5 % of the worth, a position) a book that is set off is asked 0.5 % and a
one-way book 6 %.

Not decided: how many ledger notes one statement on the reserve takes, and what a booked object costs in bytes (one a
leg, where a row was four numbers a market).

**The second model** (`tests/research_solvency_notes.rs`, five tests; 26 November 2026): no margin of side B in
a position, legs booked or not, ledger notes paid when somebody applies them and a statement on the reserve waiting for
them, the two levels, a call that pays every ledger note the same share, and whoever watches coming every so many
ticks. Three owners, each knowing the next tick: one that enters positions of its own the way the price goes and
closes the ones that would lose; one that holds a pair of its own positions under statements, lets the one that
won close and the one that lost stand (H1); one whose own positions' entries are never booked (H2).

| Rules | Owner | Ticks of | Visits | Users unpaid |
|---|---|---|---|---|
| all | each of the three | 0.5 %, 2 %, 4.5 % | every tick | on 0 of 1,000 paths, nine times |
| a liquidation does not reach a position that carries a statement | the pair | 2 % | every tick | 340 of 1,000 |
| every leg is paid, booked or not, and the requirement is asked at a withdrawal alone (as built today) | the unbooked | 2 % | every tick | 996 of 1,000 |
| all | the first | 1 % | every 2nd, every 4th tick | 0 of 1,000 |
| all | the first | 4.5 % | every 4th tick | 72 of 1,000 |

**What the second model found that was not looked for: a book that is set off is held by the rate on the
gross.** Nothing gates a close, and none should (a user closes when it likes). So one side of a set-off book
closes, and until the next visit the other side stands against a reserve that holds what a set-off book is asked:
the rate on the gross, and nothing on a net of nothing. Two users, 1,000 units each way at 10, the owner having
withdrawn all it may: the reserve holds 100 KAS. The short closes. A rise before the visit of 1 %, 1.5 %, 2 %: the long
is paid in full (the rate on the gross of the two sides and the band of the tolerance are 2 % of its worth). Of
4.5 %: it is short 245 KAS of 345. So the claim's bound is two bounds:

| Book | The move between two visits that is held |
|---|---|
| one way | the maintenance rate less the tolerance (4.5 % with the terms as they are) |
| set off | twice the rate on the gross, and twice the tolerance (2 %) |

The rate on the gross was the liquidation fee's rate, taken because the terms had the number. What it is here is
the capital a set-off book keeps for the time between one side's close and the call: for the one bound to be
the other, it is half the maintenance rate less three times the tolerance (1.75 % for 0.5 %), and a set-off
book is then asked 1.75 % of its legs' worth where two parties' margins are 5.5 % (three times less, not eleven).
It is a number of the reserve's terms, read by its users, like the others.

Order: review of the second model (round 43: section 13, at its head); the scripts' design on paper (section
13); then scripts.

## 13. The smallest form of section 12, as scripts (26 November 2026; on paper, after review 43)

**State, 2 December 2026** (this heading's words are of its day): on paper, then built at the engine. (`THREAT_MODEL-WHOLE.md` 5.4)

**Review 43** attacked the second model (`tests/auditT1_solvency.rs`, module `second`) and the draft of this
section:

| Found | What it is | Decided |
|---|---|---|
| N1 (high): a leg not booked loses what it loses and is paid nothing of what it gains | An entry settled with the reserve holder's signature, and its booking was another statement, on the reserve, that might never come (no room; and the gate, counting what the leg gained since it entered, takes losers and not winners). For the owner's own position that is right; for a user it is a bet it can only lose | **There is no leg that is not booked.** An entry is applied by a transaction that spends the reserve with the position: the gate is asked there, at the prices the entry stated for the reserve's rows, and the rows and the number take the leg in the same transaction. Where the gate does not hold, the entry is ended, the position as it was. No note of an entry, no booked leg as an object, no leg in a position that the books do not have |
| N3 (high for the claim as worded): an owner makes any book set off, then leaves | It enters a position of its own against its users' net (the gate welcomes it: the requirement falls to the rate on the gross), withdraws what a one-way book was asked, and leaves its position, at no loss, before a tick that goes its users' way. Unpaid on 38 of 1,000 paths at ticks of 3 %, 92 at 4.5 %, with the rate on the gross at 0.5 % | One bound, and the rate on the gross is what gives it: half the maintenance rate less three times the tolerance (1.75 % with the terms as they are), a number computed from the terms and not the liquidation fee's rate. With it that owner leaves nobody unpaid at 4.5 % (the reviewer's run). The claim is worded with the one bound |
| N2 (medium): two levels are one for a set-off book | The levels differed by the tolerance of the net; with a net of nothing they are one, and a reserve withdrawn to its level is called at a hair, the capped fee being all it held | Two levels for the gross as well (the upper counts it the tolerance more); the fees of a call are a share of what is left when the users are paid |

Also taken from it: a call is stated over anything the reserve carries but another call; a withdrawal of nothing is no
statement; the ledger note of every close, gain or loss, ends a statement on the reserve that it landed before and is
not applied in; whoever watches is not asked to wait a dispute period a leg at a call (the call closes are
stated together, one statement a position).

**One thing of the goal's wording is given up, and why.** `GOAL.md` says of the bond that many positions refer
to it and touch it only at its default. Here an entry touches its reserve once, in the transaction that applies
it. The reason is N1: where taking a leg and booking it are two acts, there is a time in which the leg is in the
position and not in the ledger, and no rule for that time is both safe for the reserve's users and fair to the leg's
(paid for neither way, the user cannot hedge with it; paid for both ways, it is F61 again). What the goal's line
is for is kept: no trade waits on the reserve holder after it signed (anyone applies an entry), a reserve is one
reserve holder's and not everybody's, and nothing but an entry touches it short of a default (a close, a withdrawal
and a liquidation leave ledger notes).

### The form

Correct before it is cheap. Futures legs only; no gain withdrawn without closing; no leg moved between
positions. A position that no reserve backs keeps everything it has (two parties' margins, entries that move with
a statement, options).

**A reserve-backed position**: its user's margin and its legs. Nothing of side B. A leg's entry is the price
it entered at and stays so. What its legs gained or lost counts for the user's standing (the trace) and moves no
coin until a leg closes.

**A reserve**: what it holds; four rows of net and gross units; what its legs were entered at (the sum of side
B's units times their entries: one number, where a position has a counter margin); whether it is called. Equity at prices:
what it holds, and its net units' worth, less that number. Requirement: the maintenance rate of the net's worth
and the rate on the gross of the gross's; the upper level counts both the tolerance more, the lower the
tolerance less.

| Statement on a reserve-backed position | Rule | Applied |
|---|---|---|
| A leg enters (kind 6; `KpfTEnter` exists) | as built, and it states a price for each of the reserve's rows (answered as a withdrawal's are). The user stands at its maintenance with the leg | **with the reserve**: its equity at the prices stated, with the leg, is at least the upper level; the rows and the number take the leg. Else the entry ends |
| The user withdraws margin (kind 2) | of its own coins, standing at its floor after | as today |
| A leg closes by the user's statement (kind 4) | the user stands at its maintenance, or the leg lost. The leg is settled alone, from its entry to the price stated | as today; leaves the ledger note that it closed (the leg whole, the user's key, what the reserve is asked: its gain beyond the band) and, where it lost, the deposit of what it lost, out of the user's margin |
| A partial liquidation of the user (kind 3, side A) | the user is below its maintenance; the leg is its largest, or it stands at its maintenance after. Stated over a statement that is none | the same, the fee out of the user's margin |
| The call closes (kind 3, side B) | stated with the reserve's call shown; every leg of the position closes in one statement | the same; the fee is a ledger note the reserve pays after its users |

| Statement on a reserve | Rule | Writes |
|---|---|---|
| A withdrawal (kind 5; exists) | leaves the equity at the upper level, and is of coins; not while called; not of nothing | as today |
| A call (new) | the equity is below the lower level at any price within the tolerance; anyone, with a bond; stated over a withdrawal | the reserve called, and the call: an object that the call closes show |
| The call ends (new) | no row has a unit, or the equity is at the upper level again | the reserve not called |

| Ledger note to a reserve | Does |
|---|---|
| A leg closed | takes the leg out of the rows and of the number (by its units and its entry, which the ledger note has from the leg); pays what it asks to the user's key: outside a call in full as far as the reserve holds, in a call its share once no row has a unit |
| A deposit | adds to what it holds |
| The fee of a call close | paid after the users, of what is left |

A statement on the reserve, and the applying of an entry, is ended by a ledger note to the reserve that landed before it
and is not applied.

**What goes** of what is built: side B's margin in a reserve-backed position and all that guarded it; the ledger notes of an
entry and of what is owed; entries that move with a statement, in a reserve-backed position; options and the move of a
leg under a reserve; `KpfTLegAdd`, and with it F61 as it was found.

**What a user does to be backed**: reads the reserve (its committee, terms, periods, what it holds against what
it is asked); opens a position under it; states an entry with the reserve's holder and waits its dispute period;
has it applied (anyone does), and is backed from that transaction, or is not in. To close: states, waits,
applies, and has its ledger note applied.

**Not in the first form, and wanted:** a gain withdrawn without closing; options; a leg moved between positions;
an entry that does not wait a dispute period (a citation in place of the wait).

**Sizes are not known.** The applying of an entry carries the reserve's rows and terms beside the position's.

### Review 44, and what it changes of the form above

Review 44 attacked this section on paper before any script. What round 43 asked is in (no leg is unbooked; the
rate on the gross holds against both reviewers' owners). Two things would have made the scripts wrong:

| Found | What it is | Decided |
|---|---|---|
| S2 (high): a leg settled alone, in an account whose standing counts its other legs | An account of the owner's keys holds 10,000 units each way, at its floor: its standing is its coins, the books show nothing, no step and no call is ever due. The price drifts up 34 %. The long leaves alone and is paid all the shard holds; the short pays its coins, which are less than it lost; a user owed 3,324 KAS is paid nothing | Two tests where there was one. **Standing** is of the net, as today (a gain of one leg is margin for another): it decides a step. **What leaves an account as coins** (a take; what a leg that leaves is paid) leaves the coins at the maintenance and at what the legs that stay have lost: a gain of a leg that stays is no coin. And a leaving is of one leg or of all: of all, the shard is asked the account's net, once. A step (of the user's liquidation, or under a call) lets every leg leave |
| S1 (high): an entry stated at one time and its gate asked at another | Applied a dispute period after it was stated, at the prices of then against the rows of now, by whoever decides that the gate holds: the owner, whose room it is. It applies the entries that lost for the user and lets the ones that gained end; and while the shard carries a draw nothing is applied | **An entry is stated with the shard.** The transaction that states it spends the shard: the gate is asked there, at the prices stated and the rows as they stand, and the rows and the number take the leg at once. The statement then stands on the account as any does, and the shard is not held. Where the entry is answered wrong or its disputed point lapses, the script that ends it leaves the shard a note that the leg did not enter (a leaving at its entry, asking nothing). Nobody has a time to choose in |
| S3 (medium): prices by a row's place | a row emptied and taken by another market between stating and applying | gone with S1: the rows are those of the transaction that states |
| S4 (medium): a call that cannot empty | one account nobody steps keeps a row from emptying; with fees after the users nobody is paid to step; the steps' prices were not said | A call states a price a row, answered for as a draw's. A step under a call is no statement: one transaction in which the account's legs leave at the call's prices, over anything the account carries. A flat part of its fee is paid before the users. A call has a time: after it, what the legs nobody stepped would be owed at the call's prices is set aside at the same share, and the others are paid |
| S5 (medium): the arithmetic | a row's units and the number are sums with no count, and a sum beyond 64 bits could be neither applied nor ended; rounding; a row no committee prices | a row is bounded before a leg is added, and beyond the bound the gate does not hold; rounding against the owner at the upper level and for the shard at the lower; a leg is counted by one quote where it enters and where it leaves; a price of a call that nobody answers leaves the call standing |

The reviewer would build the entry otherwise: one transaction with the two signatures, the shard and the
committee's citations, which asks the gate at the price and time of the entry and holds no account. It asks the
committee at every entry and carries a citation a row (some 5 kB each). Stating with the shard gives what that
gives but the wait (an entry is final a dispute period after it is stated), with a citation only where somebody
disputes: it is the form taken. The other is kept in mind for a user who pays for no wait.

What this makes of a covered account: one margin (its user's coins), legs whose entries stay, and three numbers a
statement computes over them (the net gain, the worth, what the legs that stay have lost). Its scripts are not a
position's with a longer moving part any more: they are written for it.

**Order of the scripts** (the reviewer's, taken):

1. The shard's arithmetic alone: rows with the number, the equity, the two levels, the bounds, the rounding.
   Review: script against model on random books.
2. The notes of a leaving and a deposit, and the guard of a note not applied. Review: the books are the model's
   under any order of notes.
3. The covered account with one margin, the two tests, a leaving of one leg or of all, the step. Review:
   accounts of several legs.
4. The entry stated with the shard.
5. The call, the steps under it, its end.
6. What goes.

Before 3: the model with accounts of more than one leg.

### Built so far (26 November 2026; at the engine only)

**Stage 1, the reserve's arithmetic** (`KpfResAnswerWithdraw`, `KpfResOpen`; `reserve.rs`; `tests/thin_withdraw.rs`). A
reserve's moving part carries, where a position has its two counter margins, what its legs were entered at and whether it is
called. The end of a withdrawal counts the equity (what it holds, and what its net units are worth, less that number)
against the upper level (the maintenance rate of the net's worth and the rate on the gross of the gross's, each
the tolerance more); a withdrawal is of coins the reserve holds and is not made while it is called. Run: a reserve that
lost withdraws no sompi of the 100 KAS it holds; the most is right and a sompi more wrong, at two prices; no more than
its coins; nothing while called; and on 60 random reserves the script takes the model's verdict.

**Review 45** of it (at the engine; 360 random withdraws, each as the arithmetic written out says):

| Finding | What it is | Now |
|---|---|---|
| F68 (high while stage 1 stands without what writes the number) | nothing writes what the legs were entered at until an entry is stated with the reserve: a reserve with legs of the old entry has that number at nothing, and its equity counts the whole worth of its long rows as gain. A reserve of 50 KAS with a user short 10 units was withdrawn empty | open until stage 4 and the old entry's removal; the box at the head of 6a stands |
| F69 (medium) | a row nobody prices is equity at whatever price its owner states: the price's dispute lapsed with both bonds back | a point of a withdrawal that nobody answers costs the stater its bond, as a point of an entry does (`KpfStmtDisputePoint`) |
| F70 (low) | a reserve was opened with the bytes the engine reads as nothing in place of nothing; whoever read the numbers and wrote them again had another hash | `KpfResOpen` holds the bytes |
| F71 (low) | the model said wrong where the script computes an equity that does not fit and gives no verdict | the model gives none there |

To do with the call (stage 5): a short row's worth is rounded down, which is for the owner by less than a sompi
a row at the upper level.

**Stage 2, the ledger notes of a close** (`KpfResApplyLeft`, 4,503 bytes; `KpfResVoidWithdrawByNote`; `tests/thin_withdraw.rs`). One ledger
note for legs that closed, one leg or all a position has (the chain of the legs, the user's key, what the reserve is asked):
applied, each leg is taken out of its row and out of what the legs were entered at, and what is asked is paid as
far as the reserve holds; what it does not hold goes on as an IOU. Nothing is paid by it while the reserve
is called. A withdrawal is ended by either ledger note where it landed before the withdrawal and is not applied. Run: six
legs of three users in three markets booked by hand, three ledger notes applied in each of their six orders, the ledger as it
began and the reserve holding what it paid less; more asked than is held; the rest paid; a called reserve; five
things that are not applied. The script is large for what it does (a loop of six legs): to be made smaller.

**Review 46** of stage 2 and of the fixes of review 45 (at the engine): no finding. F69, F70 and F71 are closed
(a withdrawal over a row nobody prices is ended by the dispute of that price, at its stater's cost; the three openings
with bytes that read as nothing are refused; the model and the script part on none of 360 random withdraws). On 240
random notes over reserves of one to eight booked legs the engine takes exactly what the script's arithmetic gives,
and the model agrees on all; 41 changed transactions of one note and of an IOU are refused. The three
shapes of a note (a leg's or a deposit's, legs that left, the rest) differ in their third push and their length:
none is read as another. One thing is asked of stage 3: **a note that legs left is written only for legs that are
in the reserve's rows** (a note of legs in no row would end every withdrawal and could never be applied). It holds by
there being no leg in a reserve-backed position that the books do not have (stage 4), and until then by nothing writing
such a position but a test.

**The third model** (`tests/research_solvency_positions.rs`; numbers only): positions of up to six legs in two
markets, with the two tests, a close of one leg or of all, and the partial liquidation. Six owners (one that only withdraws; the
two of the second model; a straddle, which is review 44's case; a spread across the two markets by an owner who
knows the next tick; a position that enters a second leg on what its first gained), ticks of 0.5 %, 2 % and
4.5 %, 1,000 paths each: no user is unpaid, and **no act on a position (an entry, a withdrawal, a close) makes what
the reserve is good for fall**, to the sompi (what it is good for: its coins, less what it owes and what its
positions gained, and what the positions that lost can pay, each no more than its coins). With one test the
straddle's owner takes 47 KAS a path out of a reserve of 500 by acts alone, and in review 44's case a user is short
39 KAS. What the second test costs users: a leg of theirs that gained was refused closing alone up to 437 times in
1,000 paths (they then close with all their legs).

**Stage 3, the reserve-backed position's own statements** (`KpfBackedAnswerRow`, 2,060 bytes; `KpfBackedAnswerWithdrawClose`, 2,700; `backed.rs`;
kinds 7 to 9 in `KpfStmtState`, `KpfStmtDisputePoint` and `KpfStmtAnswerPrice`; the last five tests of `tests/thin_withdraw.rs`).

| Kind | Who | Right when (m: the user's coins; at the prices stated) | Makes |
|---|---|---|---|
| 7, a withdrawal | the user | the coins that stay are at the maintenance and the tolerance of what all legs are worth, and at what the legs that lost have lost, and at a ledger note's least | the position, the amount less; the amount to the user |
| 8, one leg closes; it gained | the user | the coins are at the same of the legs that stay | the position without it; the ledger note: its gain beyond the band (twice the tolerance of its worth) |
| 8, one leg closes; it lost | the user | the coins pay what it lost, a ledger note's least staying | the position without it, the loss less; the ledger note, which holds the loss |
| 8, every leg closes | the user | always | what the position held to the user, less what the net lost (as far as the coins go, a ledger note's least staying); the ledger note: the net beyond the band, or what was paid |
| 9, a liquidation naming a leg | anyone | the coins and the net are below the maintenance less the tolerance of what all are worth. The leg lost and the coins pay its loss and its fee: it closes. Else every leg closes (it lost and they do not pay; or no leg lost). Naming a leg that gained while another lost is wrong | as a close, and the fee to whoever stated it |

What is stated is two numbers (the amount: a withdrawal's, or a liquidation's fee; the leg that closes, -1 for all), the chain
of the leg that closes alone, and a trace of a row a leg (112 bytes, as a position's, with other sums: the net
gain, what all are worth, what the legs that stay are worth and have lost, what the legs that close gained). A
dispute names a row (`KpfBackedAnswerRow`), a price (`KpfStmtAnswerPrice`, as it is) or the end (`KpfBackedAnswerWithdrawClose`); a point nobody
answers costs the stater its bond.

**Changed against the form above, and why.** There is no deposit beside the ledger note of a close: **the ledger note that
legs closed asks below zero where the position pays, and holds those coins** (`KpfResApplyLeft` adds them to what the reserve
holds). With two ledger notes there was an order in which the coins were in and the leg still in the ledger, its loss
counted twice; with one there is none. And a ledger note's carrier is not the user's: whoever applies the statement puts
it in, and whoever applies the ledger note has it.

Run at the engine: a withdrawal to the sompi (a sompi more, and another key, are answered wrong); the five closes
above, each ledger note applied to a reserve and the ledger compared; the lie the second test is for (a leg that gained
closes alone from coins that do not hold the other) answered wrong; the liquidation in its three outcomes; five rows that
are not the rule's; a price within and beyond the tolerance; a lapse; and 57 random statements on positions of one
to four legs, each answered right, and wrong with a sompi more. Sizes: a statement on a position of two legs is a
transaction of 2,952 bytes, its applying 2,602; the applying of a ledger note 6,545 (`KpfResApplyLeft` is 4,532: too large).

Not yet: nothing enters a reserve-backed position in this form but a test (stage 4), so F68 and the requirement of
review 46 stand; a statement is not yet stated over another (review 42's M1: a liquidation over a statement that is
none); kinds 2 to 4 still serve a reserve-backed position of the old form (they go at stage 6).

**Review 47** of stage 3 (at the engine) and of the paper below. The two scripts take their model's verdict on
180 statements and 180 rows, sums at the 64-bit ends among them, and every note a statement of the rule's writes
on a position of up to six legs is applied. Over 21,829 statements on 10,000 positions no withdrawal and no leaving
makes what the reserve is good for fall. Found, and what was done:

| Finding | What it is | Now |
|---|---|---|
| F72 (high) | a note of more than six legs was applied by nothing: the legs stayed in the books for good, and the note ended every withdrawal | **a note is applied a leg at a time**, the last of its chain first; with its last leg what it asks is settled. Of any number of legs. `KpfResApplyLeft` is 2,278 bytes (it was 4,532) |
| F73 (medium) | a step that took one leg took its fee before what the legs that stayed had lost | one leg only where the coins pay what it lost, its fee, and what the legs that stay have lost; else every leg, the loss first |
| F75 (medium) | a note's least stays with the user, and no test counted it | every test counts the user's coins less a note's least |
| F74 (medium) | one sompi of side B's makes every statement of kinds 7 to 9 wrong | with what a reserve-backed position refuses (section 14) |
| F68, a second path | a leg of the old entry that leaves the new way takes out of the number an entry that was never in it | the old entry goes with the new one's coming (section 14) |

The paper of stage 4 below stands corrected by section 14 (P1: a mark where a position has an ask is read by
nothing, and every script took the marked position; P2: nothing bounded the time a leg is in the books and has not
entered; P3: a point beyond the trace is answered right by the row's script; P5: the wait before a leg that did
not enter is taken out is needed by nothing).

### Stage 4 on paper: an entry stated with the reserve (26 November 2026; nothing built; superseded by section 14)

**The transaction that states an entry** (one script, `KpfBackedOpenLeg`) spends the position and its reserve, with the
user's and the reserve's holder's signatures. What is stated: the coins the user adds; the leg, whole; the row of
the reserve it takes; a price for each of the reserve's four rows; and the position's trace with the leg as its last
row. The script computes, there:

- the leg is a futures leg within its bounds, its entry the price of its own row and of the reserve's row it takes;
- the reserve's row is its market's (or no market's, and no other row is its market's); the row takes the leg's
  units and the number takes its units times its entry, each within a bound;
- the gate: the reserve is not called, and its equity at the four prices stated, with the leg, is at least the
  upper level.

It writes the reserve with the leg in its ledger, and the statement, on the position **marked**: the position with
the leg at the end of its chain, the coins added, and a mark in its moving part (where a position has a counter margin)
that says the last leg has not entered. Nothing that exists is shown a marked position and takes it: it carries
no withdrawal, no close, no liquidation.

| The statement then | By | The position | The reserve's ledger |
|---|---|---|---|
| is applied after its dispute period | `KpfStmtApply`, as it is | the position with the leg, unmarked (what the statement's outputs say) | as they are |
| is answered wrong, lapses, or is void | the scripts that end a statement, as they are | the marked position (what the statement was stated on) | still have the leg |
| ... and is undone | `KpfBackedCancelLeg`, by anyone | the position without the leg, unmarked, the coins added staying | a ledger note that the leg did not enter: applied (no sooner than a dispute period of the reserve after it is written), it takes the leg out at its entry and pays nothing |

So no script that ends a statement is changed, and none needs the reserve.

**What is disputed** of an entry, a point at a time: the rows of the position's trace and their prices (as a
reserve-backed position's are); its end (the user's coins with what is added, and what its legs gained or lost, are at
the maintenance and the tolerance of what all legs with the new one are worth; the outputs are the position with
the leg, unmarked); and the four prices stated for the reserve's rows (as a withdrawal's are: a row no committee prices
is its staters' to show). The gate itself is not disputed: it was computed.

**A leg that is in the ledger and may yet not have entered** is the price of asking the gate when the entry is
stated. The reserve's holder signs every entry, so it chooses what is pending. What it could do with one of its
own:

| It could | Held by |
|---|---|
| withdraw against what a pending leg lost, then have the entry ended: the loss was never owed | **a withdrawal is ended by an entry that is not applied**: by showing, under the reserve, a statement of an entry that stands, a marked position, or a ledger note that a leg did not enter (whenever it landed; it cannot be applied before a dispute period of the reserve has passed, so that it outlives any withdrawal stated before it). Whoever withdraws does so when no entry of its reserve is pending |
| let users in on what a pending leg lost (the gate counts it), and end the entry after | not held by a script: the reserve is then below its upper level, and a call is due below its lower. A user reads the reserve and what is pending on it before it signs |
| hold a position of its own under an entry it disputes again and again, so that it is not liquidated | not held yet (review 42's M1: a liquidation is stated over a statement); with stage 5 |
| gain by ending the entry of a leg that gained | nothing: a leg that did not enter is owed nothing, and its position lost nothing |

**Scripts of stage 4**: `KpfBackedOpenLeg`; the end of an entry (`KpfBackedAnswerOpenLeg`), its rows by `KpfBackedAnswerRow` and their
prices by `KpfStmtAnswerPrice` (kind 6 of the new form is another kind, 10, so that nothing of the old entry reads
it); the reserve's four prices by a script made of `KpfResAnswerPrice`; `KpfBackedCancelLeg`; the ledger note that a leg did not
enter and its applying; the three ways an entry not applied ends a withdrawal. Then the opening of a reserve-backed position
with no leg, and `KpfTLegAdd` and the old entry go (stage 6), which closes F68 and gives review 46 what it asked.

## 14. The rest of the form, whole, on paper (26 November 2026; third writing, after reviews 48 and 49; nothing of it built)

**State, 2 December 2026** (this heading's words are of its day): built (14.10). (`THREAT_MODEL-WHOLE.md` 5.4)

What is built and reviewed: the reserve's arithmetic, the ledger note that legs closed, a reserve-backed position's
withdrawal, close and liquidation (section 13, stages 1 to 3; committed). What follows is everything else, as one design,
to be reviewed as one before any of it is written: its parts lean on one another.

**Review 48** verified the fixes of review 47 at the engine (F72, F73, F75 closed; the whole workspace passes:
1,268 tests) and attacked the first writing of this section. Found at the engine, F76: a note applied a leg at a
time shows, between two legs, an equity that is neither the one before nor the one after (a long and a short of
1,000 units from 10, the price at 15: 2,000 KAS before and after, 7,000 between), and a gate or a call would
read it. Found on paper, fourteen things; the five that were high, and what this writing does with them:

| Found | What it is | Here |
|---|---|---|
| Q1 | "one right answer makes it final": a stater disputes a right point of its own at once, answers it, and no watcher can any more name a price and leave the showing to the stater. A price no committee answers goes through (F69 undone) | 14.1: no finality by an answer; a bound by a last time to dispute |
| Q4 | an entry both signed is an option for whoever planted a point: the user cannot check the reserve's four prices; the owner disputes one when the leg gained | 14.3: no price of the reserve's is said at an entry (review 49's cut); a price nobody answers ends an entry at nobody's cost; each tool signs only well within the tolerance, on either side. What is left is said there |
| Q7 | a step stated over a statement ended it, right or not: a wrong step cancelled a right leaving for a bond | 14.2: no step over a statement; a position says a time before which its user states nothing again |
| Q8 | a call's price that nobody answers left the call standing, and every position was liquidated at it | 14.6: a call's prices are the caller's to show |
| Q9 | a position of more than six legs under a call was liquidated by nobody, and only its user ended the call | 14.2: six legs a position, counted |

**Review 49** read the second writing: nine of its thirteen findings closed as written, the others in substance,
and fourteen new things (R1 to R14), four of them not to be gone past (R3, R5: who pays where an entry lapses or
lands late; R6: `KpfBackedOpen` asks nothing of the places the count and the time are kept in, run at the engine;
R7: the time written left nothing free). It can be finished, the review says, and is not yet for strangers. It
would cut one thing more, and this writing does: **nobody disputes the reserve's prices at an entry, and no gate
is computed there.** With the two signers choosing the prices, a gate computed on them held nothing; disputed, it
cost a script, a second bond, three ways out and a lapse of its own, and bounded a leg that should not have been
let in to a statement's life, which a call does as well. What holds a reserve to its requirement is the withdrawal (the
upper level) and the call (the lower), each at prices that are disputed. What a user has at its entry is what it
reads of the reserve before it signs.

**A form considered and measured, and not taken.** A statement that says only its prices, anybody correcting a
price with the committee's, and the rule computed once, when it is applied (no trace, no point of a row or of
an end): it would end the planted point and let the band be small. A script that computes a reserve-backed position's
three kinds over legs shown whole is 3,539 bytes at two legs, 4,739 at four, 5,939 at six (600 bytes a leg);
an operation would be some 10 kB where it is 5.5 kB today. Not taken. Nor an entry made final when it is
stated, by the committee's prices shown with it: a citation is 4.4 kB a price, and the gate reads up to four
rows; it waits for a committee (or miners) that attests many prices at once.

### 14.1 The life of a statement

Today a point answered right lets the statement stand again, and it can be disputed again without end. For
every statement answered a point at a time (kinds 2 to 11):

1. **A point is disputed only by a dispute that lands by the statement's time, its max delay and one dispute
   period** (`t0 + late + window`). A script cannot hold a transaction to "no later than": the answer and the
   lapse read when the dispute landed, and one that landed later is dismissed by anyone, at its disputer's cost.
2. **A right answer is taken at once, from anyone.** Of the disputer's bond a quarter is the stater's, a
   quarter whoever answered's, and half stays in the script's copy (a stater that answers its own other key's
   dispute loses half a bond a round: review 49, R1). Whoever answered may name the next point in the same
   transaction, with a bond of its own.
3. A statement answered right stands again, as today, and keeps its max delay (it is written beside the mark
   that it stands again: the last time to dispute is counted from it). It is applied once it stood a dispute
   period, or at once after the last time to dispute.
4. A point nobody answers within a dispute period lapses as today: for kinds 5 and up at the stater's cost
   (its prices are the stater's to show).

So a statement lives no longer than its max delay and two dispute periods from its time. A stater that
disputes points of its own to keep others out pays for every round, and whoever answers it may put the point
it wants looked at in the same transaction. Outside the scripts: a price the committee signed for one is had
by anyone at once (a citation only the stater holds would keep a watcher from answering).

### 14.2 A reserve-backed position

- It is opened with no leg, its user's coins, nothing of a second party's (side B's margin is refused at the
  opening and after: F74), no leg counted and no time (the opening holds the bytes of both places: review 49,
  R6).
- **Six legs at most.** The moving part counts them, where a position has its first counter margin: an entry counts one
  more and refuses a seventh; a leg that closes alone, one less.
- A position of no leg takes a withdrawal (stated with no row) and an entry. The close of its only leg leaves it
  with no leg; the close of every leg (-1) ends it and pays its user; `KpfBackedCloseEmpty` ends a position of no leg.
- **The position's time.** A withdrawal, a close and an entry write, in the position they leave (where a position has
  its second counter margin), a time before which its user states nothing again: its own time and **twice** the longest
  a statement lives (the max delay and two dispute periods, twice: review 49, R7). A statement of the user's
  stated before the time the position says has a wrong end. A liquidation is held to no such time: between two
  statements of its user's a position is free for a liquidation for at least as long as it was held (review 42's M1). A statement that is ended writes no time: stating again at once costs a bond each
  time.
- **A ledger note is applied whole** (F76): `KpfResApplyLeft` for a ledger note of one leg (the common one: 2.3 kB), a second script
  for two to six. No state of the ledger between two legs.
- From the transaction in which the new entry exists, **nothing of the old form takes a reserve-backed position**:
  kinds 2 to 4 and their answers, `KpfTEnter` and `KpfTStepEnter`, `KpfTLegAdd`, `KpfTLegOut`, `KpfTLegMove`;
  `KpfTNoteApply` for the ledger notes of a leg and of what is owed (a deposit stays). A position no reserve backs keeps
  all of it. This closes F68.

### 14.3 An entry (kind 10)

**Stated** by `KpfBackedOpenLeg`, in a transaction that spends the position (under no statement, at or after its
time) and its reserve (not called), signed by the reserve's holder, who is the position's second key, and by the
user. **The owner signs first; the user signs last and lands it**: a statement that lands late is its user's
doing, and costs the user its bond as any late statement does (review 49, R5). What is said: the coins the user
adds; the reserve's row the leg takes; the leg, whole; and the position's trace with the leg as its last row.

Computed there, not disputed after: the leg is a futures leg within its bounds, **of the reserve's committee**
(the reserve's id is the hash of its opening, of its committee, and of the terms and periods of its positions: the
opening is shown; review 51, F80); the row is its market's (or no market's, and no other row is its market's);
the row and the number take the leg, within bounds; the position has fewer than six legs. No price of the reserve's
is said and no gate is computed (the head of this section). **It writes the reserve's time** (14.5): the later of
what the reserve says and the entry's time, its max delay and two dispute periods.

Written: the reserve, with the leg in its ledger; and the statement, on the position **marked**: the leg at the end
of its chain, the coins added, one leg more counted, its moving part a push longer (180 bytes: every script that
takes a position asks for 171 or 138 and refuses it; review 48 ran that).

**Disputed**, a point at a time, as a reserve-backed position's statements are: a row of the trace (`KpfBackedAnswerRow`; the last
row is of the leg said, at its entry), a row's price (`KpfStmtAnswerPrice`; the last row's is the leg's own), the end
(`KpfBackedAnswerOpenLeg`: the user's coins with what is added, less a ledger note's least, and what all legs gained or lost, are
at the maintenance and the tolerance of what all with the new leg are worth; the outputs are the position with
the leg, unmarked, with its time). A point answered wrong ends the entry at the user's cost: the trace is the
user's, and the owner's tool reads it before it signs. **A price nobody answers ends the entry at nobody's
cost** (both bonds back): an entry is two parties' trade, and with a committee that answers, whoever wants the
entry to stand answers and has its part of the disputer's bond.

**Applied** by `KpfStmtApply` as it is. **Ended** by the scripts that end a statement as they are: the
marked position again. **Undone** then by `KpfBackedCancelLeg`, by anyone, for the terms' least fee of a keeper out of
the position's coins: the position without the leg, unmarked, one leg fewer, the coins added staying; and the ledger note
that the leg did not enter (a ledger note that a leg closed, asking nothing, of a kind of its own): applied, it takes the
leg out at its entry.

Each signer's tool signs only where every price of the trace, the leg's own first, is well within the tolerance
of what it sees, **on either side** (a price off in one's own favour is a point the other can have answered
wrong when it suits). What is left of review 48's Q4: while a committee does not answer, either signer ends any
entry by disputing a price, at no cost, when the leg went against it. Left for later, and what it would buy: a
price of the leg's own that is answered wrong corrected to the committee's (the position written with the leg at
that entry, a ledger note of the difference to the reserve's number) in place of ending the entry; with it the band
need not be twice the tolerance.

### 14.4 A leg that is in the books and has not entered

An entry is in the reserve's ledger from its statement and in the position from its application. Between the two the
ledger may be wrong by that leg, if the entry ends. It ends where it was stated wrong and answered so, where it
landed late, or where a price of it is answered by nobody.

| With such a leg | Held by |
|---|---|
| the owner withdraws on a requirement the leg sets off, or on what the leg lost, and has the entry ended | **no withdrawal is stated before an entry is applied or ended**: the entry wrote the reserve's time. And **a withdrawal is ended by an entry that ended and is not undone**: by showing, under the reserve, a marked position or a ledger note that a leg did not enter, whenever it landed. (A statement that stands is not shown: written again it would land again, late, and be ended at its user's cost: review 51, F82.) |
| a call is hidden: the leg sets its users' gains off in the ledger for as long as it is there (in numbers: a user long 1,000 units, the price up 2 % a tick for five ticks; the leg kept five ticks: no call, the user short 155 KAS; kept one tick, or the price up 0.9 % a tick: nothing) | 14.1: the entry is applied or ended within its max delay and two dispute periods; it is then undone, and its ledger note applied, by whoever watches (each is paid: the fee of 14.3, the ledger note's carrier). **The bound of the claim is on what a price moves in a max delay, two dispute periods and the time between two visits** |
| a call is stated on a loss the leg shows and that is not owed (a pending leg that gained), and stands when the leg is undone | not held: the call was right on the ledger. Its positions are closed at the call's prices and paid (review 49, R10) |
| its position is not liquidated | the same bound |
| either signer gains by having the entry end when the leg went against it | a wrong point is the user's cost; a price nobody answers is nobody's (14.3) |

If the bound does not come out as a number a market's terms can carry, the fallback is on paper (review 48):
**a pending leg counts against the reserve only** (in the row's gross and in two numbers a row of pending units,
not in the net or the number; a ledger note that it entered moves it in). It costs a ledger note more an entry and a wider
row.

### 14.5 A reserve is not held under statements

Entries and ledger notes spend and write the reserve in one transaction. A withdrawal holds it: so a withdrawal writes, in
the reserve it leaves (where a position has its expiry, which no script reads today), **a time before which no withdrawal is
stated again** (an entry writes that place too: 14.3) (its own time and twice the longest a statement lives: review 49, R7), and the end of a withdrawal
stated before the time the reserve says is wrong. Between two withdrawals the reserve is free for at least as long as it
was held: ledger notes are applied, a call is stated. A withdrawal
that is ended writes no time and costs its stater a bond: an owner whose other key disputes a price of its own
withdrawal that nobody answers, and lets it lapse, keeps its reserve under withdrawals at half a bond a dispute period (review
50). A call holds the reserve at a bond (14.6).

### 14.6 The call

**A call is a statement on the reserve** (kind 11, by anyone; `KpfStmtState` as it is): a price for each row, and
that at those prices, each moved the tolerance in the reserve's favour, the equity is below the lower level. Its
bond is the reserve's, and no more than a hundred times the terms' least fee of a keeper. Disputed: a row's price
(**the caller's to show**: a price nobody answers ends the call at the caller's cost) or the end. Applied, it
writes the reserve **called** (its time) and **the call**, an object of its own under the reserve's id (the
reserve's id, the call's time, the rows' names, the prices), and pays the caller its bond and the terms' least
fee of a keeper out of what the reserve holds.

**While a reserve is called** nothing enters and nothing is withdrawn. A ledger note that asks something is not paid: applied
(whole), what it asks is added to **what the reserve owes by claims** (a number, where a position has side B's
margin) and it goes on as a claim (the key, the amount); an IOU likewise. A ledger note that pays the
reserve is applied as always.

**A call close** is no statement: one transaction, by anyone, that is shown the call (spent and written
again as it is) and spends a position as it stands, or under a statement of kinds 7 to 9 that landed at or
after the call's time, standing or disputed (it is ended, its bonds back). A statement that landed before the
call's time stands: it is answered and applied as any, and the position is liquidated after. Every leg closes at
the call's price for its row. In this order: what the position lost, to the reserve, out of its coins as far as
they go, a ledger note's least staying; then the terms' least fee of a keeper to whoever liquidated, out of what is left
and, where that is short, out of the ledger note's least (every position with a leg holds one; a fee is no more than
it: no claim of a fee on the reserve, which positions of dust would take ahead of every user: review 49, R11); the
rest to the user. A position marked is first undone (`KpfBackedCancelLeg`); a statement of kind 10 that landed at or
after the call's time is ended by showing the call, and one that landed before it stands, as any statement
(R9); no entry is stated on a called reserve, so no position is marked again.

**Claims are paid at one share, once no row has a unit**: a claim of `a` is paid `a` times what the reserve holds
over what it owes by claims, both as they stand, rounded down (the two fall together). Every position has six
legs at most and is liquidated by anyone, so the rows empty without any user's leave.

**A call ends** where no row has a unit and nothing is owed by claims: the reserve is not called, and the call is
spent. (An owner that adds coins to a called reserve raises the share; it does not end the call.)

**Fixed where it was written as scripts** (26 November 2026; decided by reasoning back from the form above; each
held against the engine in 14.10 (c)):

- *What a call says* is a withdrawal's 40 bytes with nothing where the amount is, so that a row's price of either is
  answered by one script (`KpfResAnswerPrice`, told the kind).
- *Its bond* is the reserve's, no more than a hundred of the terms' least fee of a keeper, **and no less than a
  ledger note's least**: the reserve's bond is a rate of what it holds, and a reserve that holds nothing would be called by
  nobody.
- *The fee is paid whole or not at all*: where the reserve holds less than the fee the caller has its bond back
  and no fee (a part of a fee is no payable amount, and a statement that cannot be applied would hold the reserve).
- *The call's coins* are half of what the reserve's output holds beside what the reserve holds (0.5 KAS of its
  carrier), and return when the call ends: nothing of what users are owed is in them.
- *No ledger note that is not applied ends a call*, as one ends a withdrawal: an owner writes ledger notes at will (a close of a
  position of its own), and a call could then never be applied. The owner keeps its reserve's ledger notes applied; a
  reserve called because a ledger note that paid it was not applied is called.
- *"Of the call's time or after"* (review 54, F90): a statement is ended by a call close where the time it says is at
  or after the call's; or where it stands as it was stated and its output landed at or after it (the DAA score
  of the output a script spends). One that stands again, or is disputed, is an output no older than the answer
  or the dispute, and is held to the time it says: a statement of before the call stands whoever disputes it
  afterwards.
- *No band under a call*: every leg closes at the call's one price for its row, for every position alike, and
  what the positions gained is paid at one share.
- *A claim is the IOU*, and no kind of its own (review 54, F94): whatever a reserve does not pay of
  what a ledger note asks is counted in what it owes when the IOU is written, called or not, and uncounted
  as it is paid. A called reserve pays none in full and each at one share, in whatever order they are shown.
- *The share* of a claim of `a` is `a` times what the reserve holds over what it owes, rounded down, and no more
  than `a`. A script's numbers are of 64 bits, so above 3,000,000,000 sompi owed both are counted in a unit of a
  thousand, a million, ... sompi (what is owed rounded up, what is held down): a claim is paid at most 7 parts in
  ten million less than its exact share, never more, and what is left of that is the reserve's when the call ends.
- *What a block takes decides the payments of a call close.* An output weighs as the inverse of what it holds, and
  one under a covenant four times a plain one: the call and a ledger note, each at a ledger note's least, were four fifths of a
  block, and no call close fitted. So the call holds 0.5 KAS; a call close has **no output of the fee** (what the
  transaction leaves is the liquidator's, who funds it); **a payment of less than a ledger note's least is not asked**
  (it is the liquidator's: a position that cannot be liquidated would keep the rows from emptying, and every claim
  from being paid); and the bond of a statement the user itself stated is paid with the user's coins, in one
  output. A user whose position is left with less than 0.2 KAS after what it lost and the fee is paid nothing.
- *The ledger note's least of a call close is the position's own* (review 54, F93): the ledger note's least that stays in
  a position while it has a leg becomes the least of the ledger note the call close writes, so that the liquidator adds
  nothing and has the fee; whoever applies the ledger note, or pays what it asks, has that least. A user liquidated under
  a call is the poorer by the fee and by a ledger note's least (0.3 KAS with the terms in use), and has the least back where it
  applies its own ledger note and is paid its own share.
- *A call close ends a statement at nobody's cost but for bonds too small to pay* (review 54, F92): a bond of less
  than a ledger note's least is the liquidator's, as every such payment is.
- *A position's output that holds less than the position says* pays what it holds (review 54, F89): its legs
  leave the ledger all the same.

### 14.7 What rests on whoever watches, and what pays for it

| Whoever watches | Is paid |
|---|---|
| disputes a wrong statement within its period; answers a right point | half the bond lost |
| applies an entry that stands | nothing: its user and its owner each want it applied |
| undoes an entry that ended; applies a ledger note | a keeper's fee from the position; the ledger note's carrier |
| ends a withdrawal stated with an entry pending or a ledger note not applied | half the bond lost |
| states a call that is due; sends the call close of every position of a called reserve | a keeper's fee each |

Not paid for, and nobody's to enforce: that a user reads a reserve and what is pending on it before it signs
(nothing is computed of the reserve at an entry). A statement's prices are of a time up to the max delay before
it landed, which whoever states picks, and an entry is landed by its user: that is worth what a price moves in
a max delay, and the terms keep it short.

Rules of a tool, held by no script: whoever watches answers a price of an entry wrong with the committee's
price where it has one, and does not wait for the lapse (a lapse costs nobody: two who are one try a false entry
for nothing). The owner, who signs an entry first, spends in what it signs an output of its own, and spends it
elsewhere where the entry has not landed: its signature is else a leg the user can put into the ledger at any
time within the max delay.

Said plainly to a user, before any coin of a stranger's: the band (14.9); that a call closes every position of
its reserve at prices of the last max delay, and that a call can be right on the ledger by a leg that then does not
enter; that a committee that does not answer lets either party of an entry end it.

### 14.8 What goes, the order, and what is cut from the first form

Goes, once nothing reaches it: side B's margin in a reserve-backed position and what guarded it; the ledger notes of a leg
and of what is owed and their applying; `KpfTLegAdd`, `KpfTEnter`, `KpfTStepEnter`; kinds 2 to 4, options and
the move of a leg under a reserve; their commands.

Order of writing, each reviewed at the engine: (a) 14.1 (it rewrites the end of every answer once) and 14.2
with the two times, the opening and the second script of a ledger note; (b) 14.3, the first row of 14.4, and 14.5;
(c) 14.6; (d) what goes; then the commands, and what an Executor does for positions and reserves.

Cut from the first form: positions of more than six legs; a liquidation stated over a statement; claims paid before a
called reserve's rows are empty; a gate at an entry and the dispute of a reserve's prices there; a price that is
corrected in place of ending (14.3); an entry final when it is stated.

### 14.9 Not known, and for the owner of the design to decide

- **Sizes.** The transaction that states an entry carries the position's and the reserve's parts and two
  signatures: some 6 kB by what the parts weigh. The script of a ledger note of two to six legs is 4.5 kB.
- **The bound as a number** (review 49; arithmetic on a rate, the model's tick being a visit). With the
  tolerance (0.5 %) and the maintenance (5 %) in use the claim needs a price to move less than 4.5 % in a
  max delay, two dispute periods and a visit. In standard moves of a coin at 100 % a year, and at 300 % (a bad
  day): a dispute period of 5 s (the tests'): 50 and 17; of 20 s: 34 and 11; of 60 s: 22 and 7; of 300 s: 10
  and 3.4. Prices jump: six to eight standard moves of a bad day are wanted, which is **a dispute period of 45
  to 90 seconds with a max delay of 10**. At five minutes it fails about one bad day in ten, unless the
  maintenance is doubled.
- **The band** (review 48, Q14: no hole; a decision). Every leg that closes at a gain is paid the gain less
  twice the tolerance of what it is worth: a long of 1,000 KAS on 55 KAS of coins, up 2 %, has 9.8 of its 20;
  up 1 %, nothing; down 1 %, it pays 10. It is what keeps a reserve whole against prices stated the tolerance off
  where a leg entered and where it closes. It is a term of the reserve (the tolerance), and a smaller tolerance
  makes it smaller and makes an honest price wrong more often; the correction of 14.3, left for later, is what
  would let it be small without that.

### 14.10 Built of it (26 November 2026; at the engine only)

**(a) 14.1 and 14.2.** The life of a statement: the end of every answer pays a quarter of the disputer's bond to
the stater and a quarter to whoever answered, who is anyone; a statement that stands again keeps its max delay
beside its mark; `KpfStmtApply` applies at once a statement written at or after the last time to dispute;
`KpfStmtDisputePoint.lapse` takes only a dispute that landed by that time, and `KpfStmtDisputePoint.dismiss` dismisses one that
landed after (`KpfStmtDisputePoint` is 2,499 bytes; it was 1,487). The answerer does not name the next point in the same
transaction: a stater that answered its own key's dispute could then keep everybody out with no gap; as it is,
the statement stands undisputed between two rounds and anyone's dispute may land.

A reserve-backed position: `KpfBackedOpen` holds the count of legs and the time to nothing; `KpfBackedAnswerWithdrawClose` (3,145 bytes) holds a
withdrawal and a close to the position's time and writes the next one (its own time and twice the max delay and two
dispute periods), counts a leg less where one closes alone, takes a withdrawal of a position of no leg, and leaves a
position of no leg where its only leg closes alone. A ledger note is applied whole: `KpfResApplyLeft` (one leg; 2,069 bytes)
and `KpfResApplyLeftMany` (two to six; 3,767). Not yet: side B's margin refused, and the other refusals of 14.2 (with
the entry, in (b)).

**Review 50** of (a), at the engine: it does what is said above; the scripts take their model's verdict on 180
ends, 180 rows and 240 notes; the whole workspace passes (1,275 tests). Found: F77 (medium), a right answer's two
quarters fit in no transaction where the bond is under 0.2 KAS (two outputs of less than 0.05 KAS): **a quarter
each only where a quarter is 0.05 KAS or more; else half to the stater in one output, as before**. F79 (medium),
a max delay of the mark or more made a statement applied at once with no dispute: **no statement is stated on an
object with such a max delay**. F78 (low), `KpfTHand` reads the position's time as a least margin (with what a
reserve-backed position refuses). And a dispute is not made of a statement written at or after the last time to dispute.

**(b) 14.3, the first row of 14.4, and 14.5** (the last four tests of `tests/thin_withdraw.rs`).

| Script | Bytes | What |
|---|---|---|
| `KpfBackedOpenLeg` | 2,130 | an entry is stated: the position and its reserve are spent; the reserve is written with the leg in its ledger, and the statement on the position marked |
| `KpfBackedAnswerOpenLeg` | 1,664 | the end of an entry |
| `KpfBackedAnswerRow`, `KpfStmtAnswerPrice`, `KpfStmtDisputePoint` | 2,239; 1,698; 2,582 | take kind 10 (the last row of an entry is of the leg said, at its entry; a marked position's moving part; a price of an entry that nobody answers costs nobody) |
| `KpfBackedCancelLeg` | 770 | an entry that ended is undone: the position without the leg, and the ledger note that the leg did not enter |
| `KpfResApplyLeft` | 2,104 | takes that ledger note (kind 8, asking nothing) |
| `KpfResVoidWithdrawByOpenLeg` | 1,370 | a withdrawal is ended by an entry that is not applied: its statement, standing or disputed; a marked position; the ledger note |
| `KpfResAnswerWithdraw` | 3,162 | a withdrawal is stated at or after the time its reserve says, and writes the next |

Sizes of the transactions: an entry stated, 4,590 bytes; applied, 2,514; undone, 2,168; its ledger note applied, 4,002.

Run: an entry into a position of no leg, stated, applied, and each kind of point answered right and wrong; a
price nobody answers (the marked position, both bonds back); the entry undone and its ledger note applied (the ledger as
it was); what the stating refuses (a seventh leg, before the position's time, a count below nothing, a called
reserve, a row of another market, a second row for a market, a leg that is none); a user that does not stand
(answered wrong); a second leg entering on what the first gained; a withdrawal ended by each of the four forms of an
entry that is not applied, disputed or not; a withdrawal's time written, and a withdrawal before it answered wrong.

What a reserve-backed position refuses of the old form (14.2) came with the removal of that form, before the call:
(d) below.

**The library is at what one transaction writes.** Its genesis writes every copy of every script in one
transaction, and a block takes 500,000 grams of storage mass: an output of 10 KAS weighs 4,000, so 125 of them.
With 63 scripts, two copies at 10 KAS (126 outputs) weigh 504,002 and are refused, and one copy at 5 KAS as
well; the tests that made such libraries now give a copy 11 and 6 KAS. Twice as many coins a copy, or half as
many copies, is the price of every script added; the old form's scripts going will take some off.

**Review 51** of (b), at the engine: the end and the rows of an entry take their model's verdict on 200 random
statements; thirteen things the stating refuses; F77 and F79 closed. Found, and done:

| Finding | What it is | Now |
|---|---|---|
| F80 (high) | a leg of another committee entered a reserve's books: a row nobody but its maker prices (a call disputed at that row for ever; a withdrawal counted at a price its owner signs) | `KpfBackedOpenLeg` is shown the reserve's opening and holds the hash of it, of the leg's committee, and of the position's terms and periods to the reserve's id |
| F82 (high) | an entry shown to end a withdrawal was written again, landed again, and was late: whoever showed it ended it at its user's cost, and an owner did so on purpose for half a withdrawal's bond | a statement is not shown. **An entry writes the reserve's time**: no withdrawal is stated before it is settled or ended. `KpfResVoidWithdrawByOpenLeg` (1,138 bytes) takes a marked position or the note, which have no time |
| F81 (medium) | a marked position or a note of a leg that is in no row (a statement nobody disputed can write one) was cleared by nothing and ended every withdrawal | `KpfResVoidLeft` (1,612 bytes): a note of legs one of which is no leg of the books is spent by anyone, the reserve as it is. (Written into the two scripts that apply a note it added 1.4 kB to the one of several legs.) |
| F83 (low) | the undo of an entry on a small position fits no transaction (three small outputs) | closed later (review 55, below: the undo has no output of the fee, and the position and the note alone fit a block) |

`KpfBackedOpenLeg` is 2,282 bytes, an entry stated 4,775. The command that opens a reserve says no time (it wrote 864,000
where the withdrawal's time now stands).

**Review 52**, at the engine: F80, F82 and F81 are closed. `KpfResVoidLeft` on 170 random books spends a note
exactly where a leg of it is no leg of the books, and **no note that is applied is spent** (76 such notes,
whichever leg is named). The whole workspace passes (1,291 tests). Found: F84 (low), what a spent note held goes
to whoever spends it (a note that holds what a position paid is of the books when a right statement writes it;
it is spent only after a wrong note nobody disputed took its row's units): open, to be closed by the reserve
taking what such a note holds. Said of the reserve's time: the owner waits a max delay and two dispute periods
after every entry before it withdraws, whatever became of the entry; the time an entry writes stays; and the script
holds an entry's time to no clock, so whatever signs for the owner checks it (a time far ahead would keep the
reserve from withdrawing till then).

**(d) What went** (before (c), the call: nothing of the call rests on the old form, and every script that went
is a script the call need not be held against). The library has 57 scripts (it had 64): `KpfTLegAdd`,
`KpfTEnter`, `KpfTStepEnter`, `KpfTLegOut`, `KpfTLegMove`, `KpfTHand` and `KpfTNoteApply` are out, with their
builders, their model and their tests. What a reserve-backed position was by them, it is no more:

| Script | Now |
|---|---|
| `KpfStmtState` | kinds 2 to 4 are stated on a position whose moving part is 138 bytes: no reserve backs it |
| `KpfStmtDisputePoint` | kind 6 is no kind |
| `KpfBackedOpen` | the place of a second party's margin is the bytes of nothing |
| `KpfBackedDeposit` | side A alone adds |
| `KpfBackedCloseEmpty` | ends a position of no leg and nothing of a second party's; no deposit is written |
| `KpfResVoidWithdrawByNote` | takes a ledger note that legs closed and an IOU, and no other |
| `KpfResVoidLeft` | the reserve holds what the ledger note it spends held for it (review 52, F84) |

In the model: the ledger notes of a leg entered or closed, of a deposit and of what is owed are gone (`SNote`), with the
entry of kind 6; a withdrawal, a close or a liquidation of kinds 2 to 4 on a reserve-backed position is no statement the model
makes or takes for right. What is kept of an object (`posobj.rs`): 22 is a ledger note that legs closed (its legs whole),
25 an IOU; a statement of kinds 7 to 9 on a reserve-backed position is kept and read back, and its outcome
is the position and the ledger note its end makes. The commands: `acct-leg` and `acct-out` are gone; `position open` takes
no `--b-margin`; `position deposit` is the user's; `reserve apply-note` applies a ledger note whole by the script of its
number of legs, or pays an IOU; `position withdraw`, `leg close` and `position liquidate` refuse a reserve-backed
position. **The commands of the new form (an entry, a withdrawal, a close, a liquidation, the undoing of an entry) are not
written**: they come after the call, with what an Executor does.

Gone with it: an option under a reserve (a row of a reserve is of futures legs: `Reserve::book_of`), and a leg that
closes at once by two signatures. Both are of a position no reserve backs still.

**Review 53** of (d), at the engine: F74, F78 and F68 are closed by the removal (fourteen transactions that would
give a reserve-backed position something of a second party's are refused; no script that stays reads a reserve-backed position's
count and time as coins; a leg is in the rows and in the basis by one transaction and out of both by one), and
F84 is fixed. The removal opened nothing that was found: kinds 2 to 4 are taken on 138 bytes and refused on 171,
kind 6 is stated and disputed nowhere, the scripts of a withdrawal and of a note refuse every object of the old notes'
form, and the scripts of a reserve-backed position refuse a position of 138 bytes. The whole workspace passes (1,251
tests; it was 1,291 with the old form's). Sizes: `KpfStmtState` 1,417 bytes, `KpfStmtDisputePoint` 2,588, `KpfBackedOpen` 672,
`KpfBackedDeposit` 516, `KpfBackedCloseEmpty` 682, `KpfResVoidWithdrawByNote` 1,159, `KpfResVoidLeft` 1,719.

| Finding | What it is | Now |
|---|---|---|
| F86 (medium) | a note that says it holds what a position paid is taken at its word: the three scripts that spend a note write the reserve holding that much more and never read what the note holds. A right statement writes a note that holds it; a wrong one nobody disputed writes one that holds a note's least and says anything, and whoever clears it pays the difference into the reserve, or (a number too large) nothing clears it, and it ends every withdrawal. F81 again, for a note that asks below zero | closed (reviews 53 and 54, below: the three scripts that spend a note give the reserve what the note holds above its least, and no more than it says) |
| F85 (low) | what went is still written in five scripts that stay, behind conditions nothing reaches (`KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`, `KpfStmtAnswerRow`, `KpfStmtAnswerPrice`, `KpfBackedCloseEmpty`) | taken out later (below, with F98 and F96: `KpfStmtAnswerRow` 2,693 bytes from 3,589) |
| F83 (low) | the undo of an entry on a small position fits no transaction | closed later (review 55, below) |

Said, and no finding: `KpfBackedCloseEmpty` takes either party's signature alone, so the reserve holder ends a user's
account of no leg at will; the coins go to the user.

**(c) 14.6, the call** (26 November 2026; at the engine). The library has 61 scripts. New:

| Script | What it does |
|---|---|
| `KpfResAnswerCall` | the answer of the end of a call (kind 11): the equity, each price moved the tolerance in the reserve's favour, is below the lower level; the outputs are the reserve called, the call, the fee |
| `KpfResCallClose` | a call close: every leg of a position closes at the call's price; the position as it stands, or under a statement of kinds 7 to 9 (standing or disputed) that landed at or after the call's time |
| `KpfResCallPay` | `pay`: a claim is paid its share once no row has a unit; `end`: the call ends where nothing is owed |
| `KpfResCallVoidOpenLeg` | an entry (kind 10) that landed at or after the call's time is ended by showing the call |

Changed: `KpfStmtState` states kind 11 on a reserve, with the call's bond; `KpfStmtDisputePoint` disputes it (a point nobody
answers costs the caller); `KpfResAnswerPrice` answers a row's price of a withdrawal or of a call; `KpfResApplyLeft` and
`KpfResApplyLeftMany`, on a called reserve, pay nothing and write a claim (and count it), and an IOU shown to
a called reserve goes on as a claim. A reserve has one number more (what it owes by claims, where a position has
side B's margin), nothing while it is not called.

Sizes of the transactions: a call stated, 2,913 bytes; applied, 2,736; its end answered, 5,402; a row's price
answered (one citation), 8,226. A call close, 5,234 to 5,350. A ledger note applied to a called reserve (a claim written),
4,229. A claim paid, 3,454. The call ended, 3,347. An entry ended by the call, 2,628. (A call close is large: it is
what happens to a position when its reserve fails, and not what a user does.)

Run (`tests/thin_withdraw.rs`): a reserve at 11 against 10 called, applied, and the reserve at 10.5 not; twelve calls
that are not the rule's answered wrong (a called reserve, a sompi more than the fee, no fee, another reserve in the
outputs, prices other than those stated, a market with no price); a reserve that holds less than the fee called
for no fee at a bond of a ledger note's least; a call's price answered wrong and right by the committee's, and a point
nobody answers at the caller's cost; 80 random reserves and prices where the script takes the model's verdict and
no other (31 right, 49 wrong). Under a call, whole: three positions liquidated (a leg that gained; one that lost
more than its position had; one under a withdrawal stated after the call, standing and disputed; a statement that
landed before the call's time not ended); their ledger notes applied (two claims, and what the third held to the
reserve); no claim paid while a row has a unit, and no call ended while a claim is owed; the two claims paid at
one share (24.7 KAS against 45 owed), the last having all that was left; the call ended and the reserve not
called. On 60 random positions and calls the call close is the model's, and a ledger note that asks a sompi more or less, a
user paid a sompi less, a ledger note holding a sompi less, are refused. An entry that landed after the call ended by
it, disputed or not; one that landed before, not.

**Review 53's F86 is closed** before it: the three scripts that spend a note give the reserve what the note's
output holds above a note's least, and no more than the note says; seven notes that say more or less than they
hold, of a leg in the books and of none, are cleared at nobody's cost (`KpfResApplyLeft`, `KpfResApplyLeftMany`,
`KpfResVoidLeft`). F85 (what went, still written behind conditions nothing reaches) is left for the pass that
follows the call.

Not built of 14.6: the commands; what an Executor does (to call, to close at the call, to apply, to pay). Not decided by a
script and resting on whoever watches (14.7): that a call that is wrong is disputed. **A call nobody disputed
is the rule for every position of the reserve**: its prices are what every leg closes at.

**Review 54** of (c), at the engine. F86 is closed (60 notes that say more or less than they hold, each cleared
at no cost to whoever clears it). The call's arithmetic is its model's wherever it was pressed: the end of a
call on 344 calls (the edges: a price at its limit moved up, a price of a sompi moved down to nothing, a gross
with no net, the largest numbers, a maintenance below the tolerance), a step on 140 random positions in the three
forms, a claim's share on 765 cases at the edges of the units (no claim above its exact share; over 300 random
sets of claims in random orders, never more paid than held). No way was found to be paid twice, or to lose what
a called reserve owes or that it is called. The whole workspace passes (1,277 tests). Sizes: `KpfResAnswerCall` 3,622
bytes, `KpfResCallClose` 3,173, `KpfResCallPay` 1,562, `KpfResCallVoidOpenLeg` 1,013; `KpfStmtState` 1,508, `KpfResAnswerPrice`
1,772, `KpfResApplyLeft` 2,239, `KpfResApplyLeftMany` 3,846, `KpfResVoidLeft` 1,747. Every transaction of a call at the smallest
positions and claims is taken by a block (the heaviest, a claim of a sompi topped up to an amount that is paid:
414,346 grams of 500,000).

What it found is of whether a call reaches its end, not of its sums:

| Finding | What it is |
|---|---|
| F87 (medium) | a note whose chain nobody opens (seven legs; 32 bytes that are no chain) ends every withdrawal and is cleared by nothing: `KpfResVoidWithdrawByNote` reads the chain and opens none |
| F88 (medium) | an owner keeps its reserve from being called, and from every note, by statements of its own: a withdrawal that is not the rule's, disputed and answered wrong by its second key, gives the reserve back to the sompi for half a bond, and the bond is a rate of what the reserve holds (0.01 KAS on a reserve of 1 KAS) |
| F89 (medium) | a position whose output holds less than it must pay is liquidated by nothing, its leg stays in the row, and no claim of that reserve is ever paid |
| F95 (medium) | under a call a user leaves at a later price by a statement of its own, where nobody steps over it within its period; and nobody is paid to (F93) |
| F90 (low) | a statement that landed before the call's time and is disputed after it is liquidated over: the script reads the time of the object it spends |
| F91 (low) | two sums of the model overflow where the scripts do not (a note that says the largest number; a keeper's fee beyond anything), and a reserve of such a fee is called by nobody |
| F92 (low) | a bond under a note's least goes to whoever steps, where the paper said a step costs nobody a bond |
| F93 (low) | a step leaves whoever makes it 0.11 KAS the poorer where the user is paid: it adds the note's least, which whoever applies the note has |
| F94 (low) | a claim paid before an IOU is shown is paid at a share that does not count the note |
| F83 (low, open since review 51) | the undo of an entry on a small position fits no transaction: it now stands on the way to every claim of a called reserve |

**After review 54** (26 November 2026; at the engine, my tests; the reviewer's are round 55):

| Finding | Closed by |
|---|---|
| F87 | what ends a withdrawal is opened: `KpfResVoidWithdrawByNote` is shown the legs of a note that legs left (one to six) and holds their chain to the note; `KpfResVoidWithdrawByOpenLeg` is shown the leg of a note that a leg did not enter, and of a marked position its terms, the chain before its last leg and that leg. An object nobody opens ends no withdrawal |
| F88 | in part: a statement on a reserve (a withdrawal, a call) has a bond of a note's least at the least, whatever the reserve holds. A round of a withdrawal that is not the rule's, answered wrong by the owner's other key, costs half of that and three fees (0.13 KAS) and holds the reserve for the blocks of three transactions: an hour of it costs some thousands of KAS, on a reserve of any size. Not closed: that a caller's statement lands between two rounds is a race in the mempool, which no script decides |
| F89 | a step pays no more than the position's output holds, and its note says so |
| F90 | the rule of time above |
| F91 | the model's sums saturate as the scripts refuse; the cap of a call's bond is taken only where it is a number, so that terms of a fee beyond anything leave a reserve that is called |
| F92 | the paper says it (above) |
| F93 | the note's least of a step is the position's own: whoever steps has the fee less what the transaction costs (0.09 KAS where the position has it) and adds nothing |
| F94 | one IOU, counted when it is written |
| F95 | not by a script: a leaving stated after the call is ended by a step within its period, and a step is now paid. That somebody steps rests on whoever watches (14.7) |
| F83 | the undo of an entry has no output of the fee (the position holds it less; what the transaction leaves is whoever undoes it's): the position and the note alone fit a block at the smallest position an entry leaves |

F85 stays: the pass that withdraws what nothing reaches follows the commands.

**Review 55**, at the engine: F87, F89, F90, F91, F93, F94 and F83 are closed (what ends a withdrawal is opened, and
fifteen objects nobody opens end none; a position that says 1,000 KAS is liquidated whatever its output holds, from
a sompi up; the rule of time on 24 cases of the two scripts; whoever steps adds nothing and has 0.0873 KAS where
the position has the fee; two IOUs paid 32.07 and 12.83 KAS in either order; the undo of an entry
taken from a note's least upward, 403,764 grams of a block's 500,000). A step on 180 random positions in the three
forms, with outputs that hold the coins, more, half, or a sompi: model, arithmetic written out and engine agree.
The whole workspace passes (1,282 tests). Sizes: `KpfResVoidWithdrawByNote` 1,393 bytes, `KpfResVoidWithdrawByOpenLeg` 1,181, `KpfStmtState`
1,543, `KpfResCallClose` 3,239, `KpfResCallVoidOpenLeg` 1,051, `KpfResApplyLeft` 2,197, `KpfResApplyLeftMany` 3,825, `KpfBackedCancelLeg` 719.

| Finding | What it is |
|---|---|
| F98 (medium) | a sompi added in every block keeps a position or a reserve from every other transaction: `KpfBackedDeposit` asks no age, and each addition costs a fee and no bond (0.0067 KAS, a twentieth of F88's round). Under a call one such user keeps a row from emptying and every claim unpaid |
| F96 (medium) | an IOU that was never counted ends every withdrawal and is paid by nothing: F94's closing turned a theft into a lock |
| F97 (low) | what the rule of time leaves of F95: a statement of a block before the call's time, landed a max delay after and disputed at once by its user's other key, is not liquidated, and once answered stands again |
| F99 (low) | the undo of an entry costs whoever makes it the note's least, which it has back only by applying the note too |
| F88 | closed in part as said: a round costs 0.129 KAS on a reserve of 1 or 10 KAS, 5.03 on 1,000, 500 on 100,000; and F98 is cheaper |
| F95 | open by decision |

**Review 55 on section 15** (on paper): nothing of a third party's moves by a hand-over alone, and no way was
found round a position's time, the second test or a statement's bond. What it found is in 15.5.

**After review 55** (26 November 2026; at the engine, my tests; the reviewer's are round 56):

| Finding | Closed by |
|---|---|
| F98 | what a party does at will and for no bond asks that the object's output has stood a max delay: an addition (`KpfBackedDeposit`, on a position and on a reserve), and so a hand-over and a join (15). Between two such there is a max delay in which anybody else's transaction lands |
| F88, the rest of it | a withdrawal is stated on a reserve that has stood a max delay (`KpfStmtState`, kind 5): between two statements of its owner's a call lands. A call asks no age |
| F96 | an IOU ends a withdrawal only where the reserve owes that much (`KpfResVoidWithdrawByNote`); and one of more than its reserve owes, which was never counted, is spent by `KpfResApplyLeft.rest` for nothing, called or not. It is paid by nothing and locks nothing |
| F85 | what went with the old form is out of the five scripts that stay: the old entry's branches (kind 6) of `KpfStmtAnswerRow` and `KpfStmtAnswerPrice`; the reserve-backed position's of `KpfStmtAnswerWithdraw` and `KpfStmtAnswerClose`, which take a position of 138 bytes alone; the deposit note of `KpfBackedCloseEmpty` |
| F97, F99 | left (low): a statement of a block before the call that its user's other key disputes at once; the undo of an entry, whose maker has the note's least back by applying the note |

## 15. In and out with no wait: a position changes hands (26 November 2026; reviewed on paper, then built at the engine: 15.5, 15.6)

Section 14 is the form that is safe whoever the reserve's holder is. What it costs a user is time: a leg enters by
a statement, and the position takes no other change until the statement is applied (a max delay and a dispute
period: 45 to 90 seconds by 14.9); a leg closes by a statement, and its user is paid after the same. An exchange
answers in a second. This section is how the same form answers in a second, without a price read by any script
and without anything new that a third party must trust.

**Why a statement waits, and when nothing needs to.** A statement waits because its price is said and not read:
the wait is the time anyone has to show the committee's. A price matters to a third party only where the
reserve's ledger changes: a leg enters it (its entry is what the reserve is held to) or closes (what it gained
is asked of the reserve). **Where the ledger does not change no price is needed, and nothing waits.** Two things
leave the ledger as it is:

1. **The user's side of a position is handed to another key.** The legs stay, at their entries; the coins stay.
   What the two agree to pay each other for it is theirs alone, in plain coins, in the same transaction.
2. **Two positions of one user under one reserve become one.** The legs of both, the coins of both.

With the two, a statement is what a reserve holder (or anyone who makes a market) does ahead of time, and a user
never waits for one:

| A user wants | What happens, in one transaction |
|---|---|
| in, when somebody is leaving | the leaver's position is handed to it; it pays the leaver what the two agreed |
| in, with nobody leaving | a position the reserve holder entered before (its stock: positions of one leg, long and short, of round sizes) is handed to it |
| one position for all it holds | the position it was handed is joined to its own |
| out, when somebody is entering | its position is handed to whoever enters |
| out, with nobody entering | the reserve holder takes the position for what it quotes (and leaves the ledger by a statement, in its own time) |
| less, or the other way | its position is handed over and another is handed to it, in the one transaction: both or neither |

This is the goal's second row ("a side is handed over without the party that stays; a reserve holder takes the
user's side at once") in the form of section 14, and what was asked for on 22 November: a close and an open
joined in one transaction, a statement of a price the way out when nobody is there.

### 15.1 A hand-over (`KpfBackedHandOver`)

Spends a reserve-backed position that carries no statement and no mark, by the signatures of its user and of whoever
takes it, once its output has stood a max delay; writes it again with the taker's key where the user's was.
Nothing else of it changes: its legs, their entries, its coins, its count, its time, its reserve. The reserve is not
shown.

- *Who is paid* is not the script's: the taker's coin and the leaver's payment are in the same transaction,
  which both sign or neither.
- *The taker signs* (review 55, N11): what it is handed can lose no more than the coins in it, but a position
  handed to a key nobody has would keep its legs in the ledger for good.
- *It waits a max delay after the last thing done at will* (N1; 15.10): a hand-over is made at will and for no
  bond, and one made in every block would keep the position from a liquidation and from a call close. The position says
  the time before which nothing is done on it at will; "in the same second" is "a max delay after the last
  addition or hand-over".
- *Who signs last has an option on the other* (N5): a hand-over says no time, and a script cannot hold "no later
  than". The taker signs first and the position's side lands it; the tool of whoever signed first moves its coin
  where the other has not landed it within a number of blocks.
- *Nothing of a third party's moves.* The reserve is owed by the position what it was owed, out of the same coins;
  what the legs gain is asked of the reserve by a later statement as before, for the key that then holds the
  position.
- *The time before which the user states nothing* (its side cooldown) stays as it is: a hand-over is no way round it.

What whoever takes a position checks, and no script does: that the position is the registry's (its object's id);
what its legs gained at the price it believes; and **what its reserve is good for** (N2): not what it holds
against its requirement, but what it would pay if every position under it closed now, with every statement, ledger note
and entry that is pending. (A reserve whose stock is a long and a short of the same size reads net nothing and an
equity above its level, while the short has lost what the long is owed: the position that lost pays no more than
its coins.) The tool computes it over every position of the reserve. No script can, and a taker that does not look
is a user of that reserve like any.

### 15.2 Two positions joined (`KpfBackedMerge`)

Spends two reserve-backed positions of one user's key under one reserve, neither carrying a statement or a mark and the
same in everything but their legs, coins, count and time (N8), by that key's signature; writes one: the legs of
the first then the legs of the second (six at most), the coins of both, the later of each of their two times.
**The reserve is shown, and written again as it is: it is not called** (N3). Every object has stood a max delay (a
join is in no hurry: 15.10).

- *Why the reserve is shown.* Under a call a gain is paid at a share and a loss in full. A position that lost,
  bought after the call and joined to one that gained, would set the one off against the other at par, out of
  what the other users are owed (a gain of 100 and a loss of 80, others owed 200, 100 held: apart the user nets
  -20 and the others have 120; joined it nets +9.1 and they have 90.9). A reserve that carries a statement, a withdrawal
  or a call, is another object: nothing is joined from the moment a call is stated. What it costs: a join waits
  its turn on the reserve, and on a reserve that changes in every block it waits for a quiet max delay.
- *The reserve is not the worse for it but by the band* (N4). A gain of one's legs stands against a loss of the
  other's, and what is left of a loss is paid out of the coins of both. But a gain within its band, which was
  paid nothing apart, is set off against a loss: the reserve receives less by at most twice the tolerance of what
  the legs whose gain is set off are worth. It is what one position that entered the same legs already has, and
  it is meant.
- *The other way (one position made two) is not here.* Legs and coins divided as their user likes leave the legs
  that lost in a position of no coins: that needs a price (a statement), or it is a hand-over of the whole.

### 15.3 What it asks of a reserve holder, and what is not solved

- **Stock.** The positions it hands out were entered by statements of its own, with its own coins in them, and
  are counted in its reserve's gross (1.75 % of them, 14.9) though a long and a short of its stock are no risk to
  anybody: a stock of S each way keeps 15.5 % of S idle, 4.5 of it the gross's (review 55). (An owner's own
  position counted at no gross is not the way down: it is the owner as its own counterparty again, and a
  hand-over would have to move the ledger. N6.) And every entry of its stock writes the reserve's time: it withdraws
  only after it pauses.
- **Sizes.** A position is handed over whole. A user that wants 37 units takes positions of 20, 10, 5 and 2 and
  joins them: four legs of its six. *Legs of one market and one way made one leg* (the sum of the sizes, and an
  entry that leaves what the legs were entered at as it is) would take the count back to one. It is possible
  without the reserve (N7): the sizes summed, the entry rounded against the user, the ledger's number off by under a
  sompi a unit, and written as nothing where the last unit of a row closes. Not built: with the commands.
- **A user that is handed a position and wants out in the same second** hands it on: nothing waits. A user
  whose position carries a statement of its own (it chose the slow way out) waits for it.
- **Orders.** An offer of a position (a price for it, signed by its user) and an offer to take one are what
  Executors match. In the first form the two parties sign one transaction on one machine, or one signs a part
  and the other the rest, as an entry is signed today. An order as an object comes with the commands.
- **What a taker is not protected from by a script:** a position of a reserve that is about to be called. A call
  closes every position at the call's price and pays what was gained at one share. The tool shows the reserve's
  equity against its level; a taker that does not look is a user of that reserve like any.

### 15.4 What this leaves of section 14

Everything. A statement is how legs come into being and cease (the reserve holder's work, and a user's way out
when nobody takes its position), how a user withdraws coins, how a position that lost is liquidated, how a reserve is
called. Section 15 is how positions that exist find their users.

### 15.5 Review 55, on paper, and what was decided

| | What it found | Decided |
|---|---|---|
| N1 (high) | a hand-over or a join lands the account again at will: no bond, no time. A user below its maintenance hands its account between two of its keys in every block, and a step never finds it | each asks that the output has stood a lateness, as an addition does (F98) |
| N2 (high) | what a taker must check is what the shard is good for, over every account and everything pending | the paper says it (15.1); the tool computes it; no script can |
| N3 (medium) | a join under a call sets a loss off at par against a claim paid at a share | a join is shown the shard, which is not called (15.2) |
| N4 (medium) | "never worse" is wrong by the band | the sentence is corrected; the difference is meant |
| N5 (medium) | whoever signs first gives the other an option | the taker signs first; the first signer's tool moves its coin after a number of blocks |
| N6 (medium) | an owner's own account counted at no gross is the owner as its own counterparty | struck |
| N7 (low) | legs of one market made one is possible without the shard | with the commands |
| N8 (low) | a join must hold the two accounts equal in everything but coins, count and time | the script does |
| N9 (low) | where a wait comes back: a take; an account's time, inherited; a statement pending; a leaving when nobody quotes; a called shard; the stock running out; the owner's draw | said here: these are the waits that stay |
| N10 (low) | every hand-over spends a copy of its script, and a copy is used once a block: the copies cap the trades of a second | more copies in the library; not solved otherwise |
| N11 (low) | a hand-over to a key nobody has, or without leave | the taker signs |

Still missing for an exchange's feel (the reviewer's list, and true): a size that is not a sum of the stock's;
an order that waits; coins out with no statement; a price a user can hold the owner to; what a shard is good
for, seen in the time of a click; more trades a second than there are copies.

### 15.6 Built (26 November 2026; at the engine)

`KpfBackedHandOver` and `KpfBackedMerge`; the library has 63 scripts. A hand-over is 1,714 bytes (the position, the script, the
taker's coin; no reserve, no price); a join of two positions, 3,913, of four legs and two, 4,358. Run
(`tests/thin_withdraw.rs`): a position handed over for 3 KAS paid in the same transaction; five ways of writing the
position otherwise refused, and the position holding a sompi less; the same transaction without the taker's key
not made; the taker states on the position and the leaver no more. Two positions joined (the legs in a row, the
coins of both, the later time, the reserve as it is); four ways of writing the one position otherwise refused, and
the reserve written otherwise; no join under a called reserve, of another user's position, of another reserve's, or of
more than six legs.

### 15.7 Review 56, at the engine

F98, F96 and the rest of F88 are closed for what was found, and F85 is out (`KpfTStepRow` 2,693 bytes from 3,589,
`KpfTStepLiq` 2,487, `KpfTStepEnd` 1,954, `KpfTStepPrice` 1,687, `KpfTAcctEnd` 505). Section 15 as built holds
what the paper says: a hand-over refuses 18 other transactions and a join 31, and no way through either was
found. A hand-over under a called shard is taken, and nothing is wrong with it: what changes hands is a claim,
and the call's step pays the key that holds the account. N3 on what is built: a join under a called shard is
refused; one made before the call is what the paper says is meant (the others' 200 KAS are paid 119.93 apart and
90.82 joined before). `KpfTPass` is 537 bytes and `KpfTJoinC` 1,550; a hand-over weighs 203,764 grams of a
block's 500,000 at the smallest account, the largest join 103,557. The whole workspace passes (1,290 tests).

| Finding | What it is |
|---|---|
| F101 (medium) | a shard spent in every lateness is neither added to nor drawn, and a third party can spend it: the age F98 asks is of the shard's output, and a note, an entry or a join makes it young. Two keys that are not the owner's open two accounts under the shard's id and join them, alone; an owner that has the coins cannot add them while its users leave, which is when a call comes |
| F100 (medium) | an account and a shard are still landed again at will where no age is asked: a false step by the user's other key, disputed and answered wrong (0.129 KAS a round on an account of 20 KAS; 0.042 on one of 3, held a whole dispute period); the owner's entry on an account of both its keys (0.012 KAS); a note the owner made ahead (nothing) |
| F102 (low) | a wrong answer on a bond under 0.13 KAS is written by no builder: half of it is an output a block does not take |

### 15.8 After review 56 (26 November 2026; at the engine, my tests; the reviewer's are round 57)

**Where no age can be asked the bond is the price.** An age is asked of what a party does at will on an object
that nobody else spends without it: an addition to an account, a hand-over, a join, an entry. It is not asked
of a shard's addition or draw: anybody's note or join makes a shard's output young, and an owner must be able to
add while its users leave. What is left is priced:

| Finding | Closed by |
|---|---|
| F101 | a shard is added to at no age, a note's least or more at a time (`KpfTAddC`; an account's addition keeps the age). A draw is stated at no age, and its bond is a KAS at the least: a round of a draw that is not the rule's costs its owner half a KAS and three fees, on a shard of any size. A join asks that the accounts' second key is the shard's owner: two keys that are not the owner's no longer spend a shard by joining accounts that say its id |
| F100 | a covered account's statements (kinds 7 to 9) and an entry have a bond of a note's least at the least: a false step by the user's other key, disputed and answered wrong, costs 0.1 KAS and three fees a round on an account of any size. An entry asks that the account and the shard have stood a lateness: an owner's entries of its own no longer follow one another in every block (and a shard takes one entry a lateness: 15.3's stock is built at that pace). Not closed: a note the owner made ahead and applies when it likes, which is as many notes as it had legs leave |
| F102 | with the floors: half of a bond of a note's least is an amount a transaction pays. Left for an account no shard covers |

**The tests of the forms before the thin one are out of the default run** (the KOB evidence form, the oracle
form, the committee form's cross accounts: 78 files of 127). Each crate lists its tests and those are behind the
feature `legacy` (`cargo test -p kpf-tests --features legacy`); no file moved, and a test file that is added is
listed in its crate's `Cargo.toml` or it is not run. The default run is 596 tests in 60 targets (it was 1,290 in
138). The committee's own tests stay: every price of this form is the committee's.

### 15.9 Review 57, at the engine

F101, F100 and F102 are closed for what they named: a shard is added to at no age after anybody's note or join,
0.2 KAS at a time; a draw's bond is a KAS on shards of 1 to 100 KAS, and the owner's round of a draw that is not
the rule's costs 0.529 KAS (5.03 on a shard of 1,000); a join of accounts whose second key is not the shard's
owner is refused; the floors of kinds 7 to 9 and of an entry at the edge, and a false step's round at 0.1287 KAS
on accounts of 3 and 20 KAS; nothing honest breaks by a floor (a leaving on an account of 0.25 KAS is stated and
applied). The tests behind `legacy`: every file listed once, nothing of the thin form or of the committee behind
the feature, and nothing behind it the only cover of what the thin form uses. The default workspace: 600 tests in
60 targets, 210 seconds; with the features, 1,294 in 138, 851 seconds; none failed. Sizes: `KpfTAddC` 563 bytes,
`KpfTChange` 1,571, `KpfTJoinC` 1,565, `KpfTEnterS` 2,309.

What the age of an output does not hold (and 15.8 said it did):

| Finding | What it is |
|---|---|
| F103 (medium) | a shard that is spent in every lateness takes no entry and no join: both ask the shard's output age, and every note applied, addition, draw, call, entry and join makes it young. With two notes a lateness three entries in ten are taken; a third party's call that is not due, timed at the lateness, costs it 0.13 KAS a lateness of no entry |
| F104 (medium) | anyone keeps an account young for half a bond, and its user adds nothing to it: an addition asks the account's age, a false step by two keys that are not the account's lands it again at no age (0.1287 KAS a round). A key that wants a step's fee keeps the user from adding margin until the price is below its maintenance |

### 15.10 After review 57: a time written in the object (26 November 2026; at the engine, my tests; the reviewer's are round 58)

The age of an output is the wrong clock for what a party does at will: anybody makes an output young (a note
applied, a statement that is not the rule's and is answered wrong), and the party that must act in time then
cannot (15.8's premise, "an object that nobody else spends without it", held for none of its cases). The clock
is a time written in the object. A script has no "now", but an input that landed at or after a time shows that
it is that late; so:

- **A covered account says, where a position has its lease, the time before which nothing is done on it at will**
  (nothing at its opening). An addition and a hand-over show an input that landed at or after that time (a coin
  of whoever funds the transaction, or the account's own output), and write the time the account's output landed
  and a lateness. One who does such a thing in a row has two at most, then a lateness between two. Whoever lands
  the account again by a statement of its own moves no time: the user adds to its account as soon as the
  account is there (F104). What it asks of a wallet: a coin that landed after the account's last such change.
- **A shard takes an entry whose time is a lateness after the last**: what the entry writes as the shard's time
  (its own time, a lateness and two dispute periods) is a lateness or more after the time the shard says. No age
  is asked (F103): notes applied, additions and calls are nothing to an entry. An owner that states entries of
  its own in every block would have to say times ahead of the chain, and an entry's time is not ahead of the
  chain (15.12). After a draw is applied entries wait until the draw's time is a lateness behind.
- **A join keeps the age** of its three outputs: it spends the shard, is in no hurry, and a shard that changes in
  every lateness takes none (the rest of F103, left: a user holds its legs in two accounts meanwhile). The two
  accounts need not say the same time; the one has the later.
- A covered account is opened with no such time (`KpfTOpenC`), and the command says none.

### 15.11 Review 58, at the engine

F104 is closed: an addition and a hand-over show an input that landed at the account's time (a block older
refused by both scripts; an output that is in no block refused; somebody else's coin taken, since what is read is
when it landed, which nobody chooses), write the time (a block less or more refused), and after two in a row
wait; a third party's false step answered wrong costs it 0.1287 KAS and moves no time, and the user adds at once.
Nobody pushes an account's time more than a lateness ahead of the chain. F103 is closed for an entry: it is stated
at no age on a shard that just came out of a note, an addition or a call, a lateness after the last by its time
(0.99 entries a lateness whatever the notes); a join's wait is left, as 15.10 says. The default workspace: 601
tests, 169 seconds; with the features 1,295, 894 seconds; none failed. Sizes: `KpfTAddC` 618 bytes, `KpfTPass`
602, `KpfTJoinC` 1,625, `KpfTEnterS` 2,293, `KpfTOpenC` 684.

| Finding | What it is |
|---|---|
| F105 (medium) | a statement out of its time is ended by its own claimer's key, and the bond comes back: `KpfTChangeLate` gives the whole bond to the key the ender names, and nothing holds a statement's time to the chain. A step of next year on an account, a call or a draw of a time ahead, each stated and ended by one party, costs two fees (0.0144 KAS) and no bond: the floors of 15.8 are gone round. The owner's entries of times ahead (15.10) are this case: three in three blocks, and the shard refuses every entry for a lateness a block; one entry of the largest time closes a shard to entries and draws for good |
| F106 (low) | a taker is handed an account it cannot add to, or hand on, for up to a lateness: a hand-over writes when the account's output landed and a lateness. Whoever landed it last chooses that; a stock account whose entry was just applied does it with nobody meaning to. The taker's tool checks the time before it signs |

### 15.12 After review 58 (26 November 2026; at the engine, my tests; the reviewer's are round 59)

- **F105: a statement out of its time is ended for half its bond.** `KpfTChangeLate` pays whoever ends it half,
  and half stays in the script's copy (it paid the whole bond to the key the ender named, so a claimer that stated
  a time ahead and ended it by a key of its own had the object out of everybody's hands for two fees, whatever
  the floors of 15.8). A statement of a time that is not the chain's costs its claimer half its bond at the least:
  0.1 KAS on a covered account or a call, half a KAS on a draw.
- **F105: an entry's time is not ahead of the chain.** `KpfTEnterS` is shown an input that landed at or after the
  entry's time (a coin of whoever funds it, the shard or the account). So the time an entry writes on the shard
  is no further ahead than a lateness and two dispute periods, an owner's entries of its own are a lateness
  apart by the chain's clock, and no entry closes a shard for good.
- **F106** is said in 15.1's list of what a taker checks: the time the account will say (when its output landed,
  and a lateness) against the chain's, before it signs.

### 15.13 An order as an object: a position offered and taken (`KpfOfferPlace`; 28 November 2026; built at the engine and the command line, read by no reviewer yet)

**State, 2 December 2026** (this heading's words are of its day): read by T20. (`THREAT_MODEL-WHOLE.md` 5.4)

15.3 left the order as an object to the commands. A hand-over needs two signatures on one transaction: an offer
to take is a partly signed hand-over (step E5, the first part), which names the taker. An offer **anyone** may
take cannot be a signature: it is an object.

**The form.** The user of a position writes, beside the position, **the note of an offer**: the hash of the
note's tag (12), the reserve's id, the kind 24, **the hash of the position's state as the offer writes it**, the
user's key and a price. It is an output under the position's id, which only a script of the library writes.
Three entries of one script:

| Entry | Spends | By | Writes |
|---|---|---|---|
| `offer` | the position | its user's signature; an input that landed at or after the position's time (as a hand-over: it is made at will and for no bond) | the position again, its time a max delay after; the note |
| `take` | the position and the note of its state | the taker's signature (N11); an input that landed at or after the position's time | the position with the taker's key, its time a max delay after; the price and what the note held, to the user's key, in the last output |
| `off` | the note | the signature of the key it says | nothing under the id |

- **The position stays the position.** It is liquidated, called and stated on as any: an offer keeps it from nothing.
  Whatever changes it (a liquidation, a statement applied, an addition, a hand-over, another offer) changes its hash,
  and the note is of no position: `off` spends it. A statement that ends leaves the position as it was, and the
  offer stands again: it is the same position.
- **No price is read.** What the position is worth (its coins, what its legs gained at the price the taker
  believes, what its reserve is good for: 15.1, N2) is the taker's to judge, as at a hand-over. The user says a
  number.
- **No last day.** A script cannot hold "no later than" (15.1): an offer stands until it is taken or its position
  changes. A user that no longer means it changes the position (an addition of nothing is not one: it offers
  again at another price, or hands it to a key of its own) or spends the note; whichever lands first stands.
- **Taken at once.** An offer and a taking are made at will, as a hand-over is (15.10): each shows an input that
  landed at or after the position's time, and writes a max delay after the landing of the output it spends. A
  position that stood a max delay before it was offered is taken in the next block; no more than two things are
  done at will on a position within a max delay.
- **Both ways with one object.** A user that wants out offers its position; a reserve holder (or anyone) takes
  it. A reserve holder offers its stock, long and short, of round sizes; a user that wants in takes one. An
  offer to take (coins waiting for a position of a description) would need a script that reads the position's
  legs against the description: not built; a user that finds no offer asks for one (the first form).
- **Whole positions** (15.3): no part of an offer is taken.
- **A note is of a state, not of an output** (review T20, Y6): two positions of one user that are the same in
  everything (stock of round sizes, opened and offered alike) are one to a note, and the note of the one takes
  the other at its price. Whoever offers such positions gives them a sompi's difference in coins.
- **The price is paid at the position's place from the end** (the last output less four for each input before the
  position's: Y1), as every script of the family pays: one output is no two payments.
- **The reserve's holder** values each offered position at its own price and takes what is offered below it, to a limit
  it must be given (`--take-max`, as in the thin position family: no script holds a taker to anything). Built as
  one round over a folder of files (`offer sweep`): futures legs of one market, the best offer of the round,
  nothing under a reserve that is called or that a call is due on at its price. **Not built**: a loop that reads
  the offers from the chain. A note says the hash of its position's state and not the state: whoever offers gives
  the position's file with it, or a later form publishes the state in the offer's transaction.

**What a reviewer should try** (nobody has): a note of one position spent with another; a note of a position
that changed; the price paid to another key or short of what the note held; `take` in the block of `offer`; a
note written by another script under the id; an offer of a position that owes, or of a reserve.

### 15.14 A book: a bid as an object (`KpfTBid`; 28 November 2026; built at the engine and the command line, read by no reviewer)

**State, 2 December 2026** (this heading's words are of its day): read by T21. (`THREAT_MODEL-WHOLE.md` 5.4)

**What was asked** (28 November 2026): that an order feels as one on a perpetual's book: a price and a size, both
ways, resting or at once. What 15.13 gives is one side of it: a position for sale, whole. A user that wants in
takes one; a user that wants out posts one and waits for a taker. What is missing: **coins that wait for a
position** (a resting order to open, and the way out at once), **sizes** (15.15), and **the book itself** (15.16).

**The four things that rest**, and what each is on a book (a price is a price a unit; `e` the leg's entry, `c`
the position's coins, `u` its units, `P` what is paid for it):

| Rests | Who takes it, and has what | On the book | Its price a unit |
|---|---|---|---|
| an offered position of a long (15.13) | whoever pays `P`: has the long | an ask | `e + (P - c) / u` |
| an offered position of a short (15.13) | whoever pays `P`: has the short | a bid | `e - (P - c) / u` |
| a bid for longs (this section) | a user that hands its long over: is paid | a bid | the bid's price |
| a bid for shorts (this section) | a user that hands its short over: is paid | an ask | the bid's price |

**The object.** A bid stands under the registry's id (it is opened through an anchor, as a position is), holds its
coins, and says: the reserve's id; the bidder's key `K`; the template `T` (the hash of a position's terms, the
market of its leg, the leg's scale and its price's limit); the way of the leg it takes (long or short); **a price
a unit `p`**; the units it still takes, `left`; the most coins a unit a position may hold, `cmax`; and the least
a position must be worth a unit at `p`, `floor`. Its hash: the note's tag (12), the reserve's id, the kind 25, and
those fields.

| Entry | Spends | By | Writes |
|---|---|---|---|
| `open` | an anchor | whoever funds it (no signature: a bid in a key's name is that key's gain) | the anchor again; the bid |
| `fill` | a position and a bid | the position's user's signature; an input that landed at or after the position's time | the position with `K` where its user's key was, its time a max delay after; the bid again with `left` less the leg's units, holding what it held less `P`; `P` to the user's key at the position's place from the end |
| `off` | a bid | `K`'s signature | nothing under the id |

**What `fill` holds the position to** (nobody of the bidder's is there when it runs): it is a reserve-backed position as it
stands (no statement, no mark), of the reserve the bid says, under the id the bid stands under; it owes nothing and
is owed nothing; it has **one leg**, a futures leg of the bid's way, whose terms, market, scale and limit make
`T`; the leg's units are no more than `left`; its coins are no more than the units' worth at `cmax`.
**What is paid**: `P = c + g`, where `g` is what the leg gained at `p` (for a long the units' worth at `p` less at
`e`; for a short the other way), each worth rounded down as every script rounds it. `P`
is no less than the units' worth at `floor`, no less than a note's least, and no more than the bid holds above a
note's least.

- **The bidder does not sign a fill**: the bid is its leave (review 55, N11, asks that whoever takes a position
  signs: here it signed for every position of this description when it funded the bid, and `off` takes it back).
- **Why the coins are bounded** (`cmax`): `P` pays the position's coins one for one, and the bidder has them back
  only by a statement and its wait. A position of one unit and a thousand KAS would move the bid's coins into a
  position for nothing. A user that holds more withdraws it first.
- **Why a floor**: a position worth little at `p` is one a liquidation is about to be stated on; the bidder says the
  least margin it takes on.
- **One fill a transaction, one bid a position**: the position and the bid are the two inputs under the id
  (`OpCovInputCount == 2`), and each is written once. (A bid under no id, which a plain payment could make, was
  the first thought: two bids of one key would then each pay for one position handed over once.)
- **No part of a position** fills a bid (15.3); a bid is filled part by part, by positions.
- **What the bidder is not protected from by a script**: the reserve (15.1, N2: its bid names the reserve and no
  level of it; a tool that sees the reserve near its level spends its bids); a leg entered a moment ago (under a
  call what it gained is of the second class: 17.8c); a price that moved (`off`, or the bid is filled at `p`
  while the market is elsewhere: what a resting order is).
- **Nothing of a third party's moves**: as a hand-over. The ledger is as it was.

**What a reviewer should try**: a position of two legs, of an option, of a token leg, marked, under a statement,
owing, owed; of another reserve, another registry; a leg of another market with the same scale; `P` with a price
at the limit and units at the largest (the products); `left` passed below nothing; two fills of one bid in one
transaction, two bids for one position; `fill` with the bid at the position's place; an `open` that writes a bid
of a `left` or a price no `fill` can meet; a bid's coins taken by a `fill` that pays `P` to another key.

### 15.15 Sizes: legs of one market and one way made one (`KpfBackedNet`; built at the engine and the command line, read by no reviewer)

**State, 2 December 2026** (this heading's words are of its day): read by T21. (`THREAT_MODEL-WHOLE.md` 5.4)

A user that wants 37 units takes positions of 20, 10, 5 and 2 (offers of a reserve holder's stock) and joins them
(15.2): four legs of its six, and a bid takes positions of one leg. 15.3 (N7) said how the count goes back to one.

**The entry**, by the user's signature, at will (the position's time, as a hand-over): two legs of the position
that are the same in market, scale, limit and way (futures legs: long or short) become one: **the units summed;
the entry the price at which the sum is worth what the two were worth at theirs, rounded against the user** (up
for a long, down for a short); the leg's time the later of the two (the younger: under a call the whole is as
young as its youngest part). The coins, the other legs, the reserve: as they were. The reserve is not shown.

- **The reserve's ledger is off by the rounding.** A row counts units, and they are as they were. What the legs
  were entered at is one number of the reserve (`basis`), which is taken down by a leg's own number when it closes:
  the merged leg's is more than the two were by less than a sompi a unit (for a long; for a short, less). **The
  rounding is chosen so that the reserve's equity reads lower, never higher**: nobody withdraws by it. It is never
  taken back: a reserve's `basis` is a sum over legs, and no script asks that it is nothing where no leg is left
  (to be read at the engine before this is built: if one does, the last leg of a row does not close, and this
  section falls).
- **What it costs the user**: under a sompi a unit, once.
- **It is no way round a band or a time**: the leg's time is the younger; what a leg gained is as it was but for
  the rounding.

**Built** (`s602` to `s606`; 861 tests passed, none failed, two set aside): `KpfBackedNet` (1,791 bytes compiled;
the name `KpfTMerge` is a script of the thin position family's), `Position::merged`, `position_net`, `leg net`;
the library has 90 scripts (two copies in one genesis: 17 KAS a copy, 3,060 KAS). The script is told the merged
entry and holds it to the rounding: for a long the least price at which the sum is worth no less than the two
were, for a short the greatest at which it is worth no more; a sompi either way is refused. **Read at the engine
before it was built**: no script and no model asks that a reserve's `basis` is nothing where no leg is left. Run:
the reserve's rows count the same units, and side B's number of the one leg is lower than of the two by
under a sompi a unit, for a long and for a short.

**What a reviewer should try**: the rounding at the largest units and the limit price; legs of two ways, of two
scales, an option, a token leg; a merge that changes the count wrong; a merged leg under a call's young band; a
merge between a statement and its end; the reserve's `basis` after every leg of a row closed.

### 15.15a The goal's rows at the command line (28 November 2026; `s608` to `s614`; 864 tests passed, none failed, two set aside)

Asked by the user before the Executor's loop: every row of `docs/GOAL.md` at the command line. The engine had
them; these are commands, and nothing of a script changed.

| The goal's row | Commands | Run at the command line |
|---|---|---|
| A leg moves between positions | `position split` (kind 12), `position merge` | a leg of a position of two legs leaves for a position of its own |
| Gains are usable | `position mark` (kind 13); `reserve apply-note` applies a mark's ledger note | a long is entered anew near the price, its ledger note applied and paid |
| Spot as margin | `leg token-in`, `leg token-out`, `leg token-sold` (kinds 14, 15), `leg vault-pay`; a vault kept in a file (kind 39), token outputs written as token files | a hundred tokens enter at a discount of 20 %, leave by a statement, and their vault pays the vault note |
| What a position owes | `position pay-owed`; `reserve apply-note` applies its ledger note | not run at the command line |
| Under a call | `reserve call-close` on an entry's statement (`KpfResCallVoidOpenLeg`); `reserve apply-note --void K` (`KpfResVoidLeft`, `KpfResVoidLeftOption`) | an entry that was not applied is ended, undone, its ledger note applied, the position liquidated; the void is not run |

**Not at the command line**: a spot purchase and a deposit in one transaction (16.12 (g): the order book's fill
beside `KpfBackedDepositToken`; not run at the engine either); `leg token-sold` in a liquidation; the answer of a dated row of a
withdraw's or a call's trace (`KpfResAnswerRowOption`); an answer of a price (it reads a citation at a node: at testnet).

### 15.16 The book in the tool (no script; built at the command line, 29 November 2026; the loop's reading of a node not run)

**State, 2 December 2026** (this heading's words are of its day): run on a node from live run 19. (`THREAT_MODEL-WHOLE.md` 5.4)

- **`book`**: over a folder of files (the offers and the positions they are of, the bids) of one reserve and one
  market, the two sides by price a unit (15.14's table), with the units and what taking each asks of the user.
  It says of each row whether it is taken as it is (a position of the size) or needs sizes (15.15).
- **`buy` and `sell`** (units, a limit price): take the best rows of the other side up to the units (an offer
  taken; an own position handed to a bid), join and merge what was taken; what is left rests (an own position
  offered, or a bid opened). One transaction a row: a user's order of 37 units against rows of 20, 10, 5 and 2 is
  four takings, a join of four and three merges, each at once and none waiting on another's dispute period.
- **A reserve's holder** keeps both sides: stock entered ahead by statements (positions of round sizes, long and short,
  offered), and bids for what users hand back; and takes offers and fills bids that cross its own price
  (`offer sweep` today, one round over a folder, `--take-max` required).
- **Not solved**: the book is read from files. A note says the hash of a position's state and a bid says a
  template: a loop over the chain needs the states, which the files carry today (whoever offers gives the file).
  The form that publishes a state in its transaction is the next step after this.

**Built** (`s590` to `s596`): `KpfTBid` (2,503 bytes compiled; `open` is told what the bid holds, twice a note's
least at the least), `Bid`, `Position::filled`, `bid_place` / `bid_hit` / `bid_cancel`, the object in files (kind
38); the library has 89 scripts. At the engine (`a_bid_is_opened_filled_part_by_part_and_spent`): what each entry
refuses, output by output, and what a bid does not take. At the command line (`bid place`, `bid hit`, `bid cancel`,
`book`, `offer place --unit-price`; `a_book_of_an_offer_and_a_bid_at_the_command_line`): a bid for fifteen longs
at 12, an offer of a long of ten at 13 a unit, the book of the two, the user out at once into the bid for 45 KAS,
the bid going on with five units.

**What the user said after** (28 November 2026): a part of an order filled, outputs made one, and the other side
replaced without anyone's hand are the least a book needs, not what comes after: without them the depth is no
depth and what is left over fills the book. So, before testnet: **a part of a position taken or handed over**
(the position divided in the proportion of its units, its coins with them: no price is read, and nothing waits),
**legs made one** (15.15), `buy` and `sell`, and **the Executor's loop over the chain**. The order below is of
before that.

**A part of a position, built** (`s597` to `s600`; `KpfOfferTakePart.take`, `KpfBidHitPart.hit`; the scripts 3,181 and 4,051
bytes compiled; read by no reviewer). A position of **one futures leg** is divided where it is taken or handed
over: **whole units, fewer than all**; its coins in the units' proportion, rounded down (the part and the rest
each a note's least at the least); of an offer, the price in the same proportion, rounded up, and the rest stays
its user's, **offered for the rest** by a note of its own; of a bid, the part is paid for as a position of those
units and coins is. Three outputs under the id where there was one position: the part, the rest, the note or the
bid. **No price is read and the reserve is not shown**: a whole number of units is worth the same in two parts as
in one, to the sompi, at any price, so that the reserve's rows and what its legs were entered at are as they were
(run at the engine: the reserve with the two legs is the reserve with the one). Both parts are written with the
position's time moved, as a hand-over's. At the engine
(`a_part_of_a_position_is_taken_from_an_offer_and_handed_to_a_bid`): what each entry refuses, output by output.
At the command line: `offer take --units N`, `bid hit --units N`; the book's test takes three units of an
offered ten, hands five of the seven to the bid and then the last two.
**What a reviewer should try**: units not whole, all, none, more than left; the coins' and the price's rounding
at the largest sizes (the products); a part that leaves the rest below a note's least; the rest's note of a
price the rest is not offered at; the part written with the user's key, the rest with the taker's; a part of a
position of two legs, of an option; two parts of one position in one transaction.

**Built** (`s615` to `s618`; 864 tests passed, none failed, two set aside; no script changed):

- **`buy` and `sell`**: an order of units at a limit a unit against the book of a folder, one transaction an
  invocation. To open, the best offered position of the way is taken, whole or the part the order asks. To close
  (`--position`), the funder's own position of one leg is handed to the best bid of its way, whole or a part.
  What is left of the order is said; where nothing crosses, the command that would make it rest. Not: several
  rows in one invocation (each transaction spends the copy of a script the one before wrote), and the order
  resting by itself.
- **What a transaction publishes.** A transaction of a position's command carries in its payload the states of
  the objects it makes (`posobj::publish`: the word `KPFA1`, and each state as a file has it), unless
  `--no-publish`. **A state so read is a claim**: `chain_apply` writes the file of one only where an output of
  the transaction, under the registry's id (a vault under an id of its own), has the script of that state's
  hash and holds what the state says at the least. The files of what the transaction spends go to `spent/`. A
  reserve written with its tree as it was keeps the leaves of the file it spends; **the leaves of a tree that
  changed are not published**: an Executor's folder has them only from the files of whoever changed it.
- **`registry sync`** reads the positions' objects so, beside the positions'; **`registry read`** does it of one
  transaction's file, offline.
- **`executor run`**: the loop. Each round the folder is brought to the present (`registry sync`) and a round
  of `offer sweep` runs: the price from `--price-file` (which whoever runs the loop keeps written) or
  `--price`; `--take-max` required. Run offline: an offer's transaction read into an empty folder, the offer
  taken from it by a round, the taking read back (the two spent, the one written), and nothing left to take.
  **Not run**: the reading of a node (testnet). **Not in the loop**: bids filled, statements applied and ledger notes
  to the reserve (the keeper's part), more than one market, options.

**Review T21** (`docs/audit/REVIEW-T21-board.md`; 29 November 2026; one round, a reviewer of its own): the bid, a
part of a position, legs made one, the rule of an ended leg after T20's third round, and the command line's
money paths. Nothing high. T20's Y12 and Y13 are closed (its two tests turned round). What held, by test: a bid or
a position under another id; a part of a position whose size is no whole number of units (the books exact, the
rounding's directions, the outputs' order); the merge's rounding on 4,000 random pairs and at four places of six
legs; an ended leg's order over 240 cases by 6 orders, called and not; 20,000 payloads read without a fault.

| | Severity | What | Done (`s619` to `s622`; the reviewer has not read the fixes: its three tests of them are turned round by the author) |
|---|---|---|---|
| Z1 | Low | `KpfBidHit.hit` paid the coins a position's state says, whatever its output held | `fill` and `part` hold the position's input to its coins |
| Z2 | Medium (the tool) | `buy`/`sell --position` stopped at the best bid where it did not take the position: a bid of 0.4 KAS at a better price blocked the way out | the bid is passed over for the next |
| Z3 | Low | `open` writes bids no `fill` can meet (a price above the market's limit; numbers beyond what is counted) | `bid place` refuses them; the script is as it was (a bid is its funder's coins, which `off` returns) |
| Z4 | Low | the rule's "a lateness old" is counted from where the position's output landed: a position that landed before the day, with two legs that gained and a reserve short of coins, waits until it is landed again | **run** (T27, `t27_z4_...` of `auditT27_open.rs`): an addition to the position (`KpfBackedDeposit`) lands it again; a max delay after the day the two legs leave at the engine, in either order, for what the plain position gets and the 2 KAS added |
| Z5 | Medium (the tool) | `executor run` took "the one shard in the folder": another's reserve under the registry stopped every round | the loop is told its reserve (`--reserve`, required) and uses that reserve's file as the folder has it |
| Z6 | Low | `buy` to open bounded the price a unit and not what is paid for a position's coins | `--pay-max`; with none, no more coins than the units are worth at the limit |

**The order of building** (first said on 28 November 2026 as the basic orders first, every kind of
order after): 15.14 (script, model, builders, command line), 15.16's `book`, then `buy` and `sell` over positions
of one leg (a position is then a bundle of positions of round sizes: what one gains is no margin of another).
**After**: 15.15; a part of a position; orders with a condition (a stop, a limit that takes or dies); the loop
over the chain. One review of 15.14 as built, with what review T20 left unread.

### 15.17 The thin position family leaves the library (E6; 29 November 2026; the owner's word of that day)

Section 11 decided that the position is the one form. With the book (15.13 to 15.16) run on testnet-10 (live runs
19 to 22), the thin position family's scripts are **in no library**: `thin_artifacts::SCRIPTS` is the 64 of positions,
reserves, statements, notes and the library's own two; the 26 of the thin position family are `POSITIONS`. The family
is where the three before it are: a build with the feature `legacy` writes the 90 in its genesis as before, and
that family's tests are of that build (`cargo test -p kpf-protocol --features legacy`; the files
`thin_builders`, `thin_proof` and `auditT1_cli` whole, and 62 tests of `auditT1_builders`, `committee_cli` and
`auditT18_option_entry` one by one). Its sources and artifacts stay pinned and read by the audit of every entry
(`auditT1_tests`), in either build. Its source files are not moved yet (`thin.rs` holds types both families
use): that is the last phase's. (1 December 2026: the Rust of the three earlier families, which the folders
`src/legacy/` of the two crates held and the crate roots named again, is at the crate roots: the default build
uses every module of it but `sim`, which alone stays in `kpf-protocol/src/legacy/`, of the build with `legacy`.
A move of files: no test changed its answer in either build. The build with `legacy` was found with 55 tests
failing, and had been since the library grew past 64 scripts: 52 for their libraries (that build's 94 scripts in
two copies at 15 KAS a copy weigh 501,260 of a block's 500,000 of storage mass: 16 KAS a copy in that build's
tests), two for the path of the sources that moved to `contracts/legacy/positions/`, one that counted one of the
four outputs the signing spreads a change over. The tests' own numbers: no script and no builder changed. **The build
with `legacy` is frozen from 1 December 2026** (the founder's word: it is not to be used again): its tests
passed a last time with the book's scripts an operation each (1,675; the tag `legacy-frozen-2026-12-01`), and
are neither run nor corrected for what changes after. Its sources stay.) The 26 `.sil` sources moved on 30 November 2026, to `contracts/legacy/positions/`;
their artifacts stay in `contracts/artifacts/`.

What follows of it:

- **A library is another library.** One of 90 scripts is refused by the default build's `library check` (an output
  under a library's id that is not one of its scripts takes every object of it): testnet runs from here are of
  a new genesis. For its genesis to fit a block, one copy of each script asks 6 KAS a copy
  (9 with the 90), two ask 12 (17): `lib_copy_least`.
- **Review T18's W1 and review T20's Y11 are closed**: the fifteen scripts that paid a key at the last output
  less two a place are in no library with the scripts that pay at less four.
- At the command line a command of that family says so (`script_of` refuses a script that is in no library),
  and `legacy exec-run` names `executor run`.

**What a position does in its place.** By hand, every row has a command; two rows are another rule, not a
missing one.

| The thin position family | The position family |
|---|---|
| A position opened by its two parties; orders placed, matched, cancelled, expired (`KpfTOpen`, `KpfTPlace`, `KpfTMatch`, `KpfTCancel`) | `position open`, `leg open` (the other side is the reserve: nobody to find). The book: `offer place`, `bid place`, `offer take`, `bid hit`, `offer cancel`, `bid cancel`, `book`, `buy`, `sell`, whole or a part |
| Margin added (`KpfTAdd`) | `position deposit`; withdrawn, `position withdraw` |
| What the two sign together (`KpfTBoth`) | an offer taken or a bid filled, at once; a hand-over (`position hand-over`) |
| A close declared, settled, ended as late, disputed, proved (`KpfTClose`, `KpfTSettle`, `KpfTLate`, `KpfTDispute`, `KpfTProve`) | `leg close`, and the statement's own life: `statement apply`, `statement void`, `statement dispute`, `statement lapse`, `statement answer` |
| A liquidation declared, settled, disputed, proved (`KpfTLiq`, `KpfTLiqSettle`, `KpfTLiqDispute`, `KpfTLiqProve`) | `position liquidate`: a liquidation, a leg at a time, a statement as any other |
| A liquidation cured (`KpfTCure`) | **another rule**: no script of its own. Coins are added (`position deposit`) before a liquidation is stated; a partial liquidation takes one leg and leaves the rest |
| The "no price" claim (`KpfTExit`, `KpfTExitEnd`, `KpfTExitRefute`) | **another rule**: no script of its own. The ways out that read no price are the hand-over and the book; a statement nobody disputes is applied, and a disputed point no committee answers lapses (14.1) |
| Two positions made one (`KpfTMerge`) | `leg net` (two legs of a market and a way), `position merge` (two positions) |
| A user leaves two positions that cancel (`KpfTNovate`); who leaves is replaced by who enters (`KpfTReplace`) | the position changes hands whole or in part: `offer take`, `bid hit` |
| Two legs: joined, turned, folded, one sold (`KpfTJoin`, `KpfTTurn`, `KpfTFold`, `KpfTLeave`) | a position has up to six legs: `leg open`, `position split`, `position merge`, `position hand-over` |
| `legacy exec-run --do`: match, take, novate, merge, late, lapse, settle, expire, sweep, dispute, watch, answer | `executor run --jobs`: take, void, apply, dispute, lapse, dismiss, notes, expire, liquidate, match (below). By hand still: `fees sweep`, `statement answer`; a bid is filled by its seller, and a merge is its user's |

**The Executor of positions keeps house** (`executor run --jobs LIST`, of take, void, apply, dispute, lapse, dismiss, notes, liquidate, or
`all`; `take` alone where none is said, as before (the reserve's holder's own act); `--acts N` transactions a round, 4). Each is the command
anyone runs by hand, with the Executor's coins, over the folder the round read from the chain, for the positions
of the reserve `--reserve`: a statement that landed outside its max delay is voided; one that stood its dispute period
is applied; a disputed point nobody answered within a dispute period lapses, and a dispute that landed after
the last time to dispute is dismissed at once (`statement dismiss`); a ledger note the registry holds is
applied to the reserve (one a round: each spends the reserve); with the round's price, a liquidation is stated on a
position of futures legs of the round's market that is below its maintenance at it (the tool asks the rule,
`Position::c_state`, before it asks the node for anything: the fee of a liquidation is the liquidator's). A statement on
the reserve itself is its owner's to apply. **A statement at a price far from the round's** (live run 25: the loop
applied a leaving stated 5 % off, and its reserve paid 1.4 KAS): on a position of futures legs of the round's market,
a row's price that is outside the tolerance of every price within `--watch-bps` of the round's (50, and 200 before live run 27: the round's
price is its Executor's own, not the committee's of the statement's time, and this is how far it trusts it) is not
applied by this loop, whatever its age, and with `dispute` that price is disputed while a dispute lands by the
last time to dispute, 100 DAA kept (a bond of no more than `--bond-max`; the statements are a round's first
acts). Nobody answering, the loop lapses its own dispute, at the stater's cost (14.1). An entry's statement is
watched as a close's is. Not watched: the funder's own statement, and one that stands again (it was answered
right, or its dispute came late). A round that was to have a price and has none applies no watched statement.
What stays the Executor's risk: its price is of now and its own; where that is further than `--watch-bps` and the
tolerance from the committee's of the statement's time, it disputes a right statement and loses the bond. With
the feed's log (`--price-log FILE`, the `oracle.jsonl` of `tools/feed`) a statement is held to the feed's reading
of the statement's own time (the nearest, no more than `--price-log-gap` seconds from it, 20), and to the round's
price only where the log has none: what the price did since that time is then no part of the risk, and what is
left is the feed's distance from the committee's at one moment.
**Not done by the loop**: answering a dispute (a member's signature). `--take-max` is asked only of a round that
takes, and `--bond-max` (the most a liquidation's bond is) of one that liquidates. A price read from a file is a number above
zero written no more than `--price-age` seconds ago (120): a feed that stopped says nothing of the price now. With no node: `--now DAA` and `--scripts DIR`
(`an_executor_of_positions_keeps_house_over_its_folder_at_the_command_line`: nothing done at 20 DAA, applied at
140; no liquidation at 10 and at 8 of a long of 10 from 10 with 25 KAS, a liquidation at 7.8; a statement that landed 150 DAA
after its time voided and not applied).

Every test of the default build passes (740); the thin position family's, in the build with `legacy`
(387 in the files this changed). Not reviewed. Run on testnet-10 with a new library of 64 scripts
(`docs/LIVE-23.md`): an entry, a leg that left, a late statement and a step, each applied by the loop with no
command by hand; the loop now knows its reserve by its id (it lost it where the file given was the folder's own).
Live run 24 (`docs/LIVE-24.md`): the loop took an offer under this library, went on after its own note, and
lapsed a dispute nobody answered.

**Review T22** (`docs/audit/REVIEW-T22-tools.md`; 29 November 2026; one round, a reviewer of its own, over the
tool's changes since T21: the loop's house, an entry in one command, the family that left, the indexer and the
feed). Nothing in a script. Two high, both of the tool, both closed; the reviewer has not read the fixes (its
tests of them are turned round by the author).

| | Severity | What | Done (`s649` to `s652`) |
|---|---|---|---|
| A1 | High (the tool) | the loop read the chain's time once a round and stated every step at it: a step that was a round's second or third act landed outside its max delay, and a late step loses its bond | the time is asked again as each step is built; `--bond-max` |
| A2 | High (the tool) | no command for `KpfStmtDisputePoint.dismiss`: a dispute that landed after the last time to dispute neither lapsed nor was answered, and its position stood frozen | `statement dismiss`, and `--do dismiss` |
| A3 | Medium | an entry's time gave 30 of its 100 DAA away, of a coin up to 60 old: built slowly it landed late | 10 DAA, of a coin no older than 40 (the funder sends itself one from 20); asked again before it is sent |
| A4 | Medium | the indexer read a trade of what a payload said: a bid ended by its own key with the payload of a fill was a line of the chart | a trade is read of the states the transaction's outputs have; an offer taken hands its leg to another key |
| A5 | Medium | a reserve under a statement (a call, a withdrawal) stopped the whole house; a note applied before the withdrawal spent the reserve the withdrawal was of | the reserve is known by a file read once; only a note asks for its file; the withdrawal is first |
| A6 | Medium | the feed wrote a middle of a venue at zero and a venue that was right; a feed that stopped left its price standing; a step had no limit | the feed writes nothing where a venue says no number or two are 3 % apart; `--price-age`; `--bond-max` |
| A7 | Low | a price file read empty ended the round | the price is read once; the feed puts its files in place whole |
| A8 | Medium | the coin a funder sent itself was looked for as its largest: with two coins alike it was never seen | the first coin is the freshest |
| A9 | Low | four tests that are not of the thin position family run only in the build with `legacy` (`lib_check`, `registry_check`, two of `sign_apart`) | **written** (T27, five tests of `auditT27_open.rs`, of either build): over a position, a reserve and a hand-over. Not the middle part of the test of F19: it needs a transaction with a coin of each machine, and none of the three has one |
| A10 | Low | the chart page drew a file's text as markup, and read a folder of any site | text alone; a folder of its own site; the library held to its hash |

A second round, by another reviewer, over the fixes and the loop's watch (below): nothing high; four medium, all
of the watch, closed (B1 to B4 of the report: a statement that stands again and the loop's own are not disputed;
100 DAA kept for a dispute to land; no price, no watched statement applied; an entry watched).

Live run 25 (`docs/LIVE-25.md`): an option ended at the committee's price of its day, on a node. A price of a
position's statement could not be answered: the note's command took a position alone (`price write --statement`
since). A wrong statement the loop applied 1.2 s before its dispute was sent stood: a watcher's round is to be
well inside the dispute period.

Live run 26 (`docs/LIVE-26.md`): a member's answer of a disputed price, on a node (sign, note, dispute, answer:
the statement judged wrong, half of the stater's bond to who answered); a late dispute dismissed by the loop;
steps that were a round's second and third acts landed in time; an entry in one command in 8 to 10 s.

Live run 27 (`docs/LIVE-27.md`): the loop's watch on a node (a leaving 5 % off disputed and lapsed by the loop,
3 of 3 at dispute periods of 60 and 120 s, 1 of 3 at 20 s); a round with no price applied nothing watched; the
numbers of 15.18.

**The premium, shown.** No script counts a holding fee (a funding rate is not a goal: `GOAL.md`). The side that
is crowded is paid for once, in the price a position is offered at over the index, and not while it is held. So
that it is seen, as a funding rate is read on a venue: `book --price KAS` (or `--price-file`, the feed's) shows each
price of the book in per cent over the index or under it, the best of each side and their middle; the chart page
shows the last trade beside the feed's price. Both are the reader's own: nothing of them is on the chain.

**The index, said.** A market's id hashes the text of its feed's definition (what is priced, in what unit, from
which sources, of what time, in which sessions: `markets/xag-kas.feed.txt`): a book of that market is of that
index and no other, and a member's signed price is judged against it. Neither venue of this feed trades silver or
KAS for delivery: each of the four prices is a perpetual's, held to an index of its venue's own by its funding, and
the definition says so. `book --feed FILE` prints the definition under the book (refused where the text is not
the one the market hashes), with the tolerance; the chart page shows `feed.txt` where it lies beside the candles.
**Open, before any market on mainnet**: whether a venue's terms let its prices be what a market is held to. A
price is a fact, and its use is bound by the terms of who publishes it: some venues name "use as a benchmark" as
a use that asks a licence (Coinbase's market data terms, CME's; the benchmarks of spot silver are licensed). No
such clause was found for the two venues of this feed, and none was ruled out (29 November 2026, a search and no
lawyer). The protocol names no index: who opens a market writes its definition, and each member reads the venues
itself and signs a number of its own, so nothing of a venue's is passed on; that does not answer for the opener
or the members.

### 15.18 Numbers to run it by (live run 27, testnet-10, 29 November 2026: `docs/LIVE-27.md`)

No script changes with these: they are what a reserve's opener and an Executor choose. Measured on three reserves
(dispute periods of 20, 60 and 120 s, a max delay of 10 s) with one loop, 10 s between its rounds.

| what is chosen | by whom | measured | to run by |
|---|---|---|---|
| the dispute period | the reserve's opener | a wrong statement disputed in time: 1 of 3 at 20 s, 3 of 3 at 60 s and at 120 s | **60 s** (600 DAA) with a loop as below; 20 s holds no watcher whose round is over 8 s |
| the seconds between a loop's rounds (`--every`) | the Executor | a round is 17 to 30 s with nothing to do and to 37 s acting, 10 of them the wait | 10; the longest round and 10 s to land, and the seconds a statement took to land, are to be inside the dispute period |
| the watch's reach (`--watch-bps`) | the Executor | the feed moved 29 basis points at most in 120 s, its venues 19 apart (three quiet hours) | **50** (the default since): with the tolerance of 50, a statement 1 % off is not applied and is disputed |
| the tolerance of a price (the market's) | the market's opener | the same | 50 as it is: under it a right statement is answered wrong where two venues differ |
| the age of a price file (`--price-age`) | the Executor | a round with a price 10 minutes old applied no watched statement and took nothing | 120 s as it is |

What a user waits, with a dispute period of 60 s:

| path | seconds |
|---|---|
| `buy` or `sell` against what rests on the book (one transaction) | 7 |
| a position offered, until a loop takes it | 25 to 30 (a round) |
| an entry stated, one command, to its landing | 6 to 10; the position has the leg after the period: about 90 |
| a leaving stated, until a loop applies it | about 90 (the period and a round); 30 to 42 at 20 s, 132 at 120 s |
| the next statement of that user on that position | 260 from the last one's time (two max delays and four periods: 100 at 20 s, 500 at 120 s) |

The book is the way in and out that waits for nothing (this section's subject); a statement is the way that asks
nobody, and what it costs in seconds is the dispute period, four times over before the next. A shorter period
buys those seconds with the watcher's: at 20 s two wrong leavings of three stood, and their reserve paid. Not
applying a statement is no defence (anyone applies it after its period): a dispute in time is.

**Where the price moves fast.** Two widths, and they are not one. The watch's reach is the Executor's: held to
the price of now, a reach of 50 disputes a right statement once the price has moved 1 % since the statement's
time, and loses a bond each time; so the loop holds a statement to the feed's reading of that time
(`--price-log`, the feed writing a reading every 10 s), and the reach needs no widening with the hour. The
tolerance is the market's, written when it opens (50): it is how far an honest user's price may be from the
committee's of the same moment, and what widens that in a fast hour is the venues' distance from one another and
the seconds between a user's reading and its statement's time. Nothing widens it while a market lives; a user who
will not carry that goes by the book, where no price is stated. No measure of a fast hour yet: the feed is left
writing for one.

**A round's own seconds, after the run.** Each of a round's two steps asked the node once a file of the folder:
13 files, 26 questions, eight seconds. A folder is now asked in one question for every fifty files (`aload_dir`).
On the node, the same folder, nothing sent: the withdrawal's step 1.7 s (4.9 before), the house's 2.7 s (5.5). With the
reading of the chain as it was (3.3 s) a round with nothing to do is about 8 s of its own and 10 of waiting, where
it was 14 and 10; a statement is seen by the house about 6 s into a round, where it was 12. Left: each step
opens its own connection to the node (about a second each).

Not measured: a loop with less than 10 s between rounds (a round's own 7 to 14 s are the limit of it: the last
phase's); a busy hour of the feed, where a reach of 50 may dispute a right statement and lose a bond (the
Executor widens it, or stops disputing: `--do` without `dispute`); the 100 DAA a dispute keeps to land (it took
4 s in live run 26).

### 15.19 A holding fee, said by the leg (29 November 2026; built; an entry, a leaving, an offer and a buy on a node in live run 28, to the sompi; a bid's fill, a merge and a call's step on no node)

**Why.** A futures leg of a reserve-backed position has no last day, and nothing is asked for holding it. Its user and its
reserve's holder both sign its entry (`KpfBackedOpenLeg`), so no owner carries a leg it did not take; but once it is in,
the owner cannot end it, and it goes from hand to hand on the book. Where the index is a perpetual's price (this
feed), the leg is that perpetual without its funding: an owner that hedges at the venue pays the venue's funding
and is paid nothing, and a user long here and short there is paid the funding for no risk. A venue's funding
holds its price to an index; here a statement is paid at the index, and nothing needs holding to it. What is
missing is the price of being carried. It is not the non-goal of `GOAL.md` (a rate computed from the total open
interest): no sum over positions is read.

**The form.** A futures leg says two numbers more, where an option leg says its day and its strike (17.2: the
second and third of the four; nothing there in a leg entered before this):

- **how long before its time its fee is counted from**: nothing as it enters (its time is its entry's, 17.2's
  first number); two legs made one say it;
- **its fee a unit a day**, written as a price is (for `scale` units): no more than a two-hundredth of its entry
  (50 basis points a day), agreed by the two signatures of its entry as its price is. No rate of a reserve, no rate
  of a market: an owner says what it asks where it says its prices, and a leg keeps what it entered at.

In every statement on the position, of the time `t0`:

    a day's fee = worth(units, the fee a unit a day)                  (as a price's worth is counted)
    counted from = the leg's time - what it says
    ticks       = (t0 - counted from) / 864, rounded down; nothing where t0 is not later; no more than 1,000,000
    fee         = a day's fee x ticks / 1,000, rounded up

and what the leg gained is less by it, for a long and for a short alike: where it stays (the position's first sum,
and what it lost alone), where it closes (what its ledger note asks or pays), where it is marked (the first sum; see
below). Nothing else of a row changes. A tick is 864 DAA, a thousandth of a day at ten blocks a second. A leg is
charged for its first thousand days: the product is within what a script counts whatever the leg (a day's fee is
at most a two-hundredth of the most a leg is worth).

**Not of the price.** First written as basis points of the leg's worth at the statement's price; not so, for
three reasons. What a position is asked (17.4) is what its legs lose by a move of the rate: a fee that moved with
the price would be a loss the sums do not count (a short's, larger by the fee's part). A fee of the price would
be argued with the price in a dispute. And a user would not know what a day costs. As it is, a leg costs so many
sompi a day from its entry to its end, whatever the price does; the rate an owner means is turned to it once, at
the entry's price, by the command.

**Where the coins go.** Nowhere new. A close that gained asks its reserve for less, and the reserve keeps the rest;
one that lost pays more into its ledger note, and the ledger note pays the reserve (`KpfResApplyLeft`, as it is). The ledger holds a leg's
units and its worth at entry and no gain: they agree as they do. A fee not yet paid is in no number of the reserve:
its equity reads low by it, the safe side, and what is paid is its owner's to withdraw as any surplus.

**A mark changes nothing of it.** The fee is of the units, the number said and the time: a mark moves the entry
and neither. The mark's ledger note asks what the leg gained to the price said, as it does; the fee stays with the leg,
counted in the position's first sum, and is paid where the leg closes.

**A part, an offer, a hand-over, a join, a split.** The leg is copied with fewer units or whole: the number is a
unit's, so the parts owe together what the whole owed (within a sompi a part, rounded up each).

**Two legs made one** (`KpfBackedNet`). The merged leg's fee a unit a day is the least at which the sum of the
units is charged a day what the two were (as its entry is the price at which it is worth what they were: rounded
against the user, who signs). Its fee is counted from the later of the two times theirs were, less so many ticks
as the earlier leg's part of a day's fee is of the ticks between (both rounded up, against the user: where the
later leg is charged nothing that is up to a tick before the earlier). From the later
time on, the merged leg owes at every time at least what the two owed (but a sompi: one rounding where there were
two), and no more than two ticks' fee and the rounding of the unit's fee beyond it; a leg's thousand days are
counted again from the merged leg's time. Its time is the later of the two, as it was: what it says is that time
less the time its fee is counted from. Two legs that say no fee are made one as before.

**A bid** (`KpfTBid`). No script knows the time of now from above. A bid says two numbers more: the most a fee a
unit a day it takes, and the time its fills are counted to. A fill pays less by the leg's fee to that time. A bid
filled before that time pays its seller less than the leg owes yet, and the seller signs; one left standing
beyond it pays for a fee it did not count, as a bid left standing pays a price of the past. An offer of a
position is valued by who takes it.

**A call close** (`KpfResCallClose`). Each futures leg's gain at the call's price is less by its fee to the call's
time.

**What changes.**

| script | change |
|---|---|
| `KpfBackedOpenLeg` | the leg says the entry's time, nothing, and a fee a unit a day within the cap, where it says a time and nothing thrice |
| `KpfBackedAnswerRow` | the fee off what a futures leg gained |
| `KpfResCallClose` | the same at the call's time |
| `KpfBackedNet` | the merged leg's fee and the time it is counted from, as above |
| `KpfTBid` | two numbers more in a bid; a fill and a part pay less by the fee |

Beside them the model (`backed_row::fee_at`, `crow_after`, `call_close_at`, `merged`, `filled`, `leg_entered`); the
commands (`leg open --fee-bps`, the fee shown wherever a position is, `book` with each leg's fee, the loop
valuing what it takes with its fee); tests of the model against the scripts. Not changed: the head of a
statement, the terms (46 scripts say their 90 bytes), the reserve, the notes, the options' scripts, `KpfOfferPlace`,
a hand-over, a join, a split.

**In numbers** (`tests/fee_model.rs`, the model alone): a row with a fee is the row without it but for the
first, fourth and fifth sums, on 3,000 positions of one to six legs; a leg marked on its way closes for what it
closes for unmarked, to the sompi, 3,000 legs; two legs made one owe from 1 sompi less to two ticks' fee more
than the two, at twelve times each of 3,000 pairs; a part and its rest owe what the whole owed or a sompi more;
the largest leg a market takes, at the cap, at the last time a statement says, is counted.

**Held, and where.**

1. **Never paid to a user.** A fee below nothing would be a claim on the reserve that its ledger does not hold: the
   entry refuses it, and a row reads one as nothing.
2. **It does not change while its leg lives.** An owner that wants more signs no entry at less; for the legs it
   has, it waits or buys them. A fee held to a number the committee signs is another design.
3. **A statement of a time before the leg's** (a liquidation's is held to no time): the fee is nothing there. Before
   the later of two merged legs' times a merged leg may owe less than the two did: such a time is before a leg
   the position already holds, and no statement of its user's is of one.
4. **Legs entered before this** say nothing there: no fee.
5. **Not counted in what a position is asked.** The fee of the days to come is no part of R: a day's is at most
   50 basis points, and a statement lives minutes.
6. **Charged for a thousand days, and no more.** After them a leg is carried for nothing, and its owner cannot
   end it: at a basis point a day it has paid a tenth of its worth by then. An owner that means to be paid for
   longer says a fee that pays it in a thousand days.
7. **A leg with a fee is an eighth of the largest leg at the most** (`KpfBackedOpenLeg`, `KpfBackedNet`): with its
   thousand days it is in a trace's sums no more than a leg without one.
8. **Units charged nothing a day.** A number below a sompi a day for the leg's units charges nothing; two such
   legs made one say no fee. The entry's command refuses a fee that charges the leg nothing.

**Read on paper by one reviewer, before the scripts** (its findings and what was done): the fee was read from
where a leg that enters says its committee (the fee is given apart: `c_enter_fee`, `leg_entered_with`); the
model did not hold an entering leg to the entry's time (it does); two legs of the largest size with a fee
overflowed the sums near a thousand days (7); the thousand days and the dust were not said (6, 8); a bid left
standing beyond its time (the command sets it a day ahead, more by `--fee-days`).

**Built.** The five scripts (`KpfBackedAnswerRow` 8,061 bytes from 7,778; `KpfResCallClose` 7,413 from 6,543, the fee once a leg
of six; `KpfBackedOpenLeg` 3,118 from 3,039), the model, the commands (`leg open --fee-bps N` or `--fee-a-unit KAS`;
`bid place --fee-bps N | --fee-a-unit KAS --fee-days N` (`--fee-max-a-unit` is gone: docs/DESIGN-SWITCHES.md, "As built, Part A"); `book`, `buy`, `sell`, `offer --unit-price` and the loop's take
count what a leg owes to the chain's time, or to `--now DAA`). At the engine (`docs_15_19_*`): an entry with a
fee at the cap, and above it, below nothing, with a time back or a fourth number refused; forty rows of five
statements answered as the model writes them, a mark among them; two legs made one by the rule and by no other
number; a bid filled whole and in part for the price less the fee; a call close with a fee
(`auditT3_legtime`). Not run by a test: the bid's refusal of a leg above its most (no builder writes one). The
trades the indexer reads do not count a leg's fee in an offered position's price a unit.

### 15.20 More copies of a script, written by whoever needs them (30 November 2026; built; on a node in live run 28)

**Why.** Review 55 said it and it was set aside (N10, 15.5): every operation spends a copy of its script, and
the copies cap the trades of a second. It is not a small thing: a user takes it that positions which share no
output wait for nothing of one another's. What holds, read in the scripts and in the node's sources:

- An object asks one thing of the script beside it: that it carries the library's id (`KpfObject`). There is no
  operation without an input under that id.
- A block takes no transaction that spends an output of another of the same block, and the node's mempool
  gives a child to a block only once its parent has left in one. One output turns once a block: a copy serves
  ten operations a second at the most, and blocks side by side add none.
- A library's genesis writes 1 to 8 copies of every script alike, and no script writes one more: each asks for
  as many outputs under the id as inputs. The engine does not ask that: an output carries an id where the
  input that authorizes it does, any number of them. What a genesis locks grows with the square of its
  outputs (an output under an id weighs 4 x 10^12 over its value against a block's 500,000).

So a book's trades a second were a number chosen at a genesis and paid for at its square.

**The form.** One script more in the library, `KpfLibCopy`, and no other script changed.

- `copy(who, n, at, k)`: nobody signs. The input at `who[0]` is under the library's id and runs its `release`,
  as it does beside `KpfFeeSweep`. It is shown to be a script: the last `n` bytes of its signature script hash to
  what it pays to, and begin as an operation's script begins (ten bytes: a state of eight, its version, which
  is 1; an object's state is a hash of 32 bytes, or two: no object is copied). It goes on as it is, holding no
  less. This script goes on with its fee. The `k` outputs from `at`, 1 to 8, each pay to what the copied input
  pays to, under the library's id, and each hold at least what that input holds. Two inputs under the id, two
  and `k` outputs.
- `more(at, k)`: the same of this script itself: one input under the id, one and `k` outputs.

**Why this is no way in.** The one output more has the script of an input under the id, and that input is
shown to be an operation's script. By the same step from the genesis on, everything under the id is a script of
the genesis, or an object one of them wrote as it writes it today (`KpfResWriteExpiry`, `KpfPriceWriteExpiry`, `KpfPriceWrite`, each
pinning what it writes). An object is not copied: a note twice would be a claim twice. `KpfFeeSweep` and
`KpfFeePay` have no `release`: they are not copied (nothing asks ten sweeps a second).

**What a copy costs.** It holds what the copy it is of holds: no less than what the genesis gave each (a sweep
leaves that in a copy, and nothing else takes value out of one). So the fees of the committee are held back by
no thin copy; whoever writes it pays about that (6 KAS in the library of live run 23) and a transaction's fee.
Nothing takes a copy away again: what it holds stays.

**The tool.** `library copy --copy NAME --count K` (eight a transaction at the most; of the copies at the node the
one that holds least is copied, since a copy costs what that one holds, fees not yet swept with it). A command of
the book that found its script at the node, and whose transaction the node refuses for an output another
spent, is run again with what is at the node then, three times at the most. `library status` counts the copies.
Copies are written ahead of the need: where every copy of a script is taken every block, the command that
writes more waits its turn as any other.

**What it does not lift.**

1. **A bid is one output**: one fill a block. A bidder that means to be filled fast stands several bids.
2. **A reserve is one output**: one entry a block. The entries are the owner's stock (15), not the book.
3. **A registry's anchors**: a bid's opening spends one (1 to 64 at its genesis).
4. **One trade a transaction**: a taking asks that the position and its note are the two inputs of their id.
5. **An offered position is one output**, and its taker's coin another: one taking a block each.
6. **A command sees a copy again only when the node lists it**: a copy turns less often than once a block.
7. **The chain's own room, which is the nearer wall.** An output under an id weighs 4 x 10^12 over its value
   in sompi, of a block's 500,000 (less what the inputs give back). In the transactions of live runs 23 to 27
   (191 files, their storage mass as the node counted it; the median of each):

   | transaction | storage mass | of them in a block, the whole chain |
   |---|---|---|
   | an offer (its note holds 0.2 KAS) | 202,000 | 2 |
   | a statement applied that writes a note of 0.2 KAS | up to 237,000 | 2 |
   | a position opened | 46,000 | 10 |
   | an offered position taken | 21,000 | 24 |
   | an entry stated | 6,300 | 80 |
   | a leaving stated | 4,100 | 120 |

   So the copies were not the first wall: what an output under an id holds is. Two offers a block is twenty a
   second for every book on the chain, whatever the copies. What is to be done of it (the least an output
   under an id holds) is 15.21, not this section.

**Read on paper by one reviewer, before the script**: no way in found. From its findings: `k` copies a
transaction; ten bytes compared, not two; a genesis whose copies hold less than its floor is refused by
`lib_check`; the comments that said nothing is written under the id after the genesis (`KpfFeePool`, `KpfObject`,
`lib_check`, the `release` of 62 scripts); rows 5 to 7 above. Not done of them: a test of each entry that asks
the counts `copy` asks (`KpfResWriteExpiry.price` asks two inputs and three outputs and fails beside it only because
its second input must pay to a day's note).

**Built.** `KpfLibCopy` (1,035 bytes; the library has 65 scripts), `thin_build::lib_copy`, `library copy`, the command
again where a copy was taken. At the engine (`thin_fees`): three copies of a script whose copy gathered fees,
eight, two of `KpfLibCopy` itself; a copy a sompi short, or paying to another script, the copied copy left short,
this script without its fee, a count told that is not the count written, each refused; the fee pool named where
the copy is, refused, where another script's copy in the same place is taken; every script of the library
begins with the ten bytes and no object does.

**On a node (live run 28, `docs/LIVE-28.md`).** Eight hand-overs started at one moment, each of another user's
position:

| copies of `KpfBackedHandOver` | accepted at the first try | after the tool's retries | refused | s to the last |
|---|---|---|---|---|
| 1 | 1 | 3 | 4 | 10.7 |
| 9 | 5; 4 | 3; 4 | 0; 0 | 4.9; 5.0 |

With one copy a hand-over was accepted each 2 to 4 s (a try's time); with nine, five at one DAA score. The nine
still collide, for the tool picks a copy by chance among those the node shows and the node shows a copy a
waiting transaction has taken. `library copy --count 8`: 2,941 bytes and a storage mass of 66,247 for copies of 6
KAS.

**A sample of the rate (live run 30, `docs/LIVE-30.md`; the shared testnet was not filled).** Where commands
that start together meet at one copy, one is accepted each 3.0 to 3.4 s, the tool's round: 0.3 a second a copy
through the tool, against the 10 a copy turns. Eight positions over eight copies: 19 of 21 hand-overs at the first
try, none refused; four offers at one moment over four copies: three at the first try. Before it picks a copy (or
an anchor) the tool asks the node which of them a transaction waiting there spends
(`getMempoolEntriesByAddresses`, as KOB's wallet does) and leaves those to their spenders where another is free;
the pick is by the clock and by the process; a node that does not answer leaves it as it was (built after run
28; seen in 10 of 45 commands of run 30, all in a second round: commands started at one moment find nothing
waiting yet). **And one position moves at will once in a
max delay (10 s; 15.10): the tool's path does about the lesser of positions / 10 s and 0.3 x copies a second.**
A command alone takes 4.3 to 4.6 s on the driver's machine. Not measured: 0.3 x copies above one copy; more
than eight at one moment; minutes on end.

### 15.21 What an output under an id holds, and the chain's room (30 November 2026; the founder's decision of that day: about 5 KAS, as long as nothing more is consumed; the tool's side and the scripts' built; a leaving, an offer and a late statement on a node in live run 29; a mark and a point nobody answers on no node)

**The wall.** An output under a covenant id weighs 4 x 10^12 over its value in sompi (a plain one 10^12), of a
block's 500,000, less what the inputs give back (KIP-9). It is the chain's price of a small output that stays.
0.2 KAS is 200,000: two a block, for every user of the chain. Measured in 15.20, row 7. Counted from the
builders, the outputs under an id alone, at the least each script allows and with every such least at 5 KAS (a
copy of a script at 10 KAS in both):

| transaction | at the least today | every least at 5 KAS |
|---|---|---|
| a position opened | 244,000 | 20,000 |
| an entry stated; applied | 144,000; 204,000 | 19,700; 12,000 |
| a close stated; applied, one leg; all | 104,000; 404,000; 204,000 | 11,700; 20,000; 12,000 |
| an offer | 404,000 | 20,000 |
| an offered position taken, whole; a part | 204,000; 604,000 | 12,000; 28,000 |
| a bid opened | 144,000 | 20,000 |
| a bid filled, whole; a part | 404,000; 604,000 | 20,000; 28,000 |
| a hand-over, legs made one, coins added | 204,000 | 12,000 |

A part of a position at the least is more than a block takes. The live runs passed because their positions held
tens of KAS; the scripts allow less.

**What is small, and whose it is when it is spent** (read in the 65 scripts; `NOTE_MIN`, 0.2 KAS, is declared in
48 of them and means four things):

| output | least | when spent, its value is |
|---|---|---|
| an offer's note | 0.2 (at least) | its user's again, at a taking and at `off` |
| a bid | 0.4 at its opening; 0.2 after a fill | the bidder's at `off` |
| a position's coins | above nothing at its opening; 0.2 kept while it has a leg | its user's |
| the ledger note of legs closed, of a mark, of an entry undone, of a liquidation | 0.2 and what is paid, exact | above 0.2 the reserve's; **the 0.2 whoever applies the ledger note's** |
| the IOU, what is owed | 0.2 (at least) | whoever spends it's; under a call the user's |
| a statement, a disputed statement | the object and the bonds (0.2 at the least) | the stater's, the disputer's |
| a day's price note, a price note | 0.2; 1 | stays; its writer's |
| an anchor, a reserve's carrier, a copy of a script | 1; 1; what the genesis gave (10) | never leave |

**Decided (the founder, 30 November 2026)**: the least rises to about 5 KAS, as long as nothing more is
consumed than today. A user parks it and has it back.

**Whose a ledger note's 0.2 KAS is, read again in the scripts.** It is nobody's loss today. Whoever
applies a statement puts it in the ledger note (`KpfStmtApply` asks each output for at least what the statement
says, and the position's coins pay none of it: in live run 28 a position of 30 KAS became one of 29.969831 and a
note of 0.230169), and whoever applies the ledger note has it. It is an Executor's own coins, out for a round or two.
A ledger note that held 5 KAS in the same form would be 5 KAS for whoever applies it first, put there by somebody else.

**The form: what a ledger note holds for its user, in the statement's bond** (built, 30 November 2026; fourteen
scripts).

1. **The statement.** A statement of the user's own that writes a ledger note (kind 8, legs close; kind 13, a leg
   marked: each writes one ledger note, in the entry after the first) has a bond of `NOTE_BACK`, 5 KAS, more than the
   rule's. `KpfStmtState` adds it after the floors, so the stater's transaction pays it in with the bond.
2. **Applied.** `KpfStmtApply`, for those two kinds, a bond above `NOTE_BACK` and a ledger note in the entry after
   the first: that note holds what the statement says and `NOTE_BACK`; the stater is paid the bond less
   `NOTE_BACK`. A statement of those kinds with no ledger note there pays its stater the whole bond.
3. **Late.** `KpfStmtVoid`, for those two kinds and a bond above `NOTE_BACK`: the stater is paid `NOTE_BACK`
   and the bond that is ended is the rest. A user whose statement landed late loses what it loses today.
4. **A point nobody answered.** `KpfStmtDisputePoint.lapse`, the same: the stater is paid `NOTE_BACK`, and what the
   point costs it (half to the disputer, half in the copy) is the rest.
5. **The ledger note applied.** The ten scripts that apply a ledger note of legs or of a mark (`KpfResApplyLeft`, `C`, `D`, `DC`,
   `KpfResApplyLeftMany`, `C`, `D`, `DC`, `KpfResApplyMark`, `C`): what the note's input holds above a note's least and
   above what goes to the reserve is paid to the note's key, in the output that pays it what the reserve pays, where
   it is a note's least or more. Less than that is whoever applies it's, as all of it was.
6. **Nothing else changes.** No position's coins, row, band or reserve; no rule of a close or a mark; a note's
   least stays 0.2 KAS, an Executor's, as today.

**What a user sees.** A close stated: the bond and 5 KAS from the wallet; the bond back when it is applied, the
5 KAS when its ledger note is (54.5 s after the statement's landing in live run 28). Consumed: what is consumed today.
A ledger note then holds 5.2 KAS and what the position paid: 7,700 of a block's 500,000 where it was 200,000.

**What it costs that is not nothing.**

- A dispute matches the bond: who disputes a close or a mark puts 5 KAS more, and has it back where it was
  right. The loop's `--bond-max` is to be above 5.2 KAS and the position's own bond.
- A statement of those kinds that is not the rule's loses 5 KAS more where it is disputed and answered; and
  where nobody disputed it and its ledger note names a leg of no row, the 5 KAS are whoever spends that ledger note's
  (`KpfResVoidLeft`, `D`: not changed).
- A wallet needs 5 KAS free to state a close.
- Under a call that ends a standing statement, the whole bond goes back with the position's coins as today; in
  a position with token legs it stays in the position as coins.
- Bytes: `KpfStmtState` 21 more, `KpfStmtApply` 83, `KpfStmtVoid` 70, `KpfStmtDisputePoint` 78, the ten that apply
  a ledger note 28 to 49 each; a ledger note's application pays one output more where the reserve paid nothing.

**Read on paper by one reviewer, before the scripts.** One High: a point nobody answers took the whole bond of
a statement that was right, the 5 KAS with it (point 4 is its fix). From the rest: after the floors, so that
the stater's payment at the settlement is never dust; the place of each payment; the two scripts that spend a
note no script applies; that a keeper funds the note of an entry undone; kind 14's note has its user's key and
is spent by a script that pays nobody. Not checked by it: the weights, the sizes, the options' paths.

**At the engine** (`thin_draw`, `auditT1_builders`): the bond of each kind; a close with the rule's bond
alone and a withdrawal with 5 KAS more, refused by the script; the close applied and its ledger note applied by another
key (the stater the bond less 5 KAS, the note's key what the reserve pays and the 5 KAS, who applied the note's
least less its fees); a close out of its time (the stater 5 KAS, whoever ends it half of the rest); a point
nobody answered; a mark; a ledger note that holds more than it says (what is above is its key's, or the spender's
below a note's least); every output a sompi short, refused.

**The code read by a second reviewer** (the commit of the fourteen scripts; nothing run by it): no High and no
Medium; the scripts, the builders and this section agree on every path it traced, with the place of each
payment and what goes in and out of each transaction. From it: `show` said a bond without its floor and
its 5 KAS, and said the note's part of a bond where the statement writes no note (both corrected); a second
test, of the 5 KAS going to no other key (the note's payment made to whoever applies it, the 5 KAS to the
disputer of a point nobody answered: refused). Its list of what no test asks, not done: the kinds beside 8
and 13 shown unchanged one by one; a call's step that ends a standing leaving; the loop over a leaving at the
command line; the options' and the called reserve's scripts with the 5 KAS, each by its own assertion (they run
with it in the tests of the notes that hold more than they say, and of an option's leaving).

**On a node (live run 29, `docs/LIVE-29.md`).**

| transaction | storage mass | before (live run 28) |
|---|---|---|
| a leaving applied, its note written | 16,651 (a note of 5.2 KAS) | 183,465 (0.23 KAS) |
| an offer | 9,965 (a note of 5 KAS) | 201,557 (0.2 KAS) |
| a position opened | 10,205 (an anchor of 5 KAS) | 42,209 (1 KAS) |
| a registry of 8 anchors | 64,003 | 320,000 |

A leaving of a position of 30 KAS cost its user 0.011164 KAS, the network's fee and the 0.002 of the script's
copy: the bond of 3 came back at the settlement and the 5 KAS at the note's application, 53 s after the
statement landed. A leaving that landed out of its time lost the bond of 3 and had the 5 back. What weighs now
is the payer's own small plain outputs: a buy funded from several small coins carried three fillers of 1 KAS,
30,000 of its 30,318. The fillers and the change now share what is left in equal parts (on a node in live run 30: a taking from
four coins of 3 KAS weighed 16,945, from two of some 15 KAS 4,050).

**Not in this form, at 0.2 KAS as today** (each alone still fits a block; two a block):

| note | written by | why not |
|---|---|---|
| of a liquidation (9), of a keeper's statement (kind 9) | a keeper | the 5 KAS would be the keeper's, paid to the user. It holds what the position lost besides |
| of an entry undone (8) | a keeper, out of its own coins | the position's coins are its margin: none is taken unasked |
| of tokens that leave (14) | the user's statement | spent by `KpfBackedPayVaultNote`, which pays nobody: off the book's path |
| of what is owed (15), an IOU | | no key in the note; off the book's path |

**By the tool alone, in any library** (built, 30 November 2026; `--small` writes what the scripts allow):

- an offer's note holds 5 KAS where none is said (`--offer-coins`);
- a bid is opened holding 10 KAS at the least; the part of a position that is taken and what is left of it
  hold 5 KAS each at the least, or `offer take`, `bid hit`, `buy` and `sell` refuse (the scripts allow 0.2: who
  takes a smaller part pays for its weight);
- a position is opened with 5 KAS at the least;
- a registry's anchors hold 5 KAS where none is said (they held 1: 40,000 an opening).

Not changed: a library's copies hold 10 KAS where none is said (4,000 a use; `library create --value 40` makes it
1,000, at four times the coins); what is left in a bid after a part is not looked at by the tool.

**Another way, for the offer alone**: no note; the price said in a mark on the position, as an entry marks it.
One output less in an offer and in a taking. A larger change of `KpfOfferPlace`; not chosen.

### 15.22 Who meets whom at a copy, and what a user sends (30 November 2026; on paper, a first writing; read by no reviewer; nothing built)

**State, 2 December 2026** (this heading's words are of its day): parts built and read (T23). (`THREAT_MODEL-WHOLE.md` 5.4)

**Why.** Two parties trade and nobody else has a part in it; yet their transaction is refused because of a
third pair's. The founder's words: with only two parties to it, why do the copies collide so; and would it not
be cleaner that a user puts on the chain what it wants and an Executor carries it, trying as often as it takes,
as KOB does. What holds, read in the scripts and measured in live run 30:

- **What is shared.** An object (`KpfObject`) is held to one thing: an input under the library's id names it. That
  input is a copy of the operation's script, an output, and an output turns once a block. The copies of one
  library serve every market and every reserve under it (a position's legs are of several markets: a library a
  market would part what is one margin). An object's birth spends an anchor of the registry, an output too: 8 in
  run 29's registry. No input is read without being spent; what `KpfPriceCite` reads without spending is a past
  transaction, shown by the chain's commitment (5 kB), and data cannot run.
- **What a collision costs today.** Commands that start together and take one copy: one is accepted each 3.0 to
  3.4 s (0.3 a second a copy), the tool's round of connecting, reading the node, building and sending; a copy
  turns ten times a second. Eight positions over eight copies: 19 of 21 at the first try. Picked by chance, k
  commands over N copies leave N(1 - (1 - 1/N)^k) of them alone: nine in ten where N is five times k.
- **What bounds a user more than the copies.** One position moves at will once in a max delay (15.10: 100 DAA in
  every run, 10 s), so that a liquidation and a call close land between two; and a command takes 4.3 to 4.6 s on the
  driver's machine before the node has it (2.1 to 2.3 s in run 28), most of it the process's start, its
  connection and its reading.
- **The chain's room** is the wall behind all of them: an offer and its taking are 20,033 of a block's 500,000
  of compute mass, 250 trades a second for every book together at ten blocks a second. The founder holds that
  to be fair ("200 at 10 BPS, 2,000 at 100"; the room a block at 100 is the chain's to say).

**Three things that can be done, the least first.**

**(a) More copies, and a tool that tries again fast. No script changes.** A copy costs what the genesis gave
each (6 KAS), is written by anyone (`library copy`) and stays. With N at five times the commands of one moment a
command in ten tries again; with fifty times, one in a hundred. What a second try costs is the tool's, not the
chain's: a process that stays (one connection, the copies and the position already read) sends again in the next
block, 0.1 to 0.3 s, where a command started anew takes 3. So: (1) a way to run the book's commands in a
process that stays, and the loop's rounds through one connection (each opens its own today); (2) the pick among the
copies no waiting transaction spends, built (15.20); (3) a refusal as an orphan tried again as a collision is
(run 30); (4) `library status` saying how many copies of each script a block's commands would need. This is
statistics, not a cure: two strangers still meet now and then, and whoever writes the copies pays for all.

*Built of (a), the first step*: a process keeps its connection to the node (checked to run testnet-10 once, taken
again while it answered within 15 s), so a command sent again, and a loop's next round, do not connect anew. On
a node: four additions at one moment over the one copy of `KpfBackedDeposit` were accepted 5.0, 6.8, 8.9 and 10.8 s
after their start: a round of 1.8 to 2.0 s where it was 2.9 to 3.4 (0.5 a second a copy where it was 0.3). What
is left of a round is the tool's reading of everything again and its wait of 0.6 s; not done: a second try that
reads only the copies again, and a process that stays for a user's commands.

**(b) A copy of one's own.** A copy that says a key, and serves only a transaction that spends a plain coin of
that key (no signature more: the coin's own, of the whole transaction). Strangers never meet at it. What it
asks: the key is in the script's state, so a copy's script is no longer the same bytes for all; `KpfLibCopy`
writes the copy of a key from a copy of none; **every script that serves users is changed** (the same lines in
each, 60 or so of 65), and the three that hold `KpfPriceCite` to its bytes (`KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtAnswerPrice`,
`KpfResAnswerPrice`: `CITE_SPK`) keep `KpfPriceCite` of no key. A user of five operations holds five copies, 30 KAS,
back when it ends them (an end of a copy is new too: today nothing takes a copy away). Not looked at further
here: an anchor of one's own (three scripts read an anchor), and a check by the script's hash against a root in
`KpfObject` in place of the id (a plain output of the user's as the copy: 224 bytes of proof an operation, and the
committee's fee has nowhere to gather, an output of 0.002 KAS being ten blocks heavy).

**(c) The user says what it wants; an Executor carries it (KOB's form).** A KOB order is an output its maker
alone writes and anyone fills: the maker's transaction spends nothing shared and meets nobody. Here the user's
thing is a position, an object, and nothing changes it but a transaction with a copy in it. So the user sends
no such transaction: it signs what it wants as data, and whoever carries it builds the transaction, picks the
copy, and tries again.

- *What is signed* (`checkMsgSig`, as the committee's prices are): the operation and its terms (a sale of the
  position at no less than a price; a hand-over to a key; a statement of a close), the hash of the position's
  state as it stands (its time is in it, and every operation moves it: what is signed serves once), the least
  the user is paid or the most it pays, the carrier's fee, and **a coin of the user's, by its outpoint**.
- *How it ends.* A script cannot hold "no later than" (N5). The coin named is spent by the carrying transaction
  (the script reads the input's outpoint: `OpOutpointTxId`, `OpOutpointIndex`, in the node's sources; no script
  of ours uses them yet), signed by the user ahead for its own input and one output (`SIGHASH_SINGLE |
  ANYONECANPAY`: in the node's sources; not used by the tool yet). The user takes its word back by spending that
  coin itself, a plain transaction that meets nobody; its tool does so when the word's time is over. The coin
  holds the carrier's fee and what the operation asks of the user (an offer's note, a statement's bond).
- *Where it is said.* In the payload of a plain transaction of the user's (public, read by every Executor; no
  script reads a payload), or handed to an Executor directly. The first is the founder's "on the chain".
- *A buyer's word holds coins*: it is the bid (`KpfTBid`), which is filled by anyone that brings a position
  within its terms; but its birth spends an anchor. A bid born of the bidder's own coins alone is the question
  of a plain output held to a script by its bytes, and of what tells a true one from one written by anybody
  (the reason an anchor is asked: N23). Open.
- *What the carrier may do with it.* Carry it late, or not: the user's price is a limit, the word ends by the
  coin. Take what lies between a seller's least and a buyer's most: to be said (the carrier's, as a solver's;
  or the maker's, as KOB rounds). Ten Executors race for one word: the race is the collision, and it is theirs.
- *What stays.* The user's own transaction, as today, for whoever has no Executor or trusts none: nothing is
  taken away. One position still moves at will once in a max delay. A merge of two legs, a join of two positions
  the user's alone can be words too: what was said on 22 November (an Executor brings them together, unsigned)
  in the form the position allows (signed ahead, carried by anyone).
- *What it costs.* One entry more in each script a word reaches (`KpfOfferPlace`, `KpfBackedHandOver`, `KpfStmtState`,
  `KpfBackedNet`, `KpfBackedMerge` at the first), a signature counted (1,000 of compute mass each, of an offer's
  9,531), a plain transaction ahead where the word is said on the chain, and an Executor alive. A new library.

**What was decided** (the founder's word of the same day, after (a) to (c) were said to it). **(a) is the
form: many copies, written once and left**: "fifty or a hundred, the chance of two meeting made small, and no
third party's part in it". The copies of a script are all one script and hold nothing that two of them must
agree on (a copy is a chain of its own: what changes in it is the fee it gathered), so a hundred side by side
are a hundred operations a block and nothing to keep in step. (b) and (c) are not built: (b) touches every
script for what the numbers give; (c) puts a carrier where two parties were enough. Both stay written here so
that neither is thought of again as new. What (a) leaves as it is: one position at will once in a max delay; the
seconds of a command; one signature a transaction. A hundred copies of a script are 600 KAS that stay (6 KAS
each as this library gives): for the library that is kept, not for one that a change of scripts ends.

*Built of (a), the second step*: `library copy --count K` to 200, a transaction of eight after another, each tried
again until the one before is in a block; a command sent again after a collision waits 0.1 s where it waited
0.6 (the node that refused holds the other transaction and says what it spends).

*Found by it, and corrected: the pick among the copies took a quarter of them.* It was the clock's nanoseconds
XORed with the process's number, modulo the count; on Windows the clock counts in hundreds of nanoseconds and a
process's number is a multiple of four, so the pick was a multiple of four: sixteen copies were four, eight were
two. Four additions at one moment over sixteen copies of `KpfBackedDeposit`: two met (3.6 of 4 pass alone by the count).
The two are now mixed so that every bit reaches the pick (`node::pick_of`, with its test); after it, four at one
moment twice: eight of eight at the first try, 3.5 to 6.0 s from start to acceptance. **What runs 28 and 30
counted as met at the first try was counted with this fault** (their drivers ran on Windows): nine copies and
eight copies were three and two to the pick, and their numbers are a floor, not the form's.

*Built of (a), the third step: a process that stays* (`kpf shell`): the tool's commands, a line each from the
standard input, in one process, the node's connection kept from line to line (one left idle is asked the network
again before it is taken). On a node: four additions, a line each, 2.4 s the first (it connects) and 1.5 s each
after, from the line to the node's acceptance, where a command alone took 3.5 to 6.0 s. What is left of the 1.5 s
is what a command reads at the node, a question after another over a far connection; not looked into further.

**One leg only, as a choice at a position's opening** (asked the same day): not as a kind of position (a second
kind is the thin position family again, and whoever wants a second leg later opens anew). A script that goes over
every leg gets a form for one leg, taken where the position has one at that moment, as a ledger note of one leg has
`KpfResApplyLeft` (1,740) beside `KpfResApplyLeftMany` (4,511). Read after it was said: of the three large ones only `KpfResCallClose`
(7,413 bytes: a call close) goes over six legs; `KpfBackedAnswerRow` (8,061) and `KpfBackedAnswerWithdrawClose` (5,871) answer a point
of one row and have no loop: they are large by the kinds they hold (17.8e's "an operation a script"). **Built:
`KpfResCallCloseOneLeg`**, the 66th script: `KpfResCallClose` with its loop written once, 3,003 bytes; the tool takes it where
the position has one leg. At the engine, in the random positions of round 54's test: every position of one leg is
liquidated by it as by the other, the call and the ledger note the same outputs, in its three forms (as it stands, under
a statement, under a disputed one); a position of two to six legs is refused by it. Six legs a position stay as
they are until options enter a position (17).

**Beside, found by the same run.** The wait of a position at will is the terms' max delay (15.10: the position
writes the time its output landed and a max delay; two such things in a row, then a max delay between two), one
number for a statement's time and for this. Read again after the run: it is 10 s because every run's terms say a
max delay of 100 DAA, not because a script does; terms with a shorter one wait less, and shorten with it the time
a statement has before it is late and what is counted from it (17.4's T). A number of its own would be a place
more in the terms, read by every script that reads them: not done; whoever opens a reserve chooses the max delay
knowing the two. `leg open` sends its payer
a coin first, every time. A plain send whose change is small weighs a quarter of a block.

**Not done.** Any of it. No reviewer read this. The sizes of (c)'s transactions are not counted. Whether
SilverScript writes the two opcodes and the tool the sighash is not tried.

### 15.23 What leverage the form bears (30 November 2026; asked by the founder: a hundred times, and where the wall is; a model, no script)

**It is the terms', not a script's.** What a position is asked at its entry is the maintenance rate and the
tolerance of what its legs are worth (17.4): a hundred times is terms of 0.75 % and 0.25 %, where every run
had 5 % and 0.5 % (eighteen times). No script says a rate; a reserve is opened with its terms.

**The wall is the tolerance, and then the clock.**

- A reserve's rules take the maintenance rate to be three tolerances or more (the rate on the gross is half the
  maintenance rate less three tolerances, and nothing below that: 17.8f). So what an entry asks is four
  tolerances at the least, and the most leverage is one over four tolerances: a hundred at 0.25 %, two hundred
  and fifty at 0.1 %.
- The tolerance cannot be nothing. No script reads a price: a statement says one, and the tolerance is how far
  from the committee's it may be and not be disputed. It is as small as the price's sources agree (two venues,
  the committee's spread), and no smaller.
- The liquidation fee comes out of what a position has left where a liquidation is due (the maintenance rate less the
  tolerance): it is below that, or nobody liquidates.
- **In numbers** (`research_solvency_positions.rs`, the model of 14.2 with its rates made settable; terms of
  0.75 %, 0.25 % and a fee of 0.25 %; an owner that withdraws, takes a way, sets off, straddles, spreads, or knows
  the next price; 1,000 paths each): no user is left unpaid while the price moves no more between two visits of
  whoever watches than the maintenance rate less the tolerance, 0.5 % here (4.5 % at the runs' terms). Beyond
  it: none at 0.75 % and at 1 % a visit; on 15 paths of 1,000 at 2 %; on 93 at 5 %. What is unpaid is the
  reserve's to pay first, out of what it holds (it is asked 1 % of its net, not 5.5 %), and its users' loss
  after.

So the wall of a high leverage is how far the price goes between two visits: a watcher that comes every few
seconds (15.22: a command of a process that stays is 1.5 s) against a price that moves half a percent in that
time. There is no fund shared by all and no forced reduction of the other side (`GOAL.md`, not goals): what a
venue covers by those, here the reserve's holder carries, and a market of a high leverage is a reserve whose owner
chose it. Unlimited it is not: one over four tolerances.

**What moves between two readers, and between two visits: the clock, not the sources** (the founder's word
of 30 November, against the author's first thought of a spread signed with every price: a market's sources
are fixed by its definition, `markets/xag-kas.feed.txt`, so two honest readers differ by when they read and by
nothing else). Measured on one day of this feed (`run/feedlog`: 7,474 readings ten seconds apart, 29 November
09:10 to 30 November 06:26 UTC, a Sunday and a Monday morning: the weekend's thin books are in it and no day of
news is; the day's range 4.1 %), in basis points of the price:

| over | half the moves below | 99 % below | 99.9 % below | the most | above 25 | above 50 |
|---|---|---|---|---|---|---|
| 10 s | 1.8 | 14.4 | 25.8 | 51.7 | 0.12 % of the times | 0.01 % |
| 30 s | 3.4 | 26.8 | 44.8 | 60.4 | 1.18 % | 0.05 % |
| 60 s | 5.1 | 38.1 | 65.1 | 98.3 | 3.52 % | 0.29 % |
| 300 s | 11.0 | 95.3 | 131.7 | 143.1 | 18.1 % | 4.5 % |

The two venues stood 10.8 apart at the middle reading, 24.2 at the 99th of a hundred and 41.7 at the most:
more than the price moves in ten seconds. The price is their middle, so that is no disagreement while both
answer; a reader that one venue did not answer reads half of it off.

- **For a hundred times** (a tolerance of 25, a liquidation due 50 below an entry's level): a watcher that comes every
  ten seconds met a move beyond 50 once in the day; every minute, in 0.29 % of its visits. Two readers ten
  seconds apart were more than a tolerance apart in 0.12 % of the times; a reader of one venue is within it.
- **For the runs' terms** (50 and 450) nothing in the day came near.
- What the tool does that the definition does not say: the feed takes each venue's latest price when it asks
  ("the price at the DAA score t0" is the definition's), so a reader's price is of its own second; and it
  writes nothing where the venues are more than 3 % apart, so whoever watches by it stops there. Neither was
  met in the day (the most apart was 0.42 %). Each venue gives its past by the minute and no finer, so "the
  price of a second" that anyone computes again later is not to be had from them: a reader records as it goes,
  and the tolerance is what two records differ by.

**A price that moves as the feed did, and one that jumps** (1 December 2026; the model's ticks were even:
`with_a_price_that_moves_as_the_feed_did_and_with_a_jump`, in `research_solvency_positions.rs`). A visit's move
is drawn from what the feed moved in a visit's time (the log grown to 13,108 readings, 37 hours to 30 November
22:29 UTC, a range of 5.9 %; over 10 s the most was 51.7 basis points still, over 300 s 143.1), eighty visits a
path, a thousand paths an owner, the six owners:

| | a visit every 10 s | 30 s | 60 s | 300 s |
|---|---|---|---|---|
| the runs' terms (5 %, 0.5 %): users unpaid | on none of 6,000 paths | none | none | none |
| a hundred times (0.75 %, 0.25 %): users unpaid | none | none | none | on 1 of 6,000, 1.0 KAS |

With a jump besides, either way, in one visit of eighty in each of the two markets (so on most paths; an owner
that only withdraws, 1,000 paths; unpaid on so many paths, and what is unpaid on such a path: the mean and the
most, in KAS; at a visit every 10 s, the three other times within three paths of it):

| a jump of | the runs' terms | a hundred times |
|---|---|---|
| 1 % | none | 1 path (0.4) |
| 2 % | none | 6 paths (2.9; 9.4) |
| 5 % | none | 13 paths (13.1; 36.4) |
| 10 % | 2 paths (1.3; 1.5) | 15 paths (31.7; 81.4) |

- As the feed moved, how often somebody watches did not matter at the runs' terms, and at a hundred times a
  watcher every minute was enough on those 37 hours.
- A jump is one visit's whatever the time between visits: what it is held against is the maintenance rate less
  the tolerance (4.5 % and 0.5 %), not the watcher. Beyond it a position owes more than it holds, the reserve pays
  out of what it holds, and users are unpaid on the paths where that is not enough: about one path in a hundred
  at a hundred times, by some tens of KAS of a reserve that began with 500. Who loses first is the reserve's holder
  (the model counts users unpaid, not what the owner lost).
- What the model does not have: a jump that comes with others (a day that moves 10 % in an hour is many jumps),
  a ledger larger than the reserve's coins bear, and a watcher that fails. The numbers are of its users (one to
  forty units a leg at 10 and 25 KAS) against its reserve.

**Two readers of one grid time: the chain's clock, not the wall's** (2 December 2026; the founder's word: regions
differ, so a reader judges by the DAA score of its tip as it receives; a measure, nothing built). A grid time is the
tip's score crossing a multiple of 100. Over three hours (1,080 grid times; the node asked its score once a grid time,
the price read at the grid time and again 0.5, 1 and 2 seconds after it), in basis points of the price:

| two readings | half below | 99 % below | the most | above 10 | above 25 |
|---|---|---|---|---|---|
| of one grid time, 0.5 s apart | 0.87 | 7.24 | 19.62 | 0.37 % of the grid times | none |
| of one grid time, 1 s apart | 0.88 | 7.42 | 20.93 | 0.37 % | none |
| of one grid time, 2 s apart | 1.03 | 7.42 | 19.62 | 0.46 % | none |
| a grid time apart (10 to 20 s: what the tool does today) | 2.33 | 14.70 | 27.35 | | 0.09 % |

- Read by grid times, two readers are half as far apart at the 99th of a hundred, and none was a tolerance of 25
  apart (terms for a hundred times); a tolerance of 10 would have been passed in four grid times of a thousand. The
  first hour and a half were calmer (the most 8.4): a number of one afternoon.
- The score goes 10.06 a second at the middle and 7.3 to 12.5 over ten seconds: grid times are eight to fourteen
  seconds apart by the wall's clock. Every reader sees the same score, so that is no disagreement.
- A reading takes 0.18 s at the middle, 0.65 at the 99th, 2.1 at the most.
- The two venues stood 10.9 apart at the middle and 39.8 at the most: more than two readers of a grid time. What a
  reader that one venue did not answer reads is half of that off: the rule where the venues part matters more
  than the clock.
- Built of it (2 December; no script): the feed reads at each grid time and writes its number
  (`tools/feed/xag_kas.py --tick 100 --kpf PATH --node URL`; three grid times on the testnet); the loop holds a
  statement whose time is a grid time's to the feed's reading of that grid time, before any reading near in time
  (`executor run --price-log`; a test). Not built: a statement that says a grid time and price of itself
  (its user gives `--t0` and the price). What that leaves: a price as old as a grid time and a max delay, which a
  stater chooses to use or not.
- Built after it (2 December; no script): `kpf node daa --follow MS` says the node's score again every so many
  milliseconds on one connection, and the feed's `--tick` listens to it (grid times 20 DAA apart read without one
  missed, 21 in 40 seconds); a statement with `--feed-log FILE` and no `--t0`, no `--prices` is of the feed's
  last grid time and at its reading (a test: it is the statement its user would have given by hand; a feed whose
  last grid time is eight seconds old states nothing). The score counted on by a clock between two askings ten
  seconds apart was off by more than 20 DAA at one asking in ten (it goes seven to twelve a second): a grid of
  two seconds is listened to, not counted. On a node (`docs/LIVE-32.md`): a leaving stated at the feed's last
  tick was accepted in 4.1 s and applied by the loop on the same log in 7.2 s.
- **Two readers that do not share a clock, at grid times 20 DAA apart** (2 December; two processes of the feed, each
  listening to the node on a connection of its own, twenty minutes, 581 grid times both read, none missed, four
  read by one alone): the same price at 31 % of the grid times; apart by 0.37 basis points at the middle, 7.27 at
  the 99th of a hundred, 15.54 at the most; above 10 at 0.69 % of the grid times, above 25 at none. The grid time
  reached them 0.14 s apart at the middle and 0.85 at the most. One machine and one node: two regions add
  what a block takes to cross between them.
- **A grid of 100 DAA does not fit a max delay of 100**: a statement lands within its max delay of its time, and
  the last grid time is fifty DAA old at the middle and a hundred at the most before the statement is built: half
  of them would land late. So the grid is a fifth to a half of the max delay (20 to 50 DAA: a reading takes 0.2 s
  at the middle, 0.65 at the 99th), or the max delay twice the grid. A grid of 20 DAA is what the tool reads now (above): the last
  grid time is two seconds old at the most when a statement is built. A market's definition is still to say its
  grid.

**How many positions are liquidated a second** (2 December 2026; arithmetic on what the testnet's runs weighed;
asked after the survey: the model takes every position to be visited every ten seconds). A block takes 500,000
of compute mass and of storage mass, ten blocks a second.

| a transaction | compute mass | storage mass | a block takes |
|---|---|---|---|
| a liquidation stated (`position liquidate`) | 4,658 to 5,687 | 9,871 to 14,769 | 33 by storage mass |
| a statement applied (`statement apply`) | 6,989 to 7,100 | 15,914 | 31 |
| a ledger note applied to the reserve (`reserve apply-note`) | 6,675 | 2,976 | 74 by compute mass, and one a reserve |
| a call close (`reserve call-close`) | 11,964 to 15,028 | 282,596 to 300,757 | **one** |

- Where a reserve is not called, some 300 liquidations are stated a second by the blocks' room, and no more than ten
  for every copy of the script that states them (a copy serves a transaction a block: 15.20). The liquidations of
  different positions meet nowhere else.
- **Under a call a close weighs three fifths of a block: one a block, ten positions a second**, whatever the
  copies. A called reserve of a thousand positions is liquidated in a hundred seconds, of ten thousand in seventeen
  minutes. On the feed's log the price moved 0.98 % in a minute at the most and 1.43 % in five: within the
  runs' 4.5 %, and beyond the half a percent of terms for a hundred times after the first few hundred positions.
- A ledger note applied spends its reserve: what a reserve's users are paid goes one transaction a block a reserve.

So the wall of a large reserve at a high leverage is here as well: its size is held by what a call can close
before the price has gone the maintenance rate less the tolerance. Lighter call closes are the last
phase's (17.8j: `KpfResCallClose`, the heaviest transaction of the form).

**What an order that rests costs whoever is late** (2 December 2026; the feed's log, 43 hours, every reading a
start; a measure). An order rests at the price of the moment plus a spread; its maker sees the price as others
do and is so many seconds late in taking it off (a transaction to a block, and a position's max delay of ten
seconds where it moved just before); it is taken where the price has gone past it. In basis points:

| late by | no spread: lost a start | a spread of 5: taken in, lost a start | a spread of 10 | a spread of 25 |
|---|---|---|---|---|
| 10 s | 1.35 | 7.7 % of the starts, 0.22 | 1.3 %, 0.05 | hardly ever |
| 20 s | 1.99 | 14.3 %, 0.55 | 3.7 %, 0.15 | 0.1 %, 0.01 |
| 30 s | 2.47 | 18.7 %, 0.86 | 6.1 %, 0.29 | 0.3 %, 0.02 |
| 60 s | 3.47 | 25.9 %, 1.64 | 11.8 %, 0.74 | 1.2 %, 0.10 |
| 300 s | 7.33 | 36.4 %, 5.22 | 26.2 %, 3.66 | 8.5 %, 1.25 |

So whoever quotes within ten to twenty seconds of the price holds an order at a spread of five to ten basis
points for a fraction of a basis point a quote; a maker a minute late asks 25. This is the book's own price
of a grid time and a max delay: the max delay of ten seconds is of the order of what a market maker's spread already
is on this feed, and a grid of ten seconds by the chain's clock (above) is no worse than that.

**A jump in every market at once, and a crowd of one way** (2 December 2026; asked after a survey of what
venues have: every market is quoted in KAS, and a reserve counts a market at a time; `a_jump_in_every_market_at_once`).
The same paths, a visit every ten seconds, a jump in one visit of eighty; users left unpaid, of 1,000 paths:

| | a jump of 5 % | 10 % | 20 % |
|---|---|---|---|
| the runs' terms: a market at a time | none | 2 (1.3 KAS a path of those) | 10 (41.6) |
| the runs' terms: both markets at once, the same way | none | 7 (4.4) | 12 (40.6) |
| both at once, and seven legs in ten long | none | 3 (1.3) | 8 (37.5) |
| both at once, and nine legs in ten long | none | 6 (0.9) | 7 (43.1) |
| a hundred times: a market at a time | 13 (13.1) | 15 (31.7) | 16 (68.3) |
| a hundred times: both at once | 12 (12.8) | 13 (31.1) | 13 (71.1) |

A jump in both at once is a few paths worse at the runs' terms and no worse at a hundred times; a crowd of one
way is no worse. What holds it is an entry's gate: a reserve takes a leg only where it holds its requirement on
what its ledger then comes to, and a crowd of one way is refused once the reserve's coins are what its net asks.
What the model does not count is unchanged: the owner's own loss comes first, and a market of one way stops
taking entries rather than failing its users.

**Not done**: a day of news (the log goes on: `run/feedlog`); the feed's rule where the venues part. (The tool
opens no reserve on terms with a maintenance rate below three tolerances since review T23: 17.8f.)

### 15.24 An offer and a bid that cross are filled by anyone (30 November 2026; the second writing, after one reviewer read the first on paper; `meet`, `hit` and the loop built, read at the engine by a second reviewer, and on a node in live run 31; a part built after it, read at the engine by a third, and on a node in live run 32; an order's end not built)

**Why.** The founder's words: an order is put on the chain and whoever is on the other side picks it up at its
limit; can that not happen by itself; what KOB's basic experience has should be covered. What there is: an
offer (15.13: a position with its price, taken by whoever pays it) and a bid (15.14: coins that wait for a
position, filled by a position's user). Each rests and is picked up by an act of the other side. **Two that rest
and cross stay as they are**: an offer's taking asks the taker's signature, a bid's fill the user's.

**The form: `KpfBidMatch`, a script of its own** (the 67th; the bid's script is 4,808 bytes and an entry more
would be carried by every fill). Two entries.

**`meet(who, ageb, slotLen, terms, leg, moving, b, ask, f)`: nobody signs; anyone sends it.**

- *The three objects.* The position at `who[0]`, the bid at `who[1]`, the offer's note at `who[2]`: three
  inputs, no two the same, all three under the position's id (a bid is written under the anchor's id, a note
  under its position's: the registry's). **Three inputs under that id and two outputs**: the position and the
  bid. Every other script that spends one of the three asks another count (an offer one and two, a taking two
  and one, a fill two and two, a part two and three, `off` one and none, a bid's opening one and two), so none
  runs beside it, and a fourth object under the id is refused by the count.
- *Of the position and the bid, every line of a fill* (`KpfBidHit.hit`): the position as it stands, of one
  futures leg; the bid's state of its eight fields; the leg of the bid's terms, market, scale, limit and way;
  `size <= left`; the price above nothing and within the leg's limit; the position's output holding its coins;
  `pay`, what the bid pays by its own rule (the coins, and what the leg is worth at the bid's price less at its
  entry, less the leg's fee to `upto`); the leg's fee within `fmax`; the coins within `cmax` a unit; `pay` at
  least `floor` a unit, at least a note's least, and at most what the bid holds less a note's least; an input
  `f` that landed at or after the position's time.
- *Of the note, every line of a taking* (`KpfOfferTake.take`): it is the note of this position's state as it
  stands, of its user's key, at the price `ask`; `ask` is a note's least or more.
- *It crosses*: `ask <= pay`.
- *What is paid, and where.* `fee` is the least of: the terms' least fee of a keeper (nothing where that reads
  below nothing), a note's least, and `pay - ask`; **and nothing where the bid's key is the note's key** (a
  wash is matched, and nobody is paid for matching a user with itself).
  - the position's user: `ask` and what the note's output held, to its key, at the position's place from the end
    (15.13, Y1);
  - the bid: written again as a fill writes it, **always** (a fill ends no bid: with no unit left it stands
    until its key takes it off), with `left - size` and holding at least what it held less `ask` and `fee`;
  - whoever sends: no output of its own. It has what the transaction leaves, and the three lines above leave
    it `fee` and no more.
  So a user is paid what it asked, a bidder pays `ask` and at most a keeper's fee where it bid `pay`, and
  what is between the two limits beyond that fee stays the bidder's.
- *Written*: the position with the bidder's key, its time as a taking and a fill write it; the bid; the note
  spent.

**`hit(...the same..., s)`: the user signs, and is paid what the bid pays.** A user whose position stands
offered and who sees a bid above its price cannot take it by a fill (the note would stand, and a fill counts
two inputs under the id): it would take its note off and then fill, and a sender's `meet` between the two
pays it `ask`. `hit` is `meet` with the user's signature: the note is spent, the user is paid `pay` and what
the note held, the bid is less by `pay`, and there is no fee.

**The two leaves, as they are.** The note is the user's leave to hand the position to whoever pays `ask` (it
signed the offer). The bid is its bidder's leave to pay for any position of its template, handed to the key it
names; a bid's opening asks no signature, so that key is whatever its opener wrote, as in a fill today. A
position handed to a key nobody holds keeps its leg in the reserve's ledger (N11): a fill has that already, the
coins behind it are the opener's, and a call closes any position. What is new is who chooses the bid: in a fill
the user, in a match whoever sends. The user agreed to "whoever pays `ask`".

**What a match is not.**

- *No price or time priority.* Whoever sends takes any pair that crosses. Nobody is bound beyond its limit;
  the bidder, not the user, has what is between (a venue gives it to whichever order came second; a script
  cannot tell which did in a way a bidder cannot refresh).
- *No wait of its own.* A taking, a fill and a match are at will: they ask an input that landed at or after
  the position's time, and write as its time the later of what it was and the landing of the position's input
  and a max delay. A position that stood a max delay before it was offered is matched in the next block: its own
  output shows its time (live run 31: two met by a loop whose coins were all older). One that was changed
  within a max delay of its offer is matched by a sender that holds a coin which landed since its time, and by no
  other until that time has passed. **A user takes its offer back
  by `off` and by nothing else, and `off` races a match** as it races a taking today; with senders watching,
  the race is lost more often.
- *A note is of a state, not of a position* (Y6). A position whose state comes back (handed over and back with
  its time unmoved) is offered again by its old note; an offer made again at another price where the position's
  time does not move leaves two notes of one state. The tool takes the old note off before it offers again.
- *Whole positions, and parts by a script of their own* (below: `KpfBidMatchPart`). A part's fee is a match's:
  the first writing's "by the units, so that a sender is paid once in all" did not hold (review T25).

**Who sends, and what it must be able to read.** `kpf bid match` by hand; `executor run --jobs match` in the loop
(the lowest ask against the highest bid that pays it; one transaction a pair); a user's own process for its
own orders (the user by `hit`; a bidder's process by `meet`, for a fee of its own coins back). **A sender
builds the transaction from the position's terms, leg and moving part, and a note says only their hash**
(15.13: "whoever offers gives the account's file with it"). So `offer place` writes them into the payload of
its transaction (372 bytes; no script reads a payload), and whoever follows the chain's transactions has
every offer; a bid's fields are in its opening's and its fills' signature scripts already. Until that is
built "anyone" is whoever was given the file.

**An order's end after its time (the second step; KOB's "good till"). To be written again before it is
built**, with what the reviewer said: the tip of whoever clears is in the order's own state (as KOB's
`refundTip`: nobody shows the terms beside a note) and is at most what the order holds less the least a
payment is; a bid has a time already (`upto`, 15.19) and may need no ninth field; the time is soft (an order
past it is matched until somebody clears it: as in KOB, and to be said to users); a note's and a bid's state
change, so a new library and what stands under the old one moved by hand; the proof (an input that landed at
or after the time) is sound.

**Not in "basic", and not here**: conditional orders (KOB's `Cond` and `Ifd` families).

**Read by one reviewer on paper (the first writing): one High as written, eight Medium, three Low.**

| | What | What was done |
|---|---|---|
| M1 (high as written) | the first writing ended a bid with no unit left "as a fill does": a fill ends none, and with no output of the bid its coins were the sender's | the bid is always written again |
| M2 | the sender's fee was a sentence and no bound: copied from a fill's line, the sender had all that is between | `fee` and the bid's least, as above |
| M3 | the counts, the three ids, the distinct places and half of a fill's lines were not said | said |
| M4 | anyone met a user with itself and was paid for it | no fee where the two keys are one |
| M5 | a user could not take a bid above its own offer without being met at its offer first; and what is between is the bidder's, which the first writing denied | `hit`; said as it is |
| M6 | nobody but who has the position's file can build a meeting | the offer's payload; said |
| M7 | "an order rests a lateness before it is met" was not so; two notes of one state | written as the scripts have it; the tool's `off` before an offer |
| M8 | the second step: where the clearer's fee comes from, its bound, the soft time, the migration | to be written again |
| M9 | a part's fee, farmed by cutting | pro rata, when parts are written |
| M10 | "the key is of whoever put coins behind it": a bid's opener writes any key | said as it is |
| M11, M12 | "each of the two has its fill by it": only the user has a fill; twins of a position are taken by one note | corrected; said |

Not decided from reading, by the reviewer or the author: what a meeting weighs (to be counted at the engine
before anything else is built on it); whether the node lets a meeting of a higher fee replace an `off` that
waits; whether an input's DAA score is its accepting block's (a bid and an offer of one block).

**Built (the first step).** `KpfBidMatch` (4,032 bytes, the 67th script; `match`, `hit`, `release`),
`Position::met`, `thin_build::bid_match`, `kpf bid match` and `kpf bid hit`. A match is 6,004 bytes: the position, the
script's copy, the bid, the note and the sender's coin in; the position, the copy, the bid, the sender's change
and a filler of its own, and the user's payment out (six: the filler keeps the payment at the last place). At
the engine (`auditT21_board`, three tests): an offer at 35 and a bid that pays 40 for the
position are matched by a third key, which alone signs; the user is paid 35 and what its note held, the bid is less
by 35 and the terms' keeper's fee, and the sender's change is its coin and that fee less the network's and the
copy's; refused: the user a sompi less, the bid left a sompi less, the position to the sender's key, a fee or an
ask a sompi off the rule's, the bid left a unit more, `hit` without the user's signature, an ask above what the
bid pays, the note of another position's state, an input that landed a block before the position's time. A bid
and an offer of one key are matched and no fee is taken (a sompi of one is refused). `hit`, signed by the user,
pays it 40 and takes no fee. At exactly what the bid pays the two match for no fee. At the command line: `meet`
by a key that is neither the user's nor the bidder's; `hit` by that key refused.

**Anyone can build a match already (M6, read again).** Every transaction of the tool says the states of
the objects it makes in its payload (15.16; `--no-publish` leaves it out), and `registry sync` writes their
files from the chain: an offered position, its note and a bid are in the folder of whoever follows the registry.
15.13's "whoever offers gives the account's file with it" was written before that.

**The loop**: `executor run --jobs match` (or `all`). After a round's other acts, each offered position of the
reserve is held against every bid in the folder by the rule (`Position::met`), the bid that pays most for it is
taken, the matches that leave the sender most go first, and a bid is matched once a round. What a match leaves
the funder is its fee; one that leaves nothing is sent as well (the fee of the network is the funder's: a loop
that is to send only what pays is told `--jobs` without `match`).

**Read at the engine by a reviewer (T24; the script as built, the model, the builder, the loop): nothing
High, nothing Medium.** Every statement of a fill and of a taking is in a meeting, or is one of the thirteen
that the rule changes (the counts, the two signatures, what is paid and what the bid is less by). On 505
random cases (a keeper's fee from below nothing to the largest number, what is between from nothing to a note's
least and beyond, one key behind both in 138, the bid holding exactly what it pays and a note's least in 201)
the model's fee, payment and the bid's remainder are the script's to the sompi, each refused a sompi off, and
the sender's gain is the fee less the network's and the copy's on every one; 145 of `hit`. Two meetings in one
transaction, a bid met by two positions, a fourth object under the id, a fill beside a meeting of the same
three: refused. Its 19 tests are `auditT24_meet`.

| | What | What was done |
|---|---|---|
| K1 (low) | the loop sent meetings that leave it nothing: 0.014 KAS lost each, and anyone writes a pair that crosses for nothing | `--match-min` (0.02 KAS where none is said): a meeting that leaves less is not sent by the loop |
| K2 (low) | the builder showed the time by the sender's first coin only | by any of its coins; said above who meets "in the next block" |
| K3 (low) | two notes of one state gave the loop one position twice a round | a position once a round |
| K4 (low) | the outputs of a meeting were said as five | six |
| K5 (low) | a meeting reads nothing of the reserve (a called reserve's position is met, as it is filled and taken); the fee is waived by the keys alone (a user of two keys pays it) | said here |

What a match weighs: 6,004 bytes, a compute mass of 9,494, a storage mass of 6,226 (a fill 6,521 bytes and
10,651; a taking 4,670 and 8,590). Forty-one of them a block by their bytes.

**On a node (live run 31, `docs/LIVE-31.md`).** Two offers below two bids were met by a loop of a third key 6.2
and 18.7 s after each offer was accepted; each user was paid its ask and its note's 5 KAS to the sompi, the bid
was less by the ask and 0.1 KAS, and the loop's key gained 0.084 a meeting. Two offers above the bids stood
untouched for five minutes. A user's own `hit` on a bid opened above its ask was accepted 6.9 s after the bid
and paid it what the bid pays; the loop, a round behind, found the pair spent. A bid and an offer of one key
were not met by the loop ("below --meet-min").

**A part (built after the run).** `KpfBidMatchPart.match`, a script of its own (2,363 bytes, the 68th), sent by
anyone and signed by nobody: where a bid still takes fewer units than an offered position has, **those units, all
of them and no other number** (whoever sends chooses none), go to the bidder with their part of the coins; the
rest stays its user's and a note is written that offers it for the rest of the price. Every line of
`KpfBidHitPart.hit` and of `KpfOfferTakePart.take`; three inputs and four outputs under the position's id. The user is paid
the part of what it asked, rounded up; the bid is less by that and by **a match's fee** (the terms' keeper's
fee, a note's least at the most, no more than what is between, nothing where the bid is the user's own). A
user's own match of a part is its fill of a part (`bid hit --units`), after which it takes its note off.
`kpf bid match` and the loop take the script of a part by themselves; the tool writes no part and no rest below its
floor of 5 KAS (`--small`). A part match is 4,457 bytes.

**Read at the engine by a reviewer (T25; the part as first built, its fee a part of the keeper's fee by the
units): nothing High; two Medium, both of that fee.** Its 20 tests are `auditT25_meetpart`: every line of the
two `part` entries is in it or is one the rule changes; 66 changes of one output or one field, each refused;
520 random cases in four scales, the model's to the sompi, and for each accepted one the same units by
`KpfBidHitPart.hit` and by `KpfOfferTakePart.take` pay what this pays; a chain of parts (two quick meetings, then one a
max delay); six other entries beside a part meeting of the same objects, each refused.

| | What | What was done |
|---|---|---|
| P1 (medium) | "a sender is paid once in all" was not so: a part's fee was by the units of the position **as it stands**, and the last meeting of a position is a whole one: ten units met as nine parts and a whole paid 2.93 keeper's fees | **the fee of a part is a meeting's**, and it is said as it is: each meeting, whole or part, pays its sender a keeper's fee at the most, out of its own bidder's price. A fee by the units was no bound in all, and left a bid of few units against a large position to no sender (a loop sends nothing that leaves it less than its costs) |
| P2 (medium) | a sender with a bid of its own cut the position first, and another bidder's one unit then paid a larger part of the fee | with one fee a meeting there is nothing to raise: a bidder pays a keeper's fee at the most for a meeting, cut first or not |
| P3 (low) | a position of some 38 lots or more at a scale of 10^8 is refused by the script's own arithmetic (a remainder times the units beyond 63 bits), as a bid's part and an offer's part refuse it; the model counts in 128 bits and takes it | said: such a position is met whole, or sold in parts by its user's own split first |
| P4 (low) | `meet` wrote a part and a rest below the tool's floor | held to it, as a fill and a taking of a part |
| P5 (low) | the trade the index reads off a meeting is said at the bid's price, where the user was paid its ask | not corrected: within what is between the two limits |
| P6 (low) | a part meeting carries the note on, and weighs by what the note holds: with a note of 0.2 KAS 212,612 of a block's 500,000; of 5 KAS, the tool's, some 20 fit a block; a whole meeting 41 | said |
| P7, P8 (low) | a part, a rest and a note each at the script's least are refused by the builder as too small to mine together; a loop given its scripts as files without this one fails that pair each round | said |

**A part on a node (live run 32, `docs/LIVE-32.md`).** One account of four units offered whole and three bids of
one, one and two units: the loop met a part, a part, and then the whole of what was left, 8, 22 and 15 s after
what made each possible; the user was paid a quarter of what it asked, then a third of the rest, then the rest
and its note's 5 KAS; each bid less by that and 0.1 KAS; the loop's key gained 0.084 to 0.086 a meeting, to the
sompi of its balance. A part meeting weighed 18,505 and 20,165 of storage mass with the note of 5 KAS.

**Not done**: an order's end after its time (15.24a); a bid opened within a max delay of a match of the same
position.

### 15.24a An order's end after its time, and what a loop does not see (30 November 2026; on paper; not built, and why)

**State, 2 December 2026** (this heading's words are of its day): the end not built; `--begin-from` built. (`THREAT_MODEL-WHOLE.md` 5.4)

**An order's end** (15.24's second step, written again with its reviewer's M8). Today an order stands until
its key takes it off, or, an offer, until its position changes. KOB's orders say a time, after which anyone
clears one for a tip; until somebody does, it is filled: a soft end. What the same would take here:

- *A bid* needs no new field. It says a time already (`upto`, to which a fill counts a leg's fee: 15.19), and
  its template is the hash of its terms and its leg's market, scale and limit: whoever clears shows those, the
  script reads the terms' keeper's fee from them, and after `upto` (an input that landed at or after it) the
  bid is spent, its coins paid to its key less that fee, the fee at the most what the bid holds less the least
  a payment is. One entry (a script of its own, as a match is). A bid that says no time (`upto` of nothing,
  which a bid for legs of no fee says) has no end but its key's.
- *An offer* needs two fields in its note, a time and a tip: a note says the hash of its position's state and
  not the terms, and a position that changed since leaves nobody able to show them. A note's state is hashed by
  `KpfOfferPlace`'s four entries, by `KpfBidMatch` and by `KpfBidMatchPart`: six places, the tool, and every note that
  stands under the library before.
- *What either gives*: an order of a user who went away is cleared by somebody else, and until it is, it is
  matched at its limit, as today. No script holds "not after".

**Not built.** An order that stands until it is taken off is a rule a user can hold in its head, and what an end
adds is a keeper's errand and a soft promise. The bid's half is small and is the first to build if it is
asked; the offer's half changes a state six scripts hash. The founder's word of the day on a larger thing of
this kind (15.26): it may only make things complex.

**What a loop does not see.** A loop's folder is the registry as the chain showed it since the folder's
reading began: it follows the chain's accepted transactions from a block it remembers, and a node keeps a day
and a half of them. A loop that starts today has no order written before it, unless it is given its file; one
that stood still for two days begins again (`--from-now`). So "anyone meets a crossing pair" is anyone that
was following, or was handed the two files: a maker whose order should be matched by loops that come later says
it again (takes it off and offers anew), or gives its file.

**A folder that begins from another's (built; on a node).** `registry sync --dir NEW --begin-from DIR`: the
files of the objects that stand in somebody's folder (an index's, another loop's), its templates and its place
in the chain are copied, and the reading goes on from that place. Nothing of the other folder is believed: an
object's file is held to the node where it is used, and the place is one of the chain or the reading fails. What
the other folder left out is not seen: that costs the new loop a match, not a coin. On the testnet a new
folder began from the folder a loop left three hours before and read to the present: 12 objects standing, 36
gone since; the node was asked the ids of 584,418 transactions of the chain, 50 MB in 93 calls. That is what
three hours cost, and a day and a half is ten times it: a folder to begin from is better a recent one.

**On the covenant index (17 December 2026; docs/DESIGN-OPTIONS.md, "As built, the covenant index", decisions 128 to
136).** A folder no longer follows the chain's accepted transactions. It lists what stands under the library's and
the registry's ids (`getUtxosByCovenantIds`, rusty-kaspa v2.3.0, a node run with `--utxoindex --covenant-index`) and
walks the library's copies back from where they stand to where they stood, each transaction asked by the landing its
output or its spender's input shows (`getTransactionsByAcceptingBlock`). A folder away for hours reads the registry's
operations of those hours, not the ids of every transaction of the chain; a reorganization is found by the outputs
(an input of a transaction read stands again, or another spends it, and the node no longer gives it at its landing).
What the node no longer keeps is still not seen: a folder begun at the present knows what was written before it from
files only (`--begin-from`, a file given, `registry read-tx`).

### 15.25 What a user holds, brought into one position (30 November 2026; the tool's; built; on a node after live run 31)

**Why.** A venue has one position a market: every fill adds to it and its entry is the average. Here whoever
buys is handed a position, and holds as many positions as it bought; the founder's words: bringing legs together
looks needed, and what is rounded matters where they change hands often. The two acts exist (15.2 a join of two
positions of one user under one reserve; 15.15 two futures legs of one market and way made one) and are the
user's own: its signature, nobody else's part. What was missing is that they follow a buy by themselves.

**`position merge --net --position A --with B --reserve S`.** The join, then a merge of every two legs that can be made
one, a transaction each, by the funder's key. With `--submit` and a node it tries the join again every five
seconds for `--wait-for` seconds (60 where none is said) and waits for each transaction to be in a block before the
next; without, it builds the join and says what it would make one after. A process that stays (`kpf shell`)
runs it after a buy.

**What it waits for, which no tool shortens.** A join asks that the two positions and the reserve each stood a
max delay (15.10: a position just bought, ten seconds at the runs' terms), and it spends the reserve: a reserve that
takes an entry or a ledger note in every max delay takes no join (F103, left as it was). Until then the user holds its
legs in two positions: each is asked what it is asked alone, and a gain of the one is no margin of the other. A
merge waits for nothing but its position's time.

**What is rounded.** Units are whole lots, and a merge's entry is the price at which the sum is worth what the
two were worth at theirs, rounded against the user: under a sompi a unit of the leg's scale. A thousand merges
of ten lots cost their user under 0.0001 KAS in all, and a reserve's ledger reads lower by it after the leg has
closed, never higher. So it is no cost worth a rule; it is said so that it is not found later as a loss.

**On a node (after live run 31, with its library and reserve).** The bidder of that run held two positions it had
been handed by two meetings, one unit long each from 17.01 and from 17.02. `position merge --net`: the join (5,164
bytes, compute mass 8,834) and then the merge (3,941 bytes, 7,241), both accepted, 16.1 s from the command to
its end: one position of two units long from 17.015. The two positions and the reserve had stood for an hour: the
wait of a join was not met.

**Several positions, and what "tidy" comes to.** `position merge --net --position A --with B --with C ...`: the positions
joined one after another, and after every join the legs of one market and way made one, so that many positions of
a few markets fit the six legs a position has (a join of more than six legs in all is refused, and the legs are
made one before the next). What it makes of whatever a user holds under one reserve: **one position, a leg a
market and a way**. What it does not do, because each is a choice and not a tidying: a long and a short of one
market stay two legs (they are asked what they can lose together, 17.4, and each pays its own fee: to end both
is a close, a statement); a leg is not moved to another position (that is a split, a statement, 16.2); legs
under two reserves are two positions.

**`buy --into FILE`, `sell --into FILE`.** An order that opened says the user's own position: once its taking is
sent, what it was handed (the position of the order's folder whose user is the funder) is merged into it by
the same command, which waits for the join as `position merge --net` does (`--wait-for`). Without a node it says what it
would merge. On no node.

**On a node again (live run 32).** A bidder's three positions of one, one and two units, merged twice into
one of four. In the first merging the merge was accepted by the node and was in no block a minute and a half
later, the join's position still standing; the command now sends its last step again where it is in no block
after 20 s. The second merging: 11.7 s.

**`--into` and a join that waits, on a node (after live run 32, `docs/LIVE-32.md`).** A buyer holding two
positions bought one unit more at the market with `--into` its first: the taking, a join that was refused once
for its max delay (3.5 s short) and taken at the next try, and the merge: 27.1 s for the one command, one position
of two units after it. Three positions of one unit in one merging (`--with` twice): two joins and two merges,
the second join refused once for its max delay: 27.5 s, one account of three units.

### 15.26 A price that two committees of three signed (30 November 2026; on paper, the second writing, after one reviewer read the first; **not to be built**: the founder's word after it, "not sure it is a good plan; it may only make things complex")

**Why.** A market names one committee, and that committee's quorum is its market's price: one that lies takes
every position of its markets, and a third of its weight stops them (`DESIGN-COMMITTEE.md` 7). A committee has
fifteen members at the most (a node admits fifteen signature operations an input), and anyone makes a
committee and a market of it. The founder's words: up to three committees chosen by themselves, matched at
random an epoch; where one is stuck, the others go on with what the book needs.

**What makes it small.** A committee's id is read as a covenant's id in three places of the library and no
more: `KpfPriceWrite.write` and `KpfPriceWriteExpiry.write`, which are spent beside a committee's epoch table spent by its
`attest` and write a price note of that committee, and `KpfFeePay.pay`. Everything else takes it as 32 bytes: a
reserve's id is a hash of it (`KpfResOpen`, `KpfBackedOpen`), an entry holds it to that id, and whoever reads a
cited price compares the price note's with it (`KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtAnswerPrice`, `KpfResAnswerPrice`, `KpfResWriteExpiry`). So a second
way of writing a price note is a second kind of committee, and no script that reads one changes.

**The form: a set of three committees is a committee of its own id.**

- *The set's id*: `S = blake2b("kpf-set-1" + A + B + C)`, the three committees' ids in rising order by a
  function the script and the tool share (four numbers of eight bytes each, as `KpfResAnswerPrice` compares keys:
  to be written out, since two strings that differ in a chunk of nothing compare equal there). No covenant has
  the id S, and no set a committee's.
- *`KpfTNote2.note(u, v, n, A, B, C, mkt, t0, owner)`*, anyone. The inputs `u` and `v` are epoch tables, each
  spent by its `attest` for the market and the time, **under two different ids of the three** (the ids are
  compared, not the inputs: two tables of one committee write nothing). Their prices `pu`, `pv` and spreads
  `su`, `sv` as `KpfPriceWrite` reads one. With `lo` the lower price and `s` the larger spread:
  `(the higher - lo) x 10,000 <= s x lo` (so where one is nothing both are); the price note's price is
  `(pu + pv) / 2` rounded down; **its spread is `su + sv`**. The price note is
  `blake2b(9, S, mkt, t0, price, spread)`.
- *`KpfTDay2.write`*: the same twin of `KpfPriceWriteExpiry.write` (a day's price note has its own tag).
- *A market of a set* says S where it says its committee, and its reserve's id is of S.
- *The fees: three pools, and no payment of three at once.* A library has one fee pool, of the committee its
  genesis names, whatever market an operation was of. A library made for a set has three, of A, of B and of C;
  `KpfTSweep3` moves a third of what a copy gathered into each; `KpfFeePay` as it stands pays each committee
  alone, beside its own table. Nobody is paid twice and nobody waits for another.

**What it gives, as it is.**

| | one committee | two of three |
|---|---|---|
| a market stops where | a third of the committee's weight does not sign | two of the three do not sign; or no two are within the larger spread of each other; or fewer than two have a table that holds the time (a table ends an epoch after its own, and is retired by whoever is paid for it) |
| a false price needs | the committee's quorum | the quorums of two committees, **for a price further than about one and a half spreads from the true one**: nearer than that one committee and whoever writes the price note suffice |
| members behind a price | fifteen at the most | thirty at the most (two attests) |
| a member that signed a false price | charged, judged, slashed | the same: a signature is over its own committee's id, and nothing of a charge reads a price note. A lie of two is two charges |

- **The spread a set's market counts with is the sum of two.** Whoever writes a price note takes, of three true
  prices, the pair that suits it, and each attest lets it place its price anywhere its signers are within the
  spread of. So a price note says `su + sv`, and a market of a set takes a tolerance of four times that or more (the
  readers ask `4 x spread <= g`): 80 basis points at spreads of 10, where a market of one committee takes 40.
  Two true price notes of one time differ, as two of one committee do today (15.5).
- **A set is as good as its two weakest.** Three committees of one hand are one; a known one beside two of
  nothing is the two of nothing. No script sees a committee's stake, and a committee is made with a member of
  1 KAS and a quorum of just over half. **A set is not changed**: stake leaves after its exit time, and a third
  that died leaves a market of two of two for good. "Where one is stuck the others go on" is so once.
- **A time is answered while two tables hold it.** Each committee has its own epochs. A set is made of
  committees whose epoch is at least the market's time for a proof, or a statement's time has no two tables by
  the day it is answered. A point that no price note answers lapses and both bonds go back (14.1): a statement is
  then made again, and a disputer that keeps two committees' tables busy costs it fees and time. With one
  committee it needs one busy.

**What the tool must do, which the first writing denied.** Whatever takes "the committee's id" to be a
table's own id works for one committee and refuses S: signing a price (`price sign`, `member run`: the message
is of the member's own committee, never of S), checking one, writing a price note and a day's price note, paying the fees,
and the guard of a market's file, which recomputes its committee's id from its genesis and refuses a
committee that did not begin empty. For a set: the market's file names three geneses, each recomputed, and S;
a price note is written with two tables; the watch finds tables by A, B and C. The guard is not dropped: a forged
committee in a set is a forged third. Unchanged: the roll, the answer of a point, a citation, the loop, a
reserve's opening, a position's commands, the sweep's own form, a charge.

**"Chosen by themselves."** Where a market is made the tool takes three committees among those it is shown
and says of each its stake, its members, its quorum, its spread and its epoch, and **of the set the two
smallest stakes**; a user is shown the same before it enters. That is a choice at the making, once.

**Matched at random an epoch: not taken up.** A market of a pool, of which three serve an epoch by a number
nobody chose. Read with the reviewer: (a) the number a script reads here is a chain block's commitment, and
`KpfPriceCite` takes any block of twelve hours: a draw must hold itself to one block (two proofs more, some 5 kB),
and that block's miner still chooses what is in it; (b) a pool's places must be by stake, and a stake is no
output a script reads beside the draw: a past note of it would have to be cited; (c) **a draw is a lottery an
epoch**: whoever holds a tenth of the pool has two of three in 2.8 % of the epochs, a fifth in 10.4 %, and
waits for its epoch, where a set that was chosen asks two committees that are named; (d) the script that
writes a price note would read the draw, so "nothing that reads changes" ends. It buys that nobody knows which
committees price a market next; it costs more than a stuck committee asks for. Kept here so that it is not
thought of again as new.

**What it costs.** Three scripts (`KpfTNote2`, `KpfTDay2`, `KpfTSweep3`; 70 in a library) and a genesis with
three pools. A price note of a set carries two attests: an epoch table's script is 3,143 bytes and an attest 1,153 of
its own, so a price note is some 10 kB where it is 5.8, where a price is disputed or a day ends, and on no trade.
The tool's part above.

**Read by one reviewer on paper (the first writing): one High, six Medium, five Low.**

| | What | What was done |
|---|---|---|
| S1 (high), S2 | a payment of the pool to three committees at once (`KpfTPay3`) is stuck for good by one that is dead, never signs or never was; and is a lever, and rarely payable | three pools, `KpfTSweep3`, and `KpfFeePay` as it is |
| S3 | the note's rule was not said in whole numbers | said |
| S4 | the larger of the two spreads understates what a note's writer does with one committee of three: a note half a spread further than two honest ones allow | the note's spread is the sum; the market's tolerance and the table's row say it |
| S5 | "the tool reads S as a committee's id" is not so for signing, checking, a note, a day's note, the fees and the market file's guard | said, with what stays |
| S6 | a set is not changed and is as good as its two weakest | said; what the tool shows |
| S7 | a market stops in two more ways, and a committee's short epoch makes a time unanswerable | the row; the epochs at the making |
| S8 | thirty members and not forty-five; 4.3 kB more and not 2; a reserve-backed position's leg does not say the committee (its reserve's id does); a library has several notes of one time | corrected |
| S9 | "rising order" has no one meaning in a script; "two different" must be of the ids | said |
| S10 | a library's fee pool is of one id, set at its genesis | said |
| S11 | charges are as they are; a bias within the spread is judged by nobody | in the table |
| S12 | the second step: the block is chosen, the miner chooses, a draw is a lottery, the readers change | not taken up, with the reasons |

Not decided from reading: what `KpfTNote2` costs in script units (two tables' scripts hashed); whether a
genesis of 70 scripts and three pools is still one transaction.

**Not done**: any of it.

### 15.27 What a user reads before it enters: who prices a book, and what a price moves there (30 November 2026; the tool's; built)

**Why.** One book, one committee: asked by the founder whether that makes chains of liquidations or a
privileged party. A chain through the price it does not make: the price is two venues' outside, and no trade of
the book enters it; what a committee does wrong or does not do stays within the markets that name it; a reserve
that is called has its positions liquidated, inside the reserve. **A privileged party it does make**: a committee's
quorum is the price of its markets (`DESIGN-COMMITTEE.md` 7: "a quorum that lies takes every pair of its
markets"; "nothing caps open interest against the committee's stake"; a third of the weight stops them; the judge
of a charge is a vote of another stake). Anyone makes a committee and a market of it, and nothing forbids a
committee's members a reserve or a position of their own book. What bounds it is the charge (`KpfCharge`:
anyone, with a bond, that a member signed a false price; judged; the stake slashed) and that whoever enters
looks first.

**`market risk --reserve S --market M --committee R --price P`.** The committee the market names: its members,
its stake, what of it a price needs, what stops it, its spread, its epoch and its exit time, and a warning
where it holds less than its members claim. The reserve: what it holds, and what its book of that market is
worth at the price, the two ways together and their difference. Then the one over the other: how many times
what a price's signers can lose stands under this reserve at their price. No script reads that number; it is
what a user has to decide by.

**What it does not say.** Every reserve of every market of the committee stands at the same prices: the
command counts one reserve, or with `--dir DIR` every reserve of the market that a folder holds (a loop's, an
index's), each once. A cap an epoch, of what stands under a committee against its stake, held by a script, is
`DESIGN-COMMITTEE.md` 8 and not built: a sum that a script holds is an object every reserve writes to, which is
what the goal says no user should have to touch (`GOAL.md`, "Not goals": one pool that every trade touches).
The number is read; it is not enforced. Two committees of three (15.26) is on paper and not to be built.

### 15.28 An order that takes every row it crosses, and an order at the market (30 November 2026; the tool's; built; on a node after live run 32; read by one reviewer, T26, and corrected)

**What was missing.** `buy` and `sell` took one row a command and said "the same command again takes the next
row", and they asked a limit. KOB's ticket does neither: an order is said once and is filled against as many
orders as it takes, and a market order says no price: it is held to the best price now and a slippage (3 % by
default), and what is not filled comes back.

**An order that opens takes every row.** `buy | sell --units N`: the offered positions that cross, the best
first, a transaction a row until the units are taken: each row whole, the last the part the order still asks.
With a node each row waits for the coins the one before gave back (a second or two). A row that is refused
(taken by another meanwhile) is passed over for the next. `--pay-max` is the most paid in all. What it leaves
the user: a position a row; `--into FILE` merges them all (15.25).

**An order at the market.** `--at-market [--slippage 3]` in place of `--limit`: the rows from the best one to
the slippage beyond it, whole percent. The best row itself is always taken: on a book of one far row that is
the row. The command without `--submit` says the price first; `book --price` and `market risk` say where the
index is.

**A coin that landed late enough, by itself.** What is done on a position at will shows an input that landed at
or after the position's time (15.10): the funder's coins are older where the position just changed, and the
command was refused ("fund with a coin that landed at or after it") until its user sent itself a coin. The
tool does it: every builder takes any of the payer's coins that landed late enough (the first alone before);
where there is none, with `--submit` and a node, the funder sends itself half of what it holds once the chain is
at the position's time, the coin is waited for, and the command runs again, once.

**What is unlike KOB, and stays.** KOB's market order is an auction a matcher fills over twenty seconds; here
the taker's own key sends each taking, and nobody else has a part. An order that rests and is crossed later is
the bid and the offer of 15.24, matched by anyone's loop. No stop, no order of a time, no ladder.

**An order that closes goes on to the next bid.** `--position FILE`: the position is handed to the best bid; where
that bid took less than the order asks, what is left is a new position, and with a node the command waits for it
to be in a block and hands it to the next bid. A position moves at will once in a max delay (15.10): the second
handing goes at once, and a third waits for a coin of the funder's that lands at the position's time, which the
tool sends. A bid that does not take the position (its floor, its template) is passed over.

**On a node.** Three offers at 16.95, 16.97 and 16.99; `buy --units 2 --at-market`: the two best rows in two
transactions, 5.9 s for the command, 10.08 KAS paid in all. An offer by a key whose coins were all older than
its position's time: the coin sent and the offer taken in 8.9 s. `sell --units 2 --at-market --position FILE`
against bids of one unit each: the coin, a part to the bid at 16.81, the rest to the bid at 16.8, in 14.0 s; two
bids whose floor a unit was above what the position was worth at their price were passed over.

**Review T26 (one reviewer, of the tool's changes of the day: these orders, the coin, the merging of 15.25,
`--begin-from` of 15.24a, `market risk --dir`; its tests in `auditT26_orders.rs`).** The builders' input that
shows a position's time was read right for every builder that names a coin of the payer's.

| | | What was found | What was done |
|---|---|---|---|
| A | High | a command is run again whole for a refusal of the node (a copy another transaction took) or for a coin that landed too early; `buy` and `sell` are now several transactions and a merging after them: a refusal of the merging would have bought the order's units again, three times at the most | a command is run again only where its try had the node accept nothing (the process counts what it sent) |
| B | High | the slippage of an order at the market held the rows of an order that opens and not the bids of one that closes: a sale went on to a bid at half the best one's price | the bids are held to the best bid's price and the slippage, whether that bid takes the position or not, and what goes on to the next bid is held to the same price |
| C | Medium | with a node, a first row that was refused was "passed over" and the order ended as done with nothing bought; a coin that could not be sent ended the order after rows were taken | nothing taken and a row refused is the order's refusal; a row whose coin fails is passed over |
| D | Medium | a merging's merge after a merge was refused for a minute and failed: its position's time is a max delay after the merge before, and the funder's coins landed before it | the step is sent a coin that lands at the position's time, once |
| E | Medium | a `hit` was recorded at the offer's price; its user was paid the bid's | a meeting of a whole position is recorded at what its transaction paid the user |
| F | Low | `--begin-from` copied the other folder's place among its files: what that folder read meanwhile was thought read | the place is read first and written last |
| G | Low | the next join of a merging took the first reserve's file of the folder, not the newest | the newest |
| H | Low | at the market, a best price below nothing dropped the best row | the slippage is of the price's size |
| I | Low | `--pay-max` counts what the rows ask: not a copy's 0.002 KAS, the network's fee or a coin the funder sends itself | said here; not changed |
| J | Low | with `--funding FILE` and a node, a second row waited thirty seconds for coins that could not come | the order stops after its first row and says so |
| K | Low | `--into` with an order that closes merged the files of what was left of the position, which are spent | refused: `--into` is of an order that opens |

Not covered by a test, as the reviewer said: what runs only with a node (`close_on`, the coin, the two ways a
command is run again, an order of two rows and more, a merging past its first join, `--begin-from`); those
were run by hand on the testnet before the review. After it, with the corrected tool: `sell --units 2
--at-market --position FILE` against two bids ("the best bid is at 16.69; no bid beyond 16.1893 (3 %)"; the coin,
a part at 16.69 and a part at 16.67: 15.2 s), a merging of three positions (15.25), and on 1 December an order
that opens and takes two rows at the market (two keys' offers, 9.79 KAS paid in all, 6.4 s: `docs/LIVE-32.md`).
`--begin-from` and a refusal that is not run again were not run again.

### 15.29 What bounds a quorum that lies: a cap on what reserves let out, not on what stands (1 December 2026; research asked by the founder; a model and a conclusion for now, in four parts; no script; read by no reviewer)

**State, 2 December 2026** (this heading's words are of its day): read in part (BIL 10.5). (`THREAT_MODEL-WHOLE.md` 5.4)

**The question.** `DESIGN-COMMITTEE.md` 7: "a quorum that lies takes every pair of its markets; nothing caps
open interest against the committee's stake". 15.27 left the number to be read by whoever enters, for a sum a
script holds is an object every reserve writes to. Asked again: is there a bound a script can hold, with no
object a user's transaction touches?

**A cap on open interest is the wrong quantity.** What a false price takes is not a share of what stands. It
is what the reserves and their users' positions HOLD (a gain paid at the false price as far as the reserve holds; an
honest position liquidated at it, to its last coin): 13.5 % of the gross worth at the least at the runs' terms, a
half of it where users hold more than they are asked. A cap on the gross would have a quorum stake that much:
a market of 100,000 KAS of legs behind 13,500 to 60,000 KAS of stake. And the gross is counted where an entry
is, in `KpfBackedOpenLeg`, which has no place of its stack to spare.

**What a lie takes leaves through the reserves.** The ways out, each read in the scripts' rules:

| A way | Where the coins go | Bounded by |
|---|---|---|
| a gain paid at the false price (a ledger note of a close, a liquidation, a mark, a day; a claim under a call) | out of the reserve, to the ledger note's key | **the cap below** |
| a withdrawal counted at the false price | out of the reserve, to its owner | **the cap below** |
| an honest position liquidated at the false price | INTO the reserve (what it lost), and a fee to whoever liquidates | the fee: the terms' liquidation rate of the leg's worth, once a leg |
| a withdrawal, a hand-over, an offer, a bid | between a position and its own user, or two users who chose | nothing to bound: no false price moves another's coins there |

So the quantity is **what a reserve lets out over the time a lie lasts**. Every script that pays out of a reserve spends the
reserve already (the ten that apply a ledger note, a withdrawal's end, a claim's payment): none is a user's entry, and a
hand-over, a withdrawal, an offer and a bid stay as they are.

**The form (on paper; the second writing of the day).** The first writing gave a reserve a payout limit an epoch
and had a charge that is filed stop the allotting, so that a lie lasted two epochs and a stake of 3 % of the
gross was enough. That rule is not the committee's: **a charge does not stop a member** (`DESIGN-COMMITTEE.md`
5a: anyone could otherwise silence a committee for the bonds). So a lie lasts until its signers are slashed and out
of the tables: a charge contested within an hour, judged, and an epoch more. Taken as 24 epochs of 300 s.

- A reserve has a **bucket**: it lets out at most `burst` at once, and `refill` more an epoch (two numbers in its
  state: the level and the time it was counted at). What it owes beyond the bucket waits, as what it owes
  beyond its coins waits today (an IOU).
- The committee has one **cap object** under its registry. A reserve asks its bucket of it once (its owner's
  transaction; again to change it or give it back): all or nothing, and the sum of every bucket's burst and 24
  refills never above what a quorum has at stake. No user's transaction touches it; a reserve that has no bucket
  lets nothing out: safe, and stopped.
- So what a lie takes while it lasts is a full bucket and every refill, of every reserve: no more than its signers
  lose.

**In numbers.** On the feed's own path (`run/feedlog`, 40 hours in epochs of 300 s at ten offsets; a reserve all
one way pays the moves its users' way whole, a reserve set off half of every move; every gain withdrawn in its
epoch, the worst): a reserve paid 0.074 % of its gross an epoch at the mean, 1.41 % at the most, and 4.9 % in the
worst two hours. And `research_committee_cap.rs` (twelve reserves of 200 to 20,000 KAS of legs holding 13.5 % to
60 % of them, 200 days of epochs drawn from the feed's moves of 300 s, which have not the path's order):

| burst, refill an epoch (of a reserve's gross) | a quorum's stake, of all the gross under it | an honest payment waited: the feed's path | 200 days of draws | a lie takes, of the stake: with the buckets | without |
|---|---|---|---|---|---|
| 1 %, 0.1 % | 3.4 % | in 16 % of the epochs | 7.5 % | all of it, no more | 11 times it |
| 2 %, 0.15 % | 5.6 % | never | in 0.03 %, an hour at the most | all of it, no more | 6.5 times |
| **3 %, 0.15 %** | **6.6 %** | **never** | **never** | all of it, no more | 5.5 times |
| 2 %, 0.3 % | 9.2 % | never | never | all of it, no more | 4 times |

**The conclusion for now.** A bound exists that no user touches and that asks no member to be stopped: a quorum
with about 7 % of the gross worth under its markets at stake (6.6 %, and the liquidation fee's rate, 0.5 % at
the runs' terms, for the liquidations) takes no more by a false price than it loses, where today it takes whatever
stands and is held (four to eleven times such a stake, in the model's reserves). Said the other way: a committee
carries about fourteen times its quorum's stake in legs. A cap on the open interest itself would ask 13.5 % to
60 %. The stake is of the flow: what a committee sells is a bucket, which is also what its members could be paid
for (a fee by the bucket; `DESIGN-COMMITTEE.md` has no income that grows with what a committee carries).

**Corrected, 2 December 2026: a lie lasts thirteen hours and not two, and the stake is about a fifth of the
gross.** The 24 epochs above were a charge's hour and "judged": a judge's round is twelve hours (`JudgeParams`,
432,000 DAA; found by the reviewer of `DESIGN-BILATERAL.md` 9). With 156 epochs, on the feed's own path a
reserve paid up to 15.7 % of its gross in the worst thirteen hours, and the buckets that let that through
without a wait (8 % at once and 0.07 % an epoch) let a lie take 19.7 % of the gross (3 % and 0.1 %, a payment
waiting in 0.1 % of the epochs: 18.6 %). **So a quorum's stake of about 20 % of the gross, not 7 %**, and a
committee carries five times its quorum's stake, not fourteen. **And thirteen hours is the earliest a
verdict comes, not how long a lie lasts**: every change of the lead in a judge's dispute begins its round
again, and whoever lied answers a contest with a larger stake (`DESIGN-BILATERAL.md` 10.5, D8); a lie that
lasts longer takes a refill an epoch more, and a shorter round only brings the earliest verdict sooner. So "a
fifth" is of one round, sized on the worst thirteen hours of one path of forty. The table above, the model's
`LASTS`, the seasons of 24 epochs and the jump's table of 3 % and 0.15 % below, and the page that shows this
say two hours: they are to be read with this.

**Those who did not lie made whole (the third part; on paper and in the model).** After a false price is
judged its signers' stake is a pot. A transaction that used the false signed price is cited, and the quorum that sits
after the slash signs the price of that time on demand, as it signs any price: the difference is what the
transaction moved wrongly.
- A position liquidated at the false price claims of its reserve what it paid in beyond the true price (the reserve
  holds it: nothing took it out beyond the bucket), and of the pot the fee its liquidator took.
- A reserve claims of the pot what it let out beyond the true price: its bucket bounds it.
- A ledger note written at the false price and not yet paid is spent with nothing paid.

In the model (5,000 lies of 2 % to 60 % above the price, liars long and liquidating the honest shorts; a stake of
what the buckets let out and the liquidation fees at the most, 7.4 % of the gross): every honest position and the
reserve hold what they held, the pot is enough in every world, and the liars are behind in every world. With no
bucket the same stake is short in 2,940 of the 5,000, and there somebody who did not lie is short.

**Who gets a bucket, and a stake that leaves (the fourth part).** A bucket is of a **season**, as long as a
member's exit takes (24 epochs: a member that leaves says so a season before, so what a quorum has at stake in the
next season is known in this one). A reserve asks its bucket of the next season in this one and pays a **rent**
by what the bucket lets out, to the committee's fee pool; a bucket not asked again is free. So whoever asks all
of a season pays the rent of all of it and has none of the season after unless it pays again, and nothing is
allotted beyond a season's stake (the model: 500 runs of 30 seasons of stakes that rise and fall).

**What a jump costs in time.** A reserve all one way owes its users the jump of its gross at once; the bucket
pays the burst and the rest at the refill. With 3 % and 0.15 %:

| a jump of | a reserve all one way is paid whole in | a reserve set off |
|---|---|---|
| 3 % and less | at once | at once |
| 5 % | 14 epochs (70 minutes) | at once |
| 10 % | 47 epochs (four hours) | 14 epochs |
| 20 % | 114 epochs (nine and a half hours) | 47 epochs |

That is the dial: a larger stake buys larger buckets, and a wait is what a small one costs on the day of a jump.
What a reserve does not hold waits today as well.

**What is still not known.**
- It holds while a false price is charged and judged rightly within the 24 epochs, and while the quorum that
  sits after says the true price of that time: the judge is a vote of another stake, and a price of a past
  second is what its readers recorded (15.23). A lie that lasts longer takes a refill an epoch more.
- The model of restitution has one reserve, legs entered at one price, liars one way. An honest position that
  took a gain at the false price keeps it: the reserve's claim of the pot covers it, within the bucket.
- The numbers are of 40 calm hours; the rent's size is not chosen; the honest flow modelled is the worst
  (every gain out in its epoch), and what users do is not measured.
- To build: two numbers in a reserve's state and a line in each of the twelve scripts that pay out of a reserve,
  a script for the cap object and its seasons, the pot and its claims (a citation, `KpfPriceCite`'s, and the
  quorum's price of a past time): a new library and its review. Not begun: this is the paper and the model.

## 16. The goal's rows in this form: what holds, and the rest on paper (26 November 2026; 16.2 to 16.5 on paper, nothing of them built)

**State, 2 December 2026** (this heading's words are of its day): built. (`THREAT_MODEL-WHOLE.md` 5.4)

Section 10 asked of each service of `GOAL.md` whether the forms of that day carried it. The form has changed since
(sections 12 to 15): a reserve-backed position holds its user's coins and futures legs, and the other side is a reserve's
ledger, and the user is paid as far as that reserve holds. This section asks again, row by row, of the form as it is, and writes what is missing.

### 16.1 Row by row

| Service of the goal | In this form | On paper | Scripts, at the engine |
|---|---|---|---|
| One position, one risk number | a reserve-backed position of up to six legs, futures and tokens: one pot of coins, standing counted on the net, tokens counted as coins at a discount (14.2, 16.12) | yes | yes, for futures, token legs and option legs (a leg with a day: `KpfBackedOpenLegOption`, 17.8j; at the engine in reviews T18 and T19, at the command line, on a node in live run 20) |
| Any counterparty: a side is handed over without the party that stays | a hand-over (15.1): the user's side to another key, the reserve not shown | yes | yes (`KpfBackedHandOver`) |
| A reserve holder takes the user's side at once | the owner (or anyone who makes a market) is the taker of a hand-over: at once, or within a max delay where the position's time is ahead (15.10) | yes | yes |
| A leg moves between positions | one position is made two by a statement (16.2), and the new one is merged with another (15.2): at the price of a dispute period and the merge's wait | yes | yes (`KpfBackedAnswerSplit`, `KpfBackedMerge`: 16.7) |
| One price | the committee's signed price, cited (4a) | yes | yes |
| Gains are usable: margin for another position | a gain of one leg counts for the standing of the others (14.2) | yes | yes |
| Gains are usable: taken out without closing | a mark (16.3): the leg is from now entered at a higher price and the reserve is asked what it gained up to there; the band a close takes stays in the leg | yes | yes (`KpfBackedAnswerMark`, `KpfResApplyMark`: 16.9) |
| Spot as margin | a token leg: the tokens are owned by a vault born for them under an id of its own, count as coins at their worth less a discount, leave by a vault note, and are sold where the position owes (16.12 to 16.24) | yes | yes, at the engine with the reference token's own script (`KpfBackedDepositToken`, `KpfBackedPayVaultNote`, `KpfBackedAnswerTokenOut`, `KpfBackedPayOwed`), and at the command line (`leg token-in`, `leg token-out`, `leg token-sold`, `leg vault-pay`); reviewed at the engine through a split, a hand-over, a sale and a call close (16.26). On no node |
| A spot purchase and a futures sale in one transaction | **two transactions**: the tokens bought are margin from the block they are bought in (a deposit beside the order book's fill: the places do not collide), and the futures leg is an entry stated on that transaction's output, in the next block (16.12 (g)) | said as it is | not run (the deposit alone is) |
| Default is handled in partial liquidations | a liquidation takes one leg that lost, or all (14.2, kind 9) | yes | yes |
| One bond behind many positions | the reserve, held to its requirement, called by anyone (12 to 14) | yes | yes |
| ... touched only at its default | not so: an entry spends it (14.3), every ledger note of a close or a liquidation is applied to it, and a merge shows it. What does not touch it: a hand-over, a withdrawal, a split, and the statement of a close or a liquidation itself | said as it is | yes |
| Options | under a reserve, as legs with a day in a reserve-backed position, each market's day priced once in the reserve's ledger (17, 17.8g to 17.8j) | 17 | yes (`KpfBackedOpenLegOption`, `KpfResWriteExpiry`, `KpfBackedExpireLeg`, the dated twins of the ledger notes' scripts) |

*(The table as it stood on 26 November said options under a reserve were missing and spot had no command; the two rows and the first are as of 30 November. What the book and the tool gained since is section 15: 15.13 to 15.27.)*

One thing is missing: options under a reserve (a leg that moves, a gain withdrawn and spot were the others: 16.7,
16.9, 16.23). It asks the reserve's ledger to hold any number of rows: section 17.

### 16.2 One position made two: a leg leaves for a position of its own (kind 12)

15.2 left this out: legs and coins divided as their user likes leave the legs that lost in a position of no
coins, and whether that is so is a question of prices. A question of prices is a statement.

**The user states that leg i leaves its position for a position of its own, with `c` of the coins**, at prices
stated one a leg (a trace, as kinds 7 to 9; the rows are a close's of one leg, and `KpfBackedAnswerRow` answers them as
they are). The end is right where:

- the position that stays passes the test of a withdrawal with what stays: its coins less `c`, less a ledger note's least, are
  at least the maintenance and the tolerance of what the legs that stay are worth, and what those lost, each
  counted alone;
- the new position stands by its own leg, counted alone: `c`, less a ledger note's least, is at least the maintenance and
  the tolerance of what the leg is worth, and what it lost.

Applied, it writes two positions under the same id: the one that stays (the legs without leg i, the coins less
`c`, a leg fewer counted, its time), and the new one (leg i at its entry, `c`, one leg counted, the same keys,
terms, periods and reserve, the same time). No ledger note, and the reserve is not shown: its ledger is as it was, since
no leg left them.

- *Nothing of a third party's moves by it.* Each of the two positions stands by itself at the prices stated, each
  leg counted as badly as it can be; the reserve is owed by the two what it was owed by the one, out of the same
  coins.
- *A leg moves between positions* is then this and a merge (15.2): the new position is merged with the other. *A part
  of a position is sold* is this and a hand-over (15.1).
- It waits as a withdrawal waits (the position's time, a dispute period). A user that is in a hurry hands the whole
  position over.
- *What whoever watches a split answers:* the end does not open the chain the statement says for the new
  position; the row of the leg that leaves does (`KpfBackedAnswerRow`, as for a close). A split that names another chain
  has a right end and a wrong row (review 59).
- New: the end of kind 12 (`KpfBackedAnswerSplit`, of `KpfBackedAnswerWithdrawClose`'s close of one leg: the same sums, other outputs), and
  kind 12 in `KpfStmtState` and `KpfStmtDisputePoint`. The applying writes the second position as it writes a ledger note (an
  object of a hash stated, under the same id).

### 16.3 A gain withdrawn without closing: a mark (kind 13)

**The user states that leg i is from now entered at a price it says**, between the leg's entry and the price
stated for it. What the leg gained up to that new entry is asked of the reserve. What the leg has beyond it,
unrealized at the price stated, is at the least the tolerance twice of what the leg is worth there: the band a
close takes. No unit moves: the leg stays, in the same market, with the same size, and no row of the ledger
changes.

- *The band is taken once.* A close asks what the leg gained less the band. A mark asks what the leg gained up
  to its new entry and leaves the band in the leg; the leg then closes from its new entry, and the close takes
  the band. At one price, and at any later price at or above it, the two together ask exactly what the close
  alone asks: there a mark is an advance on the close. Where the price comes back by the band or more, the leg
  closes from its new entry as a leg that lost: it pays back what it lost, whole, and no band is taken. The user
  then has up to the band more than the close alone gives at that price, and never more than the leg gained
  from its first entry at the last price stated: it is the band that is not earned, not coins that were not
  gained (review 60, F107). What bounds how often is the time a mark writes: no statement of the user's for
  twice the longest a statement lives.
- *Why not without a band* (what review 59's N12 asked, and what was decided there and is taken back): a price is
  stated within the tolerance of the committee's. A mark at the price itself, stated at the tolerance above a
  price that did not move, would be paid the tolerance of the leg's worth; the leg then closes at the same stated
  price having gained nothing, and the reserve has paid for nothing. The band at the close does not cover it:
  the entry moved. With the band left in the leg, the new entry is below the committee's price less the tolerance
  whatever is stated, and what is paid was gained.
- *Who states it:* the user, of a leg that gained more than the band. Nobody marks a leg for another, and no leg
  that lost is marked (decided after N15, built, and taken back). A mark of a leg that lost is a close and an
  entry at the lower price: where the price comes back the user is out by as much as the band, each time, since a
  gain from the new entry pays the band again; and the one who gains by it is the reserve's holder, who would do it
  at every dip. Leaving the band with the user instead has the reserve forgive two thirds of a fall marked in steps.
  The sum a close pays is not a straight line (a loss whole, a gain less the band), so no entry written by
  another is fair to both.
- *What N15 found stays so:* a reserve pays a mark from the coins it holds, and a ledger that is set off holds its
  owner's coins while the legs that lost stay where they are. Where it holds less than is asked the rest is an IOU:
  counted in what the reserve owes, paid as the reserve comes to hold, ending every withdrawal until then, and
  a claim under a call. A user that will not wait hands the position to a reserve holder and takes one of the same
  legs back at today's price (15): that asks somebody's leave, and the mark does not.
- *The time:* it waits by the position's time and writes it, as a withdrawal.

The end is right where the statement is the user's, at or after the position's time; the leg gained something up
to its new entry; what it has beyond is the tolerance twice of its worth or more; and the position passes the
test of a withdrawal: its coins, less a ledger note's least, are at least the maintenance and the tolerance of what all its
legs are worth, and what the other legs lost, each counted alone. Applied, it writes the position with the leg at
its new entry (the coins as they were), and **a ledger note that a leg was marked**: the leg as it was, its new entry,
the user's key, what is asked. (The ledger note's least is put in by whoever applies the statement, as a close's is;
the end's test keeps as much of the position's coins out of every sum.)

- *The ledger note cannot be a lie that costs the reserve its equity.* The script that applies it computes, of the leg and
  its two entries, what the leg gained between them, and takes no ledger note that asks anything else. What the legs
  were entered at moves by exactly what is asked: at any price the reserve's equity is what it was. A ledger note that asks
  otherwise (a statement nobody disputed wrote it) is applied by nothing; it holds a ledger note's least and ends no
  withdrawal.
- *It is applied whatever the rows hold by then* (N13): no row is read. The leg may have closed first: the two
  ledger notes end the ledger the same in either order. Until it is applied the ledger says the old entry and has not
  paid: the equity is the same, the coins are not. So a ledger note of a mark that landed before a withdrawal was stated and
  is not applied ends the withdrawal, as a ledger note that legs closed does (16.11).
- *The rows.* A mark's trace has a reserve-backed position's five sums, read so: what all the legs are worth; what the
  others are worth (so that the marked leg's worth is had apart); what the others lost, each counted alone;
  what the marked leg gained up to its new entry; and, where the others have what all gained, what the marked leg
  keeps beyond it, to which no other leg adds. `KpfBackedAnswerRow` answers them (it has the leg and its direction); the
  end holds the sums to the rule (it has the tolerance).
- *No entry's rule is asked* (a max delay after the last, the two signatures): no unit enters the ledger.
- *Under a call* a mark stated at or after the call's time is ended by a call close, as kinds 7 to 9 and 12 are. A
  ledger note of a mark applied to a called reserve is owed whole, as a ledger note that a leg closed is.
- New: the row of a mark in `KpfBackedAnswerRow`; the end of kind 13 (`KpfBackedAnswerMark`); the applying of its ledger note
  (`KpfResApplyMark`); kind 13 in `KpfStmtState`, `KpfStmtDisputePoint`, `KpfStmtAnswerPrice` and `KpfResCallClose`.

### 16.4 Options under a reserve

On a position no reserve covers an option is a leg (4b): its row adds what it is worth exercised, less what it was
worth at its entry. Under a reserve the question is the ledger: a reserve knows what its side gained by one number
(what its legs were entered at) because a futures leg gains its units times the price. An option does not: what
it is worth exercised bends at its strike.

**The form proposed:** a row of a reserve for options is of one market, one kind and one strike (a call or a put;
the units its side holds, long or short). What such a row is worth to the reserve at a price is its units times
what an option of that strike is worth exercised there, which a script computes as it computes a futures row's
worth; what its legs were entered at is one number as before (each option's entry is what it was counted at,
and a mark moves it). The requirement counts an option row at the whole of its underlying (the maintenance and
the tolerance of the units' worth at the price), as section 12 said.

- *What it costs:* a reserve has four rows, and a strike is a row. A reserve holder that writes options of many
  strikes has a reserve a few strikes each, or the row count grows (a reserve's rows are 408 bytes of every
  transaction that shows them).
- *What is not known:* whether a position that holds an option and a futures leg of the same market is asked the
  margin of both whole (it is, by the rule above, and that is more than the risk); and the price of an option's
  entry (the premium), which no committee signs: it is what the two agree, and the band does not bound it.
- Not built, and not the next thing: the rows above ask `KpfResAnswerWithdraw`, `KpfResAnswerCall`, `KpfBackedOpenLeg`, the ledger notes'
  scripts and `KpfResCallClose` to know an option's worth.

### 16.5 Spot as margin

Section 10's design stands, and nothing of it is built: a leg of a kind of its own (a token's market and an
amount, counted at the price stated less a discount, for the user's standing alone); a vault, an object under
an id of its own that owns the tokens; tokens enter by a script that raises the leg's amount and holds the
token's output to the vault, and leave by a statement (their worth is a price).

- *Under a reserve* a token leg is nothing to the ledger: it is the user's margin, not a position against the
  reserve holder. It changes the position's two tests and no row.
- *What it needs:* a token. The reference KCC-20 is in `vendor/kob/contracts/kcc20` (2,915 bytes; its owner is a
  key, a script's hash or a covenant id: the last is an input under that id in the transaction), with the order
  book that keeps custody of such tokens by a script. And a price of the token signed by a committee. Whether a
  vault's transaction fits a block beside the token's script is what only building answers.
- *What review 59 adds* (N22): a liquidation must be able to sell tokens out of the vault; a call close takes no position
  that has a leg outside the call's four rows, so a token leg must be passed by it; the vault must say whose
  tokens it holds (every position is under the one registry's id, so "an input under that id" is not one
  position); and the discount must be more than the tolerance.
- *A spot purchase and a futures sale in one transaction* is then two scripts on one position in one
  transaction, which the position's scripts do not do today (each takes the object alone).

### 16.6 Order

The rows of the goal first, the tools after (`GOAL.md` is what is to be shown to hold; a command and an Executor
make it usable, and are written for everything at once):

1. 16.2 (a split), then 16.3 (a mark): each is a statement of the kinds that exist, with one end of its own, and
   closes a row.
2. 16.5 (spot), designed whole against the reference KCC-20 (16.12) and attacked on paper before a script is
   written. 16.4 (options under a reserve) is decided for now as 16.8 says.
3. The commands, and what an Executor does, for sections 12 to 16.

### 16.7 Built: 16.2, one position made two (26 November 2026; at the engine)

`KpfBackedAnswerSplit`; the library has 64 scripts. Kind 12 is stated by `KpfStmtState` (with the floor of a reserve-backed
position's bond), disputed by `KpfStmtDisputePoint`, its rows answered by `KpfBackedAnswerRow` and its prices by `KpfStmtAnswerPrice` as a
close's are, and a split stated at or after a call's time is ended by a call close. A split is stated in 3,181
bytes and applied in 2,643; its end is answered in 3,887.

Run (`tests/thin_withdraw.rs`): a position of a long and a short with 40 KAS; the short leaves with 10 for a position
of its own, and 30 stay; no ledger note; both positions say the time a statement of the user's writes. The end at its
four edges (the least the new position stands by and a sompi less; the most that leaves the other standing and a
sompi more), by another key, with no leg named, with nothing; a position of one leg is not made two; a leg that
lost carries what it lost. Then **a leg moved** (the new position merged with another of its user's: 3,988 bytes)
and **a part sold** (the new position handed over: 1,780 bytes). With it the row "a leg moves between accounts"
holds in this form, by a statement and no signature of the reserve's holder.

### 16.8 Review 59

At the engine: F105 is closed (a statement out of its time, ended by its own key, costs 0.1145 KAS for a step,
0.5144 for a call or a draw; ended by another, the whole bond; an entry of a time ahead of every input is not
stated, and the entry of the last time is gone). **The split holds**: on 72 random accounts of two to six legs
the engine takes the model's verdict at the end and no other; ten ways of writing the two accounts otherwise are
wrong; neither account is a step's at the price stated, at the tolerance or a tenth beyond; no coin leaves past
a take's test; splitting before a call gives what two accounts held from the start give, and no more. No new
finding at the engine. The default workspace: 607 tests, 217 seconds; with the features 1,301, 1,004 seconds; none
failed. `KpfTCSplit` is 2,251 bytes, `KpfTChangeLate` 725, `KpfTEnterS` 2,323.

Said and left: an owner's entries of times behind the chain, on a shard that says no time, land in a row; each
that is out of its time costs it half its bond and the fees (0.12 KAS at the least), and the shard's time does not
run ahead. An entry sent late by the party that lands it costs the other its bond's half (14.3's known point).

On paper (sections 16.3 to 16.5), and what was decided:

| | What it found | Decided |
|---|---|---|
| N12 | the band at a mark is taken for nothing: the stated price becomes the entry, and the end holds the tolerance | first: no band. **Taken back** while building: a mark at the tolerance above a price that did not move, and a leaving at the same stated price, had the shard pay the tolerance for nothing. The band stays in the leg, and is taken once (16.3) |
| N13 | a mark's note must be applied whatever its row holds by then, and spent for nothing by no script | so (16.3) |
| N14 | the books' number moves by the leg's worth at the new entry less at the old, as an entry counts each | so |
| N15 | a mark is the winner's alone: a book set off pays its winners from the owner's coins while its losers sit | first: anyone marks a leg that lost. Built, and **taken back**: it costs the user the band at every dip that comes back, to the gain of whoever owns the shard. It is said as it is: the note of the rest waits (16.3) |
| N16, N17 | the books between statement and note, under a draw and a call: as written; a mark is no way round the entry's rule, a step or a take | the user's mark waits by the account's time and writes it |
| N18 | build it | built (16.9) |
| N19 to N21 | options under a shard: a row a strike is as sound as a futures row and no better; the expiry is not said, nor what a row is worth after it; a holder is asked several times its risk; four rows make a shard a series | **not under a shard in this form.** Options are legs of an account no shard covers (4b: built, reviewed), where futures and options are netted in one account. Under a shard: after the expiry is designed, and only if the goal asks it there |
| N22 | spot: what a step, a call's step, the vault and the discount need; three rows of 16.1 were wrong | 16.5 and the table say it |

### 16.9 Built: 16.3, a gain withdrawn of a leg that stays (26 November 2026; at the engine, my tests)

`KpfBackedAnswerMark` and `KpfResApplyMark`; the library has 66 scripts. Kind 13 is stated by `KpfStmtState` (with the floor of
a reserve-backed position's bond), disputed by `KpfStmtDisputePoint`, its rows answered by `KpfBackedAnswerRow`, its prices by
`KpfStmtAnswerPrice`, and a mark stated at or after a call's time is ended by a call close. A mark is stated in 3,193 bytes
and applied in 2,643; its end is answered in 3,856; its ledger note is applied in 2,785 (2,820 where an IOU
is written).

Run (`tests/thin_withdraw.rs`): a long of 10 units from 10, at 12, in a position of 40 KAS beside a short. Its new
entry is the nearest to 12 that leaves the band of 120 KAS in the leg; the reserve is asked what the leg gained up
to there and pays it; its rows are as they were and its equity is the same at three sets of prices. The leg then
closes at 12: **the mark and the close together ask what the close alone asks, to the sompi**, and the two
ledger notes end the ledger the same in either order. A short that gained, the same. A reserve that holds less pays what it
holds and owes the rest; a called one pays nothing; a reserve whose rows have nothing of the leg takes the ledger note. A
ledger note that asks a sompi more or less than the leg gained between its two entries is applied by no transaction.

The ends that are not the rule's, each answered wrong at the engine and right refused: an entry a step nearer the
price than the band allows; at the price; beyond it; the leg's own entry; below it (a loss is no mark); none; by
another key; no leg or every leg; a leg that gained less than the band; before the position's time; a sompi less
than stands, alone and beside a leg that lost. The rows that are not: a close's; the marked leg said to keep
more; another leg adding to what it keeps; the marked leg passed by in the chain.

Not tested by me, and asked of review 60: random positions against the model; a mark under a call; a leg of a
fraction of a unit (the nearest entry is searched a price's step at a time, 64 steps: a leg too small has none).

### 16.10 Review 60

At the engine, the mark as built. On 80 random accounts of one to six legs (long and short, whole units and
fractions; new entries at the nearest the rule allows, a step each side, the leg's own entry, the price itself;
coins at the take's test and a sompi each side) the engine takes the model's verdict at the end and no other, and
the marked leg's row is answered as the model says; 13 ways of writing the account or the note otherwise are
wrong. On 200 random legs a mark and the leaving at one price ask what the leaving alone asks, to the sompi, and
so do three marks at rising prices and the leaving at the top; a second mark at one price, a leg that lost and
another key are refused. A take and a split after a mark are what they were before it; an account at the take's
test marks and is then no step's at the price stated or at the tolerance against it. Under a call the total a
user is asked or has back is the same marked or not. The note: applied to a shard that holds enough, less,
nothing, that is called, and whose rows no longer have the leg, the rows are unchanged and what it holds less
what it owes less what its legs were entered at is as before; a note that asks otherwise is refused. Taking back
"no band" (N12) and "anyone marks a leg that lost" (N15) is right for the form as built. The default workspace:
612 tests, 251 seconds; with the features 1,306, 1,035 seconds; none failed. `KpfTCMark` is 2,220 bytes,
`KpfTMarkNote` 1,154, `KpfTCRow` 2,607 (it was 2,245).

| Finding | What it is | Decided |
|---|---|---|
| F107 (low) | a mark, a fall of the band, the leaving: no band is taken (a long of 10 from 10, marked at 12 to 11.88 and paid 18.8 KAS, leaves at 11.5 and pays 3.8 back: 15 KAS, where the leaving alone at 11.5 asks 13.85) | said as it is in 16.3. The form that closes it (the leg keeps its entry and remembers what was advanced: eight bytes in every leg, a line in every script that reads one) is not built now: the band as a fee is tuning, which waits |
| F108 (low) | a draw stands in front of a mark's note: the equity is the same but the coins are not, and `KpfTDrawNote` opens no note of kind 13. A shard of 30 KAS, a mark that will ask 18.8, a draw of 25: the note is paid 5 and the user holds a note of the rest | `KpfTDrawNote` takes a mark's note as it takes a note that legs left, where the note is one the shard would apply (16.11) |
| said | a note of a leg that is in no account (a statement nobody disputed wrote it) takes what the shard holds while its equity stands, so that no call is due and honest claims wait behind it: the worst a wrong leaving's note does in coins, without the call | as every statement: it is disputed in its time |
| said | a set-off book whose winners all mark runs out of coins after a move of a few per cent while its equity has not moved; winners then hold notes of the rest and are paid as losers leave. The books do not know the winners' part, so the upper level cannot ask coins for it | a line in what a user reads of a shard: what it holds in coins against what it owes |

### 16.11 After review 60 (27 November 2026; at the engine, my tests; the reviewer's are round 61)

- **F108: a note of a mark ends a draw.** `KpfTDrawNote` takes a note of kind 13 that landed before the draw
  was stated, shown as the leg as it was and its new entry, where it is one the shard would apply: the script
  computes what the leg gained between its two entries and holds what the note asks to it. A note that asks
  otherwise (which `KpfTMarkNote` applies never) ends no draw: it would end every draw for good. Run: a draw
  ended by a mark's note; a note that landed after the draw; one that asks a sompi more or less; one of a leg
  that lost between its entries; one to another shard: each of these four ends none at the engine. The command
  that ends a draw by a note takes a mark's.
- A draw stated before the mark's note lands stands, as it stands before a leaving's note that lands after it:
  the note is then paid what the shard holds and the rest is owed (16.3, what N15 found).
- **F107** is said in 16.3.

### 16.12 Spot as margin under a reserve: the whole of it on paper (27 November 2026; nothing built)

**State, 2 December 2026** (this heading's words are of its day): built in steps 1 to 5. (`THREAT_MODEL-WHOLE.md` 5.4)

This replaces 16.5's sketch, and is as review 61 left it (16.13). It is written against the reference KCC-20
(`vendor/kob/contracts/kcc20/KCC20Ref.sil`) and against how the order book in `vendor/kob` keeps custody of such
tokens (`contracts/orders/KobAsk.sil`, `KobBid.sil`; its vectors: an ask placed 4,002 bytes, filled 5,534,
cancelled 5,136).

**(a) Custody: a vault under an id of its own.** A token UTXO moves where its owner allows: a key's signature; an
input whose script is P2SH(owner); or any input under the covenant id `owner` (scheme 4), which is how an order
of the order book holds what it sells. With scheme 4 the token says nothing of where the tokens then go: **in
every transaction that has an input under the owner's id, a script of ours pins the token's outputs.** That is
the whole of custody.

- Owner = the registry's id is no custody: every object of the library is under it.
- Owner = P2SH of the position's object: the object's script changes with every state.
- So a **vault**: an object under a covenant id V of its own, born by a genesis output. The tokens are owned by V
  (scheme 4, borrowing off). They move only in a transaction that spends the vault, and the vault is a slot: it
  is spent only where a script of the library names it, and that script answers for where the tokens go.
- The vault's script is the slot every object has (`KpfObject`): it asks that the input that names it is under
  the library's id, and nothing of the id it is under itself. No new script holds a vault.
- The vault's state begins with a tag no other object's state begins with (so that no script that knows nothing
  of vaults opens one: the static test of the places every script names is then the proof of custody). It says:
  **the id its position's objects are under** (a vault note is taken from under that id and no other: N23); the token
  (its covenant id T, the hash of its program's template, the two lengths that place the state in the program,
  its extension commitment); and the amount it holds.
- The token's program (2,915 bytes) is no constant of ours: a script that must know a token output takes the
  program from a token input of the same transaction (whose redeem script is in its signature script), holds it
  to the template's hash, and rebuilds the output's script with the state it wants (as `KobAsk` does; `KobBid`
  where it holds no token yet).
- **One output under V when it is born, and none when it is paid** (N24): a second output under V would be a key
  to the tokens.

**(b) The position's side: a token leg.** A leg of direction 7 (1 to 6 are taken by futures and options): push(the
market of the token's price) push(V) scale, price limit, the amount, 7, the discount in basis points. (V stands
where a futures leg has its committee: under a reserve the committee is the reserve's, and a script that needs it
opens the reserve's id, the hash of a seed, the committee, the terms and the periods.)

- **The market's name is the hash of the token** (its id, its template's hash, its extension commitment, under a
  tag for spot): the deposit holds the leg's market to the vault's token (N25). So no token is priced as another:
  a committee that signs a price for that name signs it for that token and that program.
- The leg is the bearer of the vault. A leg is never written twice (a split moves it, a merge appends it, a
  hand-over keeps it), and V is new when the leg is made: one vault, one leg, at all times.
- **What it counts:** its worth at the price stated, less the discount, rounded down, and a sompi: as coins, for
  the user's standing and for what leaves as coins. Nothing for the maintenance (no rate of its worth is asked:
  the discount is that) and nothing for the reserve's ledger: no row, no entry's rule, no ledger note to the reserve.
  (The sompi: the end of a liquidation turns to "every leg" by its sums, with rows that named one leg; that a position
  holds a token leg is then known by TK not being nothing, whatever the token is worth.)
- **A row of a reserve-backed position has a sixth sum, TK:** what the token legs that stay count. Such a row is 120
  bytes (it was 112): the price, six sums, two chains. The rows of a position no reserve covers stay 112.

**(c) What each statement asks, with TK.** (m: the coins less a ledger note's least.)

| Kind | With token legs |
|---|---|
| 7, a withdrawal | m - amount + TK >= the maintenance and tolerance of W, and LS |
| 8, a futures leg closes | a leg that gained: m + TK >= ... of WS, and LS. A leg that lost: the coins pay what it lost (coins alone: a token pays nothing; a user that holds only tokens adds coins first) |
| 8, every leg | not while the position holds a token leg (its row is wrong under "every leg"): tokens leave first |
| 9, a liquidation of a futures leg | due where m + what all gained + TK is below the lower level. As today, but never "every leg" while TK is something |
| 12, a split; 13, a mark | the leg named is a futures leg (a token leg's row is wrong where 8, 9, 12 or 13 names it: N28); the tests take TK as a withdrawal's does |
| **14, tokens leave** (new) | the user's, at or after the position's time: the leg named is a token leg (a futures leg's row is wrong where 14 or 15 names it); the position passes the test of a withdrawal without it. Writes the position without the leg, and a **vault note** to the user |
| **15, tokens sold in a liquidation** (new) | anyone's, where a liquidation is due and none of a futures leg is: no leg has lost, or m less what the legs lost (each alone) is below the liquidation fee of W. The leg named is a token leg; the stater says what it pays, at least the leg's worth at the price stated less the liquidation fee's rate; the position's coins grow by it; the vault note is the stater's. The stater's bond holds what it pays, so that anybody applies the statement |

- *Futures legs first* (N29): a liquidation takes a leg that lost for a fee of that leg's worth. Tokens are sold only
  where the coins do not pay such a liquidation, and then a whole token leg is sold for a fee of its worth.
- A **vault note** is an object under the position's id: blake2b(i9(12) + i9(14) + push(the chain of the leg alone) +
  push(a key)). It names the leg, and the leg names V and the amount. Only the end of kinds 14 and 15 writes it.
- The discount a leg says is at least the liquidation fee's rate and twice the tolerance: so the sale of 15 never
  leaves the position standing worse than the leg counted, whatever price within the tolerance is stated.
- The price of a token leg's row is answered as any (the committee's price for the leg's market, cited), by a
  script that opens the reserve's id for the committee.

**(d) Tokens enter: `KpfBackedDepositToken`.** No statement (more margin is safe at once), and two signatures: the user's
and the reserve's holder's (who signs for the amount and the discount, and by it says its reserve takes this token).
One transaction: the position, a copy of the script, a token input; outputs: the position with the leg appended
(its chain is the hash of the old chain and the leg: no leg is opened), the copy, **the vault, born here** (the
script reads the covenant id of that output for V; no input is under V, and exactly one output is: it is a
genesis, so V is new), the tokens owned by V with the vault's amount, the user's token change. The leg's market
is the hash of the vault's token; the vault says the id the position is under. It waits by the position's own time
and writes it, as an addition of coins. Six legs a position in all; a second deposit is a second leg.

**(e) Tokens leave: `KpfBackedPayVaultNote`.** Anyone, with a vault note: the vault, a copy of the script, the vault note (**an
input under the id the vault says**), the vault's tokens (the token's leader, which the vault's presence
authorizes). The leg is shown: it hashes to the vault note's chain, its V is the vault's id, its amount the
vault's. Output: the tokens to the vault note's key, whole. No output is under V: the vault ends. The vault note is
spent. A token output of another's sent to V (a stray) leaves with whoever pays the vault note.

**(f) Under a call: the rule of the coins** (N26). A position whose coins pay what its futures legs lost at the
call's prices is liquidated as today, and goes on with its token legs and what coins it has left. The call close
refuses a position that holds a token leg and whose coins do not pay. For such a position kind 15 stands under
a call (where 7 to 9 and 12 to 14 are ended by a call close): its end is shown the call. So no user withdraws tokens
from under what it owes. **Built before any token enters a position.**

**(g) A spot purchase.** A fill of an ask of the order book gives the buyer a token output that the order does
not pin, and the two projects' places for inputs and outputs do not collide (the order wants its maker's payment
at the output of its own input's index; ours wants a copy at the copy's index). So one transaction fills the ask
and runs `KpfBackedDepositToken`: the tokens bought are margin from the block they are bought in. The futures sale is an
entry stated on that transaction's output, in the next block. An entry that also binds a vault (one transaction
for both, about 11 kB) is not in the first form (N33).

**(h) Sizes, before building.** A token input carries the token's program: 2.9 to 3.2 kB each, whatever we do.
A deposit: about 6 kB. Tokens leaving: a statement (3.2 kB), its applying (2.7 kB), the vault paid (about 5.5
kB). A row 8 bytes longer: every statement of a reserve-backed position, 8 bytes a leg. The vault and the tokens' output
each hold a carrier of some KAS (three outputs of 1 KAS in one transaction are more than it may weigh: 14.6); how
much is computed when the deposit is built.

**(i) The order of building.** (0) The reference token compiled and run once in our script engine. (1) The row of
120 bytes for reserve-backed positions in the model and in every script that reads one (`KpfBackedAnswerRow`, `KpfBackedAnswerWithdrawClose`,
`KpfBackedAnswerSplit`, `KpfBackedAnswerMark`, `KpfStmtAnswerPrice` for kinds 7 and above, the entry's rows), with TK nothing: every test
as it was. (2) The token leg in `KpfBackedAnswerRow` and TK in the tests of the ends. (3) Kinds 14 and 15 and their end.
(4) The call close and kind 15 under a call. (5) The vault: `KpfBackedDepositToken`, `KpfBackedPayVaultNote`. Each a commit and a
review.

### 16.13 Review 61

At the engine: F108 is closed for a note that is there when the draw is stated (a draw stated at 6,600 is ended
by a mark's note that landed at 6,050, standing and disputed; a note that landed at 6,599 is taken, at 6,600 or
after refused; a sompi off, another entry, another shard: refused by the engine). A draw stated while a mark or a
leaving waits its dispute period stands, for a leaving as for a mark (round 60 had it otherwise, and takes it
back): closing it would give every user a way to end every draw for a bond that comes back. `KpfTDrawNote` is
1,700 bytes (it was 1,406). The default workspace: 615 tests, 200 seconds; none failed.

On paper, section 16.12:

| | What it found | Decided |
|---|---|---|
| N23 (high) | the ticket is held to no id: anybody makes an object of its own, under an id of its own, whose state is a ticket's hash for a victim's leg and its own key, and is paid the vault | the vault says the id its account's objects are under; `KpfTVaultPay` takes the ticket from under that id |
| N24 (high) | a second output under V at the deposit is a key to the tokens while the account counts them | exactly one output under V at its birth; none when it is paid |
| N25 (high) | nothing but the owner's eye holds the token to the market that prices it | both: the market's name is the hash of the token and its program; the owner signs for the amount and the discount |
| N26 (high) | under a call tokens walk: an account with no coins and tokens counted at 900, whose legs lost 800, is asked nothing by the call's step and takes its tokens out | the rule of the coins, (f); built before any token enters an account |
| N27 (medium) | the vault's state needs a tag no other object's begins with | so; the static test of the places covers the two new scripts |
| N28 (medium) | a token leg's row answered wrong where 8, 9, 12 or 13 names it, a futures leg's where 14 or 15 does; direction 3 is a held call | so; direction 7 |
| N29 (medium) | kind 15 sold a whole token leg wherever a step was due, for about twice a futures step's rate | futures legs first: 15 only where no step on a futures leg is due to be paid; the claimer says what it pays; anybody applies it |
| N30 (low) | "coins alone pay a loss" strands a user with only tokens | a line in (c) |
| N31 (low) | drop the sompi: the token row being wrong under "every leg" holds it | kept: a step's end turns to "every leg" by its sums with rows that named one leg, and must know a token leg is held whatever it is worth |
| N32 (low) | six sums is the least; the 112-byte row is shared with accounts no shard covers | the rows of covered accounts grow, the others stay |
| N33 (low) | a fill and a deposit share a transaction; an entry that binds a vault is 1 kB more script and an 11 kB transaction | the deposit with the fill, the entry on its output in the next block |
| N34 (low) | 6 kB and 5.5 kB are about right; the carriers of a vault and of the tokens are to be computed | when the deposit is built |
| N35 (low) | a split nobody disputed leaves a token leg in both accounts | as every statement; whoever watches such accounts answers every leg's row |

Whether to build it: yes, in this form (no smaller form drops a hard part: custody, a sale and the call's rule
are needed whoever sells).

### 16.14 Built: 16.12, steps 1 to 3 (27 November 2026; at the engine, my tests; nothing of the vault yet)

No token enters a position yet: the deposit and the vault are step 5, after the call's rule (step 4). What is
built is the position's side, on positions made by hand in the tests. (Step 0, the reference token in our engine:
the order book in `vendor/kob` runs it on the same engine and the same compiler; it is wired into our tests with
the vault.)

**Step 1, the row.** A row of a reserve-backed position is 120 bytes: the price, six sums, two chains (the sixth sum at
48, the chains at 56 and 88). `KpfBackedAnswerRow`, `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerSplit`, `KpfBackedAnswerMark`, `KpfBackedAnswerOpenLeg`, `KpfBackedOpenLeg` and
`KpfStmtState` read that length; `KpfStmtAnswerPrice` reads 120 for kinds 7 and above and 112 below; the three scripts
of positions no reserve covers are as they were. With the sixth sum held to what the row before had, every test of
the workspace but those that say a script's size passed.

**Step 2, the token leg.** `KpfBackedAnswerRow`: a leg of direction 7 that stays adds nothing to the first five sums and,
to the sixth, its worth at the row's price less its discount (rounded down) and a sompi; a discount beyond the
whole is wrong; named by a statement of kinds 8, 9, 12 or 13, or entering by kind 10, its row is wrong. The ends
take TK as coins: a withdrawal (and no more than the coins: with TK in the sum that had followed from the test, and is
now said), a futures leg that gained closing, the standing of a liquidation, a split's position that stays (and no more
than its coins), a mark, an entry. "Every leg" is not while TK is something.

**Step 3, tokens leave or are sold.** `KpfBackedAnswerTokenOut`; the library has 67 scripts. Kinds 14 and 15 are stated by
`KpfStmtState`, disputed by `KpfStmtDisputePoint`, their rows answered by `KpfBackedAnswerRow` (the leg named is a token leg, one; its
worth whole is the fifth sum; it counts in the sixth only where it is sold), a 14 stated at or after a call's time
is ended by a call close. The end is 16.12's table. Two things are as built and not as 16.12 said them:

- *What the stater of a 15 pays is in the statement from the start:* `KpfStmtState` asks the statement's output
  to hold the position's coins, the bond and what is said where a withdrawal has its amount. A statement's applying
  gives its stater its whole bond back, so a bond cannot hold the payment; this way anybody applies a 15 for a
  ledger note's least. A 15 that ends (answered wrong, or out of its time) leaves what it put in on the position.
- *The price of a token leg's row:* `KpfStmtAnswerPrice` has one argument more, the seed of the reserve's id. For a leg
  of direction 7 it holds the position's reserve to the hash of the seed, the committee the citation is of, the
  position's terms and periods, and the citation's market to the leg's.

Run (`tests/thin_withdraw.rs`, 38 pass): a long of 1,000 units and 100 tokens that count 800 KAS: the user withdraws its
coins, to the sompi the test binds at; no more than the coins; without the tokens, nothing. The token leg's
row right, and wrong where it counts nothing, its worth whole, among the legs' worth, or where a futures leg adds
to the sixth sum; a close that names it. A liquidation not due with the tokens and due without; "every leg" refused
while tokens are held. A split and a mark carried by the tokens. Tokens leave (stated 3,267 bytes, applied 2,644,
its end answered in 4,367) where the position stands without them and not a sompi under; the vault note is the
user's. The token row's price answered right and wrong by the committee's citation with the seed (8,298 bytes),
and not with another seed. Tokens sold in a liquidation: the stater pays their worth less the fee's rate, the statement
holds it, the position's coins grow by it, the vault note is the stater's; a sompi less paid, no liquidation due, or coins
that pay a liquidation of the futures leg: wrong; and that liquidation is then stated.

Not built: the call close and a 15 under a call (step 4); the deposit and the vault's payment (step 5); the
commands. Until step 5 no position on a chain can hold a token leg.

### 16.15 Review 62

At the engine, steps 1 to 3. On 36 random accounts with none to three token legs (discounts of nothing, of more
than the whole, below nothing) and a statement of each of kinds 7, 8, 9, 12, 13, 14 and 15, 122 rows were
disputed and the engine took the model's verdict and no other. On 129 statements the rule allows, 68 on accounts
that hold a token leg, the right end is taken and the wrong is not; a take at its edge with what the tokens count
allows the most and not a sompi more, and never more than the coins less a note's least. A token leg leaves and
its ticket is the user's; a second ticket of that leg is not written. Of 30 random accounts below the lower level
none was one on which neither a step nor a sale is the rule's. The sompi a token leg counts (N31) holds what it
is there for: "every leg" is never the rule's while a token leg is held, at a discount of the whole too (by the
model). The default workspace: 621 tests, 191 seconds; with the features 1,315, 990 seconds; none failed.
`KpfTCTok` is 2,713 bytes, `KpfTCEnd` 3,342 (it was 3,154), `KpfTCRow` 2,574, `KpfTStepPrice` 1,825.

| Finding | What it is | Decided |
|---|---|---|
| F109 (medium) | the end of kinds 14 and 15 writes a ticket for a futures leg, and the model states it: the end is right, only the leg's row is wrong. A user sheds a futures leg that lost, with no note to the shard, unless that one row is disputed | the end is shown the leg the statement names, holds it to the chain said, and asks that it is a token leg; the model writes no such statement (16.16) |
| F110 (medium) | a sale that is not applied gives what its claimer put in to the account: a claimer a block late or a price's step off loses the whole payment, and a falling token finds no claimer | nothing is put in at the stating: the claimer pays as it applies. A sale nobody applies in its life is ended by anyone for half its bond (16.16) |
| said | `KpfTCStep` asks every leg to be long or short: an account that holds a token leg is stepped under no call. No script writes a token leg into an account yet | step 4, before step 5 |
| said | an account whose coins are a note's least (a take emptied it onto its tokens) has statements whose answers are too heavy for a block (F102's kind) | with the storage mass of step 5 |

Not reached by the review: the price of a token row at the engine (a wrong seed, another committee, another
market); an entry on an account that holds a token leg; the edges of a split, a mark and a step with what the
tokens count; a sale disputed at a row or a price; directions 15 and 23.

### 16.16 After review 62 (27 November 2026; at the engine, my tests; the reviewer's are round 63)

- **F109: the end of kinds 14 and 15 is shown the leg the statement names.** `KpfTCTok.answer` has one argument
  more, the leg: it hashes to the chain the statement says (with no such leg shown nobody answers the end, and
  the point lapses against the claimer), and where it is not a token leg the end is wrong. The model writes no
  trace of these kinds that names another leg. (A statement that says a token leg's chain and passes a futures
  leg by in its rows has a right end and a wrong row, as a leaving that names one leg and passes another by.)
- **F110: nothing is put in at the stating of a sale.** `KpfTChange` is as it was. The claimer pays as it applies
  its statement (a settlement's outputs hold at least what the statement says, and whoever applies it funds
  them; the ticket is the claimer's, so nobody else does). **A sale nobody applies is ended by anyone**
  (`KpfTCTok.lapse`): where the statement's output is as old as a lateness and two dispute periods, the account
  again, half of the bond to whoever ends it and half in the script's copy. So a claimer that is a block late or
  a price's step off loses a bond, as with any statement, and one that states a sale and leaves it has held the
  account for that long for a bond.

Run: a futures leg named by a 14: no trace, the end answered wrong and right refused, its row answered wrong.
A sale stated (the statement holds the account and the bond), applied by its claimer who pays; the same sale not
applied, ended at its life (half the bond to whoever ends it) and not a block before.

### 16.17 Step 4 on paper: a position that owes (27 November 2026; replaces 16.12 (f); nothing built)

**State, 2 December 2026** (this heading's words are of its day): built (16.19). (`THREAT_MODEL-WHOLE.md` 5.4)

16.12 (f), "the rule of the coins", had the call close refuse a position that holds tokens and whose coins do
not pay, until somebody bought the tokens. Building it showed what it rests on: a buyer. A token nobody buys (it
fell to nothing; its market has no committee left) would keep the position's legs in the reserve's rows for good,
and a call ends only when no row has a unit: one such position would hold every claim of a called reserve. The same
outside a call: "not every leg while tokens are held" leaves the reserve's holder with a position it cannot close.

**The rule instead: the legs close, and the position owes.**

- A reserve-backed position's moving part has a number that is nothing today (where a position has side B's margin).
  It is **what the position owes its reserve**. Every script that takes a reserve-backed position asks that it is nothing
  (they do today), but the three below: a position that owes does nothing else until it has paid.
- **A liquidation of every leg** (kind 9, stated of every leg) on a position that holds token legs: the futures legs
  close, the coins pay what they can (a ledger note's least stays), and the position goes on with its token legs and
  owes the rest. Its ledger note names all the position's legs, as today; the scripts that apply it pass a token leg by.
  (A liquidation that names one leg and turns to every leg by its sums is still not the rule's while tokens are held:
  its rows do not say the chain of the token legs alone. It is stated of every leg.)
- **The call close** on a position that holds token legs: the same. The futures legs are counted at the call's
  prices, the coins pay what they can, the position goes on with its tokens and owes the rest; where the coins
  pay everything it owes nothing and has what is left. The call close is never refused: a call reaches its end
  whatever a token is worth.
- **A position that owes** has two ways on. Its user pays (a script that takes coins of the user's and writes
  the payment to the reserve). Or anyone sells a token leg (kind 15): of a position that owes, a sale is the rule's
  with no other test; what the stater pays goes to the reserve first, as far as the position owes, and the rest to
  the position's coins. When it owes nothing it is a position as any, and its tokens leave by its user's
  statement.
- **What is paid to the reserve** is a ledger note that holds the coins and says its reserve, which a script of one line
  applies (the reserve holds that much more). Under a call it is what the claims are paid from, late or not.
- The sale before any debt (16.12 (c), kind 15: where a liquidation is due and the coins pay no liquidation of a futures leg)
  stays: it keeps a user's futures legs where its tokens can pay. The debt is for what is left when nobody did.

**What changes in what is built.** `KpfBackedAnswerRow`: of a liquidation of every leg, a token leg stays and adds one to the
third sum (which is nothing there: so the end knows how many legs the position goes on with). `KpfBackedAnswerWithdrawClose`: a liquidation
of every leg with tokens writes the position that owes and no payment to the user. `KpfResApplyLeftMany`, `KpfResVoidLeft`:
a token leg in a ledger note's legs is passed by, and is no leg "that is not in the books". `KpfResCallClose`: token legs
passed by in the sum; the position that goes on. `KpfBackedAnswerTokenOut`: the sale of a position that owes. New: the payment's
ledger note and the script that applies it; the user's payment.

**Asked of the review, on paper:** whether the number is safe where every other script asks nothing of it (a
script that forgot to); what a position that owes and whose tokens are worth less than it owes ends as; whether
the user's own payment and a sale can race or cross; what the three covenant outputs of the call close weigh
(the call, the ledger note, the position that goes on) and what the position must hold; a split, a hand-over or a merge
that makes a position owe without its user (none should: they ask that it owes nothing); and whether the sale
before any debt and the debt together leave a state with no way on.

### 16.18 Review 63, and step 4 as it will be built

At the engine: F109 is closed (a statement of kind 14 on a futures leg is written by no tool, and written by
hand has a wrong end) and F110 is (a sale's statement holds the account and the bond; ended, it leaves nothing
in the account). Whoever applies a sale of 50 KAS puts in 50.2076, and the ticket is the claimer's. A sale lives
200 blocks: ended then by another key the claimer has lost its bond of 0.2 KAS; a block short is refused. An
honest claimer applies from an age of 50. A claimer that disputes itself restarts the life once, no more (no
dispute lands after the last time to dispute). The default workspace: 621 tests, none failed (my run, after the
reviewer's one count was brought along). `KpfTCTok` is 3,394 bytes.

| | What it found | Decided |
|---|---|---|
| F111 (low) | a sale never applied holds an account 200 blocks for the least bond: sixty times cheaper a block than a wrong step | a sale's bond is no less than a hundredth of what it pays, and its life is a dispute period and a lateness |
| N36 (high) | four scripts ask nothing of the number 16.17 uses (`KpfTAddC`, `KpfTPass`, `KpfTCStep`, `KpfTCallEnter`), and `KpfTChange` adds it to the coins for the bond | each asks that it is nothing, but where the rule below gives an account that owes a way on. First, alone |
| N37 (high) | a note that names a token leg is applied by nothing and spent for nothing by anybody | no note names a token leg: see below |
| N38 (medium) | three outputs under the id in the call's step weigh close to what a block takes where the account that goes on holds a note's least; the step's fee is taken from the coins before the shard is paid | measured when built; the loss is paid before the fee |
| N39 (medium) | a user that owes a little is sold whole in the next block | the step that makes an account owe writes its time; a sale is stated at or after it |
| N40 (medium) | coins that reach a called shard after its claims were paid at one share | decided with `KpfTCallPay` read, when the payment's note is built |
| N41 (low) | an account that owes more than its tokens are worth owes for good | with the vault |
| N42 (low) | with the debt no account is left with no way on; the sale before any debt is one rule too many | so: a sale is of an account that owes, and of no other |

**Step 4, as it will be built** (16.17, with these, and one thing more: a step of one leg makes the account owe,
so that no step of every leg is needed and no note names a token leg):

- **What an account owes** is the number at bytes 76 to 84 of its moving part. Every script that takes a covered
  account asks that it is nothing, but: a step (kind 9), a sale (kind 15), the call's step, and the payment.
- **A step of one futures leg on an account that holds tokens** does not turn to every leg where the coins do not
  pay: the leg leaves, the coins pay what they can of what it lost (and then of the fee), and the account owes
  the rest. Default stays in steps, a leg at a time. The standing a step is due by counts what the account owes
  against it. A step of every leg is not stated while tokens are held, as built.
- **The call's step** on an account that holds tokens: the futures legs leave by a note that names them alone
  (the step reads the legs: it has their chain), the coins pay what they can, and the account goes on with its
  token legs, owing the rest.
- A step that makes an account owe more writes the account's time: the time of what it reads, a lateness and a
  dispute period.
- **A sale (kind 15)** is of an account that owes, stated at or after the account's time: the claimer pays at
  least the leg's worth less the liquidation fee's rate; the shard is paid first, as far as the account owes, by
  a note that holds the coins; the rest is the account's coins. (The sale where a step was due and the coins did
  not pay a step, as built in step 3, goes.)
- **The payment**: anyone pays what an account owes, in part or whole, by a script that writes the same note.
- An account that owes nothing is an account as any: its tokens leave by its user's statement.

### 16.19 Built: step 4, a position that owes (27 November 2026; at the engine, my tests; the reviewer's are round 64)

As 16.18 says it. `KpfBackedPayOwed` is new; the library has 68 scripts. No token enters a position yet (step 5).

- **The number.** Bytes 76 to 84 of a reserve-backed position's moving part are what it owes its reserve. `KpfBackedDeposit` (a
  position's branch) and `KpfBackedHandOver` ask that it is nothing (N36); `KpfStmtState` states, of a position that owes, a
  liquidation and a sale and nothing else, and counts no debt in the bond; the ends of a withdrawal, a close, a split, a
  mark, an entry and tokens leaving ask that it is nothing, as they did. (An entry's stating asked already; a
  merge asks it of both.)
- **A liquidation of one leg** (`KpfBackedAnswerWithdrawClose`, kind 9) on a position that holds tokens and whose coins do not pay the leg:
  no turn to every leg. The leg closes; the coins, a ledger note's least apart, pay what they can of what it lost, then
  of the fee; the position owes the rest, and says the time of the statement, a max delay and a dispute period. A
  leg that gained, named where no leg lost, closes alone too. The standing a liquidation is due by counts what is owed
  against the position. A liquidation of every leg is not the rule's while tokens are held, as before.
- **The call close** (`KpfResCallClose`): a token leg is passed by in the sum; the ledger note names the futures legs alone;
  the position goes on, a third output under the id, with its token legs, what is left of its coins (no payment
  to the user's key), and owing what its futures legs lost beyond what the coins paid; where that is something it
  says the time its output landed, a max delay and a dispute period. The output holds a ledger note's least at the
  least, which whoever liquidates puts in where the coins are less. A position of token legs alone is not liquidated.
  It ends a sale that stands, as the other kinds.
- **A sale** (`KpfBackedAnswerTokenOut`, kind 15): of a position that owes, at or after its time; the stater pays at least the
  leg's worth less the liquidation fee's rate; of that the reserve has what is owed, by a ledger note that holds it, and
  the position's coins the rest; the position owes that much less. Its bond is no less than a hundredth of what it
  pays (`KpfStmtState`), and one nobody applies is ended at an age of a max delay and a dispute period (F111). The
  token leg named counts for nothing in the sixth sum, sold or leaving.
- **The payment** (`KpfBackedPayOwed.pay`): anyone, of a position that owes: all of it, or a KAS or more; the position
  owes that much less and the same ledger note holds the coins. `KpfBackedPayOwed.apply`: the reserve holds what the ledger note's
  output holds above a ledger note's least, and no more than it says; called or not.

Run (`tests/thin_withdraw.rs`, 40 pass): a position of a long, 10 tokens and 10 KAS, the long down 500: the liquidation
takes the long, the coins pay 9.8, the position owes 490.2 and says its time; a second leg liquidated adds what it
lost; a position that owes withdraws nothing, is handed to nobody. A sale of 10 tokens of a position that owes
30: the stater pays 99.5, 30 to the reserve by its ledger note, the rest the position's; a sompi less, a position that
owes nothing, before its time: wrong; more owed than paid: all of it the reserve's. The ledger note applied (to a called
reserve too; one that holds less gives what it holds). The payment, whole and of a KAS; less than a KAS, more
than is owed, nothing: refused at the engine. A sale nobody applied ended at its life and not a block before.
Under a call: a position of a long, 10 tokens and 5 KAS at a call's price of 8: the ledger note of the long alone, 4.8
paid, the position on with its tokens owing 15.2; written otherwise in five ways, refused; one whose coins pay
owes nothing and keeps what is left; one that owed already owes both.

Left, and said (N40): a claim is paid its share of what the reserve holds when it is shown, and is then spent
whole; the call ends when nothing is owed by claims, and what the reserve holds then is its owner's again. So coins
that come late (what positions that owe pay) are shared among the claims not yet shown, and after the last, the
owner's. A holder that waits loses nothing by others going first (what is held and what is owed fall together:
the share of those who wait is as it was), and has its part of what comes late; one that goes first has given
that up. Whoever holds a claim sees the positions that owe its reserve, and waits or not. A position that owes more than its tokens are worth owes for good (N41). What the three
outputs of the call close weigh is asked of round 64 (N38).

### 16.20 Review 64

At the engine, step 4. Of 31 steps of a futures leg the model allows on random accounts that hold token legs (a
quarter of them owing already) none ends the account and 22 leave it owing more; 24 were stated, disputed at the
end and answered: right taken, wrong not. Of 14 accounts below the lower level none had no way on. An account
that owes is refused an addition by the engine, a hand-over and a join by the builder, and the stating of kinds
7, 8, 12, 13 and 14 by the engine; a step is stated. What it owes is paid by a key that is not its own, with no
signature: all, a KAS, two; less than a KAS that is not all, more than is owed, nothing: refused. A sale of an
account that owes 8 KAS for 50: 8 to the shard in its note, 42 to the coins, the ticket the claimer's, the bond
(a hundredth: 0.5 KAS) back; not applied, ended after 150 blocks. The note applied, to a called shard too. The
call's step: three outputs under the id, nothing to the user's key, and the account it leaves is sold from at
its time and paid for. The default workspace: 625 tests, 297 seconds; with the features 1,319, 963 seconds; none
failed. `KpfTOwed` is 1,154 bytes, `KpfTCStep` 4,001 (it was 3,257), `KpfTCEnd` 3,726, `KpfTCTok` 3,492.

| Finding | What it is | Decided |
|---|---|---|
| F112 (medium; by the rule, not run) | a gain is paid out of the shard to a user whose account owes the shard: a leg that gained, stepped off an account that owes 20, is paid 15 to the user's key | what a leg that gained asks is set against what the account owes, in a step and in the call's step (16.21) |
| F113 (medium; measured) | the call's step on an account that goes on with no coins weighs 483,526 of the 500,000 a block takes (291,533 where the note holds what was paid); with a bond paid out beside, more | an account that goes on keeps a KAS of its coins back and owes that much more; its output holds a KAS at the least (16.21) |
| said | a stepper that names a small leg that lost first takes its fee out of coins a larger loss would have had whole: the shard is paid less by that fee at the most | left: bounded by a fee |
| said | where the coins are gone a step has no fee: the shard's owner is who has a reason to step | so |
| N40 | a claim paid at a share is closed, and the call's end gives what is left to the owner | said as it is in 16.19: whoever waits shares what comes late |

### 16.21 After review 64 (27 November 2026; at the engine, my tests; the reviewer's are round 65)

- **F112: what a leg that gained asks is set against what its account owes.** In a step (`KpfTCEnd`, one leg and
  every leg) and in the call's step (`KpfTCStep`): of what the legs ask of the shard, as much as the account owes
  is not asked, and the account owes that much less. Nothing is paid to a user's key while its account owes.
- **F113: an account that goes on from the call's step keeps a KAS.** `KpfTCStep`, on an account that holds token
  legs: a KAS of its coins is no coin to pay with (it owes that much more) and no fee is taken out of it; its
  output holds a KAS at the least, which whoever steps puts in where the account had less (an account of a
  note's least alone). The three outputs under the id are then the call (half a KAS), the note and a KAS.

Run: a long that gained 15 KAS stepped off an account that owes 200: its note asks nothing, the account owes
that much less (the band apart), nothing to the user's key; an account that owes 2 is no step's. Under a call
at 12 an account that owed 7 and whose leg gained 20: the note asks 13, the account owes nothing; one that owed
50 owes 30 and its note asks nothing. An account of a long, 10 tokens and 5 KAS at a call's price of 8: 3.8
paid, the account on with a KAS and its tokens, owing 16.2; one of a note's least alone: nothing paid, a KAS put
in, 20 owed.

### 16.22 Review 65

At the engine: F112 is closed (an account that owes 60 and whose long gained 15: the note asks nothing and the
account owes 46.15; under a call at 11.5 an account that owes 20 keeps on owing 5, one of the long alone ends
with its note asking nothing, one that owed 6 asks 9). F113 is closed for the account: it holds a KAS in every
case, and a step that pays the shard something weighs 133,533 (it was 291,533). The default workspace: 627
tests, 203 seconds; none failed. `KpfTCEnd` is 3,832 bytes, `KpfTCStep` 4,113.

| Finding | What it is | Decided |
|---|---|---|
| F113, what is left (low) | a call's step that pays the shard nothing writes its note with a note's least alone: 323,526 of the 500,000 a block takes (it was 483,526); with a statement's bonds paid out beside, not measured | left: one such step a block. Whoever steps may hold the note to more (an output holds at least what the script says) |
| F114 (medium) | what an account pays after the last claim of a called shard was shown goes to the owner, not to the claims: a shard of 100 KAS against claims of 200, an account that owes 60: every claim paid a half and spent; the 60 that come later are the owner's by the call's end. Before accounts that owe, nothing came late to a called shard | **open.** A claim paid at a share and not spent, the rest staying owed, pays whoever is first more than whoever is second (what is held and what is owed no longer fall together), so it is no fix. The fix is a share of all that was ever held: a claim is paid up to its part of what the shard has paid and holds, which needs one number more in a called shard (what it has paid). It is built with the call as section 17 rewrites it; until then a claim's holder that sees accounts owing its shard waits (16.19), and the last to wait gains nothing by it |

Not reached by the review, of what round 64 left: the call's step on random accounts and a called shard brought
whole to its end with accounts that hold tokens; the fees a step may say; an owing account at the ends of the
other kinds (by reasoning there is no way to one: a statement stands on the account as it was, and an account
comes to owe only by an end or a call's step, each of which writes a new account); sales on random accounts; a
payment racing a sale.

### 16.23 Built: step 5, the vault (27 November 2026; at the engine, my tests; the reviewer's are round 66)

`KpfBackedDepositToken` and `KpfBackedPayVaultNote`; the library has 70 scripts. With them tokens enter a position and leave it: the
goal's row "a token held in the account counts at a discount" runs whole at the script engine, beside the
reference KCC-20's own script (`vendor/kob`: the token's program, its state and its transfer were already in this
crate from the order book's evidence; an input's plan takes the token's program as it takes a script of the
library).

- **Tokens enter** (`KpfBackedDepositToken.deposit`), as 16.12 (d) says, with one thing learned at the engine: **a covenant's
  counts do not see an output that is born.** "No input under the vault's id and one output" cannot be asked by
  counting. The script recomputes the id as the consensus derives it for a genesis of that one output (the hash,
  keyed "CovenantID", of an input's outpoint, the count one, the output's index, value and script), and holds the
  output's id to it: so the id is new (an outpoint is spent once), it is the id of nothing else, and a second
  output under it would have made another id (N24). The script is told the input whose outpoint it is; the
  funder's coin.
- What it holds the transaction to: the position owes nothing, has a second key and fewer than six legs; the leg
  is written as a leg is, of direction 7, with an amount, a scale and a price limit its worth is counted at; its
  discount is the liquidation fee's rate and the tolerance twice at the least; its market is the hash of the token
  (N25); it names the vault's id; the vault's state says the id the position is under (N23), the token and the
  amount, under a tag of its own (N27); a token input shows the program, held to the template's hash; the tokens'
  output is that program with the vault's amount, owned by the vault's id, borrowing off, under the token's id;
  the position's output has the leg at the end of its chain and a leg more counted; an input landed at or after
  the position's time, which is written; the user and the reserve's holder sign.
- **A vault note is paid** (`KpfBackedPayVaultNote.pay`), as 16.12 (e): the vault's state; the leg shown hashes to the vault note's
  chain, is a token leg, names the vault's id and has its amount; the vault note is an input under the id the vault
  says; one input under the vault's id and no output; one input under the position's id (the vault note) and no
  output; the token input is the program, owned by the vault's id (scheme 4), borrowing off, of the vault's
  amount and extension commitment; the tokens' output is that program with the amount, owned by the vault note's key.

Run (`tests/thin_withdraw.rs`, 42 pass): of a user's 150 tokens 100 enter a position of one long at a discount of 20
% (6,446 bytes): the vault under an id of its own, the tokens owned by it, 50 back to the user; the tokens'
output written to another owner or of another amount, or the position without the leg: refused. They count: the
user withdraws its coins, which the long alone would not allow. They leave by the user's statement (3,342
bytes stated, 2,643 applied), which writes the vault note; the vault pays it (5,403 bytes): the tokens owned by the
user's key again, nothing under the vault's id; to another key or fewer: refused; a vault note of the same leg to
another key (a sale's stater) is paid to that key; a vault note of another leg, or under another id than the vault
says, pays nothing (the tool; by hand at the engine is round 66's).

Not built: the commands; a deposit beside a fill of the order book's ask (16.12 (g): the places are free, not
run); the entry that binds a vault; tokens of another program than the reference's (the template's hash and the
two lengths are the vault's to say, but the tool makes the reference's only).

### 16.24 Review 66

At the engine, with the reference token's script running: one deposit (6,446 bytes; storage mass 124,873; the
vault and the tokens' output a KAS each), one payment (5,403 bytes; 43,216; built and signed by a key that is
neither the user's nor the owner's), and 34 transactions rewritten by hand, all refused: a second output under
the vault's id, the vault holding a sompi more than hashed, the input the id is of said to be each other input,
one beyond the last or below nothing, the vault's output said to be the tokens', the account's, the copy's or
none; the tokens' output under no id, with borrowing on, of another extension, owned by the account's id or by
the user's key, a unit fewer or more; the leg of direction 1, of a discount under the floor or over the whole,
of a unit more, of another market, of another vault's id, of scale nothing; without the owner's signature or the
user's; the payment's tokens to another key, a unit fewer, owned by the vault's id again, under no id; a ticket
under an attacker's own id (N23), of another key, of another leg. N23 and N24 are closed at the engine. The
preimage of the vault's id matches the node's field for field. Whoever pays a ticket has 1.187 KAS more after
(the vault's KAS, the tokens' carrier, the ticket's least, less the fee): a ticket is paid. `KpfTAddSpot` is
1,466 bytes, `KpfTVaultPay` 955.

| Finding | What it is | Decided |
|---|---|---|
| F115 (medium) | the library's genesis is over what a block takes: with 70 scripts two copies at 11 KAS a copy weigh 509,043. The worlds of three of my test files made that library, and 32 tests failed (I had run my own file and a compile after step 5, not the workspace) | the least a copy holds follows the count of scripts (`lib_copy_least`: an output under an id weighs 4 x 10^12 over its value; 7 KAS for one copy of each of 70 scripts, 13 for two). The workspace again: 629 tests, none failed. Every script added raises it: at 100 scripts two copies are 18 KAS each |

**Not yet reviewed, and said so by the review:** that no script of the library but `KpfTVaultPay` can be made to
name a vault and pass (N27: every entry listed by the places it names and the state it holds each to); the
bearer rule with a real vault (a split, a join, a hand-over, a step, a sale and a call's step, with the vault's
payment at each end); the time of a deposit; and, read and not run: no ticket, the same ticket twice, a ticket
and a vault of different amounts, a continuation under an existing vault's id as the output that is born, a
look-alike token program, the token's delegates, legs of other lengths, an account that owes or has six legs.
Round 67.

Stuck for good, by reasoning: the tokens of a leg that left by a wrong statement nobody disputed (no ticket was
written: its user's loss, as with any wrong statement); the tokens of an account that owes more than they are
worth (N41).

### 16.25 Review 67

N27, the proof of custody, as a test that reads the sources of all 70 scripts: every line that holds an input's
slot to a state is sorted by how that state's preimage begins (an account, a shard or a position: a push of 32
bytes; a statement: the number 10; a disputed point: its own tag; a note: 12 and then a push or a kind that is
not 16; a ticket: 12 and 14; a vault: 12 and 16). Only `KpfTVaultPay` holds an input to a vault's form; nothing
is unsorted; no script reads a slot and holds its state on no line; and the test fails where any of the three
stops being so. At the engine a real vault put in the account's place of an addition, a hand-over and a payment
of what is owed is refused, each beside its honest transaction. It sorts lines, not entries and places: with the
older test that every entry names its places it covers most of N27, and is not the list by entry that was asked.
The default workspace: 630 tests, 170 seconds; none failed (F115's fix holds).

Not done by round 67, whose reviewer had reached what one session carries: the bearer rule with a real vault
(a split, a join, a hand-over, a step, a sale, a call's step); the time of a deposit; what round 66 read and did
not run; and section 17. They go to two reviewers that start from the review file: one at the engine (the
vault), one on paper (section 17).

### 16.26 Review T2 of the vault

A reviewer that started afresh (`docs/audit/REVIEW-T2-vault.md`; its tests `auditT2_vault.rs`, nine). **No way
to anybody's tokens in what it ran or read.** At the engine, with a real vault born by a deposit and the token's
own script running:

| The account, after its deposit | Who the vault pays | |
|---|---|---|
| is split (a futures leg leaves, the token leg stays), and its tokens leave | the user | the vault ends; nothing goes on under its id |
| is handed over, and the taker states the leaving | the taker | the old user's statement is refused |
| is stepped until it owes, and sold from | the sale's claimer | the note of what was paid is applied to the shard; paid for instead, the tokens leave to the user |
| is stepped under a call (it goes on with its token leg, owing), and sold from | the claimer | the note names the futures leg alone |
| two deposits, two vaults | each ticket its own vault | a ticket of one leg at the other's vault is refused |

Refused as well: a deposit funded before the account's time, and the second of two in a row until its time; a
token program of the same lengths with one byte of another body (the template's hash), and a script that is not
the output's; an amount of nothing, of 2^63 - 1, a discount under the floor or over the whole; an account that
owes, and one of six legs; a vault, a leg and tokens of different amounts; the payment's tokens to another key,
fewer, or owned by the vault's id again.

| Finding | What it is | Decided |
|---|---|---|
| V1 (low) | a split that names a token leg is wrong at its row (`KpfTCRow`) and not at its end: undisputed it moves the leg to a new account of the same user under the same id, the vault bound as before | said as it is: a wrong statement nobody disputes, and nobody's tokens move by it |
| V2 (low) | a deposit holds its funding coin to the time the account has, not the one it writes: an account that never waited takes a deposit at once | as meant: more margin is safe at once (16.12 (d)) |
| V3 (low) | the vault's and the tokens' carriers, about 1.2 KAS, are whoever's pays the ticket | as meant: it is why a ticket is paid |
| V4 (low; read) | a second token input a payer adds beside the tokens is the payer's own | nothing to decide |

**Read and not run:** a true join of two accounts that each have a token leg; a note that is no ticket at the
ticket's place; the output that is born said to be under an existing vault's id; the token's borrowing on what a
vault owns; the marked account and a shard in the account's place. The default workspace: 639 tests, none failed.

## 17. Options under a reserve, and the books in a tree (27 November 2026; third writing, on paper; a model in numbers, no script)

**State, 2 December 2026** (this heading's words are of its day): built. (`THREAT_MODEL-WHOLE.md` 5.4)

The goal's first row is that everything a user holds (spot, futures, options) is netted in one position, behind one
bond, and that margin is asked for the net risk only. Futures and spot are there (sections 13 to 16). Options are
legs of a position no reserve covers (4b). This section is the form that puts them under a reserve. The user's
decision of 27 November: the form that holds the goal, not a smaller one.

### 17.1 The first writing, and what its review decided

The first writing (commit 86c346e) put the premium in the option's entry, dated a market by its name, asked a
writer the maintenance of the whole underlying, and kept the reserve's rows in a tree by a hashed name. Its review
on paper (`docs/audit/REVIEW-T2-options.md`, N43 to N64) found it **not sound to build from**: four ways to lose
users' coins by the rule as written, with the owner's own keys only, and nothing netted.

| Finding | What it was | Decided |
|---|---|---|
| N43 (high) | an option's entry was a free number, and moved the reserve's equity at once: an owner's own position writes one call entered far from the price, and under a call claims a hundred times what the reserve holds | **an option's entry is its market's price, as every leg's**; the premium is a number of its own (17.3) |
| N44 (high) | the books counted a premium nobody had paid as equity: the owner withdraws on it, has itself called, and the forfeit says it is not owed | **the books never know a premium** (17.3) |
| N45 (high) | "what it lost is not paid" forgave a real loss, since one entry could not tell the premium from what the option was worth | the premium apart; what an option gained or lost exercised is settled as a futures leg's, always |
| N46 (high) | a holder was asked the rate on what its option was worth: at a price above its entry it took the premium out | **the premium is asked whole while the leg stands**, whatever the price |
| N47 (high against the goal) | nothing was netted: a covered call was asked twice its risk, a spread three and a half times | **two sums a group of legs of one underlying** (17.4), for futures as well |
| N48 (medium) | a call ends every option at what it is worth exercised, and an owner makes a call due at will | said as it is (17.3); a deterrent later |
| N49 (high for a reserve with an ended row) | "the committee signs one price for ever" was read by no script | **the price of a day is written once**, as a note (17.5) |
| N50, N51 (medium) | an ended leg left by a statement, which a leg that gained beside losers cannot; nothing refused an entry on a market that had ended | an ended leg leaves by one transaction of anyone's; no entry within a statement's life of the day |
| N52 (medium) | a dated future is a perpetual with a stop | **futures have no day; the day is in the option leg** |
| N53 (medium) | the owner's exercise by statement: it picks the price's edge and the time | **no exercise before the day by anybody** (17.5) |
| N54 (medium) | the band of an option, of the underlying's worth, took half of a premium of 2 % | the band of an option is what its worth exercised changes by where the price is moved the tolerance (17.5) |
| N55 (high for the call) | rows of one underlying had a price each, and a path cannot show that a market has no second row | **the leaves are a list in order of a plain key; one price an underlying in every trace** (17.6) |
| N56 to N58 | an empty leaf; rows that die each day; sizes | 17.6, 17.7 |
| N59 | what 17.4 did not say of a step | 17.4 |
| N60 | F114 written out | 17.7 |
| N61 | an option cannot be sold back | said as it is: a split and a hand-over; a leg that cancels another, later |
| N63 | the order would have had seventeen scripts written twice | the model first (17.8) |

One thing the review saw of the form that is built (N56, its last paragraph) is 17.9.

**The second round** read the second writing (N65 to N77): nothing of N43 to N46 is left, no premium is counted
twice and none is had early; **sound enough to start the model**, with five rules to go into it first.

| Finding | What it was | Decided |
|---|---|---|
| N65 (high) | with what is asked netted, a leg taken out of a group leaves the rest asked nothing: a long and a short of 10,000 units on 10,100 KAS, the short leaves by its user's statement (the end asks only that the coins pay), and a long worth a million stands on a fifth of what an entry asks. A step that names one leg of a pair does the same | **the position that stays is tested as it stays** (17.4) |
| N66 (high) | an ended leg's gain paid to the user's key with nothing asked of what stays: S2 through the day | an ended leg that gained leaves only where the position stands without it (17.5) |
| N67 (high) | "in no statement until its ended legs have left": no step until someone has the day's price written; a reserve uncallable from each day until its note exists | **nothing is frozen**: an ended leg is passed at its day's price (17.5) |
| N68 (high) | a hedge ends by the clock: a long and deep puts whose day is tomorrow are asked the premium, and at the day the long is asked whole and has nothing | within a time T of its day an option gives no credit (17.4) |
| N69 (medium) | the rule for a held option had a cliff at its strike (found by the model the same hour: a put bought against a long was given nothing) | a held option is counted along one of its two lines (17.4) |
| N70 (medium) | a step that names a worthless written call takes its premium and leaves the position lacking as much; "a premium received may be margin" is not safe (one user, two positions) | closed by N65's rule; a premium received is never margin |
| N71, N72, N73 (medium) | a held option in a step of every leg; the fallback pays whoever is out of the money for a committee's silence; a withdrawal over an ended row | 17.4, 17.5 |
| N74, N75 (medium) | what a script still needs said of the leaf and the trace; a row needs more than three sums | 17.6; the row's sums are found in the model |
| N76 (high; of the form that is built) | 17.9 holds by reading, and a band under a call is not enough | **a leg says the time it entered** (17.9) |

**The third round** read the model and added to it (`review_t2_*`, eight tests): faithful where it claims to
be, and its claim stands against a stronger owner and stronger users (the owner pays its reserve up after its own
entries, so that runs reach the days; every price stated at the tolerance's edge; half the users know the next
price and all take every tick; levels counted at exactly what can be lost): nobody unpaid on 1,000 paths a set,
eight sets, ticks of 0.5 % to 4.5 %.

| Finding | What it was | Decided |
|---|---|---|
| N78 (high) | the rule of a young leg, said of a leg, takes a hedge apart: a long and a short of 1,000 units entered together and called a tick later at 101: the short pays 1,000, the long asks nothing | **the young legs of a position are counted together** (17.9) |
| N79 (medium) | the claim does not count what a young leg gives up at a call | it is nothing, and no second claim; said beside the claim (17.9) |
| N80 (high near a strike) | "the stater takes the line that asks less", and a step's stater is anyone: by the lines that ask most, 15,152 of 25,383 positions with a held option between the ends were due while holding half as much again as their least lines ask | **a step is due by one price that shows it** (17.4) |
| N81 (medium; of the form that is built as well) | a book set off, one side of which leaves between two visits, is held by twice the rate on the gross: at its lower level to a move of 2.5 %, not 4.5 % | a number to set with the rates, later; the test is the one to set it against |
| N83 (medium) | "the hedge by the clock is a user's play" was an artefact of short runs: with an owner that pays its reserve up, without the day's rule users are unpaid on 131 paths of 1,000 at ticks of 4 % | the rule is needed against the owner too; the reserve's requirement counts no credit near a day |
| N84 (low) | without the rate on the gross of option rows nobody is unpaid to 4 %; it is the distance from a call | kept |
| N65, confirmed | one leg of a pair leaving as the end is built today: users' positions unpaid on 593 paths of 1,000 | under 17.4's rule: none |

**The edge of the claim**, found: a position, the lower rate less the tolerance (4 % with these terms; the first
failure in most sets at 5 % to 6 %); no earlier edge near a strike or near a day.

### 17.2 What an option leg says

An option leg is a leg of its underlying's market, priced by that market's committee as a futures leg is. Beside
what a futures leg says it says: what it is (a call or a put; held or written by the user), its **strike**, its
**day** (a time: the option is of that time's price and of no other), and its **premium a unit**. Its entry is
the market's price where it entered. **Every leg of a reserve-backed position, futures as well, says the time it
entered** (17.9): the time of the statement by which it entered; a split, a merge, a hand-over and a mark carry
it with the leg. The four numbers are 32 bytes, and lie where a leg of a position no reserve covers has its committee: a reserve
has one committee, in its id, and it is shown apart wherever a price is answered (17.9, built for futures legs).

- What it is worth exercised at a price: for a call the price less the strike, or nothing; for a put the strike
  less the price, or nothing; by its units.
- What it gained: for the holder its worth exercised at the price less the same at its entry; for the writer the
  reverse. A premium is in neither.
- A futures leg has no day.

### 17.3 The premium is coins in the user's position, from the entry to the leg's end

**Whoever pays a premium puts it into the user's position when the option enters, and it lies there until the
option has left.** The premium of a leg is its premium a unit by its units.

- **The user holds the option.** Its own coins stand for the premium: the leg's row adds the premium to what the
  position is asked, whatever the price. When the leg closes (at its day, or in a liquidation) the premium is paid to the
  reserve with what the leg lost, or set against what it gained.
- **The user wrote it.** The reserve's holder puts the premium into the position in the transaction that states the
  entry, from coins of its own (not from the reserve). They are held as a holder's are: the row adds the premium to
  what is asked, so no withdrawal reaches them while the leg stands. At the day they are the user's. Where the entry
  ends unapplied they return to the owner's key.
- **In a liquidation of the user** (its own default): an option it holds closes, and the premium is paid as far as the
  coins go, after what the legs lost. An option it wrote closes, and the reserve is paid the larger of the premium
  and what the option lost: whoever ends an option early by its own default does not keep its price. (A liquidation
  that names a written option worth nothing only to have its premium leaves the position lacking as much as
  before, and is wrong by 17.4's rule of a liquidation.)
- **Under a call** (the reserve's default) no premium moves. A holder keeps its own; a writer keeps what
  the owner paid. What the option gained or lost exercised is settled as a futures leg's.
- **The ledger** takes an option at what it is worth exercised at its entry, by its units. No premium is ever
  equity of a reserve: a holder's premium reaches the reserve as coins, when the leg closes.
- **A premium a user was paid is never margin for its other legs** (a spread is asked the premium it pays,
  beside the one it was paid). With one user's two positions it would be: the premium of one pays that one's
  loss to the reserve, and the other is paid the same by the reserve.

**Said as it is (N48).** An option under a reserve is good while the reserve is not called. A call ends it at what
it is worth exercised; what it was worth beyond that is lost to its holder, who keeps the premium. An owner can
bring a call about (no gate is computed at an entry: 14.3). It then gives up the premium and every other position
of its reserve, and pays the call's price. A deterrent, later: what is left of a called reserve after its claims
goes first to the users whose options the call ended, up to the premium of each, and only then to the owner.

### 17.4 What a position is asked: two sums a group

Today a position is asked the rate on what all its legs are worth (W): a long and a short of one market are
asked both. With options that is twice the risk or more for what options are held as. **What a position is
asked is what it can lose by a move of the rate, legs of one underlying counted together.**

- A statement says the rate it computes with (the end holds it to the terms). For a row at the price a:
  L is a less the rate, U is a and the rate.
- Each leg that stays adds to two sums what it gains from a to L (D-down) and from a to U (D-up):
  a futures leg its worth by the rate, one way and the other; an option the user wrote, exactly what it is worth
  exercised at each end, against it; an option the user holds the same where its strike is outside L to U.
- **A held option whose strike is between L and U is counted along one of its two lines, as the row says**: as
  worth nothing exercised wherever the price goes, or as exercised wherever it goes. Both lie below what it is
  worth, so either is safe; in a user's own statement (an entry, a withdrawal, a close, a split) its stater takes
  the one that asks less. (Counted at its worse end only, a put
  bought against a long was given nothing, and what a position was asked jumped as the price crossed a strike:
  N69.)
- **Within a time T of its day an option is counted in the two sums only where it adds to what is asked** (N68):
  what it would lose at each end, never what it would gain. T is one number, of what the terms have: twice a max delay and a dispute period (14.4's
  bound, a max delay for the time between two visits). It is 17.9's T, and no option enters within T of its day. A hedge so stops counting while
  both legs still stand, and a liquidation that takes the group takes it at its net. (In the model
  without it: a user's such position leaves the reserve unpaid on 955 paths of 1,000; an owner's own, where the
  owner keeps its reserve paid up, leaves users unpaid on 131 at ticks of 4 %. The reserve's requirement counts no
  credit near a day either.)
- **A group** is consecutive legs of one underlying. A leg whose underlying differs from the row before's closes
  the group: R grows by the larger of nothing, what D-down lost and what D-up lost. Rows of one underlying say
  one price, or the row is wrong.
- R takes the place of the rate on W: in the test of an entry (the coins and what all gained at least R and the
  premiums), a liquidation is the rule below. A withdrawal and the close of
  a leg that gained keep their second part as built: the coins at least R, the premiums and what each leg lost
  counted alone. Netting is of what is held, never of what leaves.
- **The position that stays is tested as it stays** (N65). Today a leg that lost closes where the coins pay it:
  without it the position was asked less. Netted, it may be asked more. So every statement that takes a leg out
  and leaves others (a close of one leg, that gained or that lost; a split's two positions) holds what stays to
  the level of an entry: the coins and what the legs that stay gained at least R of those and their premiums.
  **A liquidation of some legs is right only where the position lacks less after it than before it**; else every leg
  closes. Whether a liquidation names a leg or a whole group is decided by that and by no rule of its own.
- **A liquidation is due by one price that shows it** (N80). Anyone states a liquidation, and would choose for a held option
  the line that asks most. So a liquidation's statement names a price within the lower rate of the row's; the rows sum
  what the legs gain from the row's price to it; and the liquidation is due where the coins, what all gained and that
  sum are below the premiums. Exact, one sum, and nothing to choose against the position. A call's test of a
  reserve is the same, over its rows.
- The band stays of what the legs that close are worth; a liquidation's fee keeps its base of today (the worth of the
  legs named: what is asked is nothing for a hedged group).
- An entry says the place its leg takes among the legs, so that a hedge stands next to what it hedges. Legs of
  one underlying that are not next to one another are not netted, which asks more and never less.

Why it never asks less than can be lost: what the legs of a group gain at a price is a line with corners at
the strikes. Futures and written options bend it downward only, so their sum is least at one of the two ends. A
held option bends it upward and the lowest point could lie between: so it is counted along a line below it.

| Position (ten units, the price 100, the rate 5.5 %) | Asked today's way | Asked so | The most a move of the rate loses |
|---|---|---|---|
| A call held alone (strike 100, premium 5) | 50 | 50 (the premium), at any price | 50 |
| Long futures and a call written at 110 (premium 2) | 110 | 55, and the 20 the owner paid lie in the position | 55 |
| Short futures and a put written at 90 (premium 2) | 110 | 55, likewise | 55 |
| A straddle held (call 5, put 4, strike 100) | 90 | 90 | 90 |
| A call held at 100 (premium 5), a call written at 110 (premium 2) | 105 | 50, beside the 20 it was paid | 30 |
| A long and a short of one market | 110 | nothing but what each lost alone | nothing |

A row of a reserve-backed position's trace grows by the two sums, R, and the premiums that stay and that the legs
closing pay: nearer 160 bytes than 120; found in the model. Six legs a position, as today. The table and the
rule are run in numbers (`research_options.rs`): on 400,000 random groups what is asked is never less than what
a move of the rate loses, and exactly that where no held option has its strike between the ends.

**A liquidation** (N59) names legs under the rule above. An option named by a liquidation closes at the liquidation's price: what it
gained or lost exercised from its entry, and its premium as 17.3 says. A user's close of every leg is wrong
while it holds or wrote an option: that would be an exercise before the day. Whether an option whose premium
the coins hold goes on through a liquidation of every other leg is found in the model (N71).
A mark (16.3) names no option. A split and a hand-over move an option with its premium: that is how one is sold
(N61).

### 17.5 The day

**An option is of its day's price, and closes on no other.** Nobody exercises before the day: not the holder, not
the writer, not the owner (N53). Before its day an option closes only in a liquidation, under a call, or with its
position.

- **The price of a day is written once.** Anyone writes the price note of a market at a day, from the
  committee's signed price of that time (the citation, as a disputed price is answered). The price note stays; every
  script that needs the day's price is shown it.
- **An ended leg closes by one transaction of anyone's**, shown the price note: no statement, no dispute period (the
  price is written; the script computes the one leg). **One that lost always closes so**: the coins pay what it
  lost and its premium, and what they do not pay the position owes (16.18). **One that gained closes so only
  where the position stands without it** (the test of a close: the coins at R of what stays, the premiums and
  what each leg that stays lost alone); else it stays, at its day's price, as a gain that counts for the
  position's standing and is no coin, and closes when the test passes or with every leg (N66: S2, through the
  day). Whoever sends the transaction has a keeper's fee from the position.
- **The band** of an option is what its worth exercised changes by where a price is moved the tolerance: at its
  entry (nothing for an option that entered further from its strike than the tolerance), and at a close at a
  stated price (a liquidation). At the day's written price only the entry's part is taken.
- **No entry** of an option within a statement's life of its day, or after it.
- **Nothing is frozen** (N67). Between its day and its close a leg is passed by a row at its day's price: it
  adds what it gained or lost there, and nothing to the two sums. That price is answered by the day's price note, or,
  where none is written yet, by a citation of the committee's price of the day (what the price note would be written
  from). A liquidation, a withdrawal and a call close go on over it.
- A reserve's row of an ended day is counted at its day's price in a withdrawal's and a call's trace, answered the same
  way. Where nobody has written the price, a call's trace counts the row at what its legs were entered at (a
  leaf holds that: 8 bytes), which is what the fallback pays.
- **The fallback.** Where no price of a day was written by a time the terms say after it, an ended leg closes
  at its entry, and its premium returns to whoever paid it. It pays whoever is out of the money for the
  committee's silence (a call written at 100 whose day was at 130: 30 a unit not owed), and the owner names the
  committee: the time is long, and it is said to a user beside 14.7's lines (N72).

### 17.6 The books in a tree

**A reserve's rows are the leaves of a tree, in the order of a plain key.** Today a reserve's four rows are written
whole (408 bytes) in every transaction that shows it. Instead the reserve holds the root; a script that reads or
changes a row is shown the row and its path (six hashes: 192 bytes).

- **The key** of a row is written plain, not hashed, 78 bytes: the underlying's market, the scale, the price's
  limit, the day, what it is (futures; calls; puts) and the strike. No committee: a reserve has one, in its id
  (17.9). Futures: a day and a strike of nothing. Keys are compared as numbers of 8 bytes (the market's 32
  bytes as four), so that the rows of one underlying are next to one another, its futures first. **The key
  of nothing is below every key by rule, not by its numbers**: eight bytes of a market's id with their top bit
  set read as a number below nothing, and such a key would be below the head's (found by the model:
  `ledger.rs`, not yet the form of any script).
- **A leaf** holds its row (the key, the reserve's net units, the gross, what its legs were entered at)
  and **the hash of the key of the leaf after it**: 147 bytes hashed. The key after is shown plain only where a
  row is put in or taken out. A leaf and an inner node are hashed under different tags; an empty leaf is one
  value. **A head leaf**, of the key of nothing (below every key: a scale of nothing is no row's), is in every
  tree from its opening: a tree is never empty and every row has a leaf before it. A row's place among the
  sixty-four is whichever is empty: the order is the keys', not the places'.
- **The ledger's hash** takes the place of the hash of the four rows in a reserve's state: the hash of the sum of
  all rows' gross units, of the root, and of the hash of the claims' numbers (17.7, 17.10). No byte of the
  reserve's moving part changes, and a script that touches no row carries 32 bytes as today.
- **A new row** is shown the leaf before it (two paths, the second checked against the root as the first
  rewrote it) and written between: so no key has two rows. A row of no unit is taken out by anyone, shown the
  leaf before it, by a script of its own (a ledger note's applying stays one path). Rows of ended days leave the tree
  so.
- **The sum of the rows' gross units** is in the ledger's hash (not a count of rows: a script that missed one
  crossing of nothing would leave a count wrong for ever; review T4). A call ends where it is nothing.
- The depth is a number of the reserve's terms: six for the first form (sixty-four rows: an underlying of three
  days and ten strikes is sixty).
- What a row is worth to the reserve at a price is its net units by what a unit is worth there. What the legs
  were entered at stays one number over all rows (an option at what it was worth exercised at its entry).
- **The requirement** is the two sums of 17.4 over the rows of one underlying, which the order puts next to one
  another, and the rate on the gross as today.
- It takes away the limit of four markets a reserve.

Sums in the inner nodes (what all calls of a day are worth at a price by one path) were considered: not for the
first form. The ordered list is what they would be built on.

| What a script does | Shown | Bytes (today: the four rows, 408, always) |
|---|---|---|
| reads or changes a row that is there (an entry on a market the reserve has; a ledger note applied) | the leaf's 147, its place, six hashes (192) | about 350 |
| puts a row in (an entry on a new key) | the leaf before and its path, the key after it plain (78), the empty place's path against the root as rewritten | about 630 |
| takes a row of no unit out (anyone; a script of its own) | the row and its path, the leaf before and its path | about 700, a transaction of its own |
| touches no row (a top-up, a withdrawal's end, a claim paid) | the count, what was paid, the root | 50 |

A reserve of up to four futures markets so pays about 60 bytes less where a row changes and about 220 more where
one is new. **Open, for the review on paper:** `KpfResAnswerPrice` reads a row's committee for its citation today:
with none in the key it opens the reserve's id by the seed (an argument more). A call's object holds four heads
and four prices today (368 bytes): with a tree it holds the root of the call's trace, and `KpfResCallClose` is shown
a row of that trace by a path for each underlying of the position's legs (about 280 bytes an underlying, where
it reads 8 bytes a leg today). Who pays for taking dead rows out, at sixty-four rows.

### 17.7 A withdrawal and a call are traces; what a called reserve has paid

With any number of rows no script reads them all. **A withdrawal is stated as a position's statements are**: a trace
of a row a row of the ledger, in the tree's order, with running sums, and the end held to the rule. The
statement holds the trace whole, as a position's does, and a list of its prices in order (a market, its limit,
a day, the price): a trace held by its root would be disputed blind (17.10, T9).

- A trace's row is the leaf the row before named as next: the first is the leaf the head names, the last names
  none, and the trace says its count. A row left out or named twice is wrong at the row after it.
- **One price an underlying**: a row whose underlying is the row before's and whose price is not, is wrong
  (unless its day has passed: 17.5).
- A dispute names the end, a row (answered with its leaf's path) or a price. A withdrawal is held up for its max delay
  and two dispute periods at most, at a bond a round, as today.
- The call's object holds the list of the call's prices in order (one a market, and one for each ended day): a
  call close reads a leg's price from it at the place its liquidator names, and the list has one price for it
  (17.10, T10).

Sizes, estimated and not measured (N58): a withdrawal stated about 3.8 kB at any count of rows; a row answered about
5 kB; today's withdrawal is 3.2 kB.

**Two classes of claim (review T3, L1 and L4).** A claim is of the first class, or of the second: what the young
legs of a position gained (at a call close, where today it is nothing; at a close or a mark stated after the
call's time), less the band of those legs. The second class is paid after every claim of the first is paid
whole, of what is left, at one share among themselves. An owner that brings a call about to be rid of what its
newest users gained is not rid of it; and a leg of its own, young, takes nothing from a claim of the first
class, and from the second only what the price moved beyond the band while the call was due.

**What a called reserve has paid (F114, N60).** The reserve, called, has: H, what it holds; C, what it owes by
claims, which does not fall when a claim is paid; D, what it has paid to claims. T is H and D: it does not
change when a claim is paid and grows by every coin that reaches the reserve.

- A claim is a ledger note of its key, its amount A, and a, what it has been paid.
- Where T is at least C the claim is paid A less a, and spent. Else its part e is A by T over C (in the unit
  `KpfResCallPay` has, chosen from C; C rounded up, T down), and it is paid the smaller of e less a and H, and
  nothing where e is not above a. H falls and D and a rise by what is paid; the ledger note is written again.
- A part of less than a ledger note's least is not paid.
- No claim is paid before the call's time, a max delay and two dispute periods: no statement of before the call
  is still to be applied.
- The call ends where the count of rows is nothing and D is C. A reserve that never holds enough stays called,
  its claims standing: that is what makes late coins the claims' and not the owner's.

### 17.8 The order

1. **The model, no script** (`research_options.rs`, eight tests). The option leg with the premium beside it;
   the two sums with the two lines and the time before a day; the position that stays tested as it stays; and
   **a reserve over time**: users with the positions options are held as, an owner with positions of its own keys
   who knows the next price (a leg of any size the way it goes; a hedge that ends by the clock, its own or a
   user's; options of any premium; a position's withdrawal and a reserve's withdrawal of all the rules give, the withdrawal again after the price
   moved and before anybody liquidates a position), a day that falls between two visits, and whoever watches once a
   tick. On 15,000 paths (five sets of plays, ticks of 0.5 %, 2 % and 4 %) **no user is left unpaid and no
   position leaves the reserve unpaid**. Without a leg's time (as the form that is built) users are unpaid on 443
   paths of 1,000; without the day's rule the reserve is unpaid by a user on 955. The review's third round added eight
   tests to it (17.1). **Shown since (28 November 2026): a liquidation by a price that shows it**
   (`a_liquidation_is_due_by_one_price_that_shows_it`: on 150,000 positions a liquidation is due by some price exactly where
   the position, after some move of the lower rate, has less than its premiums; a position no price shows due
   has its premiums after any such move; a liquidation due by a price is due by the two sums with the lines that ask
   least as well, which liquidate 580 positions more than can fail to pay; and of the positions that the lines that
   ask most would liquidate on half as much again as they can lose, 8,244, none is due by any price). **And a liquidation
   of some legs** (`a_liquidation_of_some_legs_is_right_only_where_the_position_lacks_less`): a long liquidated away from
   a written call is right (the position lacks 1,500 where it lacked 6,620), and with the call close after it
   the reserve has what a liquidation of both at once gives it; the call named alone, worth nothing, for its premium
   leaves the position lacking as much as before, and is wrong (17.3's line; at random, 30,029 such liquidations, all
   wrong by the rule); **N71: a held option whose premium the coins hold goes on through a liquidation of every other
   leg** (the position then lacks nothing and is due at no price), and where the coins do not pay the others'
   loss it stays on nothing and is due next. On 58,819 positions due by a price, of every liquidation of some of their
   legs 503,427 are right and 269,239 wrong. Found: legs that close apart leave the reserve what they leave it
   together only because what the coins do not pay is owed by the position and what a later leg gained is set
   against it (16.18: without that, less in 74,463 of the right liquidations); and then never less by more than the
   bands (together, the futures legs' bands are taken from what all gained; apart, a leg's band is at most
   what that leg gained: 53,391 liquidations). **And a held leg of a group ending at its day**
   (`a_held_leg_that_gained_at_its_day_leaves_only_where_the_position_stands_without_it`). 17.5's test is read
   as a futures leg's that gained and closes (16): what the ended option gained, less its premium, is asked
   of the reserve and paid to its user, out of the position; so it closes only where the position stands on its
   coins without it, and else its gain stays in the position, at its day's price, counted and no coin. A call
   held at 100 for 5 whose day comes at 120, beside a call written at 110 that stands on: its 150 stay (the
   position would be asked 186 and has 70), the position has 120 and after a move of the lower rate 66, its
   premium and more; paid out at the day, the written call would stand on 70 having lost 100. At random
   (40,000 positions, the price then moving a lower rate a visit, the user taking all a withdrawal gives): by the rule
   the gain stayed on 3,836 paths and closed at once on 4,685; paid out at the day whatever stays, the reserve is
   unpaid on 474 paths, twenty-eight times as much. **Found (M1): with the rule the reserve is still unpaid on 34
   paths, never by more than the band.** A position may have its premiums in what its futures legs gained, and
   a liquidation pays what they gained less their band: the test of a liquidation counts no band. For the position's side
   (17.8, 6): a liquidation is due where the coins, what the legs gained less the band of the futures legs, and the
   sum to the price named are below the premiums; or a liquidation takes no band (its price is its stater's, within
   the tolerance, and the band is there for that). Decided by review T11 (D8) and shown: the test counts what
   a liquidation would leave the position (17.8g, D): the reserve is then unpaid on no path, 43 visits liquidate a position
   the plain test does not, and a position that took all a withdrawal gives is due at no price after a move of the
   lower rate. Still to say before it is carried into
   `backed.rs` and `reserve.rs`: the sums a row needs (with the position's side); N81's bound is 17.8f's, left
   for the last phase.
2. **The leg as it will stay**, futures only: the time it entered, and a day, a strike and a premium of
   nothing; under a call a leg younger than T asks nothing (17.9, F116); the two bounds of a stated price
   rounded inward.
3. The tree, futures only, with the leaf as it will stay: every test of today passing.
4. A withdrawal and a call as traces by a root, one price an underlying; what a called reserve has paid (F114).
5. The price note of a day, and the transaction by which an ended leg closes.
6. The position's side: the two sums in `KpfBackedAnswerRow` (for futures as well: what a futures position is asked changes
   here, and the tests of amounts with it), the option leg, the ends, the statement's rate.
7. Option rows; the entry with its premium; the liquidation, the call close, the entry that ends.

**Left out of the first form**, and the goal's first row holds without them: exercise before the day; dated
futures; sums in the tree's inner nodes; a depth above six; a leg that cancels another of its series; the
deterrent of 17.3.

### 17.8a The order of the books' steps, after review T4

Steps 3 and 4 above are not built in that order: a withdrawal's end, a call's end, a price of a reserve, a call close
and a claim's payment read four rows today, and with a tree and no trace they have nothing to read. Traces do
not need the tree; the tree needs traces. Four commits, each with every test of today meaning what it meant:

1. **The ledger's hash, on today's four rows**: the sum of the gross, the hash of the rows, the hash of the
   claims' numbers. No rule changes; about 40 bytes more where rows are shown. **Built** (`s286_books_sil.py`,
   run after every other generator; `Reserve::books_hash`): the nine scripts that show the rows take 41 bytes
   beside them, and the three that rewrite a row rewrite the sum. Review T3's second round: nothing found; 88
   transactions with another sum or another hash of the claims refused in the ten entries; the sum followed
   through a reserve's life (entries on a new row and on one that is there, a void note, a call, a note of two
   legs of one row, a claim, the call's end); a reserve of the old form, a position and a note refused in the
   reserve's place; no script that carries the 32 bytes compares them with rows. An entry stated is 5,040 bytes
   (4,902), a ledger note of one leg applied 4,314 (4,118), a claim paid 3,624 (3,453); the default workspace 674
   tests, none failed. **To know:** no script compares the sum it is shown with the rows it is shown: it holds
   by the hash from the opening on, since the three scripts that rewrite a row rewrite the sum in the same
   branch. The commit that reads the sum where `KpfResCallPay.end` reads the four rows today (3) keeps both until
   the tree. And: tests that change an argument by its place in the list were refusing for the wrong reason
   after an argument was added (five of the review's own, found and corrected): a change that adds an argument
   brings the places along.
2. **A withdrawal and a call as traces, on four rows**, with today's judgement of an end kept as what the trace is
   compared with; the call's object a list of prices. **Built and reviewed** (17.8b; `s294_trace_sil.py`, run after
   `s286`; `Traced`, `Priced`, `TraceRow` and `Reserve::traced` in `reserve.rs`): a withdrawal and a call say a trace;
   `KpfResAnswerWithdraw` and `KpfResAnswerCall` read no row; the new `KpfResAnswerRow` answers a row (the library has 71
   scripts); `KpfResAnswerPrice` answers a price of the list (the points 5 and above) and its order; the call's
   object is the list, and `KpfResCallClose` reads a leg's price from it. In the model, on 80,000 random reserves and
   prices, the trace judged a row at a time is the verdict of the end over the rows (14,594 right, 61,026
   wrong, 4,380 of no verdict), and each of 291,880 numbers of a right trace moved is wrong at its own row. At
   the engine (`a_draws_trace_is_answered_a_row_at_a_time` and the tests of a withdrawal and a call brought along):
   every row answered right and no other verdict taken; a sum, a place, a price's place moved, each answered
   wrong at its row and the reserve again; the counts as written, at the end; a list out of its order, a market
   twice, a price of a day, wrong at the second with nothing cited; an entry no row is of cited by nobody; a
   statement of another length refused where it is stated. **One thing is not as 17.8b has it:** a market in
   the list is the name its row has (the hash of its kind and its market, as a row's head holds it), not the
   plain market: a row's answer and a call close compare bytes they have today, the price's answer keeps its
   citation's market shown, and whoever states a withdrawal gives a price a row as before. The plain market comes
   with the tree's keys (4), where the rows' names change as well.
   **Review T5** (`docs/audit/REVIEW-T5-trace.md`; its tests `auditT5_trace.rs`; the earlier reviews' tests
   brought along; the default workspace 689 tests, none failed). Every point of a right statement is answered:
   the end, the four rows (one with no market by its sums), each price with its citation, and every point
   beyond the list up to the largest number with nothing cited. No wrong statement was found that is answered
   right everywhere: on 14 random reserves, a withdrawal and a call each, 347 points of the rule's traces answered
   right and not wrong, and 747 traces with one thing changed each answered wrong at the model's point (127 at
   the end, 551 at a row, 69 at a price), and again under a dispute of another point. A withdraw lives no longer
   for having nine points: the last time to dispute does not move.

   | Finding | What it is | Decided |
   |---|---|---|
   | R1 (high) | a list's day was read as a number by the row's and the price's answers and as bytes by the call's step, and a number of nothing has two forms in eight bytes (F70 again): a call with one byte so written was right at every point, was applied, and no account of that market could be liquidated under it: the reserve called for good | **fixed, and closed at the engine** for a call and for a withdrawal: both answers compare the eight bytes with eight of nothing, as the step does (the row of that market and the price of that entry are answered wrong and not right, the reserve again); what is said is read back only where it is written back the same. No other number of nothing is read by two readers that could disagree: the day was the only one that also goes into an object compared as bytes |
   | R2 (low) | under a false call nobody disputed, a position is liquidated only if the list has its market's entry (the end wrote the four heads itself before) | said: a call's list is looked at, as its prices are |
   | R3 (low) | the model's judgement of a row differs from the script's where a sum said is at the end of 64 bits (nothing is gained by it) | the model follows the script's order |
   | R4 (low) | the call's object says no scale: a call whose row says another scale is the same object | as meant (17.8b): a leg has its row's scale |
   | R5 (low) | measured: a price answered is 9,454 to 9,566 bytes (8,226), a call's step of one leg 6,912 to 7,024 (6,890): heavier than estimated | said |
   | R7 (low; open) | by R1's fix the model reads no statement that writes any number of nothing its other way, and the scripts still do: a wrong withdrawal so written is answered wrong at the engine, and a watcher's tool can neither name its wrong point nor answer it | the model is to keep the bytes as said beside the numbers (judge by the numbers, answer with the bytes); with the next change of these builders |

   Measured: a withdrawal stated 3,382 bytes at two markets and 3,494 at four (about 3,200); a call stated 3,423 and
   3,535 (2,913); a withdrawal's end answered 3,407 and 3,519 (about 5,050); a call's 3,512 and 3,624 (5,402); a row
   answered 4,176 and 4,288. `KpfResAnswerWithdraw` is 1,747 bytes (3,234), `KpfResAnswerCall` 1,853 (3,695),
   `KpfResAnswerPrice` 2,700 (1,810), `KpfResCallClose` 5,056 (4,829), `KpfResAnswerRow` 2,098. And found on the way: one of
   the earlier reviews' tests had passed for the wrong reason since a point's number changed its meaning, and
   another named places as rows where they are the list's.
3. **The claims**: no claim paid while a row has a unit, what a called reserve has paid (F114), two classes (L1,
   L4). In three pieces (17.8c). **(a) What a called reserve has paid: built and reviewed**
   (`s310_claims_sil.py`, run after `s294`; `Claims`, `Claim` and `Reserve::claim_paid_at` in `reserve.rs`): a
   reserve's state has the claims' three numbers, shown plain beside the rows (36 bytes where 41 were); the IOU
   says four numbers everywhere (three of nothing while its reserve is not called); `KpfResCallPay.pay`
   pays a claim its part of all the reserve ever held for its claims, the first class before the second, from
   the call's time, a max delay and three dispute periods on (an input that landed then shows it), and writes
   the claim again while it is not whole; `KpfResCallPay.end` ends the call where what was paid is what is owed.
   At the engine: a reserve of 24.7 KAS that owes 45 pays its two claims their parts (one share, whatever the
   order), stays called, and takes 30 KAS that reach it late: the claims are then paid whole and the call ends
   with what they left: **F114 is closed in this form.** A part below a ledger note's least waits; a claim that is
   covered is paid whole whatever its size; no claim is paid before the time; a sompi more, a claim spent while
   it is not whole, what is owed falling, the call ended with the numbers left: each refused. The second class's
   part is run on reserves made by hand (no script writes a claim of it before (b)).
   **Review T6** (`docs/audit/REVIEW-T6-claims.md`; its tests `auditT6_claims.rs`, fourteen; the earlier
   reviews' tests brought along: 24 failed by the change, each as it was meant to; the default workspace 703
   tests, none failed). **No finding above low; F114 is closed at the engine**, in review 65's own numbers (100
   KAS held against claims of 120 and 80, then 60 KAS a position pays later: 60 and 40, then 36 and 24, and no
   end of the call before). No claim paid more than its part and no second class before the first: the model
   is the script written out line by line on 360,000 random reserves and claims; at the engine 1,200 reserves made
   by hand, 7,087 outcomes written otherwise refused, and none of 7,720 taken for claims the model refuses;
   over 6,000 sequences of two to six claims of both classes with coins arriving between payments, nothing is
   paid beyond what is held, the second class never has what the first is still owed, what a claim has been
   paid is its two parts to the sompi whatever the order, and every call ends once what the reserve ever held is
   what it owes.

   | Finding | What it is | Decided |
   |---|---|---|
   | K1 (low) | the last part of a claim, where it was below a note's least, asked no output and was whoever paid it's: for any claim paid a part before, up to 0.2 KAS a claim (ten claims of 1 KAS, 8.1 held: an owner that pays in the rest pays each "whole" with no output, and has 1.9 of the users' 10 and their notes' least) | **fixed, and closed at the engine**: the payment that makes a claim whole pays its key the part and what the claim's note held, in one output, whatever its size (the ten users have their 10 KAS and their notes' least; the owner is out what it paid in; 129 payments with another output refused). Whoever pays a claim gains nothing and is out its fee, about 0.011 KAS: a claim is paid by its user, or by the owner, who needs every claim whole to have its reserve back |
   | K2 (low here; F96's kind) | a note that was never counted is paid as a counted one, up to what its class is still owed, and the call ends with the real claims short by it (claims of 30 and 15, a stray of 20 shown first, 45 held: the stray has 20, the 30 has 25 and goes on, the 15 is paid by no outcome, the call ends) | said: the bound makes the call end; it does not protect the claims. A set of the claims counted comes with the tree. Only a wrong statement nobody disputed writes such a note |
   | K3 (low) | a reserve kept before this form did not read back; a claim partly paid has no kept form; no command pays a claim or ends a call | the first fixed (a reserve of no claims' numbers is kept as before); the others with the commands of this form |
   | K4 (low) | "at most 7 parts in ten million less than its exact share" holds near full cover only: at half held a part in a million, at a thousandth 333; under two units in sompi, never above | the sentence of 14.6 is of the unit, not of a ratio |
   | K5 (low) | a part below a note's least waits, for good if nothing more comes: a claim of A is first paid once what the reserve ever held is 0.2 KAS by what it owes over A (in the sequences 50,695 of 84,469 claims shown waited) | said to a user; nothing is taken, the part stays in the reserve |

   For (b): a claim counted after another was paid whole (a mark's ledger note applied late, at the engine) has 50 of
   150 where its part is 75: 17.8c's "second once anything was paid". Measured: `KpfResCallPay` 2,523 bytes
   (1,691); a claim paid whole 4,455 (3,624; estimated 4,100), a part and written again 4,491, the call's end
   4,345; a ledger note of one leg applied 4,441 to 4,585 (4,314); an entry stated 5,056 (5,040).

   **(b) The second class, and (c) the row's gate: built and reviewed (S1, S2 and S6 open)** (`s322_second_sil.py` and
   `s320_gate_sil.py`, run after `s310`; `Reserve::left_class`, `marked_class`, `young`, `CallClose::young` and the
   gate in `Reserve::entered`). `KpfResCallClose` writes a ledger note of tag 9 that says, beside what is asked, what the young
   legs gained together less their band; `KpfResApplyLeft`, `KpfResApplyLeftMany` and `KpfResApplyMark` (which opens the ledger: 68
   bytes) count what a ledger note asks of a called reserve in its class, and write the claim with both amounts;
   `KpfResVoidLeft` takes a ledger note of tag 9; `KpfBackedOpenLeg` holds the row's gate. At the engine:
   - **L4's play** (a reserve of 20 KAS, a user's long of 5 units that gained 15 a hundred blocks after it
     entered, an owner's own long of 1,000 units entered at the call's time): the user's call close says 14.35 KAS of
     the young's (15 less the band of 0.65); its ledger note is counted of the second class; the owner does not have
     its reserve back while that claim stands; the claim is paid whole from the time of the claims, and the call
     ends with what is left. With the gate the owner's leg does not enter that reserve at all: it asks 1,007.5
     KAS held, and enters where the reserve is paid up.
   - **L1**: the same leg closing by its user's own statement after the call: its ledger note is of the second class,
     whole; counted of the first, refused. A leg that entered T before the call: of the first.
   - **T29**: an old leg's ledger note counted after a claim was paid: of the second class.
   - A call close's ledger note is held to its legs; shown as a position's own, refused; the young's amount a sompi more,
     without its band, as what is asked, or left out: each refused.
   - **The gate**, to the sompi: a leg of 100 units at 10 in a row of its own asks 77.5 KAS held (7.75 %); a
     sompi less, refused; a reserve that owes holds that much more; a short that sets a row off enters a reserve
     of 1 KAS (155 asked before, 122.5 after), one that turns the row and asks more does not; another row's
     requirement is not counted.
   **Review T7** (`docs/audit/REVIEW-T7-second.md`; its tests `auditT7_second.rs`, eight; the earlier reviews'
   24 failing tests brought along, none weakened; the default workspace 713 tests, none failed). **L4 and L1,
   as they were found, are closed at the engine**; N1 and T29 (a claim counted late) closed; nothing young
   dilutes the first class (108 notes made by hand of every combination applied as the rule says, 574 other
   outcomes and kinds refused); nothing is claimed twice; the gate is the model's to the sompi on 120 random
   rows. F116 is closed for a young leg: an owner's young leg is a claim of the second class, paid only what is
   held beyond the honest claims, whoever is shown first. With the gate and the second class both, L4's user
   (the reserve paid up for the owner's long) is whole at moves of 0, 1, 2 and 5 % and at 1 % down, has 18.97 of
   19.85 at 8 % and 16.21 of 21.14 at 10 %; the paper's 3.79, 2.12 and 1.16 of 15 do not hold with the gate,
   since what the owner paid in is in what the reserve ever held.

   | Finding | What it is | Decided |
   |---|---|---|
   | S1 (medium; open) | **a leaving raises its row's requirement with no gate, and the leg that stays is as old as its owner likes.** In L4's reserve: the owner's long of 1,000 units enters with 1,007.47 KAS held; its short of 1,000 from a second position enters by the gate's second arm; hedged, it withdraws 272; the short leaves by its own statement; the row is one-sided on 734 KAS (5.6 % where the gate asks 7.75 %) and a call is due at once. With no move nobody loses. With 10 % up before the call: the long old, a first-class claim of 1,436, the old user has 11.01 of 21.86 and the young one nothing; the long young, the old user whole and the young one 11.81 of 21.14. It costs the owner time, and needs a move beyond what the reserve holds while a call is due | open. Two directions: the upper rate on the gross at half the upper rate on the net (a row set off is then held as its larger side alone would be: a number, with the rates); or a leg is young where its row's net grew by a leaving within T. For the owner of the design; with the rates |
   | S2 (medium; open) | the gate reads what is held, not the equity, and one row: on a reserve that holds 20 and has an equity of 5, a leg of 2 units more enters and a call is due at once (the user then loses its band and no more); a reserve of 775 KAS takes 1,000 units in each of four rows and is asked 3,100 | said in 17.8c already (it bounds a leg; it is not the rule of 12); a number over the rows is the tree's question |
   | S6 (medium; rests on 17.9) | the gate's price is the one the entry states: a long of 10,000 units "from a sompi" enters a reserve of 1 KAS, and a call is due at once; if nobody disputes the entry's price, its step says 128,700 KAS of the young's | as every statement: a wrong price is answered wrong and the entry undone. Whoever watches disputes an entry whose price is not the market's; the second class bounds what it takes to the young |
   | S3 (low) | a young leg nobody liquidated leaves at its own later price: a second-class claim of 48.5 where its step said 18.8 (F95, inside the second class) | with F95 |
   | S4 (medium; a hole in the tests, not the scripts) | about a dozen places in the earlier reviews' tests applied a step's output as a note of tag 6, which no script writes (the builder made the input): two tests passed on the changed scripts so, one of them still asserting L4's hole | re-derived by the review: a step's note is held to its hash and applied with its tag, and the same transaction with the other tag refused. One line of `thin_withdraw.rs` has the same weakness (refused for its outcome, not its hash) |
   | S5 (low) | the gate's arithmetic refuses an entry where its row's gross is worth more than 64 bits at the leg's entry, even a leg that sets the row off | said |

   Measured: an entry stated 5,554 bytes (5,056; `KpfBackedOpenLeg` 2,982); a ledger note of one leg applied 4,852 to 4,944
   (4,441 to 4,533; `KpfResApplyLeft` 2,916, `KpfResApplyLeftMany` 5,093); a call close of one leg 7,355 to 7,407 (6,972 to
   7,024; `KpfResCallClose` 5,439); a mark's ledger note applied about 3,100. **The two common paths are about 10 % and 9 %
   heavier than before these two pieces, where 17.8c estimated 5 %.** Not reached: `KpfResVoidLeft` with a ledger note
   of tag 9 at the engine; the entry undone after S6's; S1's withdrawal at the engine and S1 in four rows; terms other
   than the tests'.

4. **The tree**: it then touches only the scripts that read one row, and a row's answer.

### 17.8b A withdrawal and a call as traces, on four rows (17.8a, 2; on paper, reviewed)

**State, 2 December 2026** (this heading's words are of its day): built, read at the engine (T5). (`THREAT_MODEL-WHOLE.md` 5.4)

Today a withdrawal says 40 bytes (an amount and a price a row), and one script, `KpfResAnswerWithdraw`, computes its end over
the four rows: five points (the end, and a price a row). A call the same (`KpfResAnswerCall`), and its object holds
the four rows' heads and prices (368 bytes). This is what they become, with the rows still four and written
whole: the rule is the same, and `draw_end_judged` and `call_end_judged` stay in the model as what a trace's
verdict is compared with, on random reserves.

**What is said** (the bytes of a withdrawal's and a call's statement):

| | Bytes | |
|---|---|---|
| the amount | 8 | a withdrawal's amount; nothing for a call (kind 11: its fee is the terms') |
| E, and **the list of prices** | 8 + 56 a price | a market, plain (32), its price's limit (8), a day (8; nothing: the price now, and nothing else until the day is built) and the price (8); in the order of the keys (`ledger.rs`), no market and day twice; four at the most |
| N, and **the rows** | 8 + 40 a row | the row's place in the ledger (8: its number among the four now, a leaf's place with the tree); the place of its price in the list (8); and the three sums up to it: what the net units are worth, what the gross units are worth, and what the reserve's net units are worth signed |

184 bytes and 56 a price: 240 at one market, 408 at four, where it is 40 today. N is four: a row with no market
is a row of the trace, and its sums are the row before's.

**The points:**

| Point | What is answered | By |
|---|---|---|
| 0 | the end: the last row's sums against the rule (the upper level for a withdrawal, the lower for a call), the amount, the outputs; and for a call that its object is the list | `KpfResAnswerWithdraw`, `KpfResAnswerCall`: no row is read, the rule's arithmetic as today |
| 1 to N | a row: the row of the ledger at that place (of the 408 bytes, until the tree), the price the list has at the place the trace's row names (the hash of its market the row's name, its limit the row's, its day nothing, the price within its limit: judged before any worth is computed; a row with no market adds nothing), the sums the row before's and this row's worths (a call's price moved the tolerance, by the row's net: the answer is told the kind) | a script of its own, `KpfResAnswerRow` |
| N + 1 to N + E | a price of the list: within the tolerance of the committee's at the statement's time (the reserve's id opened by the seed: 17.9), and strictly above the entry before it in the order (where the order is wrong, no citation is needed) | `KpfResAnswerPrice` |

Five to nine points at four rows, five today. **Every point from nothing up is answered**, and a trace that is
not well made is answered wrong and not by a script that fails: a point nobody can answer lapses at the
stater's cost (`KpfStmtDisputePoint.lapse`), and an owner's other key would end every call for nothing. So a point beyond
the trace is answered right with nothing cited, and a place beyond the list or a count that is not the length's
is wrong. The rates are counted once, at the end, on the totals, as `need_of` does: a trace of the three sums
gives today's verdict bit for bit (where a worth or a sum does not fit 64 bits, the row's script or the end's
fails, and the dispute lapses at the stater's cost). N is the reserve's rows (four) by the end's reading of the statement's
length; with the tree (commit 4) it is the list from the head, and a point more holds that the last leaf names
none.

**The call's object** is the list (E by 56 bytes, hashed flat as its body is today): 224 bytes at four markets,
368 today. `KpfResCallClose` reads a leg's price at the place its liquidator names: the entry's market and limit are the
leg's, its day nothing. No entry is twice in a list whose prices' points were open to dispute, so whoever liquidates
has nothing to choose.

**What changes:** `KpfStmtState` (what a statement of kind 5 or 11 may say: a length of 184 to 408 bytes by steps of
56, where it is 40: about 50 bytes more in every statement of every position, since the script is one),
`KpfResAnswerWithdraw`, `KpfResAnswerCall` (they read no row; the call's end hashes the list out of what is said),
`KpfResAnswerPrice`, `KpfResCallClose` (the entry a leg is shown: its market the leg's, its limit the leg's, its day
nothing; a price of nothing stays a price), the new `KpfResAnswerRow`; `Draw`, `Called` and their builders. What
does not: the rule, the bonds, the times, `KpfStmtDisputePoint`, `KpfResCallPay.end` and `KpfResCallVoidOpenLeg` (they carry the
hash of the call's body), `KpfResVoidWithdrawByNote` and `KpfResVoidWithdrawByOpenLeg`, every script of a position.

Sizes, estimated by the review: a withdrawal stated 3,450 to 3,650 bytes (about 3,200 today) and a call stated 3,150
to 3,350 (2,913); the ends answered about 3,500 (5,050 and 5,402); a row answered 4,300 to 4,500 (new); a
price answered 8,390 to 8,560 (8,226); a call close of one leg 6,520 to 6,750 (6,890). A withdrawal lives no longer than
its max delay and two dispute periods whatever the number of points, and a stall costs a bond a period, as
today.

**Said beside 14.7's lines (T23, of today's form as well):** a row of a market the committee does not sign makes
a reserve that cannot be called (that price has no citation). Whoever watches disputes any entry whose price
nobody can cite; a user reads the markets of a reserve before it enters.

The checks of each script, as lists to build from, are in `docs/audit/REVIEW-T4-tree.md` ("Second round").

**The row's gate (for commit 3, with numbers in the model first).** A gate of the whole ledger at every entry
is a trace on every entry (5.2 to 5.4 kB now, about 3 kB more at sixty rows): not that. But `KpfBackedOpenLeg` reads
the leg's own row, and can hold, with nothing more shown and about 200 bytes of script, that **what the reserve
holds less what it owes is at least the upper requirement of that row with the leg, at the leg's own entry**.
The 1,000 units of L4's play ask 1,012 KAS of a reserve that holds 19.9: refused; 14.7 units enter. With it the
review has L4's user whole at moves of 1 % and 2 % with one row, and with all four rows at their caps and
every market moving the owner's way 12.3 of 15.3 at 1 % and 9.1 of 16.0 at 2 % (2.12 and 1.16 with no gate).
It counts what is held and not the equity, and a row at a time: it bounds a leg, it is not the rule of 12.

### 17.8c The claims of a called reserve, and the row's gate (17.8a, 3; on paper, reviewed)

**State, 2 December 2026** (this heading's words are of its day): built (T6). (`THREAT_MODEL-WHOLE.md` 5.4)

Today a called reserve owes one number (what its ledger notes asked and it did not pay), and a claim is paid its amount
by what the reserve holds over what it owes, once no row has a unit, and is spent. Three things are wrong with
it: coins that reach the reserve after the last claim are the owner's (F114); a leg entered and called is a
claim (F116: closed at the call close by asking nothing of the young, which an owner uses to be rid of what
its newest users gained: L4), and the same leg closing by its user's own statement is a claim again (L1).

**The numbers.** A called reserve has: H, what it holds; C1 and C2, what it owes by claims of the first and of
the second class, neither of which falls when a claim is paid; D1 and D2, what it has paid to each. C1 stands
where what it owes stands today (its moving part): while the reserve is not called it is as today, the sum of
the IOUs that stand (it rises by what was asked and not paid, and falls as a ledger note is paid), and at
the call nothing is written but the time. C2, D1 and D2 are the claims' numbers, in the ledger's hash, shown
plain (27 bytes with their pushes) where 17.8a, 1 carries their hash. W is H, D1 and D2: what the reserve ever held for its claims; a
payment does not change it, and every coin that reaches the reserve raises it.

**A claim** is a ledger note of its key and four numbers: A1 and a1, its amount of the first class and what it has
been paid of it; A2 and a2, of the second. One ledger note, since a block takes one beside the reserve.

**When it is paid.** No claim is paid while a row has a unit (as today: every ledger note that takes a leg out is
counted first), nor before the call's time, a max delay and **three** dispute periods (one more than a
statement lives: a mark stated a block before the call's time and disputed is applied by then). Then, in
whatever order:

- First class: its part is A1 where W is at least C1; else A1 by W over C1 (in the unit `KpfResCallPay` has,
  chosen from C1; C1 rounded up, W down). It is paid the smaller of its part less a1 and H.
- Second class: S is W less C1, and nothing is paid where S is not above nothing. Its part is A2 where S is at
  least C2; else A2 by S over C2. It is paid the smaller of its part less a2 and H less what the first class is
  still owed (C1 less D1).
- A claim that is covered is paid whole whatever its size; a part below a ledger note's least waits (the least is of
  the two parts together, in one output). A ledger note says amounts no less than what it was paid, or is paid
  nothing (a ledger note is not taken at its word: F86); and no part is more than what its class is still owed (C
  less D: a ledger note that was never counted would else take what was paid past what is owed, and the call would
  never end).
- **Once anything was paid, every claim that is counted is of the second class** (review T4, T29). A claim
  counted late is else not behind: with 150 held, a user's first claim of 100, the owner's second of 50 and
  the owner's mark's ledger note of 100 not yet applied, the 50 are paid, the ledger note is then applied and paid 75, and
  the user finds 25, where at one share it had 75. Only a mark's ledger note can be counted that late; whoever holds
  one applies it before the time.
- The call ends where no row has a unit, D1 is C1 and D2 is C2: the numbers are written as nothing. A reserve
  that never holds enough stays called, its claims standing, and what reaches it late is theirs.

**Where a claim has its class: where its ledger note is applied to a called reserve, by its legs' times against the
call's** (a leg is young where it entered after the call's time less T: 17.9), for every kind of ledger note:

| Where the claim is born | Class |
|---|---|
| an IOU written before the call | first: it is in what is owed already |
| the call close (`KpfResCallClose`) | a ledger note of a kind of its own (tag 9: the legs' chain, the key, what is asked, what the young gained), written by that script alone, so that the ledger note every position's close writes does not change: what the old legs gained, with what the young lost together, first; what the young gained together, less their band, second. Where it is applied it is held to its legs: the young's amount nothing where no leg is young, the other not above nothing where every leg is |
| a ledger note of one leg (a close, a liquidation), a mark's ledger note | by that leg: young at the call, second |
| a ledger note of two to six legs | second, whole, where any leg is young; else first |

- **The band** of the second class is the tolerance twice of the sum of the young legs' larger worths (each at
  its entry or at the call's price), rounded up once, in the call close: without it a user's young gain is
  diluted for certain by an owner's leg entered at one edge and called at the other (17.10). No second band
  where a ledger note is applied: a close took its own, and a mark left its band in the leg.
- **Nothing of the second class is set off**: not against what the position's old legs lost, not against what
  the position owes. (Set off, an owner's old loss would be paid with a young leg's gain, and the first class
  would lose it.)
- Not "stated after the call's time": no script that counts a claim knows when a statement was stated, and an
  owner that says a call's time a max delay back would push a user of old legs down.

**The row's gate.** `KpfBackedOpenLeg` reads the row a leg enters, and holds that **what the reserve holds, less what
it owes, is at least the upper requirement of that row with the leg, at the leg's own entry, or that the
row's requirement with the leg is no more than without it** (a leg that sets the row off is not refused: a
reserve that holds 100 with users long 10,000 units takes the short that brings it from 775 asked to 450). The
requirement is `need_of` for the one row: the maintenance rate and the tolerance of the worth of its net units,
and the rate on the gross and the tolerance of the worth of its gross units. Nothing more is shown, about 200
bytes of script. A leg of 100,000 KAS in a row of its own needs 7,750 held; an owner's 1,000 units of L4's play
need about 990 KAS paid in, which then pay the users. It bounds a leg by what its reserve holds; it is not the rule of 12 (it counts
what is held and not the equity, and a row at a time). With it and the second class, L4's user is whole at
moves of 1 % and 2 % in one row (the review's numbers; in the model before it is built).

**What changes:** `KpfResCallClose` (the ledger note of tag 9; the band), `KpfResApplyLeft` (`apply`: the class; `rest`: the IOU
of four numbers), `KpfResApplyLeftMany`, `KpfResVoidLeft` (it takes a ledger note of tag 9), `KpfResApplyMark` (it opens the
ledger: under a call it writes what is owed of the second class), `KpfResVoidWithdrawByNote` (an IOU by its new
hash), `KpfResCallPay` (the two parts; the end), `KpfBackedOpenLeg` (the gate), `KpfResOpen` and the scripts that
show the claims' numbers. What does not: a position's statements; the ledger note a position's close writes; a reserve
that is not called.

**In three pieces, each reviewed at the engine:** (a) what a called reserve has paid: the claim of four numbers
with nothing of the second class, the first formula, the time, the end (F114's reserve is its test); (b) the
second class: the ledger note of tag 9, the band, the class at the applying, "second once anything was paid", the
second formula (L1, T29's play, L4 in the model); (c) the gate, in `KpfBackedOpenLeg` alone (the tests of F116 and L4
enter legs it refuses: their reserves are paid up, or the legs are within it).

**Said to a user:** a reserve stays called until both classes are whole: an owner that brought a call about
pays its users whole to have its reserve back, or gives it up. Apply your ledger notes and show your claim when the
time comes: within the second class a claim shown early keeps what it was paid. A liquidation, which
is anyone's, that names an old leg that gained beside a young one writes a ledger note of the second class whole.

Sizes, estimated by the review: an entry stated about 5,300 bytes (5,040), a ledger note of one leg applied about
4,550 (4,314), a claim paid about 4,100 (3,624), a call close about 350 more: everything a little heavier,
the two common paths by about 5 %.

The checks of each script, as lists to build from, are in `docs/audit/REVIEW-T4-tree.md` ("Third round").

### 17.8d The tree, in two stages (17.8a, 4; on paper, for review)

**State, 2 December 2026** (this heading's words are of its day): built (T9, T10). (`THREAT_MODEL-WHOLE.md` 5.4)

The model of the tree is `ledger.rs` (no script reads it yet): the key (60 bytes: the market, the day, what the
row is of, the strike), the row (the key, its market's scale and price's limit, the net, the gross, what its
legs were entered at where it has a day, the hash of the key after: 147 bytes hashed under a leaf's tag), the
head leaf, a row put in and taken out, the root and the ledger's hash in the form 17.8a, 1 built. What the model
decided beyond 17.6 and 17.10:

- **One scale and one limit a market are held by one leaf shown, the one before**: a market's futures row is
  its first row and is put in before any other row of the market (the leaf before it is another market's); a
  row with a day is put in after a row of its own market, and has that row's scale and limit; the futures row
  is taken out only where the row after it is another market's, or none. No third leaf is ever shown.
- An id of which a number of 8 bytes is nothing written below zero is no market's (two such ids are one key by
  their numbers).

Every script, test and tool that says `rows` changes with the tree. Two stages, each reviewed at the engine,
so that the change of what a row is CALLED is not made in the same commit as the change of where a row IS:

**Stage 1: keys for names, still four rows written whole.** Today a row's head is the hash of its kind and its
market, the committee, the scale, the limit (84 bytes), and the list of a withdrawal's prices holds that hash (17.8a,
2, the one thing not as 17.8b had it). In this stage a row is the tree's row without its last field: the key
plain (the market, a day and a strike of nothing, futures; an options row of today's one test: calls, with a
day and a strike), the scale, the limit, the net, the gross, what was entered. No committee: `KpfResAnswerPrice`
opens the reserve's id by the seed, as `KpfStmtAnswerPrice` does. The list of prices holds the plain market, in the
keys' order; `KpfResCallClose` compares the leg's market with the entry's as bytes (a hash less a leg); a price's
answer needs no market shown beside the citation. The model's `Head` and `ReserveRow` become `ledger::Key` and a
row of `ledger.rs`'s fields; `Reserve` still holds four of them. Every test of today passes with its rows said so.

**Stage 1 as it is built, and reviewed at the engine (review T9).** A row is 105 bytes, the tree's leaf without its tag
and the key after: the key (60: the market, a day, a kind and a strike, three of nothing in a futures row), the
scale and the limit (18), the net, the gross and what its legs were entered at (27; the last nothing, in a
futures row). Four rows are 420 bytes. `KpfBackedOpenLeg`, `KpfResApplyLeft`, `KpfResApplyLeftMany` and `KpfResVoidLeft` name a leg's
row by the leg's market and three numbers of nothing (no hash); a market of nothing enters no row (the rows of
no market have its key). What is held is one row a KEY: beside a row of a market with a day (made by hand:
no script writes one yet) the market's futures leg enters an empty row. `KpfResAnswerPrice` reads no row: it is shown the seed of the reserve's opening and a
committee, which give the reserve's id with its terms and periods, and the citation is of that committee and of
the entry's market, plain (an entry no row is of is priced as any other). `KpfResCallClose` holds the list's entry
to the leg's market as bytes. The model: `ReserveRow` (a key, a scale, a limit, the net, the gross, what was
entered), `RowHead` (what a leg says of its row), `Reserve::row` (the futures row of a market), `of_rows`,
`seeded`, `is_of`; one entry of a list a market, whatever rows are its (two rows of one market given two
prices have no trace). The builders of an entry and of a price's answer are given the committee and the seed.
Measured: `KpfResAnswerPrice` 2,317 bytes (2,707), `KpfResCallClose` 5,319 (5,439), `KpfBackedOpenLeg` 2,966 (2,982),
`KpfResApplyLeft` 2,914 (2,916), `KpfResApplyLeftMany` 5,059 (5,093), `KpfResVoidLeft` 2,093 (2,088), `KpfResCallPay` 2,567
(2,523: two rows of no market written out, longer), `KpfResOpen` 752 (730). Of the transactions: an entry
stated 5,550 bytes (5,554); a ledger note of one leg applied 4,862 to 5,006 (10 more: the rows are 12 bytes longer); a
call close 120 less; a claim paid and a call's end 56 more each. The patch of the scripts is
`run/gen/s333_keys_sil.py`, run after `s320_gate_sil.py`.

**Review T9** (`docs/audit/REVIEW-T9-keys.md`; its tests `auditT9_keys.rs`, ten; the earlier reviews' nineteen
failing tests brought along; the default workspace 723 tests, none failed). Held under attack: a leg enters,
leaves and is voided by the row of its futures key and no other, for the four scripts; no two rows of one key;
a leg of another scale or limit enters neither its market's row nor an empty one; the market of nothing enters
and leaves nothing. A price is answered only with the seed and the committee that open the reserve's id (five
wrong seeds, five wrong committees, the two the other way round, another market's citation: refused); a reserve
whose id no seed opens has no price answered, at the cost of whoever stated. A futures row and an options row
of one market are one entry both rows name; two prices or two limits for one market have no right statement.
A call's step finds its leg's market plain and refuses the old hashed names. Sixty random books: the model is
the engine for an entry, a leaving of one and of two legs, and a void.

| Finding | What it is | Decided |
|---|---|---|
| Q1 (medium) | **two ids that are one market by their numbers enter two rows, and no withdrawal or call over them is right.** The list is ordered by a market's 32 bytes as four numbers, and a script reads eight bytes of nothing with the top bit set as nothing; `KpfBackedOpenLeg` compares keys as bytes. Of two ids that differ so in one number, neither entry is below the other: the second is answered wrong, by anybody, in either order. It takes the owner's signature at the entry (the owner's power of P1's rest, by another door); the hashed names had no such pair | closed in stage 2, where a row is put in by `KpfResPutRowOption` alone: it refuses a market of which a number is nothing written below zero (the model's `Key::well_made`; review T8, P2), and no entry makes a row. Until then: open |
| Q2 (low) | an entry no row is of is priced as any other, as built; the model's `trace_wrong_point` still names its point wrong whatever it says (a watcher that disputes by it loses its bond; the tool computes its own) | with stage 2, where a trace's functions are written again |
| Q3 (low; not reached in stage 1) | a row emptied keeps its nine bytes of what was entered: with a number there it is not the empty row, takes no leg, and `KpfResCallPay` never sees four empty rows | a rule for stage 2 and the day: a row is taken out only with nothing entered (the model's `Ledger::out` has it), and whatever writes "entered" takes it back as the legs leave |
| Q6 (low; usability) | whoever answers a price must know the seed of the reserve's opening: no object says it, and the tool asks for it | the seed is public (the hash of the anchor's outpoint the reserve was opened with: the first transaction of the reserve's chain gives it); the tool should find it there. Not built |

**Stage 2: the tree.** A reserve's state holds the root where it holds the hash of the four rows.

| Script | Is shown | Holds |
|---|---|---|
| `KpfResOpen` | nothing more | the root of a tree of the head leaf alone, a constant |
| a row put in (new, `KpfResPutRowOption`; the owner signs) | the leaf before and its path, the key it names plain, the new row's key, scale and limit, an empty place and its path against the root as the leaf before rewrote it | the leaf before's key below the new key; the key it names above it, or nothing; the rule of a market's first row; the new row of no unit |
| a row taken out (new, `KpfResRemoveRowOption`; anyone for a row whose day has passed, the owner for a futures row) | the row and its path, the leaf before and its path, the key the row names plain | no unit, nothing entered; the futures row's rule; the leaf before names what the row named; the place empty |
| `KpfBackedOpenLeg`, `KpfResApplyLeft`, `KpfResVoidLeft` | the one row and its path (138 + 8 + 192 bytes: the row without its tag, its place, six hashes; 408 are shown today) | the row opens the root; the root with the row rewritten |
| `KpfResApplyLeftMany` | a row and its path for each leg of the ledger note, in the ledger note's order: each path against the root as the leg before rewrote it (two legs of one row: the second is shown the row as the first left it) | the same, leg by leg |
| `KpfResAnswerRow` (a row of a trace) | the row and its path, and the row before it in the trace's order and its path | the row before names this row's key (the first: the head names it); the trace's row as today |
| a point more of a trace (the last) | the last row and its path | it names the key of nothing: no row is left out at the end |
| `KpfResAnswerPrice` | no row (the reserve's id by the seed) | as stage 1 |
| `KpfResApplyMark` | no row, as today: the ledger's three numbers and the root | as today |
| `KpfResCallPay` | no row: the ledger's three numbers and the root | the sum of the gross is nothing (the four rows compared whole today, beside it) |
| `KpfStmtState` | | a trace's length by its two counts: 24 bytes, 56 a price, 40 a row; sixty-three rows and a number of prices at the most |

- A row's place among the sixty-four is whoever puts it in's to choose; the trace's row says the place (the
  first of its five numbers, which says the row's number among four today).
- No entry puts a row in: an entry on a market the reserve has no row of is refused, and the owner puts the row
  in first (a transaction of its own: about 700 bytes of rows and paths, 4 to 4.5 kB with its script; the common
  entry is not made heavier for it).
- The model: `Reserve` holds `ledger::Ledger` in a form that copies (sixty-four places); `rows` as tests say it
  today is given by a function (the rows in the keys' order), and a reserve of given rows is made by one.

**To be said by the review:** whether stage 1 is worth a commit of its own, or the two are one; the checks of
`KpfResPutRowOption` and `KpfResRemoveRowOption` exactly, with the order's comparison (the head by rule; seven numbers) and what
"the place is empty in the root as the leaf before rewrote it" needs where the leaf before and the empty place
share nodes of their paths; `KpfResApplyLeftMany` with paths (bytes, and whether one ledger note of six legs of six rows fits
a transaction: 6 x 365 bytes of rows and paths, and the script unrolled six times); `KpfResAnswerRow` with two
paths; what an owner that never puts a row in, or fills the tree, does to its users (nothing: they do not
enter); who takes a dated row out and when (its day has passed AND it has no unit); sizes of the common paths
against today's 5,554 (an entry) and 4,852 (a ledger note of one leg), which review T4 estimated 6 to 15 % heavier
before the last two pieces made them 10 % heavier already; and S1 (the close that raises a row's requirement):
does anything in the tree make either of its two directions cheaper or dearer.

**Review T8** (`docs/audit/REVIEW-T8-tree-plan.md`; on paper, nothing run; every size reasoned from the scripts
as they are, none compiled). **The tree's rules as the model has them are sound; no rule of a row put in or
taken out changes.** One leaf shown is enough for one scale and one limit a market: the order compares the
market first, so a market's rows are next to one another; its futures key is the least of its keys, so the leaf
before a new futures row is never of its market; a dated row needs a row of its market before it, which has the
market's scale and limit; the futures row leaves only where the row after is another market's. A leaf before
that another transaction rewrote opens no root; only the owner fills a tree, and nothing of a user's is held by
a full one. Decided, before any script:

| Finding | What it is | Decided |
|---|---|---|
| P1 (medium) | with the tree a row stands at no unit until it is taken out, and a trace asks a price of every row with a market: an owner puts in a row of a market its committee never signs, and no call's trace can be answered | **a row whose gross is nothing adds nothing to a trace and reads no price** (what a row of no market is today). The rest stands as today and is open: a leg of one unit in such a market does the same, and a row is the owner's to put in. With the day and the option rows: what a call does with a price nobody can cite |
| P2 | a key shown as bytes with a day written as nothing below zero is the futures row by its numbers and not by its bytes | `KpfResPutRowOption` takes the market as 32 bytes and the rest as numbers and writes the key itself; "nothing" on a shown row is compared as bytes; `KpfStmtState` holds the two counts as written |
| P3 (medium) | a place of 64 + p opens what p opens: a trace would have two right forms | every place is held within 0 to 63 before its path; a trace's row with a place beyond is answered wrong with nothing opened |
| P4 | a leaf is 147 bytes hashed (9 + 60 + 45 + 33), not 165 | corrected above; a row with its path is about 345 bytes |
| P5 (medium) | the arms of a dated row cannot be tested before the day is built | in stage 2 `KpfResPutRowOption` takes a futures key only and `KpfResRemoveRowOption` is the owner's only; the model keeps both arms, for the day |
| P6 (medium) | `KpfResApplyLeftMany` is the one path that is much heavier: the script about 7.2 to 7.8 kB (5,093), a note of six legs of six rows about 12 kB (7.6), a note of two legs about 10 kB (7.2) | the note stays whole, a path a leg, no limit of legs; it fits (the rows and paths go as one push). A test of the worst case with its bytes; a twin of three legs from the same source if the script measures above 7 kB |
| P7 (medium) | the model's `Reserve` copies, and with sixty-four places it is 8.7 kB: frames of many of them can overflow a test's stack | the type's change alone first, and the tests run; the stack set larger if it must be; an `Arc` inside and no copying is the fallback. Not fewer places in the model than the scripts take |
| P8 | stage 1 is worth a commit of its own if the tests' change is spent there once | stage 1 brings the tests the form they keep: a reserve of given rows by a function, a row read by its market and not by its number, the points of a trace by functions |
| P9 | the last point | folded into the row's answer: the last row of a trace names the key of nothing; a trace of no row shows the head alone. Rows are points 1 to 63, prices from 64 |
| P10 | `408` is two things in the scripts (the four rows; the longest trace in `KpfStmtState`) | the trace's length by its counts: 24 + 56 a price + 40 a row, each count 63 at the most (6,072 bytes the longest) |
| P12 to P14 | the market of nothing; the opened tree's root; a rule made local; a called reserve | a key of the market of nothing is no row's; a test holds `KpfResOpen`'s constant to the model's opened root; `KpfResPutRowOption` compares the named key's market with the new futures row's; no row is put into a called reserve |

Stage 1's own five points for its review: the list's order is the plain markets'; the committee by the seed (a
reserve made by hand with an id of chosen bytes fails a price's answer); "an entry no row is of is cited by
nobody" is "by anybody"; a futures row and an options row of one market are one entry of the list; which uses
of the tags 13 and 14 are a reserve's row's name and which a position's own.

Sizes, reasoned: an entry stated about 5.65 to 5.85 kB (5,554 today: 2 to 5 % more); a ledger note of one leg applied
about 5.0 to 5.2 kB (4,852: 3 to 7 % more); a price answered about 450 bytes lighter; a row of a trace answered
about 4.9 to 5.3 kB (4,290). No cheaper form is worth two forms: a depth of five saves 80 bytes a path.

S1 and the leaf: a higher rate on the gross is neither cheaper nor dearer with the tree. "Young by a leaving"
would need a time in the leaf and in the list's entry (a call close reads no row), and is a rule a row where
dated rows are judged an underlying. **The leaf has no field for it**: if S1 is closed, it is by the rate
(not decided: the owner of the design's).

**Stage 2, how it is built.** P7's trial was made (not kept): with a reserve's row padded so that the model's
`Reserve` is 9 kB, as it will be with sixty-four places, the default workspace passes whole (723 tests; no stack
is short, in the tests or the tool's), a little slower (the tests' own time 227 s where it was 158 s). So the
model's `Reserve` copies and has every place. To keep the tests' change small, without the model saying anything
the scripts do not:

- **The model's rows are the places.** `Reserve.rows` is the sixty-three places a row can stand at, a row of no
  market where none stands; the head leaf is at the last place (63), in the model and in the constant
  `KpfResOpen` writes. The key after each row is not kept: it is the next key of the rows that stand, which
  is what the scripts hold a tree to. A test's row `r` is the place `r`.
- **The tests' worlds have their markets in the keys' order**, so that the rows a test puts at the places 0, 1,
  2 are the first, second and third rows of a trace.
- **The tests' reserves are made with their rows put in** (the model's `of_rows`); a test that enters a leg into a
  reserve of no row puts the row in first, by the model or by `KpfResPutRowOption`.
- **A point is said by a function** (`trace_row_point`, `trace_price_point`): a price's points are from 64.

In this order, the default workspace passing after each: (1) the tests say rows by `of_rows` and points by the
functions, the worlds' markets in order: nothing changes in what is built; (2) the tree: the scripts that show
rows, `KpfResPutRowOption` and `KpfResRemoveRowOption`, the model, the builders, the tool, in one commit, reviewed at the engine;
(3) `KpfResApplyLeftMany`'s worst case measured, and its twin of three legs if it must be (P6).

**Stage 2 as it was built, and reviewed at the engine (review T10): kept, and not the form of the futures rows (17.8e).** A reserve's state holds the root of its ledger's tree
where it held the hash of four rows. A leaf is the hash, under a tag (20), of a row's 138 bytes: its key, its
scale and limit, the net, the gross, what was entered, and the hash of the key of the row after it; a node is
the hash of its two halves under another tag (21); the head's leaf stands at the last place (63) and a row at
one of 0 to 62; the ledger of no row has a root that is a constant (`ledger::OPENED_ROOT`).

- **One script, `KpfTRows`, of two entries** (where the plan had two scripts), signed by the reserve's holder:
  `put` (the futures row of a market, of no unit, at an empty place: shown the leaf before the new key and the
  key that leaf names, plain; not into a called reserve; not of a market of nothing, nor of one of whose id a
  number is nothing written below zero: review T9's Q1 is closed here) and `out` (a row of no unit and nothing
  entered; a futures row only where the row after is another market's). No entry makes a row, and no close
  takes one out: a row of no unit stands.
- `KpfBackedOpenLeg` and `KpfResApplyLeft` are shown the one row (138 bytes) and the six hashes beside its place's way
  (192), the place being the row the statement or the ledger note names; `KpfResApplyLeftMany` 330 bytes a leg, each against
  the ledger as the leg before left it. One function, `both`, gives the root with the row as it stands and
  the root with the row rewritten; the reserve is opened by the first and written with the second.
- `KpfResVoidLeft` is shown the row of the named leg's key (the leg is gone where it is of another scale or limit
  or has fewer units), or the leaf before that key and the key it names: no row of the key.
- `KpfResAnswerRow` is shown the leaf at the place the trace's row says and the leaf at the place of the row
  before it (the head's, before the first): the one before names this one's key, and the trace's last names
  none, so that a trace right at every row is the rows that stand, each once, in the keys' order. A row of no
  unit adds nothing and reads no price (P1); a point beyond the trace is of nothing. Rows are the points 1 to
  63, prices the points from 64.
- `KpfStmtState` holds a trace's two counts (63 at the most, written as numbers are) and its length to them, so
  that the answers read the counts and no end judges them: a trace whose counts are not its own is no statement
  (it was a statement answered wrong at its end).
- `KpfResAnswerPrice`, `KpfResCallPay` and `KpfResApplyLeft.rest` are shown the root (32 bytes) and read no row;
  `KpfResCallPay` asks that the sum of the gross is nothing, not that four rows are empty.
- The model: `Reserve.rows` are the sixty-three places; `standing`, `books`, `root`, `shown`, `put_row_option`,
  `remove_row_option`; a trace has as many rows as stand. A reserve is kept with its rows and their places. The tool:
  `shard-row-in`, `shard-row-out` (prices are still said for the first four places: a reserve whose rows stand
  beyond them is not withdrawn from or called by the tool).

**What it weighs: more than was estimated.** The way to the root is twelve hashes written out in each script
that rewrites a row (six levels, the root before and the root after), about 650 bytes, where review T8 reckoned
some 150. Measured: `KpfBackedOpenLeg` 3,573 bytes (2,966), `KpfResApplyLeft` 3,732 (2,914), `KpfResVoidLeft` 3,618 (2,093),
`KpfResApplyLeftMany` 10,042 (5,059), `KpfStmtState` 1,851 (1,760), `KpfResCallPay` 2,401 (2,567); a ledger note of one leg
applied is a transaction of about 5,735 bytes (4,862: 18 % more), an entry stated about 6,160 (5,550: 11 %
more; not yet measured as one number). A row shown with its path is 330 bytes where four rows were 420. A
tree is the lighter form from about nine rows on (four rows shown whole were 420 bytes and no hash); the rows
of options are dozens. **`KpfResApplyLeftMany` at 10 kB is P6's case**: a ledger note of two legs pays it. Its twin of three
legs, or another form of a ledger note of several legs, is the next piece (not built). And a script's stack has 244
places, every name of a function set into an entry being one: `KpfBackedOpenLeg` has none to spare (the path's
function has four names for it).

**Review T10** (`docs/audit/REVIEW-T10-tree.md`; its tests `auditT10_tree.rs`, twenty, kept with the tree; of
the tree's own mechanics, the earlier reviews' tests not brought along: 17.8e). No finding above medium; the
tree holds at the engine. The path: on sixteen random books of 0 to 63 rows a row opened the root at its place
and 1,926 other forms were refused (a place of 64 and more, a leaf a byte longer or shorter, a node shown as a
leaf, the empty leaf where a row stands). A row put in: 110 forms refused, a check at a time (the path of the
empty place taken from the books before the leaf before was rewritten is refused at every place). A row taken
out: 43 forms refused. The order: 570 random steps of rows put in and taken out, honest and not, up to a full
tree, the engine taking what the rule takes and the list from the head whole after each; sixty-three rows
stand, and one more is refused at every place. A trace's rows: 200 stated traces (145 of them lies) and 2,416
answers as the model says; 56 forms of counts and lengths are no statement. A reserve with a statement on it is
another object: no row is put in or taken out between a statement and its answer.

| Finding | What it is | For the options' tree |
|---|---|---|
| U1 (low to medium) | a note of a leg whose key is a standing row's by its numbers and not by its bytes is spent by `KpfResVoidLeft` with no leaf: the row of the same numbers is neither below nor above the key (before the tree the lookup was by bytes, and the note was spent) | the second arm takes a leaf whose key is neither below nor above the leg's and is not its bytes |
| U4 (low today) | `KpfTRows.put` holds "a market's futures row is its first" by the key the leaf before names alone: after a row of the market made by hand with a day below nothing it takes the futures row | a dated key's day, kind and strike are held above nothing and written as numbers are, in the script |
| U5 (low to medium; the model) | `trace_wrong_point` names a rightly priced entry wrong where its market's row stands at no unit and no price is given for that place | the model judges an entry it has no price for by its order alone (done for the four rows: below) |
| U3, U6 (low; the model) | `with_row_for` puts a row in with none of the checks; `Ledger::moved` writes nothing entered where the scripts keep it; a row with something entered and no unit is taken out by nothing; `standing` sorts twin keys by no order | with the day, which writes "entered" |
| U7 (low to medium; the tool) | a reserve kept in the form of before the tree is not read back | a reserve is kept in one form a stage; an older one is read by its own reader |
| U8 (by design) | `KpfResCallPay` reads the sum of the gross alone: every script that writes a row keeps the sum | said |

Measured: `KpfTRows` 6,086 bytes (review T8 reckoned 2.2 to 2.7 kB), a row put in 7,897 and taken out 7,992;
`KpfResAnswerRow` 3,985; an entry stated 6,068 (5,550); a ledger note of one leg applied 5,591 (4,862), of two legs
12,357, of six 14,154; a trace's row answered 6,311 (three rows) to 8,767 (sixty-three); a price answered
8,663. Kept, beside the repository's tree (`run/parked/tree-all-rows/`: the patch against commit `c0ef7bd`,
`KpfTRows.sil`, the review's tests; the patches of the scripts `s351`, `s352`, `s353`, `s355`, `s365`).

### 17.8e The common paths made lighter (decided 28 November 2026; on paper)

**State, 2 December 2026** (this heading's words are of its day): decided and partly built. (`THREAT_MODEL-WHOLE.md` 5.4)

An operation's transaction carries the whole script of the operation: about half of every transaction is
script, and the scripts grew with every hole that was closed. What only a called reserve needs, and what only
a ledger of many rows needs, stands in the scripts every entry and every close pays for. The yardstick is the
common path: an entry stated and a ledger note of one leg applied. In bytes of script, each number the measured
difference of the piece when it was built (none measured with the piece taken out):

| | `KpfBackedOpenLeg` | `KpfResApplyLeft` | costs |
|---|---|---|---|
| with the tree for every row (17.8d, stage 2) | 3,573 | 3,732 | |
| a market's futures row one of four written whole; the tree for dated rows only | less 607 | less 818 | four futures markets a reserve (a row more written whole is 105 bytes in every transaction that shows the rows: eight would be 420 more) |
| what a called reserve alone needs (the class of a claim) in scripts of its own (built: below) | | less 275 | three scripts more in the library; none in what holds |
| the row's gate judged where an entry is disputed, not where it is stated | less about 400 | | see below: not decided |
| | about 2,470 to 2,970 | about 2,500 | |

**An operation a script (built).** A script is shown whole by a transaction that uses one entry of it, and
`KpfResApplyLeft` carried two operations: the applying of a ledger note of one leg, and the paying of an IOU.
The second is a script of its own, `KpfResPayIou` (1,053 bytes), and `KpfResApplyLeft` is 1,949 (2,914). **A ledger note of one
leg applied is a transaction of 3,897 bytes (4,862): a fifth less**, with nothing of what is held changed (the
same lines in two scripts; the default workspace 723 tests, none failed). It was not in the table above: it is
more than any line of it. The other scripts that carry more than one operation are on no common path
(`KpfBackedAnswerTokenOut` 3,492: an answer and a lapse; `KpfStmtDisputePoint` 2,588: a dispute, a lapse, a dismissal; `KpfResCallPay`
2,567: a claim and the call's end; `KpfTLiq`, the disputes, `KpfTExit`, `KpfTCancel`, `KpfBackedPayOwed`): each is
taken apart when its path is looked at.

**1. The tree is for the dated rows.** Stage 2 put every row in the tree, and only futures rows exist: every
entry and close paid twelve hashes for a ledger of a few rows. A tree is the lighter form from about nine rows
on; a reserve's futures markets are few, and the rows of options are many. So: the futures rows stay as stage 1
has them (four, written whole, 420 bytes, made by an entry and emptied by the last close), and the ledger's
hash holds beside their hash the root of a tree of the dated rows, which only a leg with a day reads. **Stage
2 as it was built is not committed as the form of the futures rows.** What review T10 holds of the tree's own
mechanics (the path, a row put in and taken out, the order kept, the leaf before as the proof that no row is
of a key, a trace's rows as a list from the head, the counts held where a trace is stated) is the dated tree's,
as built; it is kept (`run/parked/tree-all-rows/`, with the model, the scripts, `KpfTRows` and the review's
tests) and comes back with the option rows, where the paper has to say anew: where a dated row's
scale and limit come from (its market's futures row is not in the tree: shown among the four, which must then
not be emptied while a dated row of the market stands), and how a trace goes over four rows and then a list.
Lost with it for now, and closed otherwise: review T9's Q1 (two ids that are one market by their numbers) is
closed in `KpfBackedOpenLeg`, which makes a row: a market of which a number is nothing written below zero makes none
(built, with the model's `entered`: 49 bytes of `KpfBackedOpenLeg`, now 3,015, an entry stated 5,599; and review
T9's Q2: the model judges an entry no row is of by its order alone). The default workspace: 723 tests, none
failed.

**2. A called reserve's scripts (built).** A ledger note applied to a reserve that is not called pays or leaves an IOU;
applied to a called reserve it is counted in one of two classes, with the young legs' dispute period, a call close's
ledger note of another tag, and what was paid already. The second is rare and is 410 bytes of `KpfResApplyLeft`, 783 of
`KpfResApplyLeftMany` and 229 of `KpfResApplyMark`, in every application. So: `KpfResApplyLeft`, `KpfResApplyLeftMany` and `KpfResApplyMark`
take a reserve that is not called (and a ledger note of a position's own: no call close's ledger note exists without a call), and
their twins `KpfResApplyLeftCalled`, `KpfResApplyLeftManyCalled`, `KpfResApplyMarkCalled` take a called one; each holds its reserve to its state
(called, or not), so that no ledger note is applied by the wrong one. Nothing of what is held changes. Measured:
`KpfResApplyLeft` 1,674 bytes (1,949 after the paying of an IOU left it; 2,914 before), `KpfResApplyLeftMany`
4,369 (5,059), `KpfResApplyMark` 1,188 (1,419; and it is shown the ledger's hash, 32 bytes, where it was shown 68);
the twins 1,953, 5,063 and 1,423. **A ledger note of one leg applied to a reserve that is not called is a transaction of
3,622 bytes: it was 4,862 before this section, a quarter less.** To a called reserve, 3,993. The builders name a
ledger note's script by its reserve's state (`left_script_on`, `mark_script_on`), and the tests of every review apply
their ledger notes so; given the twin, a builder builds with it, and the engine refuses it both ways, for each of the
three pairs (`a_note_is_applied_by_the_script_of_its_reserves_state_and_not_by_its_twin`). The default workspace:
724 tests, none failed. No review of its own: the lines are the same lines, in two scripts.

**What a script more costs.** A library's genesis writes a copy of every script, and an output under a
covenant weighs four million million over what it holds, in a block of 500,000: with 75 scripts a copy holds 7
KAS for the genesis to be one transaction (6 did for 72). An operation a script, and a twin a state, is paid
for there, once, by whoever makes a library; it is nothing in a transaction that uses one.

**3. The row's gate, where an entry is disputed: not decided.** The gate (17.8c) is about 500 bytes of every
entry. Judged at the entry's end instead, the entry would say the four numbers it read (what the reserve holds
and owes, the row's net and gross before it), `KpfBackedOpenLeg` would hold them to the reserve, and the end's answer
would compute the requirement. But the gate is there so that an owner's leg that its reserve cannot carry is
never in the ledger (review T3, L4: a call is due at once, and is stated at once); judged only where somebody
disputes, the leg is in the ledger for a dispute period, and a call stated in that time reads it. That is a
game in time between a call and the dispute of an entry, and three reviews went into closing it. It is taken
up only with a model of that game, and after the two above.

**What is not a matter of bytes.** Below about 2,500 bytes of script and as much of arguments and objects, an
operation of this form is not made lighter by taking things out: a script would have to be named and not
shown, which the chain does not give. And before bytes: an entry and the applying of a ledger note spend the reserve,
one output. The users of a reserve act one after another, and two that act at once are one of them refused and
stated again. For a reserve holder of many users that is the limit that is felt first; it is not designed
here, and is the next question of the form (rows, or positions' ledger notes, that are objects of their own, so that
what two users do does not meet in one output).

**Left for a last phase of refactoring and of cost** (the owner of the design, 28 November 2026: the form is
finished first; what makes a transaction lighter, and the rates, are done together at the end). Each is written
here when it is found, with its number, and is not built:

| What | What it would give | Why not now |
|---|---|---|
| the row's gate judged where an entry is disputed (3, above) | about 400 bytes of an entry | a game in time with a call: a model first |
| a ledger note of two or three legs by a script of three (`KpfResApplyLeftMany` unrolls six: 4,369 bytes for any ledger note of two to six) | about 1,600 bytes of a ledger note of two or three legs (reckoned) | a script more; a twin for a called reserve |
| an operation a script, for the scripts that still carry more than one (`KpfBackedAnswerTokenOut`, `KpfStmtDisputePoint`, `KpfResCallPay`, `KpfBackedPayOwed`, `KpfTLiq`, the disputes, `KpfTExit`, `KpfTCancel`) | what the other operations weigh, in each | none is on a common path |
| `KpfBackedOpenLeg`'s stack (244 places, none to spare) | room for a line more in an entry | nothing needs it yet |
| the most legs a position has (six) | more legs a position | every script that goes over the legs is unrolled to the most: about 540 bytes a leg more (reckoned), in every transaction of several legs |
| the rows a reserve writes whole (four) | more futures markets a reserve | 105 bytes a row in every entry and every ledger note applied |
| **S1's rate** (17.8f): the upper rate on the gross at 3.13 % | a close never leaves a reserve below its lower level | **done in the last phase** (17.8f) |
| the band where legs close apart (17.8, 1: a leg's band is at most what that leg gained) | one rule for a band, apart or together | a number, with the rates |
| what a copy holds at a library's genesis (7 KAS a copy with 76 scripts; 8 from the 77th: the genesis is one transaction, and an output under an id weighs 4 x 10^12 over its value against a block's 500,000) | a library made for less (78 outputs of 7 KAS today: 546) | a genesis in several transactions, or fewer scripts: with the scripts' final count |

### 17.8f S1 in numbers: the rate on the gross (a model; no rate changed)

Review T7's S1: a close raises its row's requirement, and nothing asks the reserve to hold it. An owner's long
and short of one row are asked little while they set each other off; the owner withdraws down to that; one of them
closes, and the reserve is below its lower level at once: a call is due at a time of the owner's choosing. The
direction taken was the rate, not a rule for the leg that stays (17.8e; the owner of the design, 28 November
2026). The model (`s1_what_a_reserve_that_held_its_upper_requirement_holds_after_legs_leave`, in `thin_withdraw.rs`:
20,000 random ledgers of one to four rows that hold exactly their upper requirement, after legs close at the
same prices; the maintenance rate 5 %, the tolerance 0.5 %):

| the upper rate on the gross | below its lower level after legs closed | by, at the most | a row set off is asked, of one side | a one-sided row |
|---|---|---|---|---|
| today: the lower rate on the gross and a tolerance, 2.25 % | in 14.5 % of the ledgers | 1.74 % of the side that stays | 4.50 % | 7.75 % |
| half the upper rate on the net, 2.75 % (what review T7 and I said first) | in 3.3 % | 0.74 % | 5.50 % | 8.25 % |
| **half the two lower rates together, 3.13 %** | **in none** | | 6.26 % | 8.63 % |

**What I said first does not close it.** At 2.75 % a row set off holds what its larger side is asked at the
upper rate on the net alone, 5.5 %; but a one-sided row's lower level is the two lower rates together, 6.25 %:
the reserve is still below it once a side closes. What closes it is that a row set off whole holds what one of
its sides alone is asked at the lower level: the upper rate on the gross is half of the lower rate on the net
and the lower rate on the gross together, (4.5 % + 1.75 %) / 2 = 3.125 %. A requirement is a sum over legs, so
a reserve that held its upper requirement is then at or above its lower level after any legs close, in any
order (the model's 20,000). It is a number in two scripts (`KpfBackedOpenLeg`'s gate, `KpfResAnswerWithdraw`) and the model:
no byte. What it costs is what the reserve's holder holds before it withdraws or takes a leg: a ledger set off whole,
6.26 % of one side where it is 4.50 % (39 % more); a one-sided ledger, 8.63 % where it is 7.75 % (11 % more).
The level a call is due at does not move. (A form that asks the more of today's upper requirement and of the
larger sides' lower levels leaves a one-sided ledger at 7.75 %, for some 70 bytes in each of the two scripts;
`KpfBackedOpenLeg` has no place of its stack to spare for it.)

**Decided in the last phase (30 November 2026; the founder's word was to go on to the goal without asking, and
the number is the author's): 3.13 %.** A close that leaves a reserve below its lower level is a hole, and a
rate that narrows it leaves it. The upper rate on the gross is the larger of the rate on the gross and a
tolerance (what it was) and half of the rate on the gross and the lower rate on the net together
(`reserve::gross_rate_up`; `KpfResAnswerWithdraw`, `KpfBackedOpenLeg`, `KpfBackedOpenLegOption`: three scripts, not two, the dated rows'
gate with them). Where the maintenance rate is below three tolerances the first is the larger, and nothing is
asked less than it was. It is a number: terms and a later library change it. What was first written, kept: the
owner of the design agreed to "the rate" on my first number (2.75 %, a fifth more for a ledger set off), which
does not close S1; the choice was 3.13 % (closed; 39 % and 11 % more), 2.75 % (narrowed: a call still due at
once, with at the most 0.74 % less than the lower level), or nothing.

**Read at the engine by a reviewer (T23; the three scripts, the model, `KpfResCallCloseOneLeg` of 15.22, 15.21's tests left
undone, and every entry's first arguments): nothing High, nothing Medium.** The three scripts and the model are
one function: 2,503,301 pairs of a maintenance rate and a tolerance against the rule in 128 bits, and the
engine on 500 statements of an entry, a dated entry and a withdrawal's end at terms of every kind (a rate below a
tolerance, below three, below nothing; none; too large for 64 bits, where the engine takes neither verdict).
No other script counts a requirement at its upper level. `KpfBackedOpenLeg` runs at its deepest (four rows, a fee, a
row opened). What was found, all low:

| | What | What was done |
|---|---|---|
| L1 | **"at the same prices" is all that holds.** A pair entered at 13 and withdrawn to its upper requirement; the short leaves 0.5 % above the withdrawal's price: at the leaving's own price the reserve is 2.76 KAS below its lower level (6.83 at 1 %). No call is due in any of ten such leavings, a call's price being moved the tolerance in the reserve's favour: nothing is lost | said here: S1 is closed for the prices a withdrawal was made at, and within the tolerance a reserve reads a few KAS under its lower level without being called |
| L2 | five scripts' rationales gave the upper level as it was | corrected |
| L3 | the model's rates wrapped (or panicked) at terms beyond 64 bits, where a script's same steps fail | counted without wrapping |
| L4 | a reserve opened with a tolerance below nothing has its upper level below its lower: only its owner is hurt, no position enters one by the builders | `reserve open` refuses terms the rules do not mean (a tolerance below nothing, a maintenance rate below three tolerances or above the whole, a fee outside the maintenance rate less the tolerance) |
| L5 | `reserve call-close` asked the node for the script of one leg for every position | only where the position has one |
| L6 | 15.21's kinds 9 and 10 by a test of their own, and the loop over a leaving at the command line, are still not written | written (T27): a test a kind (`auditT27_open.rs`) and the loop (`auditT27_cli.rs`). Found by it (T27-1, low): the loop's `notes` act applied no note without a node, its script being one of several and looked up in no folder; `reserve apply-note` takes `--scripts DIR` and the loop passes it on |

The reviewer's tests are `auditT23_rate`, `auditT23_step1` and `auditT23_notes` (16: the ten appliers each pay
the note's key what it is paid and the 5 KAS, to the sompi, called or not; a call's step ends a standing leaving
and the whole bond is the user's; a withdrawal, a split and the token kinds have no 5 KAS). An input read as another
(15.22's hazard): of 147 entries, 75 begin with the three places and the age, 64 are `release`, and of the
eight others none begins as an entry that names an object does.

### 17.8g The day's price, and an ended leg (17.8, 5; second writing, after review T11; on paper)

**State, 2 December 2026** (this heading's words are of its day): built and run. (`THREAT_MODEL-WHOLE.md` 5.4)

17.5 says what holds; this says the objects and the transactions, and what of it is built now. The first
writing (kept below, with the review's table) let every transaction take the day's price note it liked, and a
committee's attest takes its price, within the spread, from whoever builds the transaction: two true price notes of
one day differ. So: **a reserve has one price a market and a day, written once into its ledger, and every leg of
the reserve ends by it.**

**A. The committee's price note of a day** (built first, alone).

- **The object** (`KpfDay`): under the library's id, in the form the fee pool has (its `go` asks the id of its
  own input and that a script of the library names it), its state `blake2b(push8(22) + push(committee) +
  push(market) + push8(day) + push8(price) + push8(spread))`. No owner; it holds `DAY_MIN` (a note's least).
- **`KpfPriceWriteExpiry.write(u, n, rid, mkt, t0)`**, anyone: the twin of `KpfPriceWrite.write`. Beside the committee's epoch
  table spent by its attest for the market and the time `t0` (every line `KpfPriceWrite` has of that: the table of
  the time, the quorum, the time not ahead of the chain); the price is the attest's and above nothing, the
  spread the table's; output `n` is the object of that state, under the library's id, holding `DAY_MIN` or
  more; its copy goes on with the fee; one input and two outputs under the library's id. No citation: a price
  note's signatures are public and are used again while a table of the day's dispute period lives.
- **`KpfPriceWriteExpiry.copy(who, ageb, x, n)`**, anyone: the note at the place `who` names, of the state `x`, goes on
  as it is (its script, the id, its value or more), and output `n` is a second note of the same script
  holding `DAY_MIN` or more. Two inputs and three outputs under the library's id.
- **A reader** names the note at a place of `who`; holds its input to the library's id and to the script of
  the state it is shown (the committee, opened from the reserve's id by the seed; the market and the day of
  what it prices, equal; the price; the spread); asks four times the spread within its terms' tolerance and a
  price above nothing, and uses the lower of the price and its row's limit; and writes the note again as it
  is, its value or more (never a least: what a note holds above a copy's floor can be swept).
- A day's price is attested within the life of the committee's tables of that time (an epoch or two), or
  never: whoever holds a leg of the day, or will have its keeper's fees, writes the note in that time.

**B. The reserve's price of a day** (built with the dated rows of the tree: 17.8's seventh step).

- **A leaf of the day** in the tree of dated rows: its key the market and the day, its kind "the day's
  price"; it holds the price, or "none". **Put in once**: by anyone, in a transaction that spends the reserve
  beside a committee's price note of that market and day (a reader, as above: the spread is held here, once, against
  the reserve's tolerance), where no leaf of that key stands (the leaf before, as a row is put in).
- **"None"** is put in the same way, with no price note, shown an input that landed at or after the day and the
  fallback's time (two epochs of the committee at the least), where no leaf of that key stands. Whichever is
  written first is the day's for that reserve: the fallback cannot be taken where a price was written, nor a
  price after it.
- **The reserve's price note of the day** (state `blake2b(push8(23) + push(sid) + push(market) + push8(day) +
  push8(price or nothing) + push8(1 where none))`) is written by that transaction and copied by anyone
  (`KpfPriceWriteExpiry.copy` takes either note). **It is all the end of a leg reads**: of its position's reserve, by
  equality of the market and the day, and nothing of a spread.
- A withdrawal's and a call's trace count a dated row of an ended day at the leaf's price, answered by the leaf;
  where none is written yet the row is priced as a row of a day to come (the price now, stated and answered).

**C. An ended leg leaves by one transaction of anyone's, always** (`KpfBackedExpireLeg.expire`; built with the position's
side, 17.8's sixth step, and B).

- The position, not under a statement (a statement holds the position's hash; an ended leg leaves in the time
  14 leaves a liquidation); the reserve's price note of the leg's market and day, which goes on; the leg named.
- **What it gained** is what it is worth exercised at the day's price less the same at its entry (the lower
  of the price and the leg's limit), and for a held option less its premium, and less the entry's part of
  its band (17.5).
  - **Below nothing**: the coins pay it, as far as they go, into a ledger note to the reserve that says the leg; what
    they do not pay is added to what the position owes (16.18).
  - **Above nothing**: it is **credited to the position**: the number of 16.18 goes down by it, below nothing
    where the position owed less (the reserve then owes the position). It is no coin. It counts for the position's
    standing in every test, is turned into the position's coins by a payment of the reserve into it, and is
    taken out by a withdrawal under the withdrawal's test (the coins at what stays is asked, the premiums, what each leg
    lost alone): the model's rule of 17.8, 1, with nothing left in the position that is no leg and no number.
    A liquidation sets it against what the legs lost; under a call it is what the reserve owes: a claim of the first
    class (an ended leg is never young: none enters within T of its day).
  - A written option's premium is its user's coins from this transaction on (17.3: "at the day").
- **"None"**: the leg ends at its entry. A held option's premium is its user's coins again; **a written
  option's premium stays its user's** (it does not return to the owner: silence of the committee the owner
  named pays the owner nothing).
- **The ledger note to the reserve** says the leg whole (its row's key and what its legs were entered at come from
  it; a leg says whether it is a call or a put and held or written in the place a futures leg says its way),
  and what is asked of the reserve or paid to it; the dated row loses the leg when it is applied.
- **The keeper's fee**: after what the leg lost and its premium, from the coins; never owed; none where the
  input shown landed before the day and a max delay (its user ends its own leg free). Six legs, six fees at
  the most.
- A leg whose day came before a call's time ends by the day's rule, not the call's.

**D. M1**: a liquidation's test counts what a liquidation would leave the position. What the legs gained to the price named,
where it is above nothing, is counted less every band the liquidation takes (the futures legs', and an option's at a
stated price), and no less than nothing; where it is below nothing, as it is. A liquidation is due where the coins
and that are below the premiums. (Not "less the bands" outright: a position whose legs set each other off
gained nothing and gives up no band, and would be due for bands it never pays.) Shown in the model
(`due_liquidated`, in `a_held_leg_that_gained_at_its_day_leaves_only_where_the_position_stands_without_it`): the
thirty-four paths that left the reserve unpaid leave it paid; a position that took all a withdrawal gives is due at no
price after a move of the lower rate.

**What is built when.** A now: the note and `KpfPriceWriteExpiry.write`. B with the dated rows; C with the position's side.
What 17.5 said otherwise is replaced by this: the price "written once" is the reserve's leaf; a leg that gained
leaves by the one transaction, credited; an ended leg is passed by no row (it has left); a citation answers no
day.

**A as it is built** (the engine; `tests/thin_expiry.rs`, four tests; not yet read by a reviewer, and the tool has
no command for it yet: both with the first script that reads a day's price note).

- **The note is no contract of its own**: it is the fee pool's script (`KpfFeePool`, 137 bytes) with the day's
  state where the fee pool's is. `KpfPriceWriteExpiry` holds its output to that script by what stands before and after the
  state (as `KpfPriceWrite` holds a price note's).
- **`KpfPriceWriteExpiry.write(u, n, rid, mkt, t0)`** is `KpfPriceWrite.write` line for line, but for: the tag (22), no owner, the
  least (`DAY_MIN`, 0.2 KAS, where a price note holds 1), and **a price above nothing** (the committee's attest
  takes a price of nothing, and the price note's script writes it; shown). 761 bytes; its transaction 5,771
  (a price note's 5,769). The library has 76 scripts.
- **Shown at the engine:** a note of another price, market, day, committee or spread than the attest's, a
  second note, a note under no id, a price note in its place, a note before its day: refused. The signed prices
  of a price note write a day's price note (the table as it went on). **Two true price notes of one day** (the members
  signed one price; a second note is written a spread above it): review T11's D1, as the engine has it. A time
  no table covers has no attest.
- **A sweep and a day's price note** (D5): `KpfFeeSweep` takes what a note holds above a copy's floor (it passes for a
  copy), and the note stays, of its state, at the floor; a note at its least is below the floor and nothing of
  it moves; a day's price note named where the sweep reads the fee pool is refused. So a reader asks the value the
  note had, never a least.
- **`copy` is not built here.** It was for the price notes many transactions read at once, and those are the
  reserve's price notes of B (every ended leg of a reserve reads one); a committee's price note is read once a reserve, and
  anyone writes a second from the same signed prices. It comes with B, for both price notes, as a script of its own
  (an operation a script), and takes the state opened (the committee or the reserve, the market, the day, the
  price, the fifth number) and not its hash: a fee pool is of the same script, and a copy by the hash alone
  would write a second fee pool.

#### The first writing (replaced)

17.5 says what holds; this says the objects and the transactions, and what of it is built now.

**A. The day's price note** (built first, alone: nothing else needs to exist for it).

- **What it is.** An object under the library's id, in the form every object has (a slot of the library and
  the hash of a state): `blake2b(push8(16) + push(committee) + push(market) + push8(day) + push8(price) +
  push8(spread))`. A day is a time as a statement's time is. It holds a note's least, from whoever writes it,
  and has no owner: nobody takes it back.
- **How it is written** (`KpfPriceWriteExpiry.write`, anyone): beside a citation (a copy of `KpfPriceCite` spent by `cite`) of
  that committee, that market and the time that is the day, whose price and spread it copies (the six pushes
  at the head of the citing input, read as `KpfResAnswerPrice` reads them). So a day's price note says what the
  committee signed for that time and what a chain block took, and nothing else can be written into one.
- **How it is read.** A transaction that needs the day's price spends the note as an input and writes it
  again as it is (its state, its value or more): its script holds the note to the hash of the committee, the
  market, the day and the price it is shown. A note read is one output, so one transaction of a block reads a
  given note: **`KpfPriceWriteExpiry.copy` (anyone) writes a second note of the same state** beside the first, and whoever
  ends many legs of a day makes the copies it needs. (A citation is read by any number of transactions at
  once, but only while its block is within the finality depth, and it is 5.6 kB a transaction: the day's price note
  is what stays, and is 32 bytes of state.)
- **When.** The committee signs when it is asked (its prices are not a feed: decided 22 November 2026): whoever
  holds a leg of the day, or anyone who will have the keeper's fees of the legs it ends, asks for the price of
  the day, writes the price's note and the citation's transaction while they hold, and the day's price note from
  them. Nothing can be written before the day, since no price of a time is signed before it.
- **Two price notes of one day that differ** would be a committee that signed two prices for one time: the fault
  14 has for any price (two citations of one time that differ), and no more here. A reader takes the note it
  is shown; a note is a public object, and the two are the proof.
- **What a reader asks of the spread** is what an answer of a price asks (four times the spread within the
  tolerance of the reader's terms). A day whose only notes have a wider spread is a day with no price for
  that reader: the fallback.

**B. An ended leg** (built with the position's side, 17.8's sixth step: it needs a leg that has a day).

- **A leg is ended** where its day is at or before the time of the transaction's inputs, as times are held
  elsewhere (an input that landed at or after the day shows it).
- **It stays a leg until it leaves.** Nothing new is kept for "a gain that stays": the leg is in the position
  as it was, and every row that passes it counts it at its day's price (17.5: it adds what it gained or lost
  there and nothing to the two sums), the price answered by the day's price note.
- **One transaction of anyone's, no statement** (`KpfBackedExpireLeg.expire`: the position, not under a statement; the
  day's price note, which goes on; the leg named), for the two cases that need no other price:
  - *it lost* (what it is worth exercised at the day's price less the same at its entry, and for a held
    option its premium: together below nothing): the coins pay it, as far as they go, into a ledger note to the
    reserve that says the leg (as a leg that left says it, the amount below nothing: 16); what they do not pay
    the position owes (16.18). Always, whatever stays.
  - *it gained and is the position's only leg*: the ledger note to the reserve asks what it gained less its premium,
    for the user's key.
  The sender has a keeper's fee from the position's coins, the least the terms say.
- **It gained and other legs stay: by the user's own statement of a close** (the kind that is built, with
  its rows and its dispute period), the leg's row at its day's price. The test of what stays needs the prices
  of the legs that stay, and a price is stated and answered, not computed: this is the one case that is not
  one transaction, and it is the user's to make (the gain is its own; until then it counts for the position's
  standing and is no coin: the model's rule, 17.8, 1). A liquidation and a call close take it with the others.
- **The reserve's ledger** has the leg out when its note is applied (an option's row, in the tree: 17.8e).
- **The fallback** (17.5): where no price note of the day can be shown by the day and a time the terms say, the
  same transaction ends the leg at its entry, shown an input that landed after that time: nothing is asked
  either way; a held option's premium is its user's coins again, a written option's returns to the owner's
  key.

**C. M1** (17.8, 1: a liquidation pays what the legs gained less the band of the futures legs, and its test counts no
band). Proposed: **the test counts it**: a liquidation is due where the coins and what the legs gained, less the band
the futures legs would give up, and the sum to the price named, are below the premiums. The band stays what it
is (it is there for the tolerance of a stated price, and a liquidation's price is stated); a position is then liquidated
a band sooner, and pays whole.

**To be said by the review:** whether a day's price note that anyone copies and nobody takes back is the right form
against one written into each reserve (the ledger would hold a day's price in its row: a leaf of 8 bytes more,
written once by a transaction that spends the reserve); what `KpfPriceWriteExpiry.write` must hold of the citation beside
the three pushes (the committee's table of the time; the block's depth); whether "a leg is ended" by an input
that landed at or after the day can be played by whoever chooses the inputs; the two cases of one
transaction, and whether a leg that lost may leave while a statement stands on its position; the keeper's fee
and who can drain a position by ending its legs one at a time; the fallback's time and who gains by a
committee's silence at a day (17.5 has N72: the written side); M1's two forms; and what of B can be tested
before option rows exist.

**Review T11** (`docs/audit/REVIEW-T11-day.md`; on paper, nothing run). **Change first: 17.8g is not built as
it is written above.** It is rewritten before any script (not yet done):

| Finding | What it is | Direction |
|---|---|---|
| D1 (high) | **two notes of one day differ with no fault of the committee, and whoever sends picks.** The committee's attest takes its price from whoever builds the transaction (each member's signed price within the spread of it): at a spread of 0.25 % any price from 99.75 to 100.25 is a true note of one time. A user that holds a call in one position and wrote it in another of one reserve ends each by the note it likes: twice the spread of the notional a day, from the reserve. 17.5 took no band at the day because the price was "written once" | one price a reserve, a market and a day, **in the reserve's books** (a leaf put in once by a transaction that spends the reserve beside a day's note; the spread held once), and a note of the reserve's day that the ends of legs read |
| D2 (high) | the fallback is not exclusive of a note: no script shows that no note is; after the fallback's time a leg is ended either way, by whoever gains | the same leaf says a price or "none", and the first written holds |
| D3 (high; A cannot be built as written) | `KpfPriceWriteExpiry.write` beside a citation cannot write an object: a citation's transaction has as many outputs under the library's id as inputs, and only `KpfPriceWrite.write` writes one more | the day's note is written as a price's note is, beside the committee's attest (a twin of `KpfPriceWrite.write`): no citation, nothing of a block's depth |
| D4 (medium) | the fallback pays the owner twice for a committee's silence (it does not pay holders in the money, and has the written options' premiums back); and a day's price is attested within one or two epochs or never (an epoch can be passed over) | at the fallback a written option's premium stays its user's; the fallback's time at least two epochs; a keeper's duty |
| D5 (medium) | `KpfFeeSweep` takes a day's note down to a copy's floor | a least of its own; a reader asks the value it had, never a least |
| D6 (medium) | a leg that lost, ended first, leaves the position owing, and an owing position does nothing (16.19): its user cannot state the leaving of its ended gain | gains are set against what is owed; an owing position may leave an ended leg that gained |
| D7 (medium) | "gained and others stay: by the user's statement" leaves dead legs and rows: an option written that ended worth nothing (the commonest end) needs a statement, and a dozen positions of dust hold every row of a tree | **every ended leg leaves by the one transaction, and what it gained less its premium is credited to the position** (16.18's number below nothing: counted, no coin, taken by a withdrawal under the same test); the row is free at once |
| D8 (medium) | M1 | the test counts every band the step takes (the options' as well); the model first |
| D9 to D11 | the keeper's fee's order and time; what a library's move strands; what 17.8g drops of 17.5 (the entry's part of the band at the day; a call's trace where no price was written; a leg whose day came before a call) | said in the rewriting |

### 17.8h The position's side, how it is built (17.8, 6; on paper, for review)

**State, 2 December 2026** (this heading's words are of its day): built. (`THREAT_MODEL-WHOLE.md` 5.4)

17.4 says the rule, and the model has it in numbers (`research_options.rs`: `asked_as`, `lacks`, `due_liquidated`).
This says the row, the head of a statement, the test of each end, and the order. Nothing of it is built.

**The row as it will stay: 224 bytes** (232 after review T12: PO, below) (today 120: a price, six sums, two chains). Twenty numbers and the two
chains; futures and options, so that the row is changed once.

| Number | What it is |
|---|---|
| a | the price stated for the leg's market (as today) |
| q | a liquidation's price for it (17.4: a liquidation is due by one price); in every other statement the same as a |
| G, W, WS, LS, GL, TK | as today: what all gained; what they are worth; the worth of those that stay; what those lost, each alone; what those that leave gained; what the token legs count |
| M | what the legs gain from a to q (an option within T of its day: only what it loses) |
| BA, BL | the bands of all the legs, and of those that leave (a futures leg: twice the tolerance of its worth, as today's is of the sum; an option: 17.5) |
| DdA, DuA, RA | of all the legs: the two sums of the group that is open, and R of the groups that are closed |
| DdS, DuS, RS | the same of the legs that stay |
| RL | of the legs that leave, each alone: the larger of nothing and what it loses at either end |
| PA, PS | the premiums of all the option legs, and of those that stay |

- **L and U** of a row: a less, and a plus, the rate on a rounded up (L not below nothing). **q** is within
  the lower rate of a, or the row is wrong.
- **A futures leg** adds to the two sums its worth at L and at U less its worth at a, one way or the other.
  **A token leg** adds nothing (it counts as coins: TK). An option: 17.4, with the stage after this.
- **A group closes** at a row whose leg's market is not the leg before's: R grows by the larger of nothing,
  what the sum down lost and what the sum up lost, and the two sums begin again. The end closes the last group
  (R' below). So that a row knows the leg before, **its answer is shown that leg** as well (its chain is the
  row before's, opened from the chain two rows before): 111 bytes of an answer, none of a statement. Two rows
  next to one another, of one market, that say two prices (a, or q): the second is wrong.

**The head of a statement** says, after what it says today (an amount, the leg that leaves, its chain): **the
rate** (the upper: the maintenance and the tolerance), **the lower rate**, **T** (twice a max delay and a
dispute period: 17.4), and **the lines** (a bit a leg: for a held option whose strike is between the ends, which
of its two lines): 32 bytes. The rows compute with what the head says; **the end holds the three numbers to the
position's terms and times**, or the end is wrong. (A row is answered without the position's terms opened, as
today.)

**An entry says the place its leg takes** (17.4: a hedge stands next to what it hedges, or it is not netted).
Today the leg that enters is the last. So: the head of an entry says the place; the row at that place is of the
leg said, at its entry; the second chain passes it by, and the last row's second chain is the position's legs
as they were (the first, as today, the legs as they will be).

**The ends** (m: the coins less a note's least; tk and owes as today; R' is R with the last group closed):

| Statement | Today | So |
|---|---|---|
| an entry (10) | m + G + tk at the rate on W | m + G + tk at RA' + PA |
| a withdrawal (7) | m - amount + tk at the rate on W, and LS | at RA' + PA + LS |
| a leg that gained closes (8) | m + tk at the rate on WS, and LS | at RS' + PS + LS |
| a leg that lost closes (8) | the coins pay it | and what stays is at the level of an entry (N65): m + GL + tk + (G - GL) at RS' + PS |
| every leg closes (8) | the position ends | the same (with options: wrong while the position holds or wrote one) |
| a split (12) | what stays at the rate on WS and LS; what moves at the rate on its worth and what it lost | at RS' + PS + LS; at RL, its premium and what it lost |
| a mark (13), tokens leaving or sold (14, 15) | the rate on W where they test it | RA' + PA in its place (RS' + PS where a token leg leaves) |
| a liquidation (9) is due | m + G + tk - owes below the lower rate on W | **m + tk - owes + X below PA**, where X is G + M less BA and no less than nothing where G + M is above nothing, and G + M as it is where it is below (17.8g, D: what a liquidation would leave the position) |
| a liquidation, the leg named | it lost, and the coins pay it, the fee and LS: it closes alone; else every leg | **it closes alone where the position lacks less after it than before** (17.4): before, RA' + PA less (m + tk - owes + G), or nothing; after, RS' + PS less (what the coins are once the leg, its premium and the fee are paid, tk, less what is owed then, and G - GL), or nothing; else every leg closes (not while a token leg stays, as today) |

What a ledger note asks of the reserve, the fee's base, what is owed (16.18), the times: as they are built. The bands
are read from BA and BL where they are computed from W today.

**What it costs.** A statement grows by 104 bytes a leg and 32 for its head: a withdrawal of a position of one leg
by 136 bytes, a statement of six legs by 656. A row's answer by the leg before (111) and the script's lines.
For the last phase (17.8e): the numbers a kind does not read (q, M and the sums of all the legs are a liquidation's;
RL a split's) are 48 bytes a row in a statement of any other kind.

**The order.**

1. **Futures and tokens, whole** (one commit: a withdrawal by R with a liquidation by the rate on W would liquidate a hedged
   position the moment its withdrawal is paid). The row and the head as above with the options' numbers at nothing;
   `KpfBackedAnswerRow`; the ends (`KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerOpenLeg`, `KpfBackedAnswerSplit`, `KpfBackedAnswerMark`, `KpfBackedAnswerTokenOut`); what reads a row by its
   place (`KpfStmtAnswerPrice`); `backed.rs`, the builders, the tool. **What a futures position is asked changes**: a
   long and a short of one market next to one another are asked nothing but what each lost alone; a position of
   one leg, or of legs of several markets, what it is asked today (to the rounding). The tests of amounts
   change with it, and say which.
2. **The option leg**: what it is worth (17.2) where a futures leg has its way (a call or a put, held or
   written); its premium in PA and PS; a held option between the ends along the line the head says; within T
   of its day only what it loses; its band; a mark names none; a close of every leg is wrong beside one; what
   a liquidation pays of a premium (17.3). A position with an option leg is made in the tests as an object is (the
   entry with its premium is 17.8's seventh step).
3. With 17.8g's C: what a position owes may be below nothing (a credit).

**To be said by the review:** whether each of the twenty numbers is needed and whether one is missing (the two
chains and "the leg before" against carrying the market in the row); the lines in a liquidation, where the stater is
anyone: proposed, **a liquidation computes both "lacks" with every held option between the ends on its line of
nothing**, the head's bits read in the user's own statements only (to be run in the model first: `lacks` by
`asked_flat`); whether "lacks less after than before" with what is owed (16.18) in it can be played by a stater
that names a leg (the fee is of the leg's worth; a leg named again and again); the leg that lost and closes by
its user's statement, held to the level of an entry (a user that cannot close a losing leg: is that right, and
what does it do then); a split's leg alone at RL; the rounding of L, U and of a leg's worth at them against
today's rate on W, and that no position of one leg is asked less than today; the place of an entry and the two
chains; what `KpfStmtAnswerPrice` answers for q (nothing: q is the stater's, held to a by the row); and what of the
call's scripts reads a position's row.

**Review T12** (`docs/audit/REVIEW-T12-account-side.md`; on paper, nothing run; it holds the row's and the
head's places and each end as a line, to build from). **The row stands** (the twenty numbers, the group open and
closed, the leg before shown in an answer, the head held by the end, futures and tokens in one commit). Changed
before any script:

| Finding | What it is | Decided |
|---|---|---|
| E1 (high) | by "lacks less" alone a step names a leg that **gained**: its gain is paid out to the user's key (a note asks it of the reserve) while a leg that stays has lost more than the coins pay. A long that gained 3,000 beside a short that lost 8,000, coins 5,000: named, the long "lacks less" (11,000 to 9,000); 2,000 leave for the user, the fee is paid, and the short's loss is then short by 3,500. The model paid the gain into the coins and did not see it | **a leg that gained is named by a step only where no leg that stays has lost** (as built). "Lacks less" is asked of a leg that lost. Again with 17.8g's C (a gain credited) |
| E2 (high) | an entry's place is not the rows' alone: `KpfBackedOpenLeg` writes the marked position's chain itself with the leg at its end, and `KpfBackedCancelLeg` opens it to undo; a place before the end needs the legs after it shown there, or the old chain kept | **stage 1 keeps the leg that enters last**; the head of an entry has the place's 8 bytes, held to the count; the place is a commit of its own. (Until then a hedge nets where it is entered next after what it hedges) |
| E3 (medium) | "what is owed then" lets a step leave a position with no token owing: named, a short that lost 14,500 beside a long that gained 20,000, coins 1,000: the position owes 13,500, is not due, and takes nothing but a step | stage 1: **where the coins do not pay the leg named and no token is held, every leg leaves** (as built). What is owed beside options: with stage 2 |
| E4 (medium) | the model is of one underlying, has no fee, nothing owed and no tokens, and pays a gain in | **the model first**: groups of several markets, the fee, what is owed, a gain paid out; E1's position as a test |
| E5 (medium) | in a step of every leg a written option pays the larger of its premium and what it lost, a leg at a time: no sum of the row gives it | a number more now, **PO** (what the written options that leave pay, each the larger of the two): the row is **232 bytes** |
| E6 (medium, taken) | where a leg leaves from between two of one market, what stays is counted as one group across the gap only if they are then next to one another in the rows: else more is asked, never less | said here |
| E7 (medium, of use) | **a hedged pair after a move is safe and cannot be undone a leg at a time**: a withdrawal, either leg's leaving and a mark fail (what stays alone would be under); its exits are every leg leaving, which ends the legs of its other markets too, or coins added | not built and not kept room for (a leaving of a group needs a third chain and notes of the reserve's side). **Said to the owner of the design** |
| E8 (medium) | the fee and the band are of the gross worth: a long of 100,000 and a short of 90,000 barely due leave whole, for a fee of 950 on a net of 10,000 | the fee no more than what the coins hold after the loss and what the legs that stay lost (review 47's rule, kept); its base with the rates, in the last phase |
| E9 (low) | the row needs twice the tolerance for a band, and the upper rate less the lower is not that where the maintenance is below the tolerance | **the head says the rate, the tolerance and T**; each end holds them: the maintenance and the tolerance of the terms, the tolerance, twice the position's max delay and dispute period |
| E10 to E12, E14 | a position is asked less than today by at most a sompi a leg; the opening of the leg before is asked, not judged (a false leg shown would make a right row wrong); `KpfStmtState`, `KpfBackedOpenLeg` and `KpfStmtAnswerPrice` hold the shape of what is said; a mark reads the sums of all | while building |
| E13 (stage 2) | a step with every held option on its line of nothing is safe for the reserve and takes a hedge apart (a put held against a long, named alone, "lacks less" so and 5,120 more by the lines that ask least) | a held option is named alone only where every leg that stays is a held option; the model first |

**The model of stage 1** (E4; `tests/research_position_rows.rs`, four tests, no script): futures legs of three
markets, the row's sums as the review's list has them, the ends' tests, a liquidation with its fee, a gain paid out to
the user's key.

- **What is asked.** On 200,000 positions of one to six legs, R is never below what the legs lose where each
  market moves by the rate (the legs of a market counted together wherever they stand); exactly that on the
  121,633 whose markets stand together, more on 47,797 of the others. Against today's rate on the legs' worth:
  a position whose legs are each of another market is asked that, less a sompi a leg at the most; no position is
  asked more than that and a step of the price on each leg's units (**the ends are the rate on the price, rounded
  up to a step of the price**: at a price of 100 a rate of 5.5 % is asked as 6 %; a market's price has five
  digits or more, or its users are asked more). What stays when a leg closes is asked what it would be asked
  alone, and more on 7,813 closes from between two groups of one market (E6).
- **A hedge** (a long and a short of one market, next to one another): asked nothing where today's rate asks
  1,100,000 of 20,000,000; after a move of 4 % a withdrawal asks what the short lost alone; it is due at no price;
  with no coins neither leg closes by its user's statement (E7). The same two with another market's leg between
  them are asked as two.
- **E1 and E3, in their numbers**: by "lacks less" alone the long that gained 3,000 is named, 2,000 leave for
  the user's key and the short's loss of 8,000 meets coins of 5,000; as built the statement is wrong, the short
  named takes every leg, and the reserve is paid. The short that lost 14,000 beside a long that gained 20,000,
  coins 1,000: as built every leg closes and the reserve pays what they gained together less the band; nothing is
  owed.
- **In time.** 30,000 positions entered at the level of a withdrawal and something more, the prices moving the lower
  rate at the most between visits, whoever watches naming a leg at random: 35,689 liquidations (31,910 of a leg
  alone), 9,799 positions ended, **the reserve unpaid nothing**. By "lacks less" alone (any leg named, what the
  coins do not pay owed): unpaid on 162 positions. A position at the level of a withdrawal is due at no price.

**Stage 1 as it is built** (the engine; not yet read by a reviewer). A reserve-backed position's statement says its
head and rows of 232 bytes; `KpfBackedAnswerRow` computes them (`backed_row.rs` is its model); the ends test by R; a liquidation is due
by one price a group. Every test of the workspace passes (740), the reviewers' randomized walks of the model
against the engine among them, rewritten where the rule changed (below).

- **The scripts** (`s404_account_rows_sil.py`, after the regeneration's last):

  | Script | Bytes before | Now | What changed |
  |---|---|---|---|
  | `KpfBackedAnswerRow` | 2,547 | 4,193 | the leg before shown and held to the row before's chain; the two ends; a liquidation's price; the group closed; fourteen numbers more, compared as bytes |
  | `KpfBackedAnswerWithdrawClose` | 3,832 | 4,384 | the head held; R twice; a liquidation due by what it would leave; a leg that lost named, by what the position lacks |
  | `KpfBackedAnswerOpenLeg` | 1,721 | 1,994 | the head and the place held; R |
  | `KpfBackedAnswerSplit` | 2,388 | 2,614 | the head; R of what stays; what the leg that moves can lose alone |
  | `KpfBackedAnswerMark` | 2,298 | 2,546 | the head; R |
  | `KpfBackedAnswerTokenOut` | 3,492 | 3,757 | the head; R of what stays |
  | `KpfStmtAnswerPrice`, `KpfStmtState`, `KpfBackedOpenLeg` | | +16, +1, +2 | where the rows begin, and their length |

  No script met the stack's limit. The scripts that grew are answers of a dispute: none is spent where a
  statement is stated or applied.
- **What a transaction weighs** (a position of two legs): a withdrawal stated 3,631 bytes (3,374 before: 32 for the
  head and 112 a row); applied 2,608, as before; its end answered 6,293 (5,485); a row answered 6,096. An entry
  stated 5,754 (5,599).
- **The model** (`backed.rs`): `CSaid` and `CEnterSaid` say the head (and an entry the place); the traces are
  `backed_row::ctrace`; `c_step_prices` finds the prices that show a liquidation due if any do (a group's sum is a line in its
  price: the end of the lower rate at which it gains least). A row is judged with the leg before, held to the
  row before's chain opened from the chain two rows before as the rows say it (`None` where it does not open:
  the script fails there, and takes neither verdict).
- **Two legs of one market next to one another are stated at one price**: the model writes no trace of two, and
  a statement that says two has its second row wrong. So a leg that enters next to a leg of its market is
  stated with that leg at its own entry.
- **A token leg** stays in the model's trace where a statement that is not of its kinds names it (its row is
  then wrong and the end sees what it counts), as before.
- **The tests that changed, and why.** F73 (review 47): three legs that lost 45 each on coins of 138 closed in one
  liquidation; they now close in three, a leg at a time, the reserve paid the 135 whole, the liquidator the 2.8 the coins
  have over at the first, no fee after it, the position going on with a note's least: what F73 found (a fee
  before a loss) is closed the same. A liquidation whose coins pay the leg named and not its fee is no longer of every
  leg: the leg closes alone, for no fee. The walk of "what a shard is good for" (review 47) states one price a
  market: measured at the prices of two groups of one market that a close joins, a position seemed to fall;
  at one price a market no statement of 21,513 makes it fall. The written-out rules of the split's, the mark's
  and the withdrawal's walks ask R where they asked the rate on a worth. Two counts of statements a walk needs are
  lower (fewer traces are written of random prices).
- **New at the engine** (`thin_withdraw.rs`,
  `legs_of_one_market_next_to_one_another_are_asked_what_they_can_lose_together`): a hedge at 11 keeps the 10
  its short lost and a note's least of 100 (12.1 less than by the rate on its worth), its two rows answered
  right; the second row shown another leg before, or none, is taken by neither verdict; two prices in one group:
  the second row wrong; a head of another T, or of a rate a point less with the rows that makes: the end wrong;
  the two legs with another market's between them asked as two; a leg that lost refused a sompi under the level
  of an entry of what stays, though the coins pay it; a hedge with a KAS not due, a long alone due by the price
  a lower rate below, which its row says; a liquidation's price beyond the lower rate, or one that does not show it
  due: wrong.
- **Not built here**: the place of an entry (the leg that enters is the last, and its head says so: E2); the
  option leg (stage 2); a close of a group (E7).

**Review T13** (`docs/audit/REVIEW-T13-rows.md`; the engine; `tests/auditT13_rows.rs`, fifteen tests). **The
scripts are the model's and the rule's to the sompi; the rule had one hole, of this stage.** Attacked and held:
each of a row's 21 numbers a sompi off in every kind (1,806 rows, and 134 of an entry: wrong, and not right); a
row after a bent row before, the group closing at the ends of 64 bits (2,856 rows: the engine takes the model's
verdict on every one); the leg before (22 answers: it cannot be played, no right statement has a row nobody can
answer, no wrong one escapes); the ends a sompi either side and the head's three numbers (43); on the model,
12,000 positions through 13,224 takes of the most and 9,535 steps at the markets' prices: the reserve unpaid
nothing, no position stuck, none due after its own statement.

| Finding | What it is | What is done |
|---|---|---|
| W1 (high) | **a due position that holds a token leg and a partly hedged group took no step**: a leg that does not make the position lack less sent the step to every leg, and every leg is refused beside a token leg. A long of 10 and a short of 9 of one market with a tenth of a token: due at 9, short 0.7 KAS at 8, and nobody could end it. Any dust of tokens did it | **closed**: a position that holds tokens is not taken whole, so the leg named that lost leaves alone, the position owing what the coins do not pay (as before this stage: 16.18); "lacks less" decides between the leg and every leg only where no token is held |
| W2 (low) | the fee was counted in what the position lacks after: a sompi more of coins turned a step of one leg (fee 2.189) into a step of every leg (fee 4.589) | **closed**: what the position lacks after is counted before the fee |
| W3 (medium) | **whoever steps chooses the leg, and is paid most for the worst choice**: the fee of a leg alone is capped by what the legs that stay lost each alone, a hedge's losing leg whole, so the step that cures pays nothing; a leg named that the coins do not pay (a hedge's loser) takes every leg, for the coins as fee, and what the legs gained together falls under a band of the gross worth. In its numbers: a user loses 4.7 KAS by the stater's choice. In the walks, where both were right: 205.9 KAS of fees a leg alone against 891.2 for every leg. The choice was there before; netting widens it | **closed, below** (a step by what is asked): the model first, then the script. E8 with it, no longer left for the last phase |
| W4 (low; the model; not of this stage) | with every price stated the tolerance off against the reserve and moves of the whole lower rate, the reserve is unpaid on 45 of 4,000 positions, 0.41 KAS the most; at 3.5 % none. "An account at the level of a take is due at no price" holds at one price | said here: the upper rate holds the lower and twice the tolerance, to the rounding |
| W5, W6, W9 (low) | the model and the script part where no coin moves: a step's price at the least number (the script subtracts before it compares); row 1 shown a leg before (the script reads none); a token leg worth 9 x 10^18 (the script counted its worth at the upper end before it saw a token leg) | **closed**: the model takes the script's part in the first two; the script counts a token leg's worth at its row's price alone |
| W7 (low) | the bands of a row (of all, of those that leave) are computed and held by the row and read by no end: the ends count a band from the worth, as before; the scripts' head comments were of the rule before | the comments are of the rule; the bands' use with W3 |
| W8 (low) | review 47's walk of "good for" took the most by the rate on the worth, below what the rule gives on 1,335 positions of 5,000 | **closed**: it takes the most by R |

**After review T13** (`s419_t13_fixes.py`; every test passes, 755; the reviewer's tests of W1, W2, W5, W6 and W9
assert the findings closed). `KpfBackedAnswerWithdrawClose` is 4,374 bytes, `KpfBackedAnswerRow` 4,240. As a step now is: the leg named lost;
**a position that holds tokens is not taken whole**, so the leg leaves alone and the position owes what the coins
do not pay; with no token held it leaves alone where the position lacks less without it (what it lacks after,
counted before the fee) and the coins pay it, and else every leg leaves. W1's position, at the engine: the long
named leaves alone, the coins paying what they hold above a note's least and the position owing 9.5; then the
short (it gained, beside no leg that lost) is named, what it gained set against what is owed; then the tokens
of a position that owes are sold.

**Found while closing them (X1; not of this stage; closed, below).** A position that holds a note's least and no more
(what a step that made it owe leaves) can have a statement stated and applied, but **the answer of a disputed
point of it is a transaction no block takes**: the statement's bond is then the least bond (0.2 KAS), the script
pays a quarter of a bond lost in an output of its own where a quarter is 0.05 KAS or more, and beside the
position's own output of 0.2 KAS (which weighs 200,000 of a block's 500,000 by itself) an output of 0.05 KAS
is too small by a thousandth (0.05094867 at the least here). So on such a position whoever disputes a step
wins by nobody being able to answer, and the stater loses its bond. The threshold of review 50 (F77) was set
for positions whose own output is larger. **Closed** (`s437_x1_quarter.py`): a quarter of a bond lost is paid in an
output of its own only where it is 0.1 KAS or more (the fifteen answering scripts, a byte more each;
`ANSWER_PAY_MIN`); below that the stater has half in one output and whoever answered is not paid, as F77 has it
for the smaller bonds. Two outputs of 0.1 KAS fit beside an output of 0.2. Shown: the end of a step on W1's
position once it holds a note's least is answered right at the engine, and not wrong. (So the answer of a point
of a statement whose bond is under 0.4 KAS pays its sender nothing: the least bond is 0.2.)

**A liquidation by what is asked** (review T13, W3; `s432_step_net.py`; the model first:
`research_position_rows.rs`, `a_liquidation_by_what_is_asked_costs_a_user_no_more_than_its_risk_whoever_chooses_the_leg`).
Whoever liquidates chooses the leg; so no choice may pay it more than the risk it takes away. Three changes, all in
`KpfBackedAnswerWithdrawClose` (4,471 bytes) and its model, no number more in a row:

- **The fee and the band of every leg closing are of what is asked**: R of all the legs (the net, the last
  group closed) by the fee's rate over the rate, rounded down; and by twice the tolerance over the rate, rounded
  up. For a position of one leg both are what they were (R is then the rate on its worth). The band is so
  what a price stated the tolerance off can move of what the legs gained together, and no more: the legs of a
  group say one price. A user's own close of every leg has the same band; the test of a liquidation that is due
  counts it.
- **What the legs that stay lost is what they lost together**, where a liquidation reads it: in the cap of the fee of
  a leg that closes alone (the coins it leaves pay what the legs that stay lost at the prices stated), and
  where a leg that gained is named (only where the legs that stay have not lost together: E1 holds; a hedge's
  losing leg no longer counts whole against its other leg).
- **A leg that gained, named, closes alone where the position lacks less after it** (what it gained, less its
  band, leaves for its user), and else every leg closes; a position that holds tokens is not taken whole, as
  before.

In W3's numbers: the liquidation that cures now pays the fee of its leg (0.048 KAS) and leaves the position as it was
but for that leg; the liquidation that names the hedge's short takes every leg for 0.563 of fee and 1.126 of band (of
6.193 asked), the user paid its coins and the 2.6 its legs gained less those: by the stater's choice it has 1.7
KAS less, where it had 4.7 less and nothing left. With a tenth of a KAS less of coins, the long that has to
close is named and closes alone (as built first it could not be named, and every leg closed). **In the model**,
30,000 positions after a move of the lower rate, whoever liquidates taking the liquidation that pays it most, or least: the
reserve is unpaid nothing by either rule and either stater. What the choice moves of what users have: as the
legs fall, 445 million in all by the gross worth and 317 by what is asked (the most on one position 1.32
million and 0.83); **of positions that hold a hedge beside their legs, 2,090 million and 458**, the fees of the
stater that takes most 3,004 million and 1,500. The choice is not gone (a leg the coins do not pay still takes
every leg, with no token held): what it pays is now of the risk taken away.

**After review T14** (O1, O2, below 17.8i; `s440_t14_o1_o2.py`). Two of the three changes above were wrong as
built, and are now: **the band of every leg leaving is the entries' part, the tolerance of what the legs are
worth (gross: each leg entered at a price of its own statement), and the leaving's part, R by the tolerance
over the rate (net: the legs of a group leave at one price)**; one leg pays what it paid, a hedge half of the
gross band. And **a leg that gained is named only where no leg that stays has lost, each alone** (as before
the change: together, a gain of one market stood for a loss of another). The fee of every leg on R stands, and
the cap of a leg's fee by what the legs that stay lost together (the reserve can be unpaid by it, by no more
than one fee, where the prices then part). In W3's numbers now: the cure pays 0.048; every leg, 0.563 of fee,
and the 2.6 the legs gained are under a band of 12.126 again: the stater's choice costs the user 3.2 KAS where
it cost 4.7. In the model, of positions that hold a hedge: 2,090 million as first built, 512 now; the fees of
the stater that takes most 3,004 million and 1,500; the reserve unpaid nothing.

**What is not read** (W7): a row's band of all the legs (BA) is read by no end (the band of every leg is of R;
of a leg alone, of its worth, counted by the end as before). It stays for the option leg, whose band is not a
rate on a worth (17.5); if stage 2 does not read it, it leaves the row in the last phase.

### 17.8i The option leg in a position, how it is built (17.8h's stage 2; on paper, for review)

**State, 2 December 2026** (this heading's words are of its day): built. (`THREAT_MODEL-WHOLE.md` 5.4)

17.2 to 17.5 say what an option leg is and what holds; 17.8h has the row and the ends for futures and tokens,
with the options' numbers at nothing. This says what an option leg adds to a row, what each end does with it,
and what changes of 17.8h now that a liquidation is by what is asked (review T13, W3). Nothing of it is built. A
position with an option leg is made in the tests as an object is: the entry with its premium, the reserve's dated
rows, and the day (17.8g, B and C) are 17.8's seventh step.

**The leg.** Where a futures leg says its way: 3 a call the user holds, 4 a call it wrote, 5 a put it holds, 6
a put it wrote (as a leg of a position no reserve covers has them; the strike is not there). Its 32 bytes: the
time it entered, its day, its strike, its premium a unit. Its entry: the market's price where it entered. A
strike within the market's limit; a day after the time it entered; a premium not below nothing.

**What it is worth exercised**, v(p), by its units: a call held, the larger of nothing and the worth at p less
the worth at the strike; a put held, the other way; one the user wrote, that below nothing.

**What it adds to a row** (L and U, q, the head: 17.8h):

| Number | A futures leg | An option leg |
|---|---|---|
| G; GL where it leaves | its worth at a less at its entry, by its way | v(a) less v(entry) |
| W; WS where it stays | its worth at a | its underlying's worth at a (the base of the fee of a leg named, as a futures leg's) |
| LS where it stays | what it lost | the same |
| M | what it gains from a to q | v(q) less v(a); **within T of its day, no more than nothing** |
| the two sums; RL alone | what it gains from a to L and to U | v(L) and v(U) less v(a). **A held option whose strike is between L and U: along the line its bit of the head says** (worth nothing wherever the price goes: v(a) lost at both ends; or exercised wherever: what it is exercised at each end, below nothing as well, less v(a)). **Within T of its day: each no more than nothing.** In a liquidation: the line of nothing, whatever the head says (below) |
| the band where it closes alone (BL) | twice the tolerance of its worth | what it loses by a move of twice the tolerance, the worse way (17.5) |
| PA; PS where it stays | nothing | its premium by its units |
| PO where it leaves | nothing | held: its premium. Written: its premium less what it lost, or nothing (17.3: the reserve is paid the larger of the premium and what it lost) |
| NS where it stays | one | **nothing for a held option**, one for a written |

A row of a leg whose day is at or before the statement's time is **wrong**: an ended leg leaves by the day's
transaction (17.8g, C) before anything is stated on its position. T and the statement's time: the head's, and
the statement's own.

**Three numbers change in the row of 17.8h, and one is new: 256 bytes.**

- **The band of every leg closing is what the legs can lose by a move of twice the tolerance**: the two sums and
  the closed groups again, at that rate (three numbers, where the row has the band of all the legs, which no
  end reads). For futures legs it is what is built (R by twice the tolerance over the rate), to the rounding.
  For options R by a ratio is not it: a call held a hundredth out of the money is asked nothing but its
  premium, and a price stated a hundredth high shows it a gain.
- **NS**: how many of the legs that stay are not held options (a liquidation's rule, below).

**The ends** (R', m, tk, owes as in 17.8h):

| Statement | With an option leg |
|---|---|
| an entry (10), a withdrawal (7), a mark (13), tokens leaving (14) | the premiums beside R: PA where all stay, PS of what stays |
| a close (8) | **an option is named by none**: its row is wrong where it closes, alone or with every leg (nobody exercises before the day: 17.5). Of a futures leg beside options: the premiums of what stays beside R |
| a mark (13) | names no option: its row is wrong |
| a split (12) | moves an option with its premium (how one is sold: 17.4): what moves at RL, its premium and what it lost; what stays at RS', PS and LS |
| a liquidation (9) is due | the coins and what a liquidation would leave of what the legs gained **below the premiums** (PA) |
| a liquidation, a futures leg or a written option named | as 17.8h, with every held option between the ends on its line of nothing; where it closes alone the coins pay what it lost and its PO, and then the fee |
| a liquidation, a held option named | **alone only where every leg that stays is a held option** (NS of the last row is nothing: review T12, E13); else every leg |
| a liquidation, every leg | the coins pay what the legs lost together, then PO as far as they go, then the fee; what they gained together is asked less the band above. What the coins do not pay of a premium is not owed (a premium is the user's own coins, or the owner's: 17.3) |
| the fee of every leg | what is asked, **R and the premiums**, by the fee's rate over the rate (a position of held options is asked its premiums alone) |

**To be shown in the model first** (`research_options.rs`; the options' model has one underlying, no fee and
its own liquidation): a liquidation with every held option on its line of nothing and E13's rule, against the rule that
takes the lines that ask least (how many liquidations part, and that the reserve is unpaid by none; N71 as it was); the
band at twice the tolerance (a held option near its strike stated the tolerance high gains nothing by it); a
liquidation by what is asked with premiums (the walk of 17.8, 1, with W3's fee).

**To be said by the review:** whether an ended leg's row being wrong can freeze a position against its user or
its liquidator (who sends the day's transaction, and what if no price of the day is written yet); the day and T
against the statement's time where a statement stands for a dispute period across the day; whether "an option
is named by no leaving" leaves a user with a futures leg and an option no way to close the option but a split
or a liquidation; a written option that gained (it ended out of the money before its day?) named in a liquidation; the
premium of a written option in a split (the owner's coins move to another position of the same user: 17.3's
"never margin for its other legs"); whether PO as one sum is enough where a liquidation of every leg pays losses
first and premiums after, and where a leg closes alone; the band of a held option that closes alone against
17.5's (the entry's part); whether the fee on R and the premiums pays whoever liquidates a position of held options
too little or too much; what E13's rule does to a put held against a long (the long named first); and the
cost: 256 bytes a row (24 more than is built), and what `KpfBackedAnswerRow` weighs with two kinds of leg more.

**Review T14** (`docs/audit/REVIEW-T14-option-leg.md`; on paper, nothing run; it holds the leg's bytes, the row
at 256 bytes with its places, each number's rule for an option leg, each end as a line, and thirteen tests of
the model to write before any script).

*Of the step by what is asked, as it was built (17.8h):* **change**; both closed.

| Finding | What it is | What is done |
|---|---|---|
| O1 (high) | the band of every leg on R covers the price the legs leave at and not the prices they entered at (review 43's F65). The committee at 10; a long of 1,000 entered at 9.95 and a short next to it at 10.05, each statement right; every leg leaves: gained 100, R nothing, band nothing, **100 paid from prices alone**; a mirrored position takes the risk between the two entries away | **closed**: the band is the entries' part, the tolerance of the gross worth, and the leaving's, R by the tolerance over the rate. Shown at the engine (the hedge is paid nothing; a sompi more gained is asked) |
| O2 (medium; new with that change) | "what the legs that stay lost together" nets across markets: a long of X that gained 8,000 and a short of Y that lost 8,000 stay; a long of Z that gained 3,000 is named, 2,000 leave for the user's key; X falls 3 %: the reserve unpaid 3,000. A user states the step itself and is paid what a withdrawal refuses | **closed**: the guard is "no leg that stays has lost", each alone. Exact would be "a group at a time" (two numbers a row); the whole class closes where a gain in a step is credited and not paid (17.8g, C) |
| O7 (low) | positions nobody has a reason to step (a hedge under water: no fee; a hedged position that owes) | a least fee in the terms: the last phase |

*Of the option leg (17.8i):* **change first, then build.** The row's shape is right and 256 bytes hold it.

| Finding | What it is | Decided |
|---|---|---|
| O3 (high) | a leg that gained leaves alone beside a held option whose premium stands on that gain: a long from 100 with coins of 61 and a call held for a premium of 100; at 105 the long is named, 39.5 leave for the user's key, and the call's premium is then 44.25 short and not owed | a leg that gained leaves alone only where the coins hold the premiums that stay (m less what is owed, less the fee, at PS); else every leg |
| O4 (medium) | the fee of a leg alone was capped before the premiums that stay | the cap is after them |
| O5 (medium) | where every leg leaves, PO was paid from the coins alone | it is set against what the legs gained first (as the model has it); PO as one number is enough |
| O6 (medium) | the band was not 17.5's: no entry's part for an option (a call struck and entered at 100, the committee at 100.5, named at 99: band nothing, 5 hidden), and twice the tolerance at the leaving where 17.5 has once | one rule with O1: each leg's entry part, and what the legs lose by a move of the tolerance (the two sums and the closed groups at that rate) |
| O8 (low) | the fee of an option named alone was of its underlying's worth | of what it can lose alone and its premium, by the fee's rate over the rate; an option adds nothing to the legs' worth |
| O9 (medium; the seventh step's) | "an ended leg's row is wrong" freezes a due position against whoever would step it while no price of the day is written | built as written here; decided before the seventh step (a step passes such a leg by a row that adds its premium alone) |
| O10, O11 (low) | a token leg adds nothing to NS; "between the ends" is strict; the lines are of nothing in a step whatever the head says | in the text of the second writing |

The second writing of 17.8i follows the review's list; the model's tests come before any script.

**The second writing of 17.8i** (what is built from: the review's list, `REVIEW-T14-option-leg.md`, "Check list to
code from", with these words for it). The first writing above stands but for:

- **The row: 256 bytes**, the built row's twenty-one numbers in their places and three more: the two sums of
  the open group **at the tolerance** (what the legs gain to the price less and plus the tolerance), and NS.
  **The band of all the legs** (the row's ninth number, read by no end until now) is each leg's **entry's
  part** and, of the groups that are closed, what they lose by a move of the tolerance. The band of every leg
  closing is that and the open group's. For futures legs it is what is built since review T14 (the tolerance
  of the worth, and R by the tolerance over the rate), to the rounding.
- **An entry's part**: of a futures leg, the tolerance of its worth; of an option, what it is worth exercised
  changes by where its entry is moved the tolerance (nothing for one entered further from its strike). **The
  band of a leg that closes alone**: its entry's part and what it loses by a move of the tolerance (a futures
  leg: twice the tolerance of its worth, as built).
- **An option adds nothing to the legs' worth.** The fee of an option named alone is of what it can lose
  alone and its premium, by the fee's rate over the rate.
- **A liquidation, in the order loss, premium, fee.** PO is set against what the legs that leave gained (less their
  band) before the coins pay it. The fee of a leg alone is capped after the premiums that stay. A leg that
  gained closes alone only where no leg that stays has lost, each alone, **and the coins hold the premiums
  that stay** (O3); else every leg.
- **The ledger note to the reserve** is as it is: what is asked, below nothing by what the coins pay, of loss and of
  premium together (where a leg gained more than its premium nothing is paid, and where less nothing is
  asked: one number says both). What the reserve's ledger does with a ledger note that names an option leg is the
  seventh step's.
- A token leg adds nothing to NS. A strike is between the ends where it is above the lower and below the
  upper. In a liquidation every held option between the ends is on its line of nothing, by the row.
- An ended leg's row is wrong, as written; what a liquidation does beside one while no price of its day is written
  is decided before the seventh step (O9).

**The order.** (1) The model: the review's tests 1 to 8 and 12 (the row's sums of the four ways against a
direct count; a liquidation's payments against `liquidated_owing`; the band at the tolerance; O3's position; the walk
with premiums and the fee). (2) `backed_row.rs` and `KpfBackedAnswerRow` at 256 bytes, futures and tokens as they are (every
test of today passing, the band of every leg read from the row). (3) The option leg in the row, and the ends
with premiums; positions with option legs made in the tests as objects. (4) The engine's review.

**The option leg as it is built** (the engine; every test passes, 759; not yet read by a reviewer). In the order
of the second writing:

- **The row at 256 bytes** (`s446_row_256.py`), futures and tokens as they were: the band of all the legs is each
  leg's entry's part and what the closed groups lose by a move of the tolerance; the open group's two sums at
  the tolerance; NS. The ends read the band of every leg, and of a leg alone, from the row.
- **The option leg in the row** (`backed_row.rs` `option_of`, `crow_after`; `KpfBackedAnswerRow`, `s454_row_option_sil.py`): the
  four ways, the two sums exact or along a line, within T of the day no more than nothing, the entry's part,
  the band's ends, the premiums. A statement's row is of its time and of the leg's place (the head's bit).
  Wrong before anything: a strike out of range, a premium below nothing, an ended leg, a close or a mark
  that names it, the leg an entry says, a head whose lines are below nothing.
- **The ends** (`backed.rs` `c_end_as`; `KpfBackedAnswerWithdrawClose` and the four others, `s457_ends_premium_sil.py`): the premiums
  beside what is asked; a liquidation due below the premiums; the leg named in the order loss, premium, fee; the fee
  of an option named alone; E13 and O3 as decided.
- **Two things the list did not have, found while building.** (1) An end is not shown the leg named, and a
  liquidation's rule reads whether it is a held option: **NS counts, by 256, the held options that leave**, beside the
  legs that stay that are not held options. (2) **PO is of every option leg**, not of those that leave: a liquidation
  that names one leg may take every leg (E13, O3, or where the position does not lack less), and its rows were
  written with one leg closing; the premium of the others was then paid by nobody. Of the leg named alone the
  end has what it pays from the row (its premium is PA less PS; a holder's whole, a writer's less what it
  lost). Found at the engine by O3's position: the reserve had 3.95 of its 10.
- **How a statement is stated** (`backed_state`): at its time; with the lines of its held options that ask its user
  least (`c_head_least`, every choice tried: sixty-four at the most); a liquidation's fee is the rule's
  (`c_end_as`, not strict, then strict).

| Script | Bytes before the option leg | Now |
|---|---|---|
| `KpfBackedAnswerRow` | 4,873 (232 bytes a row: 4,241) | 7,508 |
| `KpfBackedAnswerWithdrawClose` | 4,488 | 5,459 |
| `KpfBackedAnswerOpenLeg`, `KpfBackedAnswerSplit`, `KpfBackedAnswerMark`, `KpfBackedAnswerTokenOut` | 1,993, 2,613, 2,497, 3,756 | 2,003, 2,643, 2,507, 3,767 |

A held call's row answered: 9,189 bytes; an end answered beside it: 7,043; a withdrawal stated beside a held call
3,423 (a leg). For the last phase: the answer of a row in two scripts, by the kind of its leg (a futures leg's
answer carries the option leg's 2,600 bytes).

**Shown** (`crow_model.rs`, the row's model: 40,000 positions of futures and options of the four ways, legs within
T of their day among them): what is asked is no less than what the legs lose at any price a move of the rate
reaches (the ends, every strike between them and a sompi either side), and exactly that on the 13,541 with no
held option between the ends and none near its day; the band of every leg is no less than what prices stated
the tolerance off, at the entries and at the close, could show the legs to have gained. **At the engine**
(`thin_withdraw.rs`, `an_option_leg_is_asked_its_premium_and_what_it_can_lose_with_its_group`): a call held alone is
asked its premium at any price; each of the seven numbers an option leg writes, a sompi off, is answered wrong
and not right; no close and no mark names an option; an ended leg's position takes no statement; a covered
call is asked what the long loses below and the premium it was paid (7.5 where the rate on the worth asked 13);
a long closes in a liquidation from beside a held call whose premium the coins hold, and the call goes on (N71); the
held call named beside the long takes every leg, in the order loss, premium, fee; O3's position closes whole
and the reserve has its 10; a put held against a long is asked nothing but its premium by its user's line, and
the long whole within T of the day.

**Not done**: the review's tests 6 and 7 of the model (the walk of 17.8, 1 with premiums and a fee; the
payments against `liquidated_owing`, leg by leg): the options' model has one underlying and its own liquidation, and the
engine's review is asked for the walks instead. The tool states no position with an option leg (none enters).

**Review T15** (the engine; `docs/audit/REVIEW-T15-options.md`, `tests/auditT15_options.rs`, fifteen tests). The
scripts are the model to the sompi for every leg of the form (17,619 rows of every kind, each of the 24 numbers
a sompi off, the lines set and cleared, the ends a sompi either side); with no token leg the rule left no loss
unpaid and no position stuck on 12,000 positions. **Both high findings are where an option leg meets a token leg**,
which no test of mine had tried.

| Finding | What | Closed by (`s463_t15_fixes.py`) |
|---|---|---|
| Y1 (high) | A take tested the coins and what the tokens count against what is asked and the premiums: tokens stood for premiums. A step pays a premium from coins alone and the rest was not owed. A written call's 2 KAS of the owner's premium beside a quarter of a token: taken out, the call then liquidated out with the token stated the tolerance low; the reserve paid nothing and owed nothing | **Tokens stand for no premium.** Every end that counts what the token legs count (a withdrawal, a leg leaving, a split, a mark, tokens leaving, an entry) holds the premiums to the coins alone as well. **Beside tokens a premium the coins do not pay is owed** (16.18), as a loss is |
| Y2 (high) | A held option named beside a leg that is not one takes every leg (E13); a position that holds tokens is not taken whole (W1); the other leg is not named while a leg that stays has lost (O2). A put held in the money that lost, a hundredth of a long, a hundredth of a token: no step was right, the legs 99.985 down on coins of 57. W1 again | **Beside tokens a held option named leaves alone**, owing what the coins do not pay of its loss and its premium. E13 stands where no token is held |
| Y3 (medium) | O3 guards the premiums that stay. An option leaving alone paid of its own premium what the coins held, the rest not owed, while the legs that stay kept what they gained: whoever states the step chose 2 KAS of the reserve's | **An option leaves alone only where the coins pay all of its premium that is not set against what it gained**; else every leg (where what all gained beyond the band is set against the premiums first). Beside tokens it leaves alone and the rest is owed |
| Y4 (low) | On legs that fail the size's rule the script counts worths the option's rule never reads, and gives no verdict where the model gives one. Nothing bounded a premium | A premium a unit is within the market's limit (`c_check`, the row's model and `KpfBackedAnswerRow`: wrong before anything). The rest stands: no account of the form has such a leg, and the test shows it as it is |
| Y5 (low; a token leg) | A token leg named by kinds 14 and 15 with a discount out of range: right by the model, wrong at the engine | The model holds a token leg to its discount where it is named as where it stays |
| Y6 (low; the model's `backed_state`, no script) | A step's prices read an option as a short futures leg and tried the two ends only (1,920 of 5,783 right steps not stated); the lines were chosen by a withdrawal's test whatever the kind; a leaving, a split and a step that name a token leg were stated, with a wrong row | `c_step_prices_at`: of the ends, the price and every strike between with a sompi either side, the one at which the group gains least by the row's own sum. `c_head_for`: the lines that ask least of what the statement's own end tests. No statement names a leg of the other sort |

| Script | Before | Now |
|---|---|---|
| `KpfBackedAnswerWithdrawClose` | 5,459 | 5,871 |
| `KpfBackedAnswerRow` | 7,508 | 7,520 |
| `KpfBackedAnswerOpenLeg`, `KpfBackedAnswerSplit`, `KpfBackedAnswerMark`, `KpfBackedAnswerTokenOut` | 2,003, 2,643, 2,507, 3,767 | 2,069, 2,716, 2,573, 3,847 |

The review's seven tests of the findings hold the closed rule now (Y4's as it stands), and its own writing of
the step's rule was changed by the three lines of Y2 and Y3. Its walks after the fixes: with no token leg, 12,000 positions (9,939 with options), 6,524 steps of a leg or of every leg: stuck 0, a loss unpaid 0, a premium short 0, due after its user's own statement 0, right steps the model does not state 0 of 11,223. With a
token leg in every position: 6,000 positions, 1,944 steps of a leg: stuck 0 (before: 142 visits), a premium short 0 (before: 331 steps, 881.6 KAS), a loss unpaid 0. The whole workspace: 774 tests, none failed.

**What the review held and a user should be told** (N68 as written): a position that stands by a hedge is **due at
once, with no price moved, the block its option comes within T of its day**; the reserve is unpaid nothing; in the
walk 95 such steps cost their users 100 KAS of fees. The tool must say the day a hedge stops counting.

**For the seventh step, from the review**: `KpfResCallClose` (a call's step) asks a leg's way to be 1 or 2, so a position
with an option leg takes no step under a call: not live while no option enters, and decided with the entry. Not
reached: prices stated the tolerance off with options (W4), a hand-over or a join of a position with option
legs, the end of a sale (15) at the engine, block weights, and O9, which stands as review T14 left it.

### 17.8j The seventh step, whole: the dated rows, an option's entry, its leaving, its day, a call (on paper, for review; nothing of it built)

**State, 2 December 2026** (this heading's words are of its day): built (T19). (`THREAT_MODEL-WHOLE.md` 5.4)

**Where it starts.** A position knows an option leg whole (17.8i, reviews T14 and T15): its row, the ends, a
liquidation. Nothing lets one in: `KpfBackedAnswerRow` says the leg an entry says is wrong where it is an option; the reserve's
ledger takes futures legs only (`Reserve::book_of`); `KpfResCallClose` takes the ways 1 and 2. The reserve's ledger is four
futures rows written whole; the tree, its two scripts and the answer of a trace's row by paths are built,
reviewed (T10) and parked (`run/parked/tree-all-rows/`). The committee's price note of a day is built (`KpfPriceWriteExpiry`).
What 17.6, 17.7 and 17.8g say stands; this section says what they left open (17.8e: where a dated row's scale
and limit come from, how a trace goes over four rows and then a list; 17.8g: B and C as transactions; reviews
T14 and T15: O9, a call close), and the order it is built in. Each numbered point is decided here unless it
says "open".

**1. The ledger's hash** is of four things: the sum of the gross of every row, the hash of the four futures rows,
**the root of the tree of dated rows**, the hash of the claims' numbers. A reserve is opened with the root of a
tree of the head leaf alone (a constant). Every script that shows the four rows is shown the root beside them,
33 bytes; only a script that touches a dated row opens it.

**2. A market's futures row is its head.** One scale and one limit a market were held, in the tree of every
row, by the market's futures row being its first leaf. With the futures rows out of the tree: **the ninth
field of a futures row (what its legs were entered at: nothing, in a futures row, today) is the count of the
market's dated rows.** A dated row is put in only where its market has a row among the four (an empty place
takes the market, with no unit, where it has none), takes that row's scale and limit, and the count rises by
one; taken out, the count falls. A futures row with a count is not the empty row: no other market takes its
place (review T9's Q3 is this rule already). The tree then has no futures key and no rule of a market's first
row: the head leaf, and keys in order. Cost: dated rows of four markets a reserve at the most, as futures.

**3. A dated row** is the parked leaf: the key (the market, the day, what it is of, the strike), the scale and
the limit, the net (side B's units: above nothing where users wrote more than they hold), the gross,
what its legs were entered at, the hash of the key after. "Of": 1 calls, 2 puts, **3 the price of the day**
(17.8g, B), with a strike of nothing: it is the last key of its market and day, so the leaf before it shows
whether a row of that day still stands. A day's leaf holds the price where a row holds what was entered, and 1
for "none" where a row holds its net; its gross is nothing.

**4. A row put in and taken out** (`KpfResPutRowOption`, `KpfResRemoveRowOption`; the parked scripts, with the four rows shown).
- In: the owner signs; the reserve not called; the key well made (a strike within the limit, a day more than T
  after the time the transaction says, which is not ahead of the chain; "of" 1 or 2); the leaf before below it
  and naming a key above it or nothing; an empty place; the market's futures row as point 2 says.
- Out: a row of no unit and nothing entered; by the owner at any time, by anyone once its day has passed. A
  day's leaf: by anyone, where the leaf before it is not of its market and day.
- No entry puts a row in (as stage 2 had it): the owner lists a series before anyone enters it.

**5. What an option leg is to the ledger.** Its row's key is its market, its day, calls or puts, its strike. Side
B's units: the size where the user wrote it, the size below nothing where the user holds it. The
gross: the size. What it was entered at: what it is worth exercised at its entry by side B's units,
added to the row's number and to the reserve's one number over all rows (17.3: the ledger takes an option at what
it is worth exercised at its entry). No premium is in the ledger.

**6. What a reserve is asked, and the trace of a withdrawal and of a call.** As a position (17.4, 17.8h): what its side
can lose by a move of the rate, the rows of one market counted together, and the rate on the gross of every row
at the market's price.
- **The order** is the list's (the markets, as today): for each market its futures row, then its dated rows as
  the tree has them. A trace's row says the place (0 to 3 a futures row; 64 and the leaf's place a dated row),
  the place of its price in the list, the two sums of the open market, what the closed markets are asked, the
  worth of the gross, side B's worth signed, and **the hash of the key the tree names next** (the
  head's at the start; carried by a futures row; a dated row is of that key and writes what its leaf names).
  88 bytes a row; sixty-seven rows at the most. The end holds that the last row has no key left, and that the
  count of futures rows traced is the count of rows with a market (their places in the list rise, so none is
  traced twice).
- **A futures row** adds what its net units gain from the price to each end of the rate (the position's `ends`).
  A market with no dated row is so asked the rate on its net, to the rounding: the amounts of today's tests
  move by a sompi, as the position's did at 17.8h's stage 1.
- **A dated row of a day to come** adds what its net is worth exercised to side B's worth; and to
  the two sums: where side B wrote (net below nothing), exactly what it gains at each end; where it
  holds (net above nothing), the same where the strike is outside the ends, and along the line of nothing
  between them (it loses what it is worth exercised now, at both ends: no line is chosen for a reserve). **Within
  T of its day** each of its two sums is no more than nothing (17.4, N68).
- **A row whose gross is nothing** adds nothing and reads no price (review T8, P1), a day's leaf among them.
- **A withdrawal is wrong while a dated row of an ended day has a unit.** (The owner ends the legs, or waits for the
  fallback: 10.) No day's price is read by a withdrawal.
- **A call** is right by one price a market that shows it (17.4, N80: "a call's test of a reserve is the same,
  over its rows"): an entry of the list says, beside the price, a second price within the lower rate of it; the
  rows sum what side B gains from the first to the second (a dated row within T of its day: no more
  than nothing); the call is right where the reserve's equity at the first prices and that sum are below the
  lower rate on the gross. This takes the place of the price moved the tolerance in the reserve's favour a row
  (`counted_at`), which has no meaning for rows counted together. An entry of the list is 64 bytes.
- **A dated row of an ended day, in a call's trace**, is counted at its day's price: its answer is shown the
  day's leaf, or the leaf before where none stands, and then counts the row at what its legs were entered at
  (17.5). A script of its own (`KpfTShardRowE`): the common answer does not carry a third path.

**7. The row's gate** (17.8c) for a dated row is the same sentence: what the reserve holds, less what it owes, is
at least what this row alone is asked with the leg, at the leg's entry, at the upper rate; or the row is asked
no more with the leg than without it. A row alone, where side B holds, is asked the rate on the
gross only.

**8. An option enters** (kind 10, as a futures leg; `KpfBackedAnswerOpenLeg` is built for it).
- `KpfBackedAnswerRow`: the leg an entry says may be an option where: its time is the statement's; its day is more than T
  after it; its strike and premium are within the limit. Its row is an option leg's that stays.
- `KpfBackedOpenLegOption`, the twin of `KpfBackedOpenLeg` for a leg with a day: the dated row and its path where the twin reads
  one of four; the row is there (4); the leg's scale and limit are the row's; the gate (7); the root rewritten.
- **The premium of an option the user writes** is put into the position in the transaction that states the
  entry (the entry's "add", which the position's gate then holds: the coins hold every premium, T15's Y1). An
  entry carries the two signatures; whose coins they are is the signers'. **Where the entry ends unapplied the
  added coins return to the key the entry says** (the owner's, for a written option; today what is added stays
  in the position). Open: read in the scripts where an entry ends unapplied (a wrong point, a lapse, the
  reserve's time) and say the one place the key is paid.

**9. An option closes before its day** in a liquidation, or with its position under a call; never by its user's
statement (17.4). The ledger note to the reserve says the leg whole (as today: its chain) and what is asked or paid; a
premium paid is coins in the ledger note, and is no row's number.
- `KpfResApplyLeftOption` (a ledger note of one leg with a day; a reserve not called), its twin for a called reserve, and
  `KpfResVoidLeftOption`: the dated row by its path; the row and the reserve's number lose what the leg was entered at.
- A ledger note of several legs of which some have a day (`KpfResApplyLeftManyOption` and its twin): a futures leg by its place
  among the four, a dated leg by its row and path against the root as the legs before left it.
- Open: whether `KpfResApplyLeftManyOption` is one script or the ledger note of a position that holds option legs is written a leg
  a ledger note (what `KpfBackedAnswerWithdrawClose` writes changes then: a liquidation of every leg writes up to six ledger notes).

**10. The day** (17.8g, B and C, as transactions).
- **`KpfResWriteExpiry.price`**, anyone: the reserve, beside the committee's price note of the market and the day (read as
  17.8g, A says: four times its spread within the tolerance); no leaf of that key stands (the leaf before); the
  leaf is written with the lower of the price and the market's limit; the count of the market's futures row
  rises. **`KpfResWriteExpiry.fallback`**: the same with no price note, shown an input that landed at or after the day and the
  fallback's time. Either writes **the reserve's price note of the day** (tag 23), which `KpfTDayCopy` copies.
- **`KpfBackedExpireLeg.expire`**, anyone: the position, not under a statement; the reserve's price note of the leg's market and
  day; the leg named, its day at or before the price note's. What it gained is what it is worth exercised at the
  day's price less the same at its entry, less the entry's part of its band, and for a held option less its
  premium. Below nothing: the coins pay it into a ledger note to the reserve, and what they do not pay is added to what
  the position owes. Above nothing: **the number of what the position owes goes down by it, below nothing where
  it owed less**: a credit, no coin. A written option's premium is its user's from here. "None": the leg ends
  at its entry and every premium is its user's. The ledger note to the reserve says the leg and what was paid; applied,
  the row loses the leg. A keeper's fee after the loss and the premium, from the coins, never owed.
- **A credit** counts for the position wherever what it owes counts against it (every end subtracts that
  number: below nothing it adds). **It is taken out by a withdrawal that says how much of it**: the withdrawal's test
  counts the credit less that; the position writes a ledger note to the reserve that asks it for the user's key (the
  form a mark's ledger note has, of no leg), and the number rises. A close of every leg asks what is left of it in
  its ledger note. Nothing touches the reserve and a position at once (14).
- **O9, decided: in a liquidation an ended leg is passed by a row that adds its premium and nothing else, and is named
  by no liquidation** (it leaves by `KpfBackedExpireLeg.expire`). **A position that holds an ended leg is not taken whole**, as
  one that holds tokens: the leg named closes alone, owing what the coins do not pay. In every other kind an
  ended leg's row is wrong, as built: its user ends it first. So a due position is liquidated while no price of a
  day is written; what an ended leg lost waits for the price or the fallback.

**11. Under a call** (17.3, 17.9).
- `KpfResCallClose` takes an option leg of a day after the call's time at the call's price for its market: what it
  gained or lost exercised from its entry, as a futures leg; no premium moves; a leg younger than T asks
  nothing (17.9).
- A position with a leg whose day is at or before the call's time is ended first (`KpfBackedExpireLeg.expire`, whose ledger note
  is a claim of the first class where it asks): the call close refuses it. **Said as it is:** no claim is paid
  while a row has a unit, so one such leg holds every claim until the day's price is written or the fallback's
  time has passed.
- A row of gross nothing is counted in no call.

**12. What moves an option without a price** (a hand-over, a merge, a split by the two signatures): the leg's
bytes go as a futures leg's; the premium is in the coins. To be read in `KpfBackedHandOver`, `KpfBackedMerge` and `KpfTLegOut`
that none of them reads a leg's way as 1 or 2 only, and that a merge keeps legs of one market next to one
another or the position is asked more (17.4).

**The order it is built in**, each a commit with every test passing, a review at the engine after B, D and E:

| | What | Scripts |
|---|---|---|
| 0 | **The model first** (no script): a reserve's ledger of futures and dated rows, the requirement by rows against what the legs under them can lose (the rows never ask less), a withdrawal and a call by one price a market, ended rows, a credit in a position through its day; with the walk of 17.8, 1 by rows | none |
| A | The ledger's hash with a root; the tree back for dated rows; a row put in and out; a trace's row for a dated row; the two sums in a withdrawal and a call (futures amounts move by the rounding) | `KpfResPutRowOption`, `KpfResRemoveRowOption`, `KpfResAnswerRow` (and a twin for a dated row), `KpfResAnswerWithdraw`, `KpfResAnswerCall`, `KpfResAnswerPrice`, every script that shows the rows (33 bytes) |
| B | An option enters and closes in a liquidation | `KpfBackedAnswerRow`, `KpfBackedOpenLegOption`, `KpfResApplyLeftOption` and twins, `KpfResApplyLeftManyOption` |
| C | A call with option legs | `KpfResCallClose`, the twins for a called reserve |
| D | The day: its leaf, the reserve's price note, an ended leg, a credit, O9 | `KpfResWriteExpiry`, `KpfTDayCopy`, `KpfBackedExpireLeg`, `KpfTShardRowE`, `KpfBackedAnswerRow`, `KpfBackedAnswerWithdrawClose` and the other ends (what is owed below nothing) |
| E | The tool: a series listed, an option entered, liquidated, ended; then testnet | none |

About fourteen scripts more: the library's genesis is then of ninety copies (17.8e's last line: with the
scripts' final count).

**For the review on paper**: each numbered point against the scripts and models as they are (does anything
built contradict it; what does it not say that a script will need); the trace's order and the count that no
row is left out or traced twice (6); the futures row as a market's head against a row emptied by the last leg
(2) and against review T9's Q1 and Q3; a call by one price a market against review T3's L4 and 17.9 (what an
owner gains by the second price being its to choose; a caller's); the day's leaf as the last key of its day
(3, 4, 10) against a row put in for an ended day; a credit (10) against every end that reads what a position
owes, and against a called reserve; O9 as decided against the freeze it was found as, and whether "not taken
whole" leaves a loss unpaid; what an owner or a user gains by the day's price being written late, or never;
the premium's return (8); whether any of it can be left out of the first form with the goal's row still held.

**Step 0, as shown** (`research_options.rs`, twenty-one tests; `s469_model_rows.py`; no script).
`a_reserves_rows_ask_no_less_than_its_side_can_lose_and_no_more_than_its_legs`: on 200,000 random ledgers of one to
eight legs (five strikes, three days, so that legs meet in one series), at the upper and the lower rate, what
the rows ask is **never less than what side B loses at any price the move reaches** (the ends, every
strike between and a price either side), exactly that on 221,886 of 400,000, and never more than the legs asked
one by one; netting a series changes nothing of what is lost at any price. On 16,521 the rows ask less than leg
by leg, 5,073 of them less than the legs counted one by one near their day: legs of one series set each other
off exactly at every price and at their day, so **a row near its day is netted as any other**, and the rule of
N68 is the row's, not the leg's. `with_the_reserves_levels_by_rows_nobody_is_left_unpaid`: review T2's walks (an
owner that pays its reserve up, states at the edge and sets its book off; users that know the next price and
take; a hedge by the clock, a user's and the owner's own) with the levels by rows, 28,000 paths: no user and no
position unpaid. **What this does not show:** in those walks two legs seldom meet in one series (what the owner
took differs from the walk leg by leg in one set of twenty-eight), so they say that nothing breaks, and the
ledgers at random are what holds the rule. **A call by one price a market that shows it** (6) is in the same walks (the lower level is what the rows lose
at the worst price of the move, exactly; the upper stays along the line of nothing): no user and no position
unpaid on another 28,000 paths, and on 30,000 paths a variant of a user's hedge by the clock at ticks of 3.5,
4 and 4.5 %. **Found on the way, in the walk and not in the form** (`s472_model_owes.py`): the walk counted
what a position's coins did not pay at a leg's day as unpaid at once. A covered call whose call ended in the
money (the long had gained twice as much) was so "unpaid" (by 57,248 on the path looked at) on one or two paths of 30,000 with today's rule, and
four times as often with a call that comes later, which is how it was seen. The form says it is owed (16.18;
17.8g, C) and set against what the position is paid later: the walk now carries it so (coins below nothing; unpaid
where the position is gone), and every variant leaves nobody unpaid. One sentence of 17.4 changes with it: the
owner's own hedge by the clock, without the rule of N68, left users unpaid on 131 paths of 1,000 at ticks of
4 % because the walk dropped what its position owed; carried, users are unpaid on 0 and 2 paths (2 and 4 %) and
the owner's own positions on 949 and 699. N68 stands on the other count, which did not move: without it the
reserve is unpaid by its users on 950 paths of 1,000. Against today's call of a futures reserve, reckoned: today a price is moved the tolerance in the
reserve's favour and the lower rate is the maintenance rate less the tolerance, which for one market is the
reserve's equity at the price below the maintenance rate less twice the tolerance of the net; so the second
price is within **that** rate of the first (the position's lower rate less the tolerance), and a futures reserve
is called where it is today, to the rounding. An ended row in a call, and a credit through a day, are 17.8, 1's
(`a_held_leg_that_gained_at_its_day_leaves_only_where_the_position_stands_without_it`) and are not shown again by
rows.

**Review T16** (on paper; `docs/audit/REVIEW-T16-seventh-step.md`): not buildable as written; five high
findings, each where the first writing joined things built apart. Two of its answers take most of the first
writing away, and both are taken: **the rows of a market are not counted together at the reserve** in the first
form (the goal's netting is the position's, and is built; what it costs is the owner's coins), and **there is no
credit**: an ended leg is a leg, at its day's price.

| Finding | What | Decided |
|---|---|---|
| Z1 (high) | A credit was in no number of the reserve: the owner ends a user's option in the money, the row is empty, the equity is whole again, and the owner withdraws what the reserve owes | **No credit.** An ended leg stays a leg of its position and a unit of its row until it leaves as a leg does (10, below): the row carries what the reserve owes |
| Z2 (high) | The day's leaf needed an empty place: a full tree takes neither a price nor "none", for good; the owner keeps the tree full and writes "none" at the fallback's time; anyone writes leaves of days no row is of | **The day's leaf is put in with the first row of its market and day**, saying "not written"; `KpfResWriteExpiry` rewrites it; it leaves with the last row of its day |
| Z3 (high) | `KpfResCallPay` holds the four rows to four empty rows: a futures row with a count holds every claim | `KpfResCallPay` reads the sum of the gross; anyone takes a row of no unit out of a called reserve |
| Z4 (high) | From a day to its leaf a call counted an ended row at its entry: a whole reserve is called, a broken one is not | **The leaf decides**: not written, the row is counted as a row of a day to come, at the market's price; a price, at it; "none", at its entry |
| Z5 (high) | The trace's end reads no row and could not hold a count of futures rows; nothing opened the head's leaf; a futures row of no unit; what a market's first dated row is checked against | With no rows counted together the four futures rows are traced as today and the dated rows after them as the parked tree's (6, below) |
| Z6 | `KpfBackedOpenLeg` writes nothing into a futures row's ninth field; the four scripts of a leaving write the empty head and keep the field; nothing writes the empty row when the count falls | each said in 2, below |
| Z7, Z8 | A number below nothing in eleven scripts; a credit under a call | gone with the credit |
| Z9 | An entry that ends unapplied leaves what was added in the position, and whoever holds a signed entry sends it late: a written option's premium is the user's for nothing | **An entry of an option the user writes adds its premium exactly; the mark of the position says the amount and a key; `KpfBackedCancelLeg` pays that key** |
| Z10 | "Within the lower rate" made a call easier than today | gone: a call is as built, a row at a time |
| Z11 | "A row alone where side B holds is asked the rate on the gross only" let the owner in at a third of the gate | the gate is what the row is asked (6), with the leg |
| Z12 | O9 as decided: from the day to its end an ended leg's loss is counted nowhere, and an ended leg of one unit shelters a position | once the leaf is written an ended leg is counted and liquidated as any leg; the rule of O9 is of the time before the leaf only (10) |
| Z13 | A script cannot hold "a day more than T after now" | no row is listed for a day whose leaf is written; an entry's own rule holds the rest |
| Z14 | The order left scripts out | the table below |
| Z15 to Z17 | A note of several legs with paths is needed under a call anyway; `KpfResWriteExpiry` on a called reserve; a join with an ended leg | one source, two twins; a called reserve takes a day's price; a join carries legs as they are |

**The second writing of 17.8j** (what is built from; where it does not speak the first writing stands).

**1. The ledger's hash**: the sum of the gross of every row, the hash of the four futures rows, the root of the
dated rows' tree, the hash of the claims' numbers. As written.

**2. A market's futures row is its head.** Its ninth field counts the market's leaves in the tree (its dated
rows and its days' leaves). `KpfBackedOpenLeg` keeps the field. `KpfResApplyLeft`, `KpfResApplyLeftMany` and their twins write the
empty row only where the count is nothing, and else keep the head with no unit. `KpfResPutRowOption` gives an empty
place to a market that has none (a market that is one: review T9, Q1), with the scale and the limit it says,
and raises the count; `KpfResRemoveRowOption` lowers it and writes the empty row where it is nothing and the row has no
unit. The model: `entered`, `left_class`, `row_for`.

**3. The tree's leaves.** A dated row as written. **A day's leaf** (of 3, the last key of its market and
day) says: not written; a price; or "none".

**4. In and out.** `KpfResPutRowOption` (the owner; the reserve not called): the key well made; the leaf before; an empty
place; the head (2); **and the day's leaf of the row's market and day: put in "not written" where none stands
(a second empty place), shown and held "not written" where one does.** `KpfResRemoveRowOption`: a row of no unit and
nothing entered, by the owner, by anyone once its day's leaf is written, by anyone where the reserve is called;
the day's leaf by anyone where the leaf before it is not of its market and day.

**5. What an option leg is to the ledger**: as written.

**6. What a reserve is asked: a row at a time.** The rows of a market are not counted together (the last phase:
it is the owner's coins, and the form of a trace's row). A futures row is asked as today, to the sompi; no
script of a futures reserve's withdrawal or call changes but by the 33 bytes of the root.
- **A dated row of a day to come** is asked what it alone can lose by a move of the rate: where side B wrote, what the row's net is worth exercised at the worse end less the same now; where it holds, what
  it is worth now less the same at the worse end, and all it is worth now where the strike is between the
  ends. It adds what its net is worth exercised to side B's worth, and its gross at the market's
  price to the gross. In a call it is counted at the price moved the tolerance in the reserve's favour, as a
  futures row is (`counted_at`: for calls, up where side B holds; for puts, down), and at the lower
  rate. (A row alone gives no credit, so N68 has nothing to take back at the reserve.)
- **A dated row of an ended day** is counted by its day's leaf (Z4): not written, as a row of a day to come;
  a price, what its net is worth exercised there and nothing asked; "none", what its legs were entered at. **A
  withdrawal is wrong while a row of an ended day has a unit and its leaf is not written.**
- **The trace**: the four futures rows as today (40 bytes a row, `KpfResAnswerRow` as it is), then a row a dated
  row in the tree's order, 80 bytes: the leaf's place, the place of its market's price, today's three sums,
  what the dated rows are asked, the hash of the key the leaf names. The answer of the first dated row opens
  the head's leaf and holds the row's key to what it names; of a later one, to the hash the row before
  carries; the point after the last row is answered by the last hash being the key of nothing (after the four
  rows: by the head's leaf naming none). A place is within 0 to 62 (P3). A day's leaf and a row of no unit
  are traced and add nothing; they read no price (P1). The ends read the last row's sums as today and add what
  the dated rows are asked; `KpfStmtState` holds the length by the two counts.
- A list's entry is as today (56 bytes); the day's price is the leaf's and is in no list.

**7. The row's gate**: what the reserve holds, less what it owes, is at least what the row is asked with the leg
(6, at the leg's entry, at the upper rate, with the rate on its gross); or the row is asked no more with the
leg than without it.

**8. An option enters**: as written, and Z9: an entry of an option the user writes adds its premium exactly
(coins of the user's own are added apart, before); the marked position says the amount and the key it returns
to; `KpfBackedCancelLeg` pays it there before the keeper's fee.

**9. An option closes before its day**: as written. The ledger note of several legs with paths is one source and two
twins (a called reserve needs it: a call close writes one ledger note a position).

**10. The day.**
- **`KpfResWriteExpiry`**, anyone, a called reserve as well: `price` rewrites a leaf that says "not written", beside the
  committee's price note of the market and the day (17.8g, A's reader), with the lower of the price and the
  market's limit; `none` the same with no price note, shown an input that landed at or after the day and the
  fallback's time. Either writes the reserve's price note of the day (tag 23). `KpfTDayCopy`: left out of the first
  form (one leg of a reserve and day is answered a block).
- **An ended leg is a leg at its day's price.** No transaction of its own, no credit, no number below nothing.
  In every statement it is passed by a row whose price is the day's (or, by "none", its entry): it adds what
  it gained or lost there, its premium as before, and nothing to the two sums. The price's point of such a
  row is answered by the reserve's price note of the day, where a leg of a day to come is answered by a citation
  (`KpfTDayPrice`, the twin of `KpfStmtAnswerPrice`).
- **It closes as a futures leg does** (17.5's first rule): by its user's statement of a close (kind 8 names
  an ended option; one of a day to come it still does not): one that lost where the coins pay it, one that
  gained where the position stands without it, a held option's premium set against what it gained, a written
  option's premium its user's; with every leg; in a liquidation, named or with every leg; under a call. Its ledger note is a
  close's, and the row loses the leg when it is applied. Until then the row has its unit and the reserve is
  asked for it: a row of an ended day stands while a user holds a leg of it, and nobody else can take it out.
- **Before the leaf is written** (O9, Z12): a user's statement over an ended leg is wrong (it writes the price note
  and the leaf first: anyone can). A liquidation passes the leg by a row that adds its premium alone and names it by
  no liquidation, and the position is then not taken whole. That holds only until anyone writes the leaf.
- Shown in the model (17.8, 1: a gain at the day that stays where the position does not stand without it; the
  walk, where what the coins do not pay is owed).

**11. Under a call**: `KpfResCallClose` takes an option leg of a day to come at the call's price for its market, as
written; **an ended leg at its day's leaf's price, by the reserve's price note** (not written: the position is liquidated
once it is; "none": at its entry). No claim is paid while a row has a unit, so the legs of a day whose leaf is
not written hold the claims until the price or the fallback's time: said, and the fallback's time is a number
of the terms to be chosen with the rates.

**12. Without a price**: as written.

**Said as it is, for a user**: an option is not closed before its day by a statement. Its user hands the
position over (15; a leg of several is first made a position of its own by a split), or writes the same series
beside it, which holds both premiums and two of six legs to the day. "A leg that cancels another of its
series" (17.8, left out) is what would make that one statement.

**The order, as it is built**:

| | What | Scripts |
|---|---|---|
| 0 | The model (done but for: a row asked alone against what it can lose; an ended row by its leaf) | none |
| A1 | The books' hash with a root; the head's count kept and the empty row's rule (2); `KpfResCallPay` by the sum | every script that shows the rows; `KpfBackedOpenLeg`, `KpfResApplyLeft`, `KpfResApplyLeftMany` and twins, `KpfResCallPay`, `KpfResOpen` |
| A2 | The tree for dated rows and days' leaves: a row put in and out | `KpfResPutRowOption`, `KpfResRemoveRowOption` |
| A3 | The trace over dated rows; what a dated row is asked; the ends | `KpfResAnswerRowOption` (new), `KpfResAnswerWithdraw`, `KpfResAnswerCall`, `KpfStmtState`, `KpfResCallClose` (the list's length) |
| B | An option enters, and closes in a liquidation; the premium's return | `KpfBackedAnswerRow`, `KpfBackedOpenLegOption`, `KpfBackedCancelLeg`, `KpfResApplyLeftOption`, `KpfResVoidLeftOption`, `KpfResApplyLeftManyOption` and the twins |
| C | A call with option legs | `KpfResCallClose` |
| D | The day: the leaf written, the reserve's price note; an ended leg in a row, at a price's point, in a close, in a liquidation, under a call; an ended row in a trace | `KpfResWriteExpiry`, `KpfTDayPrice`, `KpfTShardRowE`, `KpfBackedAnswerRow`, `KpfBackedAnswerWithdrawClose`, `KpfResCallClose` |
| E | The tool, then testnet | none |

A review at the engine after A3, B and D. About twelve scripts more.

**What a row at a time costs, in the model** (`a_reserves_rows_asked_one_by_one_ask_no_less_than_counted_together`):
on the 200,000 ledgers of step 0, asked one by one a reserve is asked the same as with its rows counted together on
220,956 of 400,000, and 27 % more in all; never less. A ledger of ten calls written at 100 against ten futures
held, the price 100: 55 together, 110 one by one. A row alone gives no credit, so it is asked near its day what
it is asked far from it. For the last phase, with the rates: the rows of a market counted together (the first
writing's point 6, with review T16's Z5 and Z10).

**Review T16, second round** (the same report, "Second round"). Both answers taken whole hold: a row asked
alone is never asked less than it alone can lose, in its three cases, and the trace leaves no dated row out,
traces none twice and starts nowhere but at the head; with no credit the row carries what is owed and no withdrawal
is wrong for good. **Steps A1 to A3 and B are buildable with the sentences below; step D is written again as a
list to build from, and read, before it is built.**

| Finding | What | Decided |
|---|---|---|
| ZZ1 (high; D) | Nobody makes a leg that lost at its day leave: the loss is counted and its coins held, so the reserve is never unpaid, but a final loss makes no position due and its user gains nothing by leaving. The holder of the other side is paid when the loser chooses (which may be the owner's own position); a premium of an option that ended worthless is paid only if its user chooses; a unit left in every series fills the tree | **From the leaf's writing, anyone's step names an ended leg whose gain less its premium is not above nothing, whatever the position's standing**: it leaves alone, the coins pay, what they do not pay is owed (16.18), the fee the keeper's least |
| ZZ2 (D) | Which of its three forms an ended leg's row takes was its stater's to say, and no row's script sees the leaf: `KpfStmtAnswerPrice` answers the price now right for an ended leg | An ended leg's row says "a price" or "none", held by the reserve's note at the price's point; `KpfStmtAnswerPrice` answers no ended leg; a step's row of the premium alone is answered wrong by showing the note, both bonds returned |
| ZZ3 (D) | One price a group makes a long beside a call written on it wrong from the day on | An ended leg's row is of no group and carries the open group's two prices on |
| ZZ4 (D) | A leaving's end computes no premium; "none" did not say whose premium | A leaving that names an ended option pays its premium as a step does (a holder's set against what it gained, then from the coins; a writer's is its own). By "none" every premium is its user's |
| ZZ5 (A2) | Nothing said how `KpfResPutRowOption` knows whether the day's leaf stands | None stands where neither the leaf before the new row nor the key it names is of the row's market and day; else the leaf is shown by its path. `KpfResRemoveRowOption` by anyone once the leaf is written is shown the leaf by a second path |
| ZZ6 (A3) | The futures answers derive the list's count from the statement's length; the points and the layout were not said; a futures head of no unit still reads a price | A withdrawal and a call say: the amount, the two counts, the list, the four rows, **a third count and the dated rows**. `KpfResAnswerRow`, `KpfResAnswerWithdraw`, `KpfResAnswerCall` and `KpfResAnswerPrice` read the counts as written. The points: 0 the end, 1 to 4 the futures rows, the prices as today, **100 and k the dated row k**, one beyond the last. A row whose gross is nothing reads no price, a futures head among them |
| ZZ7 (B) | The mark is read by six scripts | `KpfBackedAnswerOpenLeg`, `KpfResCallVoidOpenLeg`, `KpfResVoidWithdrawByOpenLeg`, `KpfStmtAnswerPrice`, `KpfBackedOpenLeg` and `KpfBackedCancelLeg`, in B. A premium below what an output holds stays in the position, and is said |
| ZZ8 (D) | A call's step over ended legs needs a note of each day; an owing position cannot state the leaving of an ended leg that gained | With D's list: a call's step is shown two days' notes at the most, and a position with ended legs of more days has them leave first; a leaving that names an ended leg is taken from a position that owes, what it gained set against that |
| ZZ9 | Before the leaf under a silent committee a loss is counted nowhere until "none"; an ended row at a price is asked nothing while its legs have not paid; `KpfResPutRowOption` with three paths | said; measured with A2 |

**A1 as it is built** (the engine; the whole workspace 777 tests, none failed; `s477` to `s482`, the scripts' part
run after `s463`: `s478_a1_root_sil.py`, `s480_a1_marknote_c.py`). The ledger's hash is of the sum of the gross, the
hash of the four rows, the root, the hash of the claims' numbers; a reserve is opened with the root of a tree of
the head leaf alone (`cc9fc119...2d50`, `Reserve::root_opened`, a constant of `KpfResOpen`). What a script is
shown beside the rows is 69 bytes (the sum, the claims' three numbers, the root's push); `KpfResApplyMarkCalled`, which
opens the ledger with no row, 101. `KpfBackedOpenLeg` keeps a futures row's ninth field; `KpfResApplyLeft`, `KpfResApplyLeftMany` and
their twins write the empty row only where it is nothing; `KpfResCallPay` reads the sum of the gross and no row
(106 bytes less). Measured: an entry stated 5,833 bytes (5,778); a ledger note of one leg applied 3,686 (3,622); a
claim paid 4,438 (4,511). The earlier reviews' tests that wrote the 36 bytes by hand say the 69; review T9's
K1, which held that an entry writes nothing over the ninth field and that a row emptied with a number there is
stuck, holds the opposite now: the field is kept, the head stands with no unit while it is not nothing, takes
its market's leg again, and the market has no second row beside it. No root other than the opened one exists
yet: nothing writes a leaf (A2).

**A2 as it is built** (the engine; the whole workspace 780 tests, none failed; `s484` to `s488`; the two scripts are written whole by `s485_a2_scripts.py`, the
tree's own functions being the parked `KpfTRows`'s that review T10 read; the library has 78 scripts).
- **The model**: `ledger.rs` (`OF_DAY`, `DaySaid`, `Key::day_of`, `Ledger::listed`, `unlisted`, `count_of`,
  `namer`) and `reserve.rs` (`Reserve::row_in`, `remove_row_option`, `RowOutBy`). A day's leaf says "not written" with its
  three numbers nothing; a price where a row has what was entered; "none" by 1 where a row has its net.
  `tests/thin_rows.rs`: a row listed with its day's leaf and every refusal by hand; 6,000 rows listed and taken
  out at random over six markets, after each of which the list is in order from the head, a day's leaves stand
  next to one another with the day's leaf last, every row has its day's leaf at its scale and limit, a
  market's futures row counts its leaves and stands exactly while it counts any, and the root is the reserve's.
- **`KpfResPutRowOption.put`** (6,577 bytes): the owner signs; the reserve not called; the key (calls or puts, a day, a
  strike within the limit) of a market that is one; the market's futures row of that scale and limit among the
  four, or an empty place where none of the four is the market's; the leaf before, below the key, naming a key
  above it or none; **no leaf of the market and day stands where neither the leaf before nor the key it names
  is of them (the first 42 bytes of a key): then the day's leaf is put in after the row, at a second empty
  place; else the day's leaf is shown by its path in the ledger as they are, and says "not written"**; the head
  counts one more, or two.
- **`KpfResRemoveRowOption.out`** (3,131 bytes): a dated row of no unit and nothing entered, by its owner's signature, by
  its day's leaf shown written, or of a called reserve; a day's leaf by anyone, where the leaf that names it is
  not of its market and day; the head counts one less, and is the empty row where it counts none and has no
  unit.
- **At the engine** (`thin_withdraw.rs`, `a_dated_row_is_listed_and_taken_out_at_the_engine`, ten transactions): a
  call listed (the head takes an empty place, the leaf with it), a put of its day (no second leaf), a call of
  another day; each taken out, a day's leaf last, the head with the last leaf: the reserve as it was opened. A
  row is listed by no other key than the owner's; an output with another count, the root of before, another
  scale in the head or a unit in it is refused; a row leaves by anyone of a called reserve and of a written day,
  and no row is listed for a written day. **Measured: a row listed is 9,190 bytes** (three paths: for the last
  phase; it is an owner's listing, not a user's path), **a leaf taken out 5,768.**
- Not built here: nothing reads a dated row yet (A3: the trace; B: an entry), and nothing writes a day's leaf
  (D). A row is listed for a day that has passed if its leaf is not written (review T16, Z13: an entry's own
  rule refuses the leg).

**A3 as it is built** (the engine; the whole workspace 783 tests, none failed; `s490` to `s496`; the scripts' part
is `s493_a3_scripts.py`, run after `s485`; the library has 79 scripts).
- **What is said.** A withdrawal and a call of a reserve whose tree has the head's leaf alone say what they said, to the
  byte. Where it has other leaves, after the four rows come **one byte (0x44), a count, and a row of 80 bytes a
  leaf, in the tree's order, the head's leaf first**: the leaf's place, the place of its market's price, today's
  three sums, what the dated rows are asked, the hash of the key the leaf names. Such a statement is of an odd
  length beyond the 184 bytes, one without of an even one, so the two forms are never one another's; with dated
  rows the list's count is read as it is written, and `KpfStmtState` holds the length to the two counts
  (sixty-four rows at the most). The head's leaf is a row so that every dated point is answered with one leaf
  shown (decided while building: with the head carried by the fourth row, the first dated point needed two).
- **The points**: 100 and k, the dated row k. The first is right where the head's leaf, shown at its place, has
  the fourth row's sums, nothing asked, and the key the head names. A later one is shown the leaf whose key the
  row before carries. One beyond the last is right where the last hash is the key of nothing; **a trace that
  says no dated row is right at the point 101 where the head's leaf, shown, names none.** A hash that is no
  leaf's key has no answer at the row after it: the row that wrote it is the wrong one.
- **What a dated row adds** (`Reserve::dated_adds`; `KpfResAnswerRowOption`, 5,745 bytes): with no unit, nothing (a day's
  leaf among them; the place of its price is read by nothing). With a unit, of a day to come: what its net is
  worth exercised to side B's worth, its gross at the price to the gross's, and what it is asked
  alone, as the second writing's 6 says; a call's price moved the tolerance in the reserve's favour (up where side
  B holds calls or wrote puts), at the lower rate. A withdrawal is wrong over a row of an ended day that
  has a unit; **a call's row of one has no answer here** (`KpfTShardRowE`, D).
- **The ends** (`KpfResAnswerWithdraw`, `KpfResAnswerCall`) read the last row's sums, a dated row's where the trace has any,
  and add what the dated rows are asked. `KpfResAnswerRow` and `KpfResAnswerPrice` read the list's count the same way.
- **A market's futures row of no unit adds nothing and reads no price** (review T16, ZZ6): in `KpfResAnswerRow`, in
  the model's judgement of a row, and in the trace the model makes (such a market is in no list). Two earlier
  tests held the opposite and say the rule as it is: the text of what `KpfResAnswerRow.answer` requires, and the
  reviewer's own writing of a row's answer in the withdrawals at random (a row of no unit and of no scale was wrong at
  its point; it is right, and the withdrawal is no longer wrong for it).
- **A reserve says the sum of the gross of its dated rows** (`dgross`): the ledger's hash is of the sum over every
  row. Nothing writes it yet (B).

| Script | Before | Now |
|---|---|---|
| `KpfStmtState` | 1,761 | 1,886 |
| `KpfResAnswerRow` | 2,114 | 2,169 |
| `KpfResAnswerPrice` | 2,326 | 2,360 |
| `KpfResAnswerWithdraw`, `KpfResAnswerCall` | 1,748, 1,854 | 1,858, 1,963 |

**Shown.** In the model (`thin_rows.rs`): a dated row alone is asked exactly what it can lose at the worst price
of the move on 200,000 rows (72,269 of them nothing); on 600 traces of reserves with dated rows, a withdrawal's and a
call's, every point is right (5,332), what is said reads back, the sums of the last row are the sums over every
row, and each number of a dated row moved, a row left out, a row said twice and a trace that says none are
wrong at their own point (5,685). **At the engine** (`thin_withdraw.rs`,
`a_dated_row_of_a_trace_is_answered_at_the_engine`): a reserve of a futures row, calls written at 10.3, puts held
at 10.2 and a row of no unit; a withdrawal and a call stated with their dated rows; the four rows by `KpfResAnswerRow`
and the seven dated points by `KpfResAnswerRowOption` each answered right and wrong by nobody; nine statements with one
thing changed each answered wrong at its point, the reserve again, and right by nobody; and **the end counts what
the dated rows are asked**: the most a withdrawal takes is 66.5 KAS where the four rows alone allow 85.5, and a withdrawal of
the 85.5 is answered wrong at its end. **Measured: a dated row answered is 8,635 bytes.**

**Not done in A:** a price's point (`KpfResAnswerPrice`) of a statement with dated rows, and a call's end with them
(`KpfResAnswerCall`), are changed and not tested at the engine by me: for the review. Nothing reads `KpfResCallClose`'s
list differently (the call's object is the list, as it was).

**Review T17** (the engine; `docs/audit/REVIEW-T17-dated-rows.md`, `tests/auditT17_dated_rows.rs`, fourteen tests).
The tree's two scripts hold: on books at random, 2,800 transactions of `KpfResPutRowOption` (431 taken, 2,369 with one
thing changed refused) and 3,000 of `KpfResRemoveRowOption` (338 and 2,662); every one taken wrote the model's reserve, no
list was cut, no leaf orphaned, no count made to disagree with the tree. The trace's own script holds: 826
points of traces of reserves of one to sixty-three leaves, 322 traces said otherwise wrong at their point, no
wrong trace right at every point, no statement of a length both forms take. **The trace did not hold, by a
script that was not meant to answer it.**

| Finding | What | Closed by (`s499_t17_fixes.py`) |
|---|---|---|
| V1 (high) | `KpfResAnswerPrice` answers every point beyond the list's last price "of nothing: right, with nothing cited". Before A3 no point above 8 meant anything; the points from 101 are the dated rows', and each was such a point. A wrong dated row was so answered right at its own point, with no leaf shown, by whoever landed first: in the test's reserve a withdrawal of 78 KAS stood where the dated rows allow 66.5. My engine test had every dated point answered by the dated rows' script alone | **`KpfResAnswerPrice` answers no point above 100. `KpfResAnswerRowOption` answers a point beyond the one after its last row right, with nothing shown**, so that no point is one nobody answers. Which script answers which point: 0, the ends; 1 to 4, `KpfResAnswerRow`; 5 to 100, `KpfResAnswerPrice` (beyond the list: of nothing); from 101, `KpfResAnswerRowOption` |
| V2 (low) | A call counted a dated row at the price moved up where side B holds calls, wrote puts, or has puts and no net unit. Where the row's worth does not rise with the price the move only raises the gross's worth: against the reserve, by the rate on the gross of twice the tolerance of the row's gross worth | Closed for a row of no net unit: down, as a futures row of none. **Stands for held calls and written puts out of the money beyond the move** (4,755 of 6,649 and 2,007 of 6,781 at random): for the last phase, with the rates (the price that leaves the reserve better of the two, computed) |
| V3 (medium; the model) | `Reserve::claim_paid_at` and `end_call` still asked four empty rows where `KpfResCallPay` reads the sum of the gross: the builders refused what the script takes | the model reads the sum |
| V4 (low; the model) | The model's call named the market of a futures row of no unit, which the trace does not: another object than the one on chain. The builders that take a withdrawal stated the four rows' trace whatever the tree | The model's call names the markets of rows that have a unit. A builder that makes a trace from a withdrawal refuses a reserve whose tree has leaves (its trace is made over its books). **Left for step C**: with units in dated rows the call's list is the trace's, and the model's call is made of four rows |

The review's four tests of its findings hold the closed rule (V2's in its two parts), and its copy of the
favour's direction was changed with the rule. The whole workspace: 797 tests (796 passed in the one run of all; the one that failed, review T5's helper that sent every point above 4 to the prices' script, sends the points from 101 to the dated rows' script and passes in its file: a right statement of a reserve with no leaf is so answered right at the points 101, 2^62 and the largest number). `KpfResAnswerPrice` is 2,367
bytes (2,360), `KpfResAnswerRowOption` 5,747 (5,745). Read and not run by the review, and for step D: a written day's
leaf is taken out with the last row of its day and the day listed again "not written"; a call over an ended
row with a unit has no answer until `KpfTShardRowE`. Not reached: sequences of listings with entries and
leavings; `KpfResCallClose` under a call with heads of no unit; `KpfResVoidWithdrawByNote` and `KpfResVoidWithdrawByOpenLeg` over a statement
with dated rows.

**Step B, the list it is built from** (read off the scripts as they are, after review T17; three commits, a
review at the engine after the third).

*B1: an option enters.*
- **The model.** `Reserve::book_of` takes an option leg (ways 3 to 6): its row's key is its market, its day, calls
  or puts, its strike; side B's units are the size where the user wrote it (ways 4 and 6) and the
  size below nothing where the user holds it; the gross the size; what it was entered at is what it is worth
  exercised at its entry, by side B's units, added to the row's number and to the reserve's one number.
  `Reserve::entered_d(books, leg, t0)`: the row is in the tree (no entry puts one in); the leg's scale and limit
  are the row's; the row's gate (the second writing's 7: what the row is asked with the leg, `dated_adds` at the
  leg's entry, at the upper rate, and the rate on its gross; or no more than without it); the root, the sum of
  the gross (`dgross`), the reserve's time as a futures entry writes it. `c_marked` and `c_check` take the leg.
- **`KpfBackedAnswerRow`**: the leg an entry says may be an option: its first number of 32 bytes is the statement's time;
  its day is more than T after it (T: the head's); its strike and its premium a unit are above nothing and
  within the limit. (Today: wrong before anything.) Its row is an option leg's that stays.
- **`KpfBackedOpenLegOption.state`**, written from `KpfBackedOpenLeg`: where the twin holds `lg.slice(34, 66)` to the time and
  three numbers of nothing and the way to 1 or 2, this holds the time, a day above it, a strike and a premium
  within the limit, and a way of 3 to 6; where the twin reads one of four rows, this is shown the leaf of the
  key by its path against the root in the 69 bytes, rewrites its net, gross and what was entered, and writes
  the new root and the sum; the gate by the row's own arithmetic (`KpfResAnswerRowOption`'s, at the leg's entry). The
  four rows are shown and not changed. Everything else as the twin: the two signatures, the reserve's time, the
  statement on the position marked.
- **At the engine**: a call held and a call written entered (the position's end right by `KpfBackedAnswerOpenLeg`, the rows
  by `KpfBackedAnswerRow`), each refusal by hand; the trace of a withdrawal over the row the leg is in.

*B2: the premium's return* (review T16, Z9 and ZZ7).
- An entry of an option the user writes adds its premium exactly (`add` is the premium a unit by the units,
  held by `KpfBackedOpenLegOption`); of any other leg, what its user likes, as today.
- **The mark says the amount: where it is `i9(1)` today it is `i9(1 + amount)`**, the amount nothing for every
  entry but a written option's. The marked position stays 180 bytes. **No key is said**: what returns, returns
  to the position's second key, which is its reserve's holder's (`KpfBackedOpenLeg` holds the two equal).
- `KpfBackedCancelLeg.cancel` pays the amount to that key in an output, before the keeper's fee, where it is a note's
  least or more; below that it stays in the position, and is said. The five scripts that hold the mark to
  `i9(1)` (`KpfBackedAnswerOpenLeg`, `KpfResCallVoidOpenLeg`, `KpfResVoidWithdrawByOpenLeg`, `KpfStmtAnswerPrice`, `KpfBackedOpenLeg`) are shown the number
  and hold it above nothing.

*B3: an option closes before its day* (a liquidation; the notes).
- `Reserve::left_class` and its kin take a ledger note whose legs have a day: each out of its row by its path, the root
  as the legs before left it.
- `KpfResApplyLeftOption` (one leg with a day; a reserve not called), `KpfResApplyLeftOptionCalled` (called), `KpfResVoidLeftOption` (an entry that
  ended: `KpfBackedCancelLeg`'s note), and one source for a ledger note of two to six legs of which some have a day
  (`KpfResApplyLeftManyOption`, `KpfResApplyLeftManyOptionCalled`): a futures leg by its place among the four, a dated leg by its leaf and
  path.
- At the engine: a held call liquidated out with its position's other legs; the reserve paid the premium as coins;
  the row and the reserve's number as before the entry.

**Not in B**: a call close over option legs and the call's list with units in dated rows (C; review T17, V4);
everything of the day (D).

**B1 as it is built: an option enters** (the engine; `s505` to `s508`; `KpfBackedOpenLegOption` is written from `KpfBackedOpenLeg` by
`s506_b1_enter_sd.py`, run after `s478`; `KpfBackedAnswerRow`'s part is in `s505`, run after `s499`; the library has 80
scripts). 798 tests: 796 passed in the one run of all, and the two that failed hold the rule as it is and pass in
their files (below).
- **The model**: `Reserve::book_of_option` (the row's key, side B's units, what the leg is worth
  exercised at its entry), `dated_gate`, `entered_d`; `c_marked` takes an option leg; `leg_entered` keeps an
  option's day, strike and premium; `c_enter` states no entry of an option within T of its day (the script that
  states takes any day after the time: the row is what is answered wrong).
- **`KpfBackedAnswerRow`** (7,778 bytes; 7,520): the last row of an entry is an option leg's that stays where the leg's
  time is the statement's and its day is more than T after it; else wrong, as it was for every option.
- **`KpfBackedOpenLegOption.state`** (4,271 bytes; the twin 3,039): as the list says. **Found while building: a call of a
  function takes a place of a script's stack for good**, and `KpfBackedOpenLeg` stands at the 244 an entry has: the
  twin's block reads its numbers and writes its pushes in place, names a number once and writes over it, and
  computes the gate in a loop of two (with the leg, without it) where a function called twice did not fit. The
  row among the four that the statement says is read by nothing.
- **At the engine** (`thin_withdraw.rs`, `an_option_enters_a_reserve_backed_position_and_its_row_in_the_reserves_tree`): two
  series listed; a call held at 11 enters a position of 20 KAS: the row has ten units written by side B and nothing entered, the reserve its root, the sum of the gross and its time, the four rows as they were;
  seven other reserves after are refused (the root or the sum as before, the units the other way, a unit less,
  something entered, the reserve's number moved, its time as before); the entry's end and the row of the leg are
  answered right and wrong by nobody; applied, the position has the leg with its day, its strike and its
  premium. A call written at 9 with the price at 10: the row and the reserve's one number take the 10 KAS it is
  worth exercised at its entry. Refused: a series that is not listed, another scale than the row's, a called
  reserve, an option within T of its day; **the row's gate**: a reserve that holds 1 KAS takes no hundred calls
  held at 9.9, by the model and at the engine, and one that holds 100 does.
- **Measured**: an option's entry stated 7,400 bytes (a futures leg's 5,833: the leaf and its path, and the
  script 1,232 more); its end answered 3,864; its row answered 9,447; applied 2,513.
- **Two earlier tests say the rule as it is.** Review T15's rows of an entry held every option that an entry
  says wrong: an option of the statement's time is right there now, on 900 entries at random beside option legs,
  and one of another time is wrong whatever its row sums. A list of the scripts that read a reserve's time has
  `KpfBackedOpenLegOption`.
- **Not in B1**: the premium of a written option is added with the entry and does not return where the entry
  ends unapplied (B2); no ledger note takes an option leg out of its row (B3): until then an option that entered leaves
  the ledger by nothing.

**B2 as it is built: the premium's return** (the engine; `s511_b2_premium_back.py`, its scripts' part run after
`s506` and `s499`; 799 tests: 798 passed in the one run of all, and the one that failed was a size's "before"
that the helper for sizes had written over, put back). **The mark does not change** (the list had it say the
amount): `KpfBackedCancelLeg` is shown the leg that did not enter, and computes the premium from it. So the five scripts
that hold the mark are as they were, and two change.
- `KpfBackedOpenLegOption` (4,346 bytes; 4,271): an entry of an option the user writes (its way 4 or 6) adds its premium
  exactly, the premium a unit by the units.
- `KpfBackedCancelLeg.cancel` (974 bytes; 719; an argument more, the output that pays): where the leg is an option the
  user wrote, its premium (as far as the coins go above a note's least) is paid to the position's second key,
  which is its reserve's holder's, before the keeper's fee; less than a note's least stays in the position.
- The model: `Marked::premium_added`, `undone_back`; `c_enter` states no entry of a written option that adds
  another amount.
- At the engine (`thin_withdraw.rs`, `a_written_options_premium_returns_to_the_owner_where_its_entry_is_undone`): a
  call written for 20 KAS: an entry adding a sompi more or less is stated by nobody and refused by the script;
  undone, the 20 KAS are the owner's and the position has its 40 less the fee; paid to the user's key, refused; a
  premium of 0.1 KAS stays in the position; a held option's entry returns nothing. An entry undone with its
  premium returned is 2,340 bytes.
- **Said as it is**: whose coins pay the premium is the two signers'; the script holds the amount. An entry that
  adds a written option's premium from its user's own coins returns them to the owner where it is undone.

**B3, the first part, as it is built: a ledger note of one option leg** (the engine; `s514_b3_left_d.py`: `KpfResApplyLeftOption` is
written from `KpfResApplyLeft`, run after `s478`; the library has 81 scripts; 800 tests: 794 passed in the one run of
all, and the six that failed were one thing, below).
- **`KpfResApplyLeftOption.apply`** (2,726 bytes; the twin 1,705): a ledger note that one option leg left (a position's own, tag
  6), or that it did not enter (tag 8), applied to a reserve that is not called: the leaf of the leg's key by its
  path; the row loses side B's units of the leg, the size, and what the leg was worth exercised at
  its entry; so does the reserve's one number; the root and the sum of the gross. What is asked is as the twin
  has it: what the position paid, which the note holds, is the reserve's coins (a premium among it: it is in no
  row's number); what is asked above nothing is paid as far as the reserve holds, the rest an IOU.
- **The model**: `Reserve::left_d` (the option legs of a note out of their rows; the futures legs and what is
  asked by `left_holding`; a note of option legs alone by the same lines).
- **At the engine** (`thin_withdraw.rs`, `a_note_of_an_option_leg_takes_it_out_of_its_row`): a held call that
  entered leaves by a ledger note that holds its premium of 5 KAS: the reserve holds 5 more, and the row, the root, the
  sum and the reserve's number are as before the entry; six other reserves after are refused. A ledger note that asks 3
  KAS pays its user. The ledger note that the leg did not enter (the entry undone by `KpfBackedCancelLeg`) takes it out and
  pays nothing. A written call in the money leaves, and the row and the reserve's number lose the 10 KAS that
  were entered. Applied by nothing: a leg of a series that is not listed, of more units than its row has (at
  the engine as well), a futures leg, two legs, a called reserve. **An option's whole way through the ledger is
  so run at the engine: listed, entered, left; or entered, undone, taken out.**
- **Measured**: a ledger note of an option leg applied is 5,046 bytes (a futures leg's 3,686).
- **A library's genesis**: with 81 scripts a copy holds 14 KAS in the test of the fee pool where 13 did for 80
  (the genesis is one transaction, and an output weighs more the less it holds: 17.8e's last line). About 1,150
  KAS to make a library of this size, held by the copies.
- **Not built (the rest of B3)**: a ledger note of several legs of which some have a day (a position of a futures leg
  and an option that is taken whole in a liquidation writes one), and the twins for a called reserve: until then such a
  note is applied by nothing.

**B3, the second part, as it is built: a ledger note of several legs** (the engine; `s517_b3_left_all_d.py`: `KpfResApplyLeftManyOption`
is written from `KpfResApplyLeftMany`, run after `s478`; the library has 82 scripts; 801 tests: 756 passed in the one run
of all, and the 45 that failed were one thing, the library of one test file, below, and pass in their file).
- **`KpfResApplyLeftManyOption.apply`** (**11,887 bytes**; the twin 4,476): for each of two to six legs, a futures leg out of
  its row among the four as in the twin, an option leg out of the leaf of its key by its path against the root
  as the legs before it left it. Each leg has a slot of its leaf, its place and its path (read for an option
  leg only).
- **At the engine** (`thin_withdraw.rs`, `a_note_of_several_legs_takes_the_option_legs_out_of_their_rows`): the ledger note
  of a long and a held call, taken whole: the futures leg leaves its row (the head stands, counting its two
  leaves) and the call its leaf; three other reserves after refused. A ledger note of two calls of one series: the row
  is empty again; **the second leg shown the row as it was before the first left is refused**. A called reserve
  takes none.
- **Measured: a ledger note of a futures leg and an option leg applied is 14,682 bytes.** The script unrolls six legs,
  each with the tree's six hashes twice. It is on no common path (a position that holds an option and is taken
  whole in a liquidation), and it is the heaviest transaction of the form. **For the last phase**: a script of three
  legs from the same source (reckoned: about 6 kB of script, a transaction of about 8.5); or a ledger note a leg where
  a position holds an option (what `KpfBackedAnswerWithdrawClose` writes changes: review T16, Z15). Whether a block takes 14.7 kB
  is for the testnet (E).
- **A library's genesis.** Review T1's tests make a library of two copies a script: at 13 KAS a copy the genesis
  of 82 scripts weighs 504,472 against a block's 500,000; 15 KAS a copy now (2,460 KAS in the copies of such a
  library; 1,230 with one copy). 17.8e's last line stands, with these numbers.
- **Not built**: the twins for a called reserve (`KpfResApplyLeftOptionCalled`, `KpfResApplyLeftManyOptionCalled`): with the call close for option
  legs, step C. A ledger note of an option leg that is in no row is spent by nothing (`KpfResVoidLeft` reads futures
  rows): no script writes such a note; said.

**Review T18** (the engine; `docs/audit/REVIEW-T18-option-entry.md`, `tests/auditT18_option_entry.rs`, nineteen
tests after its second round). The three scripts B built are the model on everything tried: 600 entries at random
(296 taken, 304 refused by the gate; 592 other reserves after refused), the gate to the sompi for nine legs and
five reserves, 400 notes of one to six legs (774 other reserves after refused), a series' whole life with two users
(listed, one holds and one writes, two notes, taken out: the reserve exactly as opened). **What it found is around
them**, twice in a script B did not touch.

| Finding | What | Closed by (`s520_t18_fixes.py`), or where it stands |
|---|---|---|
| U1 (high) | `KpfResVoidLeft` took an option leg for "no leg of these books": every note with an option leg was spent by anyone, the user paid nothing and the leg left in its row for good; and a futures leg beside one was "short" by the option's units | **`KpfResVoidLeft` judges no option leg**, and counts the units of futures legs alone against a futures row; the model's `gone_at` the same. Second round: 65 namings of the legs of 37 notes are the model's verdict at the engine; a note with an option leg is voided by nothing but a futures leg of it that really is in no row |
| U2 (high) | The output that returns a premium was at a place its builder said: two entries undone in one transaction (a library of two copies) returned 20 KAS of 40, the rest the builder's | **The place is computed from the script's own input** (`outputs.length - 1 - 4 * j`), as every script of positions and reserves pays a key; no argument. Second round: two entries return 50 of 50; beside a withdrawal's settlement and beside a note that pays the same key, each has its own output |
| U3 (high as the library stood) | An option entered with a day a block after the statement's time; from its day on its position states nothing and its reserve is traced by no withdrawal and no call; under a call its position is liquidated by nothing and its note applied by nothing | **`KpfBackedOpenLegOption` holds the day to more than T after the time** (the row held it; the script that states did not): the days from the time to T after it are refused, at the engine. **The rest stands until steps C and D**: an option that entered has no way out at its day and under a call. Nothing of this is deployed, and no option is entered on a chain before D |
| U4 (low) | The gate is of a row against all the reserve holds: a reserve of 100 KAS takes eight rows asked 799 together | the paper's L4 (17.8c), with the rates |
| U5 (low) | The model's marked position took a written option adding another amount than its premium | the model holds it |
| W1 (medium; second round; older than B) | **The two families of scripts count the places of what they pay differently**: positions and reserves four an input, positions two. A position at input 1 and a position's claim at input 2 name one output: one payment of 3,001.2 KAS to an owner served a settled claim and an undone entry's premium of 20 | **Open, and the owner of the design's to decide**: the positions' scripts out of the library (they are the form before positions; the library is then some thirty scripts smaller), or their places moved to four an input. Not specific to `KpfBackedCancelLeg`: any script of the one family that pays a key, beside one of the other |
| W2 (medium; second round) | With U1 closed, a note of an option leg that is in no row is spent by nothing, and ends every withdrawal of its reserve (`KpfResVoidWithdrawByNote`). No script writes such a note; a wrong statement nobody disputed writes any | `KpfResVoidLeftOption` (the leaf before the key shown: no leaf of the key), with the notes' twins of step C |

The whole workspace after the fixes: 820 tests, none failed (one run of all). Measured after them: an option's entry stated 7,495
bytes, undone with its premium returned 2,329; `KpfResVoidLeft` 2,244 bytes (2,110), `KpfBackedOpenLegOption` 4,366,
`KpfBackedCancelLeg` 964.

**What the two reviews of this step say of how it is built** (T17's V1 and T18's U1 are one mistake twice): a
thing was given a meaning (a point from 101; a leg's way from 3) that scripts already standing read as "nothing"
or "no leg", and took. **Before C and D: every script that reads a leg's way, a point's number, a row's kind or
a statement's length is listed and read first**, and what each does with the new thing is said in the list the
step is built from.

**What reads a leg's way, a day, a point and a place** (read off the 85 sources before C and D, a script at a
time; the lines are as of the commit that closed review T18).

*A leg's way* (bytes 94 to 102 of a leg), among the scripts of positions and reserves. **None takes a way of 3 to 6 as
a futures leg or as "no leg" any more**; each refuses it or knows it.

| Knows an option leg | Refuses it (a `require`, or the answer says wrong) | Reads no leg's way |
|---|---|---|
| `KpfBackedAnswerRow`, `KpfBackedOpenLegOption`, `KpfBackedCancelLeg` (a written one's premium), `KpfResApplyLeftOption`, `KpfResApplyLeftManyOption` | `KpfBackedOpenLeg`, `KpfResApplyLeft`, `KpfResApplyLeftMany`, `KpfResApplyLeftCalled`, `KpfResApplyLeftManyCalled`, `KpfResVoidLeft` (as the leg named), `KpfResApplyMark`, `KpfResApplyMarkCalled`, `KpfResVoidWithdrawByNote` (a mark's ledger note), `KpfResCallClose`, `KpfBackedAnswerTokenOut`, `KpfBackedDepositToken`, `KpfBackedPayVaultNote` | the ends (`KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerOpenLeg`, `KpfBackedAnswerSplit`, `KpfBackedAnswerMark`: by the trace's rows), `KpfStmtAnswerPrice` (the leg's market), `KpfBackedMerge`, `KpfBackedHandOver`, `KpfResVoidWithdrawByOpenLeg` and a close's ledger note in `KpfResVoidWithdrawByNote` (a chain's hash), the reserve's own scripts |

**Where a refusal is a dead end** (review T18's U3, by the line):
1. `KpfResCallClose` refuses the way: a position with an option leg is liquidated by nothing under a call.
2. A ledger note of an option leg to a called reserve is applied by nothing: `KpfResApplyLeftCalled` and `KpfResApplyLeftManyCalled` refuse the
   way, `KpfResApplyLeftOption` and `KpfResApplyLeftManyOption` a called reserve; and `KpfResCallVoidOpenLeg` ends an option's entry at a call, whose
   note (tag 8) is such a note.
3. So `KpfResCallPay`, which pays no claim while the sum of the gross is not nothing, pays none of a called reserve
   that has an option leg.
4. `KpfResAnswerRowOption` has no verdict for a call's row of an ended day with a unit: its point lapses at the caller's
   cost, and a reserve with such a row is not called.
5. `KpfBackedAnswerRow` says every row of an ended option wrong: its position states nothing, not even a liquidation of it.
   Nothing writes a day's leaf.

1 to 3 are step C; 4 and 5 are step D.

*A day*: compared with a statement's time by `KpfBackedAnswerRow` (an ended leg wrong; an entering leg's day more than T
after; within T no credit), `KpfBackedOpenLegOption` (more than T after), `KpfResAnswerRowOption` (ended, with a unit: a withdrawal wrong,
a call no verdict). A list's entry of a day is refused by every reader of a list (`KpfResCallClose`, `KpfResAnswerRow`,
`KpfResAnswerRowOption`, `KpfResAnswerPrice`): no price of a day is in any list, as the second writing has it. `KpfResApplyLeftOption`
and `KpfResApplyLeftManyOption` apply a ledger note whatever the day.

*A point and a length*: the ends answer the point 0; `KpfBackedAnswerRow` an odd point of a reserve-backed position's kinds, and a
point beyond the trace right; `KpfStmtAnswerPrice` an even one within the trace; `KpfResAnswerRow` 1 to 4;
`KpfResAnswerPrice` 5 to 100, beyond the list right; `KpfResAnswerRowOption` from 101, beyond the one after its last row
right. `KpfStmtDisputePoint` takes any point from 0. A withdrawal's and a call's length is held by `KpfStmtState` alone (the two
forms).

*The place of what is paid a key*: `outputs.length - 1 - 4 * j` in every script of positions and reserves and in six
of the positions' (`KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtVoidWrongKind`, `KpfStmtAnswerRow`, `KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`, `KpfStmtDispute`);
`- 2 * j` in fifteen of the positions' (`KpfTCure`, `KpfTDispute`, `KpfTExit`, `KpfTExitEnd`, `KpfTExitRefute`,
`KpfTLate`, `KpfTLiq`, `KpfTLiqDispute`, `KpfTLiqProve`, `KpfTLiqSettle`, `KpfTProve`, `KpfTSettle`, `KpfTLeave`,
`KpfTNovate`, `KpfTReplace`); at the input's own index in eight (below the inputs' count, where the two rules
above are held at or beyond it: no collision); `KpfFeePay` alone in its transaction. **The two rules meet** (review
T18, W1): open, the owner of the design's.

*Comments that say what the code no longer does* (to be put right with C): `KpfResAnswerCall`'s header (four rows'
names and four prices), `KpfResAnswerPrice`'s (points 1 to 4), `KpfResApplyLeft`'s (a tag of 9, which it refuses).

**Step C, the list it is built from** (a call with option legs; each a commit; a review at the engine at its end).
- **C1. `KpfResCallClose`**: an option leg of a day after the call's time is taken at the call's price for its market
  (the list's entry of its market, of no day): what it is worth exercised there less the same at its entry, by
  its units, for or against its user; no premium moves; a leg younger than T is counted with the young as a
  futures leg is. Its ledger note names every leg, option legs among them. An option leg of a day at or before the
  call's time: refused here until D (the position is liquidated once its leg has ended).
- **C2. A ledger note to a called reserve with option legs**: `KpfResApplyLeftOptionCalled` (one leg: a position's own, an entry that did
  not enter, a call close's) and `KpfResApplyLeftManyOptionCalled`, from the twins for a called reserve with the dated branch of
  `KpfResApplyLeftOption` and `KpfResApplyLeftManyOption`: the leg out of its leaf; what is asked counted in its class.
- **C3. `KpfResVoidLeftOption`** (review T18, W2): a ledger note of an option leg that is in no leaf, or of more units than
  its leaf has, is spent, the reserve as it is: shown the leaf of its key, or the leaf before where none stands.
- **C4. The model's call** is made of the trace's list (review T17, V4): a market whose units are in dated rows
  alone is in it.
- **At the engine, at the end**: a reserve with a futures leg and options of two users is called; every position
  is liquidated; every ledger note applied; the claims paid and the call ended; and with one thing changed, refused.

**C1 as it is built: a call close over option legs** (the engine; `s524_c1_call_step.py`, its script's part run
after `s520`; 821 tests: 819 passed in the one run of all, and the two that failed measure a call close and pass in
their files with the measures of now). With C4, the model's call made with the reserve's tree
(`Reserve::called_at_with`: the market of every row that has a unit).
- **`KpfResCallClose`** (6,369 bytes; 5,319): a leg's way is 1 to 6. An option leg of a day after the call's time: what
  it is worth exercised at the call's price for its market less the same at its entry, by its units, for its
  user where it holds the option, against it where it wrote it; no premium moves; where it is young (it entered
  less than T before the call's time) it is counted with the young, **its band's base the underlying's worth,
  as a futures leg's** (the worth exercised of an option in the money by the tolerance alone would give the
  young no band: 17.9's F116 by an option). An option leg of a day at or before the call's time: no call close (it
  has ended: D). The ledger note names every leg.
- **At the engine** (`thin_withdraw.rs`, `a_call_close_takes_an_option_leg_at_what_it_is_worth_exercised`; entries at
  10, the call at 12): a long of ten and a call held at 11: 30 KAS asked; the call written: 10; a put held at 9
  beside the long: 20; a put written at 13 alone: 20; a call held at 11 alone: 10; a young call held beside an
  old long: 20 asked and 8.8 of the young (its 10 less 1.2, the tolerance twice of the underlying's 120). A KAS
  more gained, and a leg left out of the note, refused. An option of the call's time or the block before:
  no call close; of the block after: liquidated.
- **Measured**: a call close of a futures leg and an option leg is 8,287 bytes. **A futures position's call close
  is 1,050 bytes more than it was** (8,173; 7,123), and costs whoever makes it 210,000 sompi more at the least
  rate (1,857,000 the poorer where the position has no fee for it). For the last phase: the option leg's branch
  in a twin of its own.

**C2 as it is built: a called reserve with option legs** (the engine; `s527_c2_left_dc.py`: the two scripts are
written from the twins for a called reserve with the dated branch of `KpfResApplyLeftOption` and `KpfResApplyLeftManyOption`, run after
`s514` and `s517`; the library has 84 scripts; the whole workspace 822 tests, none failed, in one run).
- **`KpfResApplyLeftOptionCalled.apply`** (3,006 bytes; `KpfResApplyLeftCalled` 1,984): a ledger note of one option leg (a position's own; that it
  did not enter; a call close's) applied to a called reserve: the leg out of its leaf, what is asked counted in
  its class. **`KpfResApplyLeftManyOptionCalled.apply`** (12,580 bytes; `KpfResApplyLeftManyCalled` 5,169): of two to six legs of which some
  have a day.
- **The model**: `Reserve::left_d_class` (the legs out of their rows, a futures leg's among the four and an
  option leg's in the tree; what is asked as `left_class` has it, a leg young by the time it entered whatever
  it is).
- **At the engine, the whole of a call** (`thin_withdraw.rs`,
  `a_called_reserve_with_option_legs_is_liquidated_applied_paid_and_ended`; entries at 10, the call at 12): the
  position of a long and a held call is liquidated (its ledger note asks 30 KAS) and its note applied (the long out of its
  row, the call out of its leaf, a claim of the first class of 30; four other reserves after refused); the
  position that wrote the same call is liquidated (it lost 10, which its note holds) and its note applied (the
  reserve holds 10 more; no row has a unit); **the claim is paid and the call ends**, the reserve not called and
  its head counting the two leaves of the series still listed. Neither script takes a reserve that is not
  called; the ledger note that an option did not enter is applied to the called reserve and asks nothing.
- **This closes the call's half of review T18's U3**: the dead ends 1 to 3 of the list above. What stands is
  the day's (4 and 5: step D).
- **Measured**: a call close's ledger note of a futures leg and an option leg applied to a called reserve is **15,463 bytes**
  (the heaviest of the form: the last phase, with `KpfResApplyLeftManyOption`); of one option leg 5,326.

**C3 as it is built: a ledger note of an option leg that no leaf takes is spent** (the engine; `s530_c3_void_d.py`,
written from `KpfResVoidLeft` as it stands after `s520`; review T18, W2; the library has 85 scripts; the whole
workspace 823 tests, none failed, in one run).
- **`KpfResVoidLeftOption.void`** (4,169 bytes; `KpfResVoidLeft` 2,244): the named leg is an option leg. It is no leg of
  the tree where it is no leg at all; or no leaf is of its key (shown the leaf before: its key below the leg's,
  the key it names above it, or none); or the leaf of its key is of another scale or limit, or has fewer units
  than the note's legs of that series together. The note is spent, the reserve as it is, holding what the note
  held for it. **The model**: `Reserve::gone_at_d`, `voided_d`. **The builder**: `void_left_option`.
- **At the engine** (`thin_withdraw.rs`, `a_note_of_an_option_leg_that_no_leaf_takes_is_spent`; the tree has ten
  units of calls at 11): a ledger note of a call at 12, of twenty units at 11, and of two legs of six at 11 are spent
  (6,546 and 6,657 bytes); a ledger note the tree takes is not; a futures leg named, a ledger that is not the reserve's
  and another reserve after are refused.
- **Not tested at the engine**: the branch of a leg that is no leg at all (no scale, size, entry, day or
  strike); a leaf of another scale or limit. For the review of step C.

**Step D, as it is built** (the user asked for the least of tokens: no list apart; each part is written here as
it is built, from the second writing's 10 and 11 and ZZ1 to ZZ4 and ZZ8, and C and D are reviewed together).

**D1 as it is built: a reserve's price of a day** (`s534`, `s536`, `s537`; the library has 86 scripts; 824 tests:
819 in the one run, and the five that failed, the audits' lists and two tests at the command line, in their
files).
- **`KpfResWriteExpiry`** (3,838 bytes; from `KpfResRemoveRowOption`; its constructor the fee pool's script around a state, as
  `KpfPriceWriteExpiry`'s). `price`: a day's leaf that says "not written" is written with the committee's price, beside the
  committee's price note of the market and the day (of the library's id, of the reserve's committee by the seed, four
  times its spread within the tolerance), which goes on as it is; the lower of the price and the limit of the
  market's row. `none`: with no price note, an input landed at or after the day and the fallback's time. Either
  writes **the reserve's price note of the day** (tag 23, in the fee pool's form under the library's id, a note's
  least). A called reserve as well. **The model**: `Reserve::day_in`, `day_fallback`, `DayNote`. **The builder**:
  `write_expiry`, `write_expiry_as`, `expiry_price_spk`.
- **The fallback's time, chosen here**: the day and twice what a call's claims wait (the late period and three
  dispute periods). To be chosen again with the rates (the last phase): it is to be no less than two epochs of
  the committee.
- **At the engine** (`thin_withdraw.rs`, `a_days_leaf_is_written_once_by_the_committees_note_or_none`): written with
  the price (6,186 bytes) and with none (5,826); a price above the limit written as the limit; refused: another
  committee's price note, another day's, a spread beyond the tolerance, another price in the leaf or in the reserve's
  price note, a leaf that is written, none before the fallback's time.
- **A library of 86 scripts in one copy needs 13.9 KAS a copy** for its genesis to fit a block's storage mass
  (7 KAS with 75). With W1 (fifteen scripts out) it is less.

**D2 as it is built: a dated row of an ended day in a trace** (`s538`, `s540`; 825 tests: 823 in the one run and
the two that held what stood before, a call with no verdict and no trace, in their files).
- **In `KpfResAnswerRowOption` itself** (6,950 bytes; 5,747), not in a twin `KpfTShardRowE`: the library stays at 86. A
  row of an ended day with a unit is shown its day leaf by a second path. Written with a price: the row adds
  what its net is worth exercised there (against the reserve where side B wrote), nothing to the gross
  sum, nothing asked, and reads no price of the list. Written "none": what its legs were entered at. Not
  written: a withdrawal is wrong; a call counts it as a row of a day to come (the dead end 4 of the list above is
  closed: a reserve with such a row is called).
- **The model**: `Reserve::ended_adds`; `traced_with` and `trace_dated_judged` by it. **At the engine**
  (`thin_withdraw.rs`, `a_dated_row_of_an_ended_day_is_counted_by_its_days_leaf`): 30 calls written at 9, the day at
  10: 30 KAS against the reserve; "none": the 5 KAS entered; every point of a withdrawal and of a call answered right
  and wrong by nobody; a KAS more wrong at the row; a withdrawal over a leaf not written answered wrong.

**D3 as it is built: an ended option leg leaves its position by one transaction of anyone** (`s541`, `s543`; the
library has 87 scripts; 826 tests: 825 in the one run, and the audit list of the scripts that read a count or a
time, in its file).
- **Not as the second writing has it (10), and to be read by the review of C and D.** There an ended leg is
  passed by a row of every statement at its day price, answered at a price point by the reserve's price note
  (`KpfTDayPrice`), and leaves by its user's close or a liquidation (ZZ1 to ZZ4, ZZ8): `KpfBackedAnswerRow`, `KpfStmtAnswerPrice`, the
  ends and a twin, each rewritten. Built instead: **`KpfBackedExpireLeg.expire`** (3,641 bytes; from `KpfResApplyLeftOption`), with no
  statement and no period. It spends the position as it stands and its reserve (they are under one id), shown the
  leg dated row and its day leaf, written, by their paths. The leg leaves the position chain and its row. What
  it gained from its entry to the day price, exercised (a written one: lost), less a held option premium (a
  written option premium is its user own; by "none" nothing is gained or lost and no premium is paid): above
  nothing, set against what the position owes and the rest paid by the reserve into the position coins; below, paid
  by the position coins to the reserve as far as they go above a note least, the loss first, and what they do not
  pay of a loss is owed (16.18), with the time of grace a liquidation gives. The first writing failed on a credit that
  stood in no number of the reserve (Z1): here the reserve is spent, the row loses the leg and the coins move at
  once, so there is no credit.
- **What it gives up, said**: (1) between its day and the writing of the leaf a position with an ended leg
  states nothing (`KpfBackedAnswerRow` says its row wrong, as before) and is liquidated by nothing: anyone writes the leaf
  (D1), and then anyone ends the leg. (2) A leg that gained is not ended while the reserve does not hold what it
  gained: the reserve is then due for a call. (3) The transaction spends the reserve: one a block and reserve, as an
  entry does. (4) ZZ1 is met by this (anyone ends a leg that lost, and one that gained); ZZ2 and ZZ3 do not
  arise (no row of an ended leg); ZZ4 as said above; ZZ8 the second half (a position that owes is paid by
  set-off).
- **The model**: `Reserve::day_end`. **The builder**: `expire_leg`, `expire_leg_as`. **At the engine** (`thin_withdraw.rs`,
  `an_ended_option_leg_leaves_its_position_at_its_days_price`; a call at 11 of ten units, entries at 10, a premium
  of 5 KAS, the day at 12): held beside a long: the reserve pays 5 KAS into the position, which keeps its long
  (6,719 bytes); written: its coins pay 10 (6,608); a position of 5 KAS pays 4.8 and owes 5.2; by none nothing
  moves. Refused: a leaf not written, a futures leg named, a KAS more in the position, the leg still in it, the
  reserve holding what it held, the row as it was, the leg at another price than the leaf.

**Review T19** (`docs/audit/REVIEW-T19-options-call-and-day.md`, three rounds by one reviewer; its ten tests in
`auditT19_options_call_day.rs`; `s548`, `s550`, `s551`; the whole workspace 836 tests, none failed: 827 in the one
run and the nine that measure `KpfResCallClose` in their files). Step C stood. Step D as first built did not: D4 is
taken back (a revert), and what stands is this.

| Finding | What | Now |
|---|---|---|
| X1 (high) | D3 took a leg out at its day's price and D4 liquidated the other at the call's, with no premium | **closed**: an ended leg leaves at its day's price alone, under a call as well (`KpfBackedExpireLeg` takes a called reserve); a call's trace counts a row of an ended day by its leaf where written |
| X2 | A leg that gained more than the reserve holds was not ended | **closed**: what the reserve holds into the position, the rest an IOU to the user's key (the reserve's owed); one case waits (X8) |
| X3 | From the leaf's writing a withdrawal took everything while the row had its legs | **closed**: a withdrawal is wrong, and none is traced, while a row of an ended day has a unit |
| X4 | A position with an ended leg is liquidated by nothing; statements hold `KpfResWriteExpiry` and `KpfBackedExpireLeg` off for a bond a round | **narrower, open**: under a call `KpfResCallClose` (6,543 bytes) lets an ended option leg stay, as a token leg, and takes the others. Where the reserve is not called such a position still states nothing and is not liquidated until its leg is ended; a statement a round still holds the two off. **Narrowed at the tool (1 December 2026)**: the Executor's loop ends such a leg the round its day's leaf is written (`executor run --jobs expire`: `leg expire`, anyone's); what is left is the time until a leaf is written, and whoever pays a bond a round to hold it off |
| X5 (low) | Nothing reads the reserve's note of the day (tag 23) | open: the last phase (out of `KpfResWriteExpiry`) |
| X11 (medium) | A user of a reserve-backed position holds off its own step for about half a bond a round: `KpfBackedAnswerWithdrawClose` checks and writes the position's time only where a statement is applied (a statement answered wrong or lapsed writes none), and kind 9 is anyone's and held to no time. A call's step goes over; nothing else does (found by the review of `DESIGN-BILATERAL-STEP2.md`, 2 December 2026; read from the scripts, not run) | open: the answer is the position's time written when a statement is made (that paper's section 10, rule (i)); a change to the 75, with the last phase or before a reserve's holder relies on steps without a call |
| X12 (high for a reserve's holder; found by the review of `RESEARCH-PASSIVE-SHARD.md`, 2 December 2026; read from the code and replayed on the feed's log, not run on a node) | A user of a reserve-backed position chooses when each leg leaves and at what price within the tolerance: a gain is paid less the band, a loss is paid whole at the price stated. One that leaves only a little below its entry gains about 24 basis points a leg beyond a fair leaving at the runs' terms (8 at a hundred times), and the reserve loses about 19 a leg with a spread of 5. The band does not pay for it as review T2's note assumed | open: a leaving checked on one side (a loser's price counted the tolerance against it), or a holding fee or a spread that pays for it. Until then a reserve's holder prices it: `--fee-bps` and the spread of `executor run --do take` above it |
| X13 (**high**; a property of the design written in 15's "A statement nobody disputed reaches the shard" and in no table of findings until a reader of the repository said so, 2 December 2026; read again from the scripts that day) | **A statement nobody disputes is applied as it says, and on a reserve-backed position it is paid by the reserve.** `KpfStmtState` takes a statement of ANY key (the stater's signature alone; no kind asks the position's user); its bond is the position's pot at the bond rate, 0.2 KAS at the least, whatever the statement's notes ask of the reserve; `KpfStmtApply` checks neither amount nor rule; the rate and the dispute period are the opener's with no bound. So a false leaving on a position of 5 KAS can state a note the reserve's whole reserve pays, for a bond of 0.5 KAS: with a reserve of 60 KAS a lie pays where it is disputed less than about 99 times in 100. Live run 27 had it: a leaving stated 5 % over the feed stood two times of three at a dispute period of 20 s (the loop's round is 17 to 35 s) and none of three at 60 s | open, and before a reserve holds anything of worth: a statement's bond no less than a share of what its notes ask of the reserve (as a sale's bond is of what it pays); a least dispute period the scripts hold a reserve and a template to; a leaving and a mark stated by the position's user alone; 15.29's payout limit for what a reserve pays notes in a period. On paper first, with X11 and X12 (the three are of statements on reserve-backed positions). A bilateral position is not reached by it beyond its own pot: only its two keys state, and it pays no note |
| X14 (**high**; found by `DESIGN-COMMITTEE-LIMITS.md` and confirmed by its reviewer at the lines, 2 December 2026; read from the scripts, not run) | **A right statement on a reserve-backed position that is disputed at its price point loses its whole bond unless a citation of its own time comes within the dispute period**: half to whoever disputed, half through the copy to the fee pool, that is to the committee's members (`KpfStmtDisputePoint` 178-200; kinds 5, 7 to 9, 11 to 15). The stater cannot answer its own price point. So disputing right statements pays whenever the committee is silent, slow (a citation took about 40 s against a period of 60 in live run 26), or refuses chosen times (five members of fifteen; refusing cannot be charged); and the loop does not answer disputes, so it is the default state. About 75 s a round: the user loses its bond (0.21 KAS at the least; 10.01 at a bond of 10) | open, with X11 to X13 (one paper: `DESIGN-STATEMENT-HARDENING.md`, and `DESIGN-COMMITTEE-LIMITS.md` with its review): on a user's own kinds both bonds back and the user's time written; what the copy keeps on a lapse never to the pool; a step and a sale stay at the stater's cost |
| X15 (**critical**; review T30 of `DESIGN-STATEMENT-HARDENING.md`, 2 December 2026; **shown at the engine**: `auditT30_statements.rs`, five tests that pass while they assert it) | X13 is wider than its row, and one way of it gives no time at all. (i) Anyone opens a reserve-backed position with a seed of its own and a dispute period of NOTHING, states a withdrawal whose note names any reserve of the registry, and settles it at once: that reserve pays (100 KAS taken and 50 more owed in the test), for a bond of 0.2 KAS given back; no watch stops it. (ii) A stranger's withdrawal nobody disputes takes a reserve or writes it with the stranger as owner. (iii) A take that writes a leg nobody entered, then a leaving right by the rule, takes 89 KAS of 100. (iv) A stranger's step on a user's position takes the position's coins and a note of all the reserve holds, for 0.2 KAS. **Any reserve of a registry on the testnet is emptied by anyone at no risk** | open; nothing of worth goes into a reserve before it is corrected. The paper's review H1 to H8: `KpfStmtState` refuses a dispute period below 600 DAA; who states; outputs held when stated by a twin; a bond of a fifth of what is taken with the answer's half to the disputer; a payout limit on payouts; a mark that asks nothing refused |
| X6 | Under a call the gain was paid whole, ahead of the claims | **closed**: a called reserve pays nothing; the gain less what the position owes is a claim of the first class |
| X7 | A leg whose day fell inside a call had two ways out | **closed**: under a call `KpfBackedExpireLeg` takes a leg of a day at or before the call's time; a later one is liquidated |
| X8 | The IOU left the position while its other legs could lose | **closed**: under a call the position is liquidated first (every other leg is one that stays), and what it then owes is set off; not called, a note is written only where every other leg is one that stays, else the leg waits for the reserve to hold the gain or to be called |
| X9 | Two ended legs in one position, one that gained and one that lost: ended in that order, the gain is noted to the key before the loss is owed | built (below) and closed as stated by review T20; held only under a call (T20, Y2) |
| X10 (low) | The KAS a step keeps back for an ended leg stays in a position of no leg that owes | built (below) and closed as stated by review T20 |

`KpfBackedExpireLeg` is 4,337 bytes; an ended leg's leaving 7,304 to 7,415.

**X9 and X10, built after the third round and read by no reviewer yet** (`s553`; `KpfBackedExpireLeg` 4,740 bytes; the
whole workspace 834 tests passed and none failed in one run, the review's two tests of X9 and X10, which assert
the defect as it stood, set aside with `#[ignore]` until its reviewer turns them round).
- **X9**: what an ended leg gained beyond what the reserve pays into the position is **held in the position while
  another ended option leg is left in it**: where what the position owes is written, a number below nothing says
  what the reserve owes it (counted in the reserve's owed at once, so it stands in a number of the reserve: Z1). A
  later leg's loss is paid out of it first. The last ended option leg turns what is left into the note of the
  rest. It is written only where every other leg is one that stays, so the position has no leg a liquidation takes;
  every script that reads what a position owes and is no statement's asks it to be nothing (`KpfBackedDeposit`,
  `KpfBackedDepositToken`, `KpfBackedCloseEmpty`, `KpfBackedHandOver`, `KpfBackedMerge`) or above nothing (`KpfBackedPayOwed`); a statement on a
  position with an ended option leg is wrong by its row (`KpfBackedAnswerRow`). At the engine (`thin_withdraw.rs`, the same
  test): under a call a position of 5 KAS with a call held and the same call written, the held one ended
  first: no ledger note, the reserve owes the position 5; then the written one: the 5 pay first, the coins 4.8, 0.2
  owed, and the reserve owes nothing more than before. The other order leaves the same (the model).
- **X10**: a position left with no leg pays what it holds above a note's least against what it owes.
- **Open still**: X4 (not called: a position with an ended leg states nothing and is not liquidated until the leg
  is ended, which the loop's `days` does the round it can; statements hold `KpfResWriteExpiry` and `KpfBackedExpireLeg` off for
  a bond a round), X5 (the last phase), and that
  an undisputed statement on a position whose owed is below nothing is ended by scripts that were not read for
  such a number (`KpfBackedAnswerWithdrawClose` and the other ends: wrong by `KpfBackedAnswerRow` where disputed).

**No option enters on a chain before the fixes of the second and third rounds and of X9 and X10 are read once
more by a reviewer, with step E.**

**Step E1: a reserve-backed position at the command line** (`s555` to `s557`). Until here the command line opened a
reserve-backed position, added to it and ended it, and no more. Now: **`leg open`** (a futures leg enters: the
statement on the position marked, in the transaction that spends the reserve; the user funds it with a coin of
the entry's time and the reserve's holder signs beside), and **`position withdraw`, `leg close`** of a reserve-backed position
(its own kinds, by `backed_state`); `statement apply` applies them and `reserve apply-note` the ledger note a close writes. The
command line's object of a statement stands on a marked position as well (`posobj::Host::Marked`). At the command
line (`clearing_cli.rs`, `a_leg_enters_a_reserve_backed_position_and_leaves_it_at_the_command_line`): a long of ten
enters with 5 KAS more, is applied, closes at its price, is applied, and its ledger note is applied to the reserve.
**Not at the command line yet**: a dispute and its answers for these statements; a liquidation (`position liquidate`); a mark, a
split, tokens; the options (a row put in, an entry, a day's leaf, an ended leg, the reserve's tree kept in a
file); a call; a hand-over, orders and the Executor of positions. The positions' family leaves the library
after those (review T18, W1: the user's word of 28 November 2026).

**Step E2, the first part: options at the command line** (`s559`, `s560`; the whole workspace 836 tests passed,
none failed, two set aside). The leaves of a reserve's tree are kept in the reserve's file (`books`; `Ledger::bytes`,
`Ledger::read`), written by every command that writes a reserve and held to the reserve's root where they are read.
**`reserve row`** (a series put in by the owner, or taken out), **`leg open`** of an option leg (`--kind`,
`--side` held or written, `--expiry`, `--strike`, `--premium`), **`reserve expiry`** (a day's leaf written "none" from
the fallback's time), **`leg expire`** (an ended option leg leaves its position, with the IOU
where one is written). At the command line (`clearing_cli.rs`,
`an_option_is_listed_entered_and_ended_at_its_day_at_the_command_line`): a series is listed, a held call
enters and is applied, is not ended before its leaf is written, "none" is written, and the leg is ended.
**The second part** (`s561`, `s562`; 837 tests passed, none failed, two set aside): **`price write-expiry`** writes the
committee's price note of a market and a day beside its epoch table and its members' signed prices, and **`reserve expiry
--price-note FILE --seed HEX`** writes the day's leaf with it. At the command line
(`an_option_is_ended_at_the_committees_price_of_its_day_at_the_command_line`): three members sign 12 at the day,
the note is written, the leaf is written with 12, and a held call at 11 of ten units is ended: the reserve pays 5
KAS into its position. **Not yet**: `price write-expiry` writes no file of the epoch table as it goes on.

**Step E3: disputes and answers of a reserve-backed position at the command line** (`s563`, `s564`; 838 tests passed, none
failed, two set aside). `statement dispute --prices` finds the first wrong point of a reserve-backed position's statement
and of an entry; `statement answer` answers a reserve-backed position's end (`KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerSplit`, `KpfBackedAnswerMark`,
`KpfBackedAnswerTokenOut`), an entry's end (`KpfBackedAnswerOpenLeg`), a row of either (`KpfBackedAnswerRow`, opened with the position's own chain) and
a price (`KpfStmtAnswerPrice`, the reserve's id opened by `--seed`); `position liquidate` states a liquidation of a reserve-backed position; a marked position
and the ledger note that a leg did not enter are objects kept in files: **`leg cancel`** undoes an entry that ended
and `reserve apply-note` applies its ledger note (a futures leg's by `KpfResApplyLeft`, an option leg's by `KpfResApplyLeftOption`). At the command
line (`a_reserve_backed_positions_statements_are_disputed_and_answered_at_the_command_line`): an entry disputed at a row
and at its end and answered right; a second entry disputed at a price, lapsed, undone, its note applied; a close
disputed at its end and at its row and answered right. **Not run at the command line**: an answer of a price (it
reads a citation at a node), and an answer that is wrong.

**Step E4: a call at the command line** (`s565` to `s568`; 840 tests passed, none failed, two set aside).
**`reserve call`** states a call by a trace over the reserve's ledger (a builder of its own, `reserve_call_with`: the
one before it states no call of a reserve whose tree has leaves); `statement apply --reserve FILE` applies it and
writes the called reserve, with its leaves, and the call; **`reserve call-close`** closes a position under it (or a
statement on one, which the call close ends); `reserve apply-note` applies a call close's ledger note and a position's own to a called
reserve (`KpfResApplyLeftCalled`, `KpfResApplyLeftManyCalled`; with option legs `KpfResApplyLeftOptionCalled`, `KpfResApplyLeftManyOptionCalled`, and to a reserve that is
not called `KpfResApplyLeftOption`, `KpfResApplyLeftManyOption`), and pays a claim or an IOU of a called reserve
(`KpfResCallPay`); **`reserve call-end`** ends the call. `statement dispute` and `statement answer` take a call (its end
by `KpfResAnswerCall`). New objects in files: the call, a call close's ledger note, a claim. At the command line: a reserve of 50
KAS against a long of ten units from 10 is called at 14.5, liquidated (45 KAS gained), its claim paid whole at the
time of the claims and the call ended; and a reserve whose only units are a held call's is called at 20, liquidated,
its note applied to the tree and its claim of 90 paid 49.9. **Not at the command line yet**: an entry ended under
a call (`KpfResCallVoidOpenLeg`), a ledger note no row takes (`KpfResVoidLeft`, `KpfResVoidLeftOption`), a mark's ledger note, and the answer
of a dated row of a withdrawal's or a call's trace (`KpfResAnswerRowOption`).

**Step E5, the first part: a position changes hands at the command line** (`s569`, `s570`; 841 tests passed, none
failed, two set aside). **`position hand-over`** hands a reserve-backed position to another key (`KpfBackedHandOver`, section 15.1) for
what the taker pays in the same transaction: both keys at hand, or the taker first (`--partial FILE`, its own
key as `--key` and as `--funder`) and the user by **`key sign`**, which reads a partly signed transaction of a
position (format `kpf-position-partial/1`: every input and output is a plain coin, a script of the library or an
object whose state the file gives; the inputs are looked up at the node) and writes the files of what it makes.
**`position merge`** makes two positions of one user under one reserve one (`KpfBackedMerge`, 15.2). At the command line: two
positions merged (a leg, 45 KAS), the merged one handed over for 3 KAS by a partial file and a co-signature (a key
it does not wait for signs nothing), and handed back. **This is 15.3's first form of an order**: an offer to take
is a partly signed hand-over. An order as an object is 15.13.

**Step E5, the second and third parts: an order as an object** (`s571` to `s579`; 843 tests passed, none failed,
two set aside, and the command line's 98 after the third part). 15.13 on paper, then `KpfOfferPlace` (9,127 bytes of
source, 1,812 compiled; three entries; the library has 88 scripts, and two copies of it in one genesis need 15 KAS
a copy), its model (`Position::offered`, `taken_by`, `Offer`), its builders and its object in files (kind 37). At
the engine (`a_position_is_offered_and_taken_or_its_offer_is_spent`): what each entry refuses, output by output.
At the command line: **`offer place`**, **`offer take`**, **`offer cancel`**, and **`offer sweep`**, the reserve's holder's
round over a folder (a limit must be given; a position of a long of ten from 10 with 25 KAS of coins is worth 25
at 10 and 5 at 8; offered for 7 it is taken at 10, not at 8, not above the limit, and not under a reserve a call is
due on). **What step E leaves**: the Executor's loop over the chain; the thin position family's scripts are still in
the library (W1).

**Review T20** (`docs/audit/REVIEW-T20-offer-and-step-E.md`; 28 November 2026): the order as an object, X9 and
X10 of T19, and the command line's money paths. X9 and X10 are closed as stated (the reviewer's two tests turned
round). Seven findings, and what was done (`s581`, `s582`; the fixes read by the reviewer in its second round):

| | Severity | What | Done |
|---|---|---|---|
| Y1 | High, across two registries | `KpfOfferTake.take` paid "the last output" wherever its position stood: one output was its payment and another script's to the same key | it pays at the place of its position from the end (`- 4 * j`), as every script |
| Y2 | Medium | what an ended leg gained and the reserve did not pay was held in the position (X9) of a reserve that is not called as well: a later call of a time before the other leg's day left the position to no script | held only under a call; of a reserve that is not called it is the IOU at once |
| Y3 | Low to medium | under a call the bilateral order ended legs still decided between coins and a claim at a share | under a call, while another ended option leg is left, a leg that lost takes no coin: what it lost is owed, whole, and set off against what the other gains; the last pays what is owed out of the coins |
| Y4 | Medium | the least a reserve-backed position's file must hold counted what it owes as coins: no command took a position that owes | its coins |
| Y5 | High for whoever runs the round | `offer sweep` and `offer take` held a position to its reserve only by the id its own state says | both hold the position and the note to the id the reserve's file stands under; `offer take` asks for the reserve's file |
| Y6 | Low | a note is of a state, not of an output: two positions of one user in one state are one to a note, and the note of the one takes the other | not changed: a script does not know the output it writes. Whoever offers twins gives them a sompi's difference; said in 15.13 |
| Y7 | Low | the positions' `cosign` said "yours" of positions alone | of every kind that says a key |
| Y8 | Low (second round) | under a call the order still decided whether a premium the coins do not pay is owed | under a call what a leg owes is owed whole, its premium as well, whichever leg is the last |
| Y9 | Medium (second round) | Y2's fix: of a reserve that is not called and holds less than a gain, the gain was a note at once and the loss of the other ended leg was then owed by a position of no coins | of a reserve that is not called, a leg whose gain the reserve does not hold does not leave while another ended option leg is left: that one leaves first, or the reserve is added to, or called. **What it costs**: two legs that both gained wait for the reserve's coins or for a call |
| Y10 | Low to medium (second round) | the position and the note were held to the reserve's file, and the reserve's file to nothing | `offer sweep` and `offer take --reserve` ask for the registry (`--registry REGISTRY-tx.json`, or `--registry-unchecked`) |
| Y11 | Low (second round; read) | the thin position family pays at the last output less two a place, the positions less four: a claim and an offered bilateral position registries share an output | closed: the thin position family is in no library (15.17) |

(With Y3: the last ended leg under a call, of a position that goes on with other legs, leaves it a KAS, as a
call's step does, and not a note's least.)

**The third round** closed Y8, Y9 and Y10 and found two more, which `s587` answers with **one rule in the place
of Y2's and Y9's** (the reviewer's two tests of them are set aside, `s588`: the rule is read by no reviewer; 856
tests passed, none failed, two set aside):

| | Severity | What | Done |
|---|---|---|---|
| Y12 | Low (older than T20) | of a reserve that is not called a leg owed what it lost and never its premium: the order decided what the coins paid first | what a leg owes is owed whole, its premium as well, called or not |
| Y13 | Medium (nothing lost; held) | Y9's wait was not always ended: two legs that both gained, a reserve short of coins and no call due | below |

**What an ended leg gained and its reserve did not pay, as it is now.** It is held in the position (what the position
owes written below nothing) while another ended option leg is left in it, called or not, and the last such leg
writes the IOU (X9, as first built). Of a reserve that is **not called** it is held only where every
other ended option leg's day is **a max delay old**: a call that lands after is of a time at or after those days
(a statement lands within a max delay of its time, or anyone ends it), so that those legs are ended under it too
and none is left to a liquidation, which a position that is owed refuses (Y2). Before that the leg waits: a max delay at
the most, and for nothing that is another's to do (Y9, Y13). Under a call, while another ended leg is left, a leg
that lost takes no coin (Y3). **Not read by a reviewer**: with 15.14's. (Read since by review T21, with 15.14:
`docs/audit/REVIEW-T21-board.md`; said 2 December 2026.)

### 17.9 Of the form that is built: a leg entered, and a call (F116, high: closed at the call's step; L1 and L4 open)

14.6 has no band under a call: every leg closes at the call's one price for its row, and what the positions
gained is paid at one share. An entry's price is held to the committee's only within the tolerance, a call's
the same, and **nothing bounds a leg's size against what the reserve holds** (no gate at an entry: 14.3). So an
owner's own position enters a long of 10,000 units at the tolerance below a price of 103 (56,400 KAS of coins,
which it has back); the reserve is far below its lower level from that transaction; the owner calls at the
tolerance above: the leg has gained 10,300 KAS and is a claim at one share. A reserve that holds 1,000 KAS and
would have paid an honest claim of 350 whole pays it 33. Read in `KpfResCallClose` (what is asked is what was gained,
whole), `KpfResAnswerCall` (the call holds the prices as stated), `KpfResAnswerPrice` and `KpfStmtAnswerPrice` (the bounds of
a stated price rounded outward); in numbers in `research_options.rs` (an honest claim of 401 paid 37.8).

**A band under a call is not enough**, though it was the first answer here. It takes back the two edges (and
not exactly: a short is left the tolerance's square twice, at every close today as well). It does nothing
about what the price moves between the entry and the call: until someone calls, the owner holds a bet that pays
one way (up a tenth of a percent, the leg claims 1,030 KAS beyond its band). And it costs every honest position
that gained 1 % of its worth at a call it did not choose, which the owner has when the call ends.

**Decided: a leg says the time it entered, and under a call a leg that entered less than T before the call's
time asks nothing where it gained, and pays what it lost.** T is 17.4's: twice a max delay and a dispute period, computed from the terms. No band under a call, as today.

- **The young legs of a position are counted together** (N78): nothing where together they gained, paid where
  together they lost, and what the older legs gained beside. Leg by leg a hedge entered together would pay for
  the leg that lost and ask nothing for the one that gained.
- **What a young leg gained is nothing, and no second claim** (N79). In the model, with users that know the
  next price: 1,276, 3,681 and 35,343 a path at ticks of 0.5 %, 2 % and 4 %, against reserves of five million.
  An owner does not gain by bringing it about (it loses its reserve).

- The leg that took the reserve below its level is younger than T at any call that whoever watches states in
  time: it asks nothing, and the honest claims are paid whole. Had the price fallen, it pays.
- A leg older than T entered while the reserve, with it, was not called for T: it was within what the requirement
  carries, and its two edges are what the levels' "the tolerance in the shard's favour" count.
- What it costs an honest user: one that entered within T of a call has no gain of those minutes. Said beside
  14.7's lines.
- It rests on what everything rests on: that whoever watches calls a reserve within T of the transaction that
  took it below its level.
- The two bounds of a stated price are rounded inward.

The same round trip with no call: one path takes no band, the close of a leg that lost. A long in one position
and a short in another, each entered at its edge, have the tolerance twice of the notional a round once the
price moved more than the band. Against an honest owner it does not exist (the owner signs every entry; its
tool signs no edge). With the owner's own keys it is the owner taking from its reserve by ledger notes, held by the call
that the entries make due and by the rule above at that call; where nobody calls for T it is open, as a withdrawal
nobody disputes is.

**Built** (17.8, step 2; under review):

- **The leg.** A reserve-backed position's leg is 111 bytes as before. Its second push, where a leg of a position no
  reserve covers has its committee, is four numbers of 8 bytes: the time it entered, and a day, a strike and a
  premium a unit, nothing for a futures leg (a token leg names its vault there, as before). `leg_more`,
  `leg_time`, `leg_entered` in `backed.rs`.
- **The committee is shown apart.** A reserve has one committee, in its id (the hash of a seed, the committee, the
  terms and the periods). `KpfBackedOpenLeg` is shown it (one argument more), holds it into the id, writes it in the
  head of the row, and holds the leg's second push to the statement's time and three numbers of nothing.
  `KpfStmtAnswerPrice` opens the id by the seed for every leg of a reserve-backed position (kinds 7 and above), as it did
  for a token leg: whoever answers a price of a reserve-backed position shows the seed of its reserve (`backed_answer_price_seeded`;
  `open_leg_answer_price` takes it).
- **A leg's row** in a reserve and in a call is found by its market's name, its scale and its price's limit
  (`KpfResCallClose`, `KpfResApplyLeft`, `KpfResApplyLeftMany`, `KpfResVoidLeft`; `Head::same_row`).
- **The call close** (`KpfResCallClose`, `call_close_at`) sums the legs that entered after the call's time less T
  apart, and adds that sum only where it is below nothing.
- At the engine (`under_a_call_the_young_legs_of_a_position_ask_nothing`): a long that entered T before the
  call asks its 30 KAS and one that entered a block later asks nothing, as does one that says a time after the
  call's; a young short pays; a long and a short entered together, young, nothing either way; an old gain and a
  young loss set off; an old loss paid beside a young gain of nothing; a ledger note that asks a young leg's gain and
  a call close that lets a young loss off are refused; an entry writes the statement's time whatever the leg given
  said, and one whose leg says an earlier time, a committee, a day or a premium is refused.
- A leg that entered before this form says, where its time is, the first bytes of a committee's id: young or
  old as those bytes fall. There is none on a chain that matters.

**Review T3** (`docs/audit/REVIEW-T3-legtime.md`; its tests `auditT3_legtime.rs`, twelve; the tests of review T1
brought along: 27 of them failed by the change, every one as it was meant to, none a regression; the default
workspace 668 tests, none failed). **F116 as found is closed at the engine, at the step**: a reserve of 19.9 KAS,
an honest claim of 15 KAS, an owner's long that gained 3,000 KAS: the honest claim is paid 15 where the owner's
leg entered a block before the call's time, and 0.099 where it entered T before. Held under attack: the time
is written by `KpfBackedOpenLeg` alone and is the statement's; a join, a hand-over, a mark and a split carry it, and
written otherwise each is refused or answered wrong; no leg makes its position one that cannot be liquidated (the
largest time, the largest below nothing, bytes of 0xff); a position has its reserve's periods; F80 stays closed
(another committee shown; the reserve's shown and another's head written; a row of another committee made by
hand); the model and the engine agree on 180 random positions of young and old legs. `KpfResCallClose` is 4,829 bytes
(4,113), a step of one leg 6,890 (6,174), of six 7,538; an entry stated 4,902 (4,825).

| Finding | What it is | Decided |
|---|---|---|
| L1 (medium) | the rule is in the call's step alone. A young leg whose position nobody steps leaves by its user's own statement after the call (F95's way, open by decision), and its note is a claim at one share: entered at 6,201, a call of time 6,500 at 12; its step asks nothing; its leaving stated at 6,601 at 15 asks 48.5 KAS of the called reserve. A mark's note is counted the same way (read) | **the rule goes where a claim is counted**: with the claims of 17.7 (step 4): a claim is of two classes |
| L4 (medium; N79 at the engine) | "an owner does not gain by bringing it about" does not hold: a reserve of 20 KAS, a user long 5 units, 100 blocks old, that gained 15 KAS; the owner signs in a long of 1,000 units of its own and the call is due at once; both legs are young, both steps ask nothing, the call ends, the reserve is open again and owes nothing: the user has its coins and nothing of the 15. Had its leg been older than T it had been paid whole | **what the young legs of a position gained is a claim of the second class**: paid after the others, of what is left, less the band (17.7). Not nothing |
| L2 (low) | a leg's time is up to a max delay before its landing: old 200 blocks after it landed, not 300 | said as it is: T counts from the time said |
| L3 (low) | a call's time is within a max delay before its landing, at the caller's choice: an honest user is sure of its gain a max delay and T after its entry (400 blocks with these terms) | said as it is, beside 14.7's lines |

Rests also on: the committee answers a call's disputed price within a dispute period (a call that lapses twice
ages a leg past T); every false statement on a position is disputed (an entry whose position says a time of
nothing is taken where it is stated, answered wrong at its end, and stands where nobody disputes). **Not built
yet:** the two bounds of a stated price rounded inward.

### 17.10 Review T4: the tree, the traces and the claims, on paper

`docs/audit/REVIEW-T4-tree.md` (T1 to T18; read, and reasoned with numbers; nothing run). **The tree is sound in
kind and can be built, not as step 3 was written.** Where 17.6 to 17.8 say otherwise, this holds.

| Finding | What it is | Decided |
|---|---|---|
| T1 (high) | the head leaf is not below every key by its numbers (a script's numbers have a sign: half of all market ids begin below nothing); found by the model the same hour | the head is below every key by rule (`books.rs`) |
| T9 (high) | a trace held by its root is disputed blind: whoever watches sees that the root is wrong and not which of sixty points; and nobody but the caller can build a path for a call's step | **the trace whole in what is said**, as an account's, with a list of prices in order. About 440 bytes at four rows, 3.5 kB at sixty-three; a row answered about 5 kB at four rows |
| T12 (high) | 17.7 had dropped "no claim is paid while a row has a unit": with a share of all ever held, whoever is shown first is paid whole (a shard of 100, three claims of 100: the owner steps and claims first and takes 100) | **kept**, beside the time before which none is paid |
| T16 (high) | the tree is not separable from the traces in the order written | 17.8a |
| T2 (medium) | "an underlying" was the market, the scale and the limit: one market could have two futures rows and two prices | **an underlying is its market**: one scale and one limit a market, held against the two neighbours where a row is put in |
| T3 (medium) | a leaf's "what its legs were entered at" against the one number over all rows: a mark's note reads no row | the leaf's number for rows with a day only (no mark names an option) |
| T4 (medium) | a count of rows is wrong for ever if one script misses a crossing (two legs of one row in `KpfTLeftAll`) | **the sum of the rows' gross**: the same 8 bytes, the same test for nothing |
| T6 (medium) | sixty-three rows beside the head; three days of ten strikes of calls and puts and the futures are sixty-one, and eighty-one across a day's roll | depth six, a constant of the scripts; a reserve holder of many series has more than one shard |
| T7 (medium) | two classes of claim need three numbers more, and the moving part has no room | **the books' hash is of the sum of the gross, the root, and the hash of the claims' numbers**: a script of rows carries the last unopened |
| T8 (medium) | the table of 17.6 counted arguments and not the script, which is in every transaction: an entry on a row that is there about 5.2 to 5.5 kB (4,902 today), a note of one leg applied 4.35 to 4.6 kB (4,002) | said: **the common path is 6 to 15 % heavier with the tree, not lighter**. Measured where it is built |
| T10 (medium) | a call's object as a root costs every step six paths (a step of one leg 8.4 to 9.2 kB, 6,890 today), and "a row an underlying" lets a stepper give a futures leg an ended day's price | **the call's object is the list of prices**: 224 bytes at four markets (368 today), no path, nothing to choose |
| T11 (medium) | an ended row counted at its entry where nobody signed its day's price: disputed, that point lapses at the caller's cost | a price said as none is right unless a note or a citation is shown; with the day (step 5) |
| T13 (medium) | "a part below a note's least is not paid" and "the call ends where what was paid is what is owed": a dust claim keeps a shard called for ever, and blocks the second class | a claim that is covered is paid whole whatever its size; the second class is paid of what is held beyond what the first is still owed |
| T14 (medium) | where a claim has its class: "stated after the call's time" is computed by no applying script, and an owner backdates a call to push a user of an old leg down | **the class is decided where the note is applied, by its legs' times against the call's**; the call's step writes two amounts in one note; a note of several legs any of which is young is of the second class whole; nothing of the second class is set against an old loss or what the account owes |
| T15 (medium) | **L4 is narrowed and not closed** (below) | said as it is; the gate, again, once the traces are there |
| T5 (low) | who puts a row in and takes one out | a script of its own, signed by the owner, puts one in; a row with a day is taken out by anyone once the day has passed, one without by the owner; the owner pays for dead rows |

**L4, as it stands with a second class** (the review's numbers: a shard of 19.9 KAS, a user's young gain of 15,
an owner's own young long of 1,000 units; the band is each young leg's larger worth, at its entry or at the
call, rounded up):

| The price before the call's time | The user is paid |
|---|---|
| does not move (honest prices, or both edges) | 14.35 or 14.67: whole |
| up 1 %, honest prices | 14.99: whole |
| up 1 %, the owner's entry at its edge | 3.79 |
| up 1 %, both edges | 2.12 |
| up 2 %, both edges | 1.16 |
| up 1 %, both edges, 10,000 units | 0.23 |
| down 1 % | 13.71: whole; the owner loses nothing |

An owner so has a bet that pays one way, of any size, on what a price moves while its own leg is young, and
what it wins is what its newest users gained in the same time, no more: nothing of a leg older than T and a
lateness, and nothing a user put in. Without the band the user has 2.1 for certain. **The review found no
closure short of a gate at an entry** (no leg enters where the shard, with it, is below its level). The gate
was cut by review 49 for what it cost before there were traces (a script, a second bond, a lapse of its own).
With a draw and a call as traces (17.8a, 2) a gate is the same trace at the entry's prices: what it costs is
then measured, and whether every entry carries it is decided there. Until then it is said to a user: what a
leg gained is its user's for sure once the leg is T and a lateness old.

Holds, with no finding: a leaf's place need not be in the leaf; a stale leaf-before does nothing; no row leaves
under a pending draw or call; a user makes no row; nothing pins the fixed part across a call; a draw is held up
no longer than today; a call dated ahead is not applied.
