# The account of two, step 2: a registry of its own, statements with a time a side, a hand-over (on paper)

Status: the second step of `DESIGN-BILATERAL.md` 13's order of building ("a hand-over of a side, the key alone
changing, and a step over a statement of the side stepped (M1)"), with what the reviews of step 1 left to it:
S3 (a registry of its own), S5 (which operations are not held to the time at will), T28-1 (a test of forms that
proves something), T28-5 (no trust in a fixed part's push bytes). On paper; read by no reviewer; nothing built.
It follows 13's decisions as written: an order asks the maintenance of the other side unless it says more; a side
carries two numbers, a cushion and a price; a step that ends the line stays; no cover; the committee's limit is
said as it is (section 8); nothing of the covered form changes. A choice the documents leave open is marked
**CHOSEN HERE** with its reason. "Step 1" is `DESIGN-BILATERAL-STEP1.md`; where its section 10 differs from the
sections above it, section 10 holds, and so here.

## 0. What step 2 is

Six new scripts and one changed; the default library of 75 does not change. All behind the cargo feature `two`
(S1), in a library of the 75 and the eleven (86), on testnet-10 alone (step 1, 11: the founder's amendment of S1).

| Script | Its one operation | Carries over |
|---|---|---|
| `KpfTPlace2` (changed) | an order enters a registry of two, through an anchor of its own tag | itself: one constant |
| `KpfTChange2` | a statement of kind 2, 3 or 4 on an account of two | `KpfTChange` |
| `KpfTOver2` | a step (kind 3) stated over a statement of the side it steps, which ends | `KpfTCStep` (a statement ended, its bonds back), `KpfTChange` |
| `KpfTStepEnd2` | the end (point 0) of a take on an account of two, answered | `KpfTStepEnd`; the time as `KpfTCEnd` |
| `KpfTStepLiq2` | the end of a step or of a close alone, answered; the account ends | `KpfTStepLiq` |
| `KpfTStepPrice2` | a price point (2i) of a statement on an account of two, answered by a citation | `KpfTStepPrice` |
| `KpfTPass2` | a side handed to a newcomer, the key alone changing | `KpfTPass` |

Served as they are, with no change: `KpfTPoint`, `KpfTStepRow`, `KpfTChangeSettle`, `KpfTChangeLate`,
`KpfTChangeDispute.lapse`, `KpfTCite` (2.2). `KpfTMatch2`, `KpfTOff2`, `KpfTAdd2`, `KpfTBoth2` are as built (1.2).

## 1. A registry of its own (a)

### 1.1 An anchor of two

Today every anchor's state is `blake2b(i9(7))`, and four scripts spend one: `KpfTOpenC` (line 82), `KpfTShardOpen`
(90), `KpfTBidOpen` (100), `KpfTPlace2` (91). So a registry of the library of 80 holds covered accounts, shards,
bids and orders of two under one id, and `KpfTChangeSettle` writes under that id the first entry of any statement
on any of them that nobody disputed (lines 129-144). That is step 1's S2 and S3.

- **An anchor of two** is a slot whose state is `blake2b(i9(28))`. `KpfTPlace2.enters` asks that state (line 91 with
  28 for 7); the three others ask 7 and refuse it at the same line. **CHOSEN HERE: tag 28.** No state begins with
  it (anchors 7, a price's note 9, changes 10, points 11, notes 12, rows 13 and 14, the tree 20 and 21, days 22 and
  23, orders of two 26). 27 is avoided: it is `TwoObj`'s file kind of an account (`two.rs` `encode`), not a state,
  and a reader of the one should not meet the other's number.
- **A registry of two** is a genesis that writes anchors of 28 under one covenant id and nothing else:
  `two_registry_genesis` and `two_registry_check`, which are `thin_build.rs` `registry_genesis` (lines 242-260) and
  `registry_check` (265-282) with that anchor in place of `TObj::Anchor`. The tool places an order only through an
  anchor whose registry it checked so, as `tcmds.rs` `anchor_of` does for a registry of the covered form (F14).
- So no covered account, shard or bid enters a registry of two, and no order of two enters a registry of the covered
  form. A statement is applied under the id of the object it is of (`KpfTChangeSettle` lines 126-181: entry 0 and
  every note under `OpInputCovenantId(j)`), so no statement on a covered account or a shard writes there.

### 1.2 What changes in the five scripts of step 1

| Script | Change | Why |
|---|---|---|
| `KpfTPlace2` | the anchor's state: 28 for 7 (line 91 and its comment) | 1.1 |
| `KpfTMatch2` | none | it reads two orders of one id and holds each to its fields and its value (S2); it never reads an anchor |
| `KpfTOff2` | none | it writes nothing under the id |
| `KpfTAdd2` | none | an addition is at will (15.10) and is refused under a statement by the state (line 78) |
| `KpfTBoth2` | none | a close by both under a statement is refused by the state: the bonds it holds may be a stepper's and a disputer's, third keys whose coins two users' signatures do not pay out |

Compiled again into the library of 86 (`KpfSlot`: "a new operation or a corrected one is a new library"). The
library of 80 and its registry on testnet-10 (`LIVE-33.md`) are left: its one account was closed by both.

### 1.3 What could still write under a registry of two

| Writer | What it writes there | Bound |
|---|---|---|
| `KpfTPlace2` | an order of 26, the anchor again | its owner signs |
| `KpfTMatch2` | an account of 183, what rests of two orders | 3.2 of step 1 and S2 |
| `KpfTAdd2`, `KpfTPass2` | the account again | 1.2, 3 |
| `KpfTChange2`, `KpfTOver2` | a statement (tag 10) on an account of 183 | 2 |
| `KpfTPoint`, `KpfTStepRow`, the three twins, `KpfTChangeLate`, `KpfTChangeDispute.lapse` | a point (11), the statement again, or the account the statement binds | the hash each statement carries |
| **`KpfTChangeSettle`** | **the first entry of `outs` of a statement nobody disputed in its period: any state its claimer said** | `KpfTChange2` refuses notes (flag 2), so this one entry and no other |
| every covered script | nothing: none takes an anchor of 28, a moving part of 183, an order of 26 or a statement of 183 (typed lengths, length lists, kinds; step 1, 1.3; `two2_forms_apart`, 6.4) | unless a state of 171 or 180 stands under the id, which only the row above writes |

So a state no script built stands under a registry of two in one way only: a false statement on an account of
two that nobody disputed (`DESIGN-BILATERAL.md` 10.3, its first row). It holds that account's coins and no other's.
From it a fake order, account or covered object can follow, each with those coins: a fake order matched with a
true one moves nothing from the true one's owner beyond what its fields say (S2); a fake account is refused by
every end and by a hand-over where it holds less than its pot (2.7, 3). Step 4 must still hold each account it
reads two of to its own input's value and fields (step 1, 10, the answer to 8).

### 1.4 The choice

| | Option | Costs | Gains |
|---|---|---|---|
| 1 | anchors of tag 28 in the shared library | one constant | 1.1 |
| 2 | a library of its own, the two family's scripts and the generic ones only | a second set of copies (the generic five, `KpfTCite`, `KpfTSweep`, `KpfTPay`, `KpfTCopy`) and a second library to keep | no covered script exists to act on a fake 171 under the id; the coins at stake are the same |
| 3 | no new registry; S2's checks alone | none | none: S3 stands |

**CHOSEN HERE: 1.** The residue of 1.3 is the same under 2 (the generic statement scripts are in both), and what 2
adds protects only coins a false undisputed statement already took. Step 3 (a shard's owner taking an order) will
spend an order under a registry of two and write a covered account under the shard's: a transaction of two ids,
for its paper.

## 2. Statements on an account of two (b)

### 2.1 The kinds

| Kind on 183 | Who states | What it states | Applied | Held to |
|---|---|---|---|---|
| 2, a take | the side's key | the entry moves to the price stated, the gain to the side's margin; an amount out above its floor | the account goes on; the side's time is written | the side's time |
| 4, closed alone | the side's key | the one leg leaves at the price stated | the account ends: each side its due | the side's time |
| 3, a step (ends the line) | anyone | a side stands below its maintenance; the leg leaves at the price stated, for the liquidation fee | the account ends: that side its due less the fee, the other its due, the stepper the fee | no time; may be stated over a statement of the side it steps (2.4) |

**CHOSEN HERE: the numbers 2, 3 and 4, and the 138 form's `said`** (side, amount, leg left out, 8 bytes each; the
leg's head of 84 bytes and units; rows of 112: `KpfTChange` lines 272-306), told apart from the 138 form by the
length alone (step 1, 1.2). Reason: `KpfTPoint.dispute` takes kinds 2 to 15 (lines 119-123), `KpfTStepRow` kinds 2
to 4 with rows from byte 116 (161, 191-196), and `KpfTChangeSettle`, `KpfTChangeLate`, `KpfTChangeDispute.lapse`
any kind: all serve a statement on 183 as they are. Numbers of their own would need twins of `KpfTStepRow` (2,694
bytes) and `KpfTPoint` (2,667). The tool writes the leg's head and units as for an account no shard covers;
`KpfTStepRow` holds the row of a leg that leaves to them (lines 283-285).

**One futures leg.** An account of two has the count 1 (`KpfTMatch2` writes it; step 1, 1.1). A leg that leaves
(kinds 3 and 4) leaves none, and the account ends in the same statement: the 138 form left an account of no leg
with no end (`DESIGN-BILATERAL.md` 2, "known holes"; `thin.rs` `stepped` keeps an account of the legs that stay,
and `Account::check` refuses none). **CHOSEN HERE: the twins keep their patterns' traces of n rows and hold the
count to 1 by one line each**, so that a leg added by both (4) removes that line and adds the branch where legs
stay.

### 2.2 Which scripts answer

| Point or act | On 138 today | On 183 | Why |
|---|---|---|---|
| stated | `KpfTChange` (138 or 171: line 136; kinds 2-4 of 138: 293-295) | `KpfTChange2` (twin) | the length list; changing it changes the default library |
| a point disputed, a point that lapses, one dismissed | `KpfTPoint` | as it is | the position as a hash; kinds 2-15 |
| a row (2i - 1) | `KpfTStepRow` | as it is | the position as a hash; kinds 2-4 |
| a price (2i) | `KpfTStepPrice` (138, 171, 180: line 145) | `KpfTStepPrice2` (twin) | it hashes the position from the terms, the root and a moving part of a listed length |
| the end (0) of a take | `KpfTStepEnd` (138: line 144) | `KpfTStepEnd2` (twin) | the time a side; held and pot (2.7) |
| the end of kinds 3, 4 | `KpfTStepLiq` (138: line 146) | `KpfTStepLiq2` (twin) | the account ends with payments |
| applied, late, lapsed whole | `KpfTChangeSettle`, `KpfTChangeLate`, `KpfTChangeDispute.lapse` | as they are | kind-blind; `KpfTChangeDispute.dispute` is kind 1 alone (line 104), and 183 has none |
| a price cited | `KpfTCite` | as it is | the leg's committee and market, the statement's time (`KpfTStepPrice` 258-264) |

A twin carries its pattern's lines, types its moving part `byte[183]`, and drops the branches of kinds it does not
take (`KpfTStepPrice`'s covered rows of 256 bytes and its shard's seed: lines 160-165, 189-196, 250-257).

### 2.3 The time a side (M1, 12.1)

- **The rule is 14.2's, a side at a time.** A take or a close alone by side X is stated at or after X's time (A's
  at 166, B's at 175: step 1, 1.1). A take writes, at X's place, its own time and twice the longest a statement
  lives: `t0 + 2 (lateness + 2 dispute periods)` (`KpfTCEnd` line 298, the lateness at 94 and the period at 103).
  The other side's time is left as it is. A step is held to no time and writes none. A statement that is ended
  (late, lapsed, answered wrong, stepped over) writes no time (14.2: "stating again at once costs a bond each
  time").
- **CHOSEN HERE: checked when stated.** `KpfTChange2` reads the side said (`said` 0..8) and, for kinds 2 and 4,
  refuses a claimer that is not that side's key or a time `t0` before that side's time. A statement lands within
  its lateness of `t0` or `KpfTChangeLate` ends it (lines 104-108), so `t0` is no earlier than the chain allows.
  `KpfTCEnd` checks at the end (line 301), which costs a dispute where a statement before its time is stated; here
  it is refused at once and costs nobody. The end twins keep their patterns' check of the key, and `KpfTStepEnd2`
  holds the time written.
- **What it gives.** Between two statements of X the account is free for at least as long as X's statement was held,
  so X keeps the other from stating for one statement's life at the most; with 2.4, X keeps nobody from stepping it
  at all. Two sides of one owner keep their account under statements for good, which harms nobody but a cover's
  seller, and there is none (12.1; decision 5).

Which operations are held to which time (S5's question):

| Operation | Time at will (85) | A side's time | Writes |
|---|---|---|---|
| an addition (`KpfTAdd2`) | yes (15.10) | no | the time at will |
| a hand-over (`KpfTPass2`) | yes (15.1, N1) | no; the newcomer inherits it | the time at will |
| a take (kind 2) | no | the claimer's | the claimer's time, when applied |
| closed alone (kind 4) | no | the claimer's | nothing: the account ends |
| a step (kind 3), plain or over a statement | no | no | nothing: the account ends |
| closed by both (`KpfTBoth2`) | no | no | nothing |
| a dispute, an answer, an application, a lapse, a late end | no | no | as 14.1 |

A cure (an addition that undoes a stated step) is not in step 2: an addition is refused under a statement.

### 2.4 A step stated over a statement of the side it steps

A loser below its maintenance can state a take of nothing or a close alone of its own and hold the step off for a
statement's life; under a silent quorum, for as long as it restates (`DESIGN-BILATERAL.md` 10.5, D10). 12.1 asks
that a step "is stated over a statement of the side it steps". Three ways:

| | How | Costs |
|---|---|---|
| (i) nested | the step's statement keeps the one under it, which comes back where the step is answered wrong | every script that restores `position` (`KpfTPoint.lapse`, `KpfTStepRow`, the ends, `KpfTChangeLate`, `KpfTChangeDispute.lapse`) twinned; a statement brought back after its own period would be late by `KpfTChangeLate`'s rule |
| (ii) ended, bonds back | the step ends the statement under it, whose bonds go back, and stands on the account as it was | Q7 (14's review 48): a wrong step ends a right statement for its stepper's bond |
| (iii) none | the time a side alone (14.2) | a loser holds its step off for one statement's life, and under a silent quorum for good |

**CHOSEN HERE: (ii), as `KpfTCStep` ends a statement of the account it steps** (lines 292-329, 377-386, 453-470;
its reviewed findings F89, F90, F93, F112, F113 in `docs/spec/scripts/KpfTCStep.md`). It is the reviewed pattern of
"a step over a statement", and (i) twins five generic scripts. What Q7 costs here, said as it is: anyone may end a
right take or close alone of side X by stating a wrong step over it, for the stepper's bond (at least 0.2 KAS:
2.5), which an answer finding the step wrong at point 0 takes from it (half to whoever answered, the rest to the
copy: `KpfTStepLiq.ends`, its verdict 0); X has its bond back at once and states again at once, its time
unwritten; it loses the fees and a lateness. Only statements of the side stepped are stepped over, and only by a
step on that side.

`KpfTOver2.over(who, ageb, slotLen, fixed, moving, was, disp, t0, said, outs, claimer, form, s)`:

- **Under it:** the object holds the statement `c0 = blake2b(i9(10) + push(position) + was)` (`disp` empty) or a
  point of it, `blake2b(i9(11) + push(c0) + disp)` (`disp`: the disputer's push and the point's, 42 bytes: as
  `KpfTCStep` line 321). `position = blake2b(push(fixed) + moving)`, `moving` of 183 bytes. `was` is the statement's
  fields after its position, 153 bytes (kind, time, two hashes, bond, claimer, period, lateness, held), whose nine
  push bytes the script checks (T28-5: no trust in push bytes it did not build); it builds the tag and the
  position's push itself. One argument in place of ten keeps the entry at 13 arguments (the 244 places: 5.2).
- **Of the side stepped:** its kind is 2 or 4, its claimer is the key of the side the step names (`said` 0..8). Not
  over a step, not over the other side's statement.
- **In its time:** a statement that stands as stated (its lateness below `LATE_AGAIN`) landed within its lateness
  of its time; one that did not is `KpfTChangeLate`'s first, for half its bond (F105). **CHOSEN HERE**, so that a
  step over it is no way to give a late claimer its whole bond back.
- **The bonds back,** as `KpfTCStep`: the claimer's to its key at `outputs.length - 1 - 4j`, a disputer's to its key
  at the one before; each is at least 0.2 KAS (2.5), so each is payable. The account holds `held' = value - form x
  bond` (form 1 standing, 2 disputed; `KpfTCStep` lines 325-328).
- **The step:** what `KpfTChange2` asks of a kind 3 (2.5, 5.1), signed by its claimer, written as
  `changeHash(position, 3, t0, blake2b(said), blake2b(outs), bond, claimer, period, lateness, held')`, one input
  and one output under the id, holding `held'` and the step's bond. It is then the same object a plain step is, and
  is answered, applied or ended by the same scripts; answered wrong, the account comes back with no statement.

### 2.5 Bond, dispute period, lateness, payment places

| | Rule | From |
|---|---|---|
| bond | the pot at the account's bond rate, rounded down; **at least a note's least, 0.2 KAS** | `KpfTChange` line 190; the floor as kinds 7-9 (lines 209-210): F100, F102 |
| dispute period | the account's (103), 1 to 864,000 DAA, the template's | step 1, 3.2 row 8 |
| lateness | the account's (94), the terms', below 499,999,999,999 | `KpfTChange` lines 169-174 |
| life | disputed only by a dispute that lands by `t0 + lateness + period`; at most the lateness and two periods from `t0` | 14.1; `KpfTPoint` 132-138 |
| a point nobody answers | lapses: both bonds back, the account as it was (kinds 2-4) | `KpfTPoint.lapse` 201-212 |
| applied | the entries of `outs`: the first at the object's own index, the others from `outputs.length - 1 - 4j` down, then the claimer's bond | `KpfTChangeSettle` 129-193 |
| answered | a right point: the disputer's bond lost, a quarter each to the claimer and whoever answered (half to the claimer where a quarter is below 0.1 KAS); a wrong one: the claimer's lost, half to whoever answered, the disputer's back; at the last places from `-4j`, the rest to the copy | `KpfTStepEnd.ends` 71-137 |
| notes (flag 2) | refused when stated: no note of an account of two is applied by anything | 1.3 |

**CHOSEN HERE: the floor of 0.2 KAS** for every statement on 183: below it half a bond is no output a block takes
(F102, "left for an account no shard covers": 15.8), and a false step by a key of the stepped side's would cost
less than a round's fees (F100).

### 2.6 What each side's cushion and price mean, in each

The cushion A keeps is at 130 (what B asked of A) and B's at 121; the prices are at 139 (A's) and 148 (B's).

| Operation | The cushion | The price promised |
|---|---|---|
| a take (2) by X | X's floor is the larger of `rate_up(worth, maintenance + tolerance)` at the price stated and the cushion the other asked of X, no more than X's due (`KpfTStepEnd` lines 229-254; `thin.rs` `Account::floor`). Both cushions are carried unchanged | carried unchanged, read by nothing (decision 1: "carried through every move"; 11.1's condition: a take moves an entry and leaves asks as they were) |
| closed alone (4) by X | not read: X stands at its maintenance and the tolerance more, or the other below its maintenance less the tolerance (`KpfTStepLiq` 308-320) | not read: the end has a price (11.1's condition) |
| a step (3) on X | not read: X is below its maintenance less the tolerance (`KpfTStepLiq` 300-307); a step is due at the maintenance, what a side brought above it was its own choice (decision 1) | not read; the line ends |
| a step over a statement | as a step | as a step |
| a hand-over (section 3) | the newcomer is held to the cushion the stayer asked, and the stayer to the one the leaver asked | each side's, carried; the newcomer's is the leaver's |
| an addition | unchanged | unchanged |

- **The take's floor holds the tolerance.** A take stated at the edge of the tolerance moves at most the tolerance
  of the worth into the taker's margin, and the taker keeps that much beyond the maintenance (`KpfTStepEnd` line
  233). At the committee's price its counterparty is due no less. 16.3's band is for a shard that pays out what a
  mark asks; here the gain stays in the pot behind its floor.
- **After a take the price promised is no longer what the taker's margin covers.** A that took its gain down to the
  cushion B asked is bust at its new entry less that cushion, above the price B was promised. That is decision 1's
  cost as 11.1 states it ("a winner's gain below its counterparty's promise" is usable); the price is for moves
  (step 4), and step 4 must not read it as covered after a take (9, question 3).
- **A side between its maintenance less and more the tolerance** can neither close alone nor be stepped: the 138
  form's rule (`KpfTStepLiq` 305 and 317). It adds, hands its side on, or waits for the price.

### 2.7 Small payments, and an account holding less than its pot

- **A take** pays its amount where it is above nothing. **CHOSEN HERE: `KpfTChange2` refuses an entry of `outs`
  paying below 0.1 KAS (`PAY_MIN`) or writing the account below a note's least.** A statement whose outputs no block
  takes is applied by nothing, landed in time, and is kept standing by a claimer that answers every dispute: it
  would hold the account for good, the other side stating nothing and only a step going over it.
- **An end** (kinds 3, 4) writes, in this order, A's payment, B's, the stepper's fee, each where it is 0.1 KAS or
  more. **CHOSEN HERE: what no entry pays is whoever applies's**, as `KpfTCStep` (a payment below a note's least
  "is whoever steps's", and its fee "is no output"): `KpfTChangeSettle` holds no output for it, and the one who funds
  the application has it in its change. An end with no entry of 0.1 KAS or more cannot be stated; its two close
  by both.
- **What the account holds beyond its pot** (a sender's or an adder's surplus: `KpfTMatch2` line 267, `KpfTAdd2`
  line 114 ask "at least") goes with the account in a take, and to whoever applies in an end.
- **CHOSEN HERE: every end twin answers wrong where `held` is below the pot, and `KpfTPass2` refuses such an
  account.** No script that builds an account of two writes one (step 1, 3.2 row 14; 4), so it is a state no script
  built (1.3), and nobody is paid out of coins it does not hold.

### 2.8 The tick

A statement on 183 is stated by the tool at the feed's last tick (15.23; `exec-accounts --tick-log`): `t0` is the
tick's DAA and the price the feed's reading at it. A watcher reads the same tick and disputes only beyond the
tolerance: two readers of a tick of 20 DAA were 7.27 basis points apart at the 99th of a hundred and 15.54 at the
most, so a tolerance of 25 holds and 10 does not (12.2). The answer cites the committee's price of `t0`
(`KpfTStepPrice` line 264). The tool states only where the last tick is younger than half the lateness (15.23: a
tick of 100 does not fit a lateness of 100), and says so where a template's lateness is below two ticks or its
tolerance below 25 basis points.

## 3. A hand-over of a side (c)

`KpfTPass2.pass(who, ageb, slotLen, fixed, moving, side, to, f, s, t)`, as `KpfTPass` (15.1, built and reviewed in
rounds 55 to 58):

| | Rule | From |
|---|---|---|
| who signs | the side's key (`s`) and the newcomer `to` (`t`), each the whole transaction; the one that stays does not | B5; `KpfTPass` lines 117-120; N11 |
| what changes | the key at the side's place, and the time at will; nothing else: margins, the leg and its entry, both cushions, both prices, the count, both times | B5: "the key alone changing"; `KpfTPass` line 128 |
| the time at will | an input `f` landed at or after it; written as the later of it and the account's input's landing and the lateness | 15.10; `KpfTPass` 107-115; N1, F104 |
| not to | either key of the account (**CHOSEN HERE**): the other side's makes an account of one owner (`Two::check`), the leaver's own moves only the time at will, for nothing | step 1, 3.2 row 3 |
| not under a statement | the state is the account's (`blake2b(push(fixed) + moving)`) | `KpfTPass` header: "an account under a statement [is another object]" |
| not of less than its pot | the account's input holds at least its two margins | 2.7 |
| what is paid | the price the two agree, in plain coins in the same transaction, which both sign or neither; no script holds it | `KpfTPass` header; 15.1 |

- **CHOSEN HERE: refused under a statement**, not carried with it. A statement binds its claimer's key and pays its
  bond there (`changeHash`); a hand-over over one would be a new form of every statement. With the time a side a
  hand-over waits one statement's life at the most (B10).
- **What the newcomer inherits**: the side's margin (it pays the leaver for it, or is paid where the side lost), the
  cushion the stayer asked of the side, which it is held to in a take, the cushion the leaver asked of the stayer,
  which is now its own, the price the leaver was promised, and the side's time (15.1: "a hand-over is no way round
  it"). Its signature is its consent to the cushion it is held to (S4's `keep` is an order's; there is no order
  here); the tool shows both cushions as rates of the worth at the newcomer's price before it signs.
- **The one that stays is no worse** at any price: the pot, the entry and the cushions are those that were, so its
  due is (9.2: "a hand-over, the key alone changing, is the case where the margin and the entry are those that
  were"). What it gets is another key to face: who signs a close by both, states, disputes (C3). No price is read,
  no entry is struck again (F41 does not arise), no margin moves (F12, F18 do not), no pot is split (F15, F16 do
  not): what the frozen `KpfTReplace`, `KpfTNovate` and `KpfTLeave` (`thin.rs` `replaced`, `novated`, `left`) had to
  hold with asks is not asked.
- **Who pays for sending it** (11.2: "not said"). **CHOSEN HERE: the newcomer funds** the fee and the copy's 0.002
  KAS, as it wants in. The newcomer signs first, the leaver last and lands it (15.1, N5); the newcomer's tool moves
  its coin where it is not landed within a number of blocks. `two-pass` is the first command of the family written
  partly signed (`--partial`).
- **A price below nothing** (a side that lost handed on, its leaver paying the newcomer to take it) is the same
  transaction with the leaver's coins in it.

## 4. A leg added by both signatures (d)

The founder asked whether six legs between the same two are possible. **Yes, by both signatures; recommended
later, not in step 2.**

- **The candidate**, `KpfTLegAdd2.add(who, ageb, slotLen, terms, root, moving, leg, ca, cb, sa, sb)`: both keys sign
  the whole; one futures leg of 111 bytes appended to the chain (the root takes one hash), the count one more and
  at most six (14.2's six, against Q9), the leg held to its bound (F56: `leg_size_ok`); the cushions written as the
  two sign them; the coins added by either in the same transaction; the times and the prices as they were. The
  pattern is the 138 form's `KpfTLegAdd` (1,059 bytes; `ARCHITECTURE-CLEARING.md` 6a, line 443; out of the library
  by 14.8 and 14.10) and `KpfTJoinC`'s "equal in everything else" (N8). Option legs are refused (no last day: 4b).
- **What it costs.** About 1,100 bytes of script; a statement and an answer 112 bytes more a leg (4b: 2,950 bytes
  stated at two legs, 3,286 at five); the sum of six legs at their limits held by the tool (F58: no script has the
  sum). A step on a side of several legs takes one leg at a time, each a statement's life, until the side stands
  above (4b), which is slower in a jump than one step that ends the line.
- **What (b) and (c) must then read.** `KpfTStepEnd2` and `KpfTStepPrice2`: nothing more (their patterns read n
  rows; the line holding the count to 1 goes). `KpfTStepLiq2`: a leg that leaves while others stay, so the account
  goes on (entry 0, flag 0: the legs that stay at the prices stated, the count one less, the margins less the fee),
  beside the end of the last leg; and which leg a step names (the 138 rule lets the stepper name any:
  `KpfTStepLiq` lines 226-242). `KpfTChange2`, `KpfTOver2`, `KpfTPass2`: nothing (the fixed part is a hash). The
  prices promised: one leg's notion; an account of several legs carries them unread, and step 4 takes accounts of
  one leg alone.
- **Why later.** Step 2's twins and the time a side are new and unread; a branch where legs stay doubles the end of
  kinds 3 and 4 and every M1 case. **CHOSEN HERE: a step of its own (2b), after step 2 is read at the engine**, on
  its own paper; 13 cuts "several legs by nobody's signature", not by both.

## 5. The scripts (e)

### 5.1 Each, its entries, its size

Sizes are the patterns' compiled bytes (`contracts/artifacts/manifest.json`) and an estimate; to be measured.

| Script | Entries (and `release(l, k)`) | Pattern | Estimate |
|---|---|---|---|
| `KpfTPlace2` | `place(who, ageb, slotLen, tpl, owner, way, left, limit, margin, tip, ask, keep, least, endAt, s)` | itself, 841 | 841 |
| `KpfTChange2` | `state(who, ageb, slotLen, fixed, moving, kind, t0, said, outs, claimer, form, s)`, 12 arguments | `KpfTChange` 1,907 | 1,450 (draws, calls, covered kinds out; the time, the key, the entries' values in) |
| `KpfTOver2` | `over(...)` as 2.4, 13 arguments | `KpfTCStep`'s statement and bonds, `KpfTChange`'s kinds 2-4 | 1,800 |
| `KpfTStepEnd2` | `answer(who, ageb, slotLen, terms, root, moving, t0, said, outs, bond, claimer, window, late, held, dkey, point, at, rkey, verdict)`, 19 | `KpfTStepEnd` 1,955 | 2,150 (the time, held, the count) |
| `KpfTStepLiq2` | `answer(...)` as `KpfTStepLiq`, with `kind`, 20 | `KpfTStepLiq` 2,488 | 2,700 (the payments of an end; the shard's `asked` out) |
| `KpfTStepPrice2` | `answer(...)` as `KpfTStepPrice`, 23 | `KpfTStepPrice` 1,838 | 1,600 (the covered branch out) |
| `KpfTPass2` | `pass(who, ageb, slotLen, fixed, moving, side, to, f, s, t)`, 10 | `KpfTPass` 614 | 750 (a side, two keys refused, held) |

Every one begins with the ten bytes `KpfTCopy` asks, has `release`, and is commented by `contracts/COMMENTS.md`
(`tools/check-sil-comments.py`); the findings go to `docs/spec/scripts/KpfTChange2.md` and `KpfTOver2.md`.
Transactions, estimated from 4a, 4b and 15.6: a statement of one leg about 2.9 kB; applied 2.6; its end answered
3.7; a price answered 7.9 (a citation); a step over a statement 3.3; a hand-over 1.8.

### 5.2 The 244 places of the stack

`KpfTMatch2` asked 245 of the engine's 244 at 24 arguments and was written again (step 1, 11). The twins carry
patterns that compile at their counts (19, 20, 23), with lines added: where one goes past, its helpers are written
out in blocks that keep their locals to themselves, as `KpfTMatch2` lines 146-149 and 161-164. `KpfTOver2` takes the
statement under it as one argument (2.4) for that reason. A test holds each entry's count and size (6.4).

### 5.3 What each refuses

- `KpfTPlace2`: what step 1 lists (its section 6, with S2, S8), and an anchor whose state is not `blake2b(i9(28))`
  (1.1).
- `KpfTChange2`: a moving part not of 183 bytes (by type; step 1, 1.2); a state not the slot's; a kind not 2, 3 or
  4 (kind 1 is of a position, 5 and up of shards and covered accounts: `KpfTChange.md`); a `form` that does not
  close the fixed part (`KpfTChange` lines 151-153); a time below nothing or at 500,000,000,000 and up (158-161); no
  signature of the claimer over the whole (163-167); a lateness out of range (169-174); for kinds 2 and 4, a claimer
  not the key of the side said, or a time before that side's (2.3); a side not 1 or 2; a `said` not of the
  length and form of kinds 2-4 (272-306); `outs` not one to four entries of 41 bytes, a first flag not 0 or 1, a
  later one not 1 (no note: 1.3); an entry paying below 0.1 KAS, or a flag 0 entry below 0.2 KAS (2.7); a bond
  below 0.2 KAS (2.5); the object not going on as the change holding its bond more (327).
- `KpfTOver2`: an object holding neither a statement nor a point of one of the account shown (2.4); `was` not 153
  bytes or a push byte of it wrong (T28-5); a statement under it of a kind not 2 or 4, or whose claimer is not the
  key of the side the step names (12.1); one that stands as stated and landed out of its time (F105); the old
  bonds not paid to the claimer's and the disputer's keys at their places (`KpfTCStep` 377-386, 453-470); all that
  `KpfTChange2` refuses of a kind 3; `held'` other than the value less the old bonds; not one input and one output
  under the id.
- `KpfTStepEnd2` (answers wrong): what `KpfTStepEnd` finds wrong (lines 208-273: no row, a leg left out, the chain
  not the root's, a worth below nothing, a claimer not the side's key, an amount below nothing, a margin below
  nothing, the side below its floor, `outs` not exactly the account and the amount); a count not 1; `held` below the
  pot (2.7); a time `t0` before the side's; a time written other than `t0 + 2 (lateness + 2 periods)` at the side's
  place, or the other side's touched (`KpfTCEnd` 291-303). It refuses a point not 0, a state not the point's
  (`KpfTStepEnd` 179-186), as its pattern.
- `KpfTStepLiq2` (answers wrong): what `KpfTStepLiq` finds wrong (lines 207-341, for kinds 3 and 4); a count not 1
  or a leg named not 1; `held` below the pot; for kind 4, a time before the side's; `outs` other than the end's
  payments of 2.7, in that order, with no entry 0 of flag 0.
- `KpfTStepPrice2`: what `KpfTStepPrice` refuses for kinds 2-4 (lines 186-292: a citation not of the library's
  `KpfTCite`, not of the leg's committee and market or of `t0`, a spread beyond the tolerance), and a moving part
  not of 183 bytes.
- `KpfTPass2`: what 3's table says; a side not 1 or 2; any byte changed but the key and the time at will; not one
  input and one output under the id, or the output holding less than the input.

## 6. The Rust side (f)

### 6.1 The model: `crates/kpf-protocol/src/two.rs` (feature `two`; nothing in `thin.rs` or `covered.rs` changes)

- Constants: `ANCHOR_TWO_TAG = 28`, `TWO_BOND_MIN = 20_000_000`; `KIND_ACCOUNT_TAKE`, `_LIQ`, `_LEAVE` and
  `LATE_AGAIN` from `thin.rs`; `PAY_MIN` and `NOTE_MIN` as they are.
- `Two::trace(a)`, `Two::form()` by `thin.rs` `row_after` and the leg's bytes; `Two::time_of(side)`,
  `Two::next_time(t0)` (2.3); `two_bond(pot, bond_bps)` (2.5).
- `Two::take(side, amount, a, t0, held) -> Result<(Stated, ATake)>`; `Two::leave(side, a, t0, held)`;
  `Two::liq(side, a, t0, held, stepper)`: the model's statements, refusing what `KpfTChange2` refuses.
- `Two::took(side, amount, rows, t0) -> Option<Two>`; `Two::ended(kind, side, rows, claimer) -> Option<TwoEnd {
  pay_a, pay_b, fee, to_applier }>` (2.7); `Two::end_right(kind, tk, claimer, outs, held, t0) -> bool`, the twins'
  arithmetic; `Two::wrong_point(kind, tk, claimer, outs, held, c, t0) -> Option<i64>`, the end first, then the rows
  by `thin.rs` `Account::rows_wrong_point_by` on a shell `Account` of no shard (it reads the legs and the
  tolerance alone).
- `Two::over(under: &Stated, disp: Option<([u8; 32], i64)>, side, a, t0, stepper) -> Result<TwoOver { step: Stated,
  tk: ATake, back: Vec<([u8; 32], i64)> }>` (2.4).
- `Two::passed(side, to, landed, f_landed) -> Result<Two>` (3).
- `TwoObj` gains an anchor of two (file kind 28), a statement on an account of two (29) and a point of one (30).

### 6.2 Builders: `crates/kpf-protocol/src/two_build.rs`

`two_registry_genesis`, `two_registry_check` (1.1); `two_lib_genesis` writes the 86 (`two_artifacts.rs` `TWO`
grows from five to eleven); `two_state`, `two_over`, `two_point` (`KpfTPoint.dispute`), `two_answer_end`,
`two_answer_liq`, `two_answer_row` (`KpfTStepRow`), `two_answer_price` (`KpfTStepPrice2` beside a `KpfTCite`),
`two_settle`, `two_late`, `two_lapse`, `two_dismiss`, `two_pass`. Each builds one transaction and returns what it
wrote; the tests and the commands verify it at the engine (step 1, 11: "the builders do not verify").

### 6.3 Commands (`crates/kpf-cli/src/twocmds.rs`; testnet-10 alone, as step 1)

```
  two-lib          as step 1, a library of 86 and a registry of anchors of two (tag 28)
  two-take         --account FILE --side a|b --amount KAS (--tick-log FILE | --t0 DAA --price KAS) --key K
                   a gain taken out above the side's floor; refused before the side's time
  two-leave        --account FILE --side a|b (--tick-log FILE | --t0 DAA --price KAS) --key K
                   the account closed alone at the price stated; each side is paid its due once it is applied
  two-liq          --account FILE --side a|b (--tick-log FILE | --t0 DAA --price KAS) --key K   anyone: a step of
                   a side below its maintenance; the account ends. Over a statement of that side where one stands
  two-dispute      --stated FILE --point N --key K       two-answer --point FILE [--cite FILE]
  two-settle | two-late | two-lapse | two-dismiss   --stated FILE | --point FILE
  two-pass         --account FILE --side a|b --to KEY --price KAS [--partial FILE] --key K   the side and the newcomer
                   sign; the newcomer funds and pays the leaver; the one that stays is not asked
  two-watch        --account FILE (--tick-log FILE) [--do dispute,answer,settle]   one pass over one account: what
                   stands on it, judged at the feed's tick, and what the user's tool sends of it
```

**CHOSEN HERE: the names of the covered family's commands with `two-`** (`acct-take`, `acct-leave`, `acct-liq`,
`acct-pass`, `stated-*`: `lib.rs` lines 724-739). The loop over a registry (`exec-accounts --do` for accounts of
two) is step 3's, with the board; `two-watch` is one account, one pass. `two-close` (step 1) refuses an account
under a statement, and says which.

### 6.4 Tests at the engine (`crates/kpf-protocol/tests/two_step2.rs`; the commands in `kpf-cli/tests/two2_cli.rs`)

- `two2_registry`: an order is placed through an anchor of 28; `KpfTOpenC`, `KpfTShardOpen`, `KpfTBidOpen` shown it,
  and `KpfTPlace2` shown an anchor of 7, each fail at its anchor's line; `two_registry_check` refuses a genesis
  with any other output.
- **`two2_forms_apart` (T28-1's test)**: every script of the 86 is given real arguments for each form (an anchor of
  7 and of 28, an order of 26, moving parts of 138, 171, 180 and 183, a statement and a point on each), and the
  engine's trace says where each run stops: a form a script does not take fails at that script's size or state
  check and at no line before it; a form it takes goes past that check; `KpfTChange`, `KpfTStepEnd`, `KpfTStepLiq`,
  `KpfTStepPrice` stop at their length lists on 183, the twins at their types on the others; the generic five
  serve a 183 statement to the end.
- `two2_state`: `KpfTChange2` states kinds 2, 3, 4, the bond at the pot's rate and at 0.2 KAS at the least; refuses
  kind 1, 5 to 15, a note, an entry a sompi below 0.1 KAS, a `said` of another length or form, an unsigned one.
- `two2_time`: a take of A applied writes A's time to the DAA and leaves B's; A's take or close before it is refused
  when stated, a DAA after it taken; B states at once; a step on A at once.
- `two2_take`: a take applied: margins, the entry at the price stated, cushions and prices unchanged, the amount to
  A; model and engine to the sompi.
- `two2_take_floor`: A takes down to the larger of the maintenance with the tolerance and B's cushion and not a
  sompi more, and B the mirror (T28-4: both sides varied).
- `two2_take_answers`: the end of a right take disputed is answered right (the disputer's bond out, the quarters at
  their places); a take a sompi over is answered wrong (the account back, the claimer's bond out).
- `two2_leave`: A closes alone: A paid at the object's index, B from the end, the bond back; answered wrong where A
  is below its maintenance with the tolerance and B is not.
- `two2_liq`: a step on A below its maintenance ends the account: A its rest less the fee, B its due, the stepper
  the fee; one at the maintenance is answered wrong.
- `two2_small`: a payment below 0.1 KAS is no entry and is whoever applies's; a statement with such an entry is
  refused; an end with none of 0.1 KAS cannot be stated.
- `two2_bust`: the loser past its margin: the winner closes alone for the pot; a step pays no fee.
- `two2_over`: a step over A's take standing, and over A's take disputed: the claimer's and the disputer's bonds at
  their places, the step's statement holding the account's coins and its own bond.
- `two2_over_refused`: over B's statement, over a step, over a late statement, `held'` or a bond a sompi off, a bond
  not paid back, a push byte of `was` changed, unsigned.
- `two2_over_wrong`: a step over A's right take, answered wrong: the account comes back with no statement, and A
  states again at once.
- `two2_points`: a row point answered by `KpfTStepRow` as it is, a price point by `KpfTStepPrice2` with a
  citation, right and wrong; `KpfTStepPrice` refuses it.
- `two2_lapse_late_dismiss`: on 183 as on 138: a point nobody answers lapses with both bonds back, a late statement
  is ended for half its bond, a dispute after the last time is dismissed.
- `two2_held`: an account holding a sompi less than its pot (built by hand) is answered wrong at every end and
  refused by `KpfTPass2`.
- `two2_pass`: A's side handed to N, both sign and B does not; the key alone changes; the time at will written;
  the leaver paid in the same transaction.
- `two2_pass_refused`: without A's or N's signature, to B's key or A's own, under a statement, an input landed a
  block before the time at will, any other byte changed, a sompi less held.
- `two2_pass_stayer`: at 2,000 random prices B's due, cushion and price are the same before and after.
- `two2_pass_then`: N states only from A's time on, and A's key no longer states or signs a close.
- `two2_random`: 1,000 random accounts and prices, each kind: the model's statement is right at every point, and
  each with one number off by one has a wrong point that its script finds (as `thin_account.rs`).
- `two2_silence`: a price point nobody answers lapses and A states again: the committee's limit, asserted as it is.
- `two2_story`: placed, matched, added, a take, a hand-over, a step over a statement answered wrong, a close alone
  applied: coins in are coins out less the fees and 0.002 KAS a copy.
- `two2_library`: the library of 86 passes `lib_check`; `KpfTCopy` copies each new script; each entry's count of
  arguments and compiled size held to what is pinned.

## 7. What step 2 does not do, and where a reviewer should look first (g)

**Not done, by 13**: the board over both forms and a shard's owner taking an order nobody met (step 3, with the
loop over a registry); going out of the middle (step 4); a step that hands the loser's side on (step 5); a cover
(decision 5); a shard's side to a user without both signatures; several legs (4: 2b); an option leg; a cure of a
stated step; a hand-over over a statement; anything of the covered form.

**Hazards, the first to look at.**

1. **`KpfTOver2`** (2.4): the bonds it pays back and where; `held'`; that what it writes is the same object a plain
   step is; Q7's cost as said.
2. **The time a side** (2.3): checked when stated and written by the end; a statement that is ended writes none;
   the newcomer inherits it.
3. **The ends** (2.7): payments below 0.1 KAS to whoever applies; `held` against the pot; no entry 0.
4. **Kinds 2 to 4 on two lengths.** The same numbers on 138 and 183, told apart by the length. Every script that
   takes a statement's state with the kind as an argument is to be read for what it does with a 183's: `KpfTPoint`,
   `KpfTStepRow`, `KpfTChangeSettle`, `KpfTChangeLate`, `KpfTChangeDispute`, and the covered answers that take a
   kind (`KpfTCEnd`, `KpfTCRow`, `KpfTCStep` and those of kinds 5 and 10 to 15), which type 171 or fix their kinds.
5. **What still writes under a registry of two** (1.3): `KpfTChangeSettle`'s entry 0 of an undisputed statement.
6. **A hand-over** (3): the two keys refused, held against the pot, the time at will; who has the option (N5).
7. **The stack** (5.2) and storage mass: an end writes up to three payments and the bond; a step over a statement two
   bonds besides.
8. **The dead band** of 2.6: a side between its maintenance less and more the tolerance.

## 8. When step 2 is done (h)

Step 1's limit, as it said it: "an account of two ends by both signatures alone: a side that will not sign holds
the other's margin". With the library of 86 on testnet-10, none of the following asks the counterparty's signature:

- **An end.** Either side ends the account alone at a price it states (kind 4), where it stands at its maintenance
  with the tolerance or the other below its own less the tolerance. Anyone ends it by a step (kind 3) where a side
  is below its maintenance less the tolerance. Each is paid its due (`clamp(margin + gain, 0, pot)`) once the
  statement is applied: after its lateness and a dispute period where nobody disputes, and no later than its
  lateness and two dispute periods from its time where every dispute is answered (14.1).
- **A gain** above the side's floor is taken out (kind 2), at the same wait.
- **A way out to another**: a side is handed to a newcomer that signs (section 3), in one transaction and with no
  wait but the time at will: a lateness after the last addition or hand-over (15.10).
- **What the counterparty can still do**: hold a side's statement off for one statement's life with its own (2.3);
  dispute, for a bond each round that a right answer takes from it; hold a loser's step off not at all (2.4).

What it does not change, said as it is:

- **The committee** (decision 4). A quorum that lies takes the margins of every account it faces; one that is silent
  leaves a disputed price point unanswered, the point lapses with both bonds back (2.5), and a counterparty that
  disputes again holds a side's end off for as long as the silence lasts.
- **Somebody watches.** A false statement of the counterparty's that nobody disputes within its period is applied
  (10.3, its first row); `two-watch` is a pass the user runs, not a loop.
- **Coins to state with.** A side that states posts a bond of the pot at the bond rate, at least 0.2 KAS (a tenth of
  the pot at the tool's 1,000 basis points); an account whose every payment would be below 0.1 KAS is ended by both.
- **What a winner is paid** is the pot and no more (4b; decision 5); at a step the winner's line ends (decision 3).
- **A side in the dead band** of 2.6 waits, adds or hands its side on.

## 9. Open for the reviewer

1. Is (ii) of 2.4 (the statement under a step ended, its bonds back) right against Q7, or is a wrong step over a
   right statement to cost its stepper more than its bond?
2. Is the time a side checked when stated (2.3) sound against every way `t0` can be said, beside `KpfTChangeLate`?
3. Should a take write the counterparty's price promised again, to what the taker's floor covers at its new entry,
   so that step 4 can read it after a take (2.6)?
4. Are kinds 2 to 4 on two lengths (2.1) safe in every script that takes a statement's state with its kind, or
   should statements on 183 have kinds of their own and twins of `KpfTStepRow` and `KpfTPoint`?
5. Is "whoever applies" the right owner of what an end does not pay (2.7), or should it go to a side?
6. Does anything but `KpfTChangeSettle`'s entry 0 write under a registry of two (1.3)?
7. Should `KpfTPass2` go over a statement of the stayer's, the newcomer taking the leaver's place in nothing stated?
8. Is a bond floor of 0.2 KAS (2.5) enough where a wrong step over a statement costs its target a lateness?
9. Should the dead band of 2.6 be closed in this form (a close alone below the maintenance paying the fee to the
   other side), or left as the 138 form has it?
10. Is 2b (a leg added by both) to come before step 3, or after step 4?

## 10. The review of this paper, and what it changes (2 December 2026; one reviewer, on paper; U1 to U6)

Verdict: step 2 is not built as written above; it may be built **at the engine** with the changes of this
section. **Where this section and the sections above differ, this section holds.**

**Found sound** (so not to be done again): tag 28 is free, and only `KpfTBidOpen`, `KpfTOpenC`, `KpfTPlace2` and
`KpfTShardOpen` spend an anchor; kinds 2 to 4 on two lengths are safe (every script that rebuilds a position
from a moving part takes it by type or by a list of lengths; `KpfTPoint`, `KpfTStepRow`, `KpfTChangeSettle`,
`KpfTChangeLate` read no byte of the moving part; `KpfTChangeDispute` takes kind 1 only; `KpfTStepRow` answers
a point beyond the trace as right, so no point is unanswerable); a side's time checked when stated; the
hand-over's two signatures of the whole (the last signer changes no output; the payment is in the same
transaction), refused under a statement; the take's floor; the sizes quoted of the patterns. The dead band
(2g of a side's worth wide: a side there neither closes alone nor is stepped) is real and is no lock: the side
adds margin and then closes alone, and what it added comes back in its due. It stays. Nothing of live run
33's library of 80 still stands, so nothing is stranded (U6).

| | Changed |
|---|---|
| **U1** (high) | **No step over a statement.** 2.4's option (ii) is the form review 48 refused ("a wrong step cancelled a right leaving for a bond"; 14.2: no step over a statement), and `KpfTCStep` is no pattern for it (it steps by no statement, at a call's price already answered). With it, one side ends the other's right statement for a bond of 0.2 KAS, again and again, and holds a free option on the price. Instead: **option (iii), as the covered form**; and **a take below the least payment is refused** in `KpfTChange2` and `KpfTStepEnd2` (as `KpfTCEnd` refuses an amount of nothing): today a take of nothing is right at any loss short of nothing left, which was 2.4's one reason for (ii). `KpfTOver2` and its four tests are struck. Five new scripts, a library of 85 |
| **U2** (medium, and the point of this step) | 2.3 and section 8 said bounds where the paper had prices: a side's own wrong statement answered by its own second key (half a bond a round, no time written), a side's own price point nobody answers (both bonds back), a step stated by a fresh key at a false price (no time holds it). Two rules, both in the twins, make them a bound: **(i) a side's time is written when it states**: `KpfTChange2` binds the statement to the account with the stater's time already written (`t0 + 2(lateness + 2 periods)`), and every end restores that account, so the time stays whatever becomes of the statement (wrong, lapsed, late); **(iii) a step (kind 3) on an account of two is stated by the OTHER side's key alone**, and is held to that side's time as any statement of its. Refused: the stater paying on a lapse (it would punish an honest stater for a silent committee, and needs a twin of `KpfTPoint`), turns, a bond that grows |
| U3 (low) | An undisputed false statement of kind 3 or 4 whose first entry has flag 0 writes any state under the registry; one whose entries exceed what the account holds is applied by nobody and can no longer be disputed: the account is locked for good. In `KpfTChange2`: **kinds 3 and 4 take a first flag of 1, and the entries sum to no more than the account holds** |
| U4 (low) | The least payment is 0.1 KAS here and 0.2 in `KpfTCStep` (2.7 cited it wrongly). An end at the least (three payments and a bond of 0.2) weighs about 355,000 of a block's 500,000 of storage mass: one such end a block. **A side's due below the least is added to the other side's entry**, not given to whoever applies |
| U5 (low) | Tests added: a signature of another kind than the whole at each signature (`KpfTPass2` both, the claimer's of `KpfTChange2`); each byte of 121 to 183 changed in an end's outputs, answered wrong; a take of nothing refused; each of U2's three holds refused or bounded; an end where the account holds more than its pot. `two2_over_wrong` is struck |

**What step 2 then gives, to the letter** (section 8 is to be read so). Each side states at the most once in
two lives of a statement (a life: the lateness and two dispute periods). A loser holds off its own step for one
statement's life at the most, and for what is left of the winner's own time where the winner has just stated
(a take). One side holds the other's close or hand-over for one life in two at the most; a dispute adds a
dispute period. No race is left: after any end only the side whose time is free states.

**What it costs, and what stays a price.**
- **Only a side steps the other.** An Executor does not step for a winner that is away: whoever wants its
  account watched runs the watch itself (`two-watch`) or leaves its key with one that does. Step 5 of the
  order (a step that hands the loser's side on) makes its stepper the side, in its own paper.
- A side that has just taken a gain does not step the other before its time, up to two lives.
- A stater whose statement a dispute nobody answers ended waits two lives: it answers its own price points.
  A dispute the committee does not answer ends a right statement for nothing: the committee's limit (decision
  4), said as it is.
- Bonds for wrong statements; three quarters of a bond a dispute answered; additions racing a partly signed
  hand-over, for fees (not confirmed).

**Found of the covered account as built** (not of this step; recorded here and in `ARCHITECTURE-CLEARING.md`'s
open rows): `KpfTCEnd` checks and writes an account's time only where a statement is applied, and a lapse costs
half a bond; kind 9 is anyone's and held to no time. A user holds off its own step for about half a bond a
round, apart from a call's step, which goes over. The rule (i) above is its answer; it is a change to the 75.

## 11. As built at the engine (read by no reviewer at the engine yet)

Built behind the cargo feature `two`, as section 10 has it: five new scripts and `KpfTPlace2` changed (anchors of
tag 28), pinned under `contracts/artifacts/two/` by `kpf-artifacts --features two` (its `check` passes); the library
of the feature is 85 (the default build's 75 and the ten); the model and builders in `two.rs` and `two_build.rs`; the
commands of 6.3 in `twocmds.rs`; the tests of 6.4 as section 10 amends them in `two_step2.rs` (31 tests: 6.4's, as section 10 amends them, with a random test of the model against each new script) and the
whole story at the command line in `kpf-cli/tests/two2_cli.rs`. The default build is as it was: 879 tests
passed and none failed; with `--features two`, 949 (917 before: 31 at the engine and 1 at the command line more).

| | compiled (estimate) | arguments | most of the stack a run asked (of 244) |
|---|---|---|---|
| `KpfTPlace2` | 842 (841 before: 28 is a push where 7 was an opcode) | 15 | |
| `KpfTChange2` | 1,568 (1,450) | 12 | 106 |
| `KpfTStepEnd2` | 1,979 (2,150) | 19 | 112 |
| `KpfTStepLiq2` | 2,412 (2,700) | 20 | 118 |
| `KpfTStepPrice2` | 1,599 (1,600) | 22 | 111 |
| `KpfTPass2` | 665 (750) | 10 | 40 |

The compiler's own analysis refuses a script that could ask more than 244 places on any path of any branch; all
five compiled at their first writing, and no block was needed. No run came near the limit (118 at the most).

| Transaction (signed, as the mass calculator counts it) | bytes | storage mass |
|---|---|---|
| a placement (step 1's, now through an anchor of two) | 1,892 | 45,754 |
| a take stated, a close alone stated | 3,133 | 4,683 |
| a step stated | 3,174 | 4,683 |
| a take applied (the account goes on, the amount and the bond paid) | 2,691 | 8,607 |
| a close alone applied (two payments and the bond) | 2,656 | 7,340 |
| a step applied (three payments and the bond) | 2,749 | 37,216 |
| an end at the least applied (three payments of 0.1 KAS, a bond of 0.2) | 2,748 | 353,763 of 500,000 |
| a point disputed (`KpfTPoint`) | 3,658 | 4,607 |
| a take's end answered (`KpfTStepEnd2`) | 3,582 | 24,016 |
| a step's or a close's end answered (`KpfTStepLiq2`) | 4,016 | 24,016 |
| a row answered (`KpfTStepRow`) | 4,167 | 24,016 |
| a price answered (`KpfTStepPrice2` beside `KpfTCite`) | 7,989 | 27,795 |
| a point lapsed (`KpfTPoint`) | 3,762 | 9,774 |
| a statement ended as late (`KpfTChangeLate`) | 1,837 | 9,107 |
| a hand-over (`KpfTPass2`) | 1,908 | 14,774 |

The paper's estimates (5.1): a statement 2.9 kB, applied 2.6, its end answered 3.7, a price 7.9, a hand-over 1.8.

**Departures from the paper (with section 10), each with its reason.**

1. **No time is read by the end twins.** 5.3 had `KpfTStepEnd2` answer wrong "a time `t0` before the side's; a
   time written other than `t0 + 2 (lateness + 2 periods)`", and `KpfTStepLiq2` "for kind 4, a time before the
   side's". Under U2 (i) the time is checked and written when stated, into the account the end twins are shown;
   `t0` can no longer be compared with the side's time there, and the take's end carries the bound account's tail
   (84..183) as it is, so the time written and the other side's time go on unchanged. A check of the time written
   at the end would read the statement's lateness, which is above its mark once a point was answered right: a
   right take disputed a second time would be answered wrong. The checks of the stater's key and of `t0` against
   its time are `KpfTChange2`'s.
2. **`KpfTStepPrice2` has 22 arguments**, not 23: `KpfTStepPrice`'s `seed` was read by the covered branch alone,
   which 2.2 drops.
3. **The sum of the entries is held for every kind** (U3 names kinds 3 and 4 for the first flag; the sum is read as
   a rule of every statement: a right take's entries sum to exactly what the account holds).
4. **Two small dues (U4).** A's due below 0.1 KAS is added to B's; then B's, still below, to A's; what is still
   below is no entry (whoever applies). A fee below 0.1 KAS is no entry (2.7): U4 names a side's due. The step's
   fee goes to the stepper in an entry of its own, after B's (the paper's order), although the stepper is now the
   other side (U2, iii): one output more than a merged entry would be.
5. **The model's signatures**: `Two::liq(side, a, t0, held)` has no stepper (U2, iii); `Two::end_right` has no
   `t0` (1 above); `Two::over`, `TwoOver` and `two_over` are not built (U1). `Two::passed` takes `held`. A
   statement the model makes is refused where its end would be answered wrong (as `two_match` refuses what the
   match refuses); the tests build the others by hand. 6.2's `two_answer_end` and `two_answer_liq` are one
   builder, `two_answer_end`, which names the twin by the statement's kind.
6. **The files.** `TwoObj` gains an anchor of two (28), a statement (29) and a disputed one (30); a statement's file
   holds the account as the statement binds it (its stater's time written), which every end gives back.
7. **The commands.** `two-answer --stated FILE [--at N] [--note FILE]` where 6.3 wrote `--point FILE [--cite
   FILE]`; `two-settle | two-late | two-lapse | two-dismiss` take `--stated FILE` for a statement and a disputed one
   alike; `two-dispute` takes `--point N` or `--price KAS`; the leaver lands a partly signed hand-over with
   `two-cosign` (the default `cosign` reads files of `aobj`). `two-watch` takes `--price` or `--tick-log`, and
   `--daa` for the present.
8. **The generic commands reused**: the covered family's `stated-settle`, `stated-dispute`, `stated-lapse`,
   `stated-late` read files of `aobj`, which knows no object of two (step 1, 11). The `two-*` commands use their
   builders as they are (`thin_build::point_dispute`, `stated_settle`, `stated_late`, `point_lapse`,
   `point_dismiss`, `step_row_at`), under `two_build`'s names for them; nothing of them is copied.
9. **The comment checker** holds `KpfTPlace2.sil`'s one changed code line (the anchor's tag) against HEAD (rule
   7, comment-only edits): it holds once the change is committed. The five new scripts pass every rule, with no
   warning.

**Hazards found** (not named by the paper).

- **A side holds the other's hand-over off by additions to its own margin** (U2 called it "not confirmed";
  `two2_pass_raced`). Once the time at will has come, A's hand-over and an addition of 0.2 KAS by B to B's own
  margin are both taken against the same output; whichever lands first spends it, and the newcomer and the leaver
  sign again over the account the addition wrote. A second addition, to an account that landed less than a
  lateness ago, moves the time at will a lateness on, and the hand-over waits for it. B's coins stay B's margin: B
  pays fees alone (S5's "whoever holds an account busy pays its two users" does not hold of a side that adds to
  itself). A's exits (a close alone, a step) are statements, not held to the time at will: this holds a hand-over
  off, not an exit. Options: (a) leave it a race for fees, as section 10
  lists it (my choice for step 2: an exit stays open, and a hand-over is the newcomer's and the leaver's to retry);
  (b) an addition by a side to its own margin moves no time at will (a change to `KpfTAdd2`, of step 1); (c) a
  hand-over held to a time of its own, not the time at will.
- **The time at the end** (departure 1): the paper's first draft would have answered a right take wrong at its
  second dispute; avoided by U2's own design.

**What is not tested.** Nothing of step 2 on a node (testnet-10). A price answered at the command line (a citation
is read at a node: `two-answer --note`); the engine tests answer prices with citations. `--tick-log` in the new
commands (`acmds`' reader, tested there). `two-watch --do dispute` and `--do answer` at the command line (they run
`two-dispute` and `two-answer`, which are run directly). `two-cosign` against a node (the test uses
`--inputs-unchecked`). The static analysis' own count of places (the compiler says only when a script is past
244). Several legs (2b).

## 12. Read at the engine (review T29; 2 December 2026; one reviewer; its twelve tests in `auditT29_two.rs`)

**Verdict: not to the testnet as a path for users before T29-1 is corrected and T29-2 decided.** The model and
the engine agreed on every case run: 2,025 random cases of the reviewer's own generator (966 statements, 550
ends of which 158 right to the sompi, 60 prices answered at the edges of the tolerance and of the limit, 329
hand-overs, 120 folds), and the fold of U4 over 1,657 ends in the model (the pot kept to the sompi; a due moves
to the other side only below 0.1 KAS).

| | | What goes wrong | To do |
|---|---|---|---|
| **T29-1** | **high** | **The bond is the pot's, and anyone adds to a side with no bound.** B adds 900 KAS to its OWN margin (the coins stay B's). A's close alone and A's dispute of anything B states then ask 94 KAS where they asked 4. B states a false close alone that pays the whole 940 to itself; a dispute posting 4 is refused; where nobody posts 94 within the period it is applied: A gets nothing of its 20 and B its bond back. Without the theft, an A that does not hold a tenth of the swollen pot neither closes, takes nor disputes | The bond is of **twice the lesser of the two margins**, not of the pot (`KpfTChange2`, the model): what a side pays to dispute or to state is the rate of its own margin at the most |
| **T29-2** | medium | The builder's hazard, measured: two additions of 0.2 KAS to oneself a lateness win the race against a signed hand-over every round (five latenesses: ten additions, 0.0568 KAS of fees, 2 KAS parked; about 98 KAS a day at a lateness of 100 DAA). **The hold has no end.** S5's reason ("whoever holds an account busy pays its two users") is false of an addition to one's own margin | **A hand-over is not held to the time additions move** (the reviewer's option c): the one that leaves and the newcomer land it in the lateness after an addition, in which nothing more is added. Not (b): an addition that moves no time is repeated without end, against statements too |
| T29-3 | medium | Seven checks no test of `two_step2` would miss: an end's `skip` and `count` (`KpfTStepEnd2` 211, 215; `KpfTStepLiq2` 215, 216: the first alone refuses a take that drops its leg, whose row is answered right), the length of the entries and the output's value at a statement (`KpfTChange2` 186-187, 226: without them an account locked, or coins taken when stating), the form (132-133) | The reviewer's tests cover them, but the counts of inputs and outputs (by reading): a test with two accounts of one id in one transaction |
| T29-4 | medium | The tool checks `--price` against nothing. `two-watch --do dispute` with a typo disputes a right statement and loses the dispute's bond; `two-take`, `two-leave`, `two-liq` with a typo are answered wrong: the bond lost and the side's time written for two lives | A price beyond the tolerance of the last tick or of the statement's own is refused unless forced; `--do dispute` asks the tick's log |
| T29-5 | low | Nothing holds the one that leaves to the price agreed: a partly signed hand-over that pays it nothing is signed unless it reads the outputs | `two-cosign --price`, refused below |
| T29-6 | low, as designed | A false statement nobody disputes takes all the margin of the side that does not watch, in each kind. A take whose first entry has flag 0 writes ANY state under the registry (an order placed through an anchor so written; an account with B's key replaced by C's, closed by A and C). A take with a first flag of 1 is always wrong at its end | A take's first flag of 1 refused when stated. Asked of the builder beyond the review: **a take's first entry held, when stated, to the account itself with the taker's margin less the amount and its time**, so that an undisputed false take lies of its amount alone |

**Found sound**: the time a side written when stated and kept through a settle, a wrong answer, a lapse, a late
end, a dismissal, two right answers; a statement with the time not written, lower, or in the other side's
place refused; outputs that move the other side's time, the time at will or the stater's own answered wrong; a
side that steps itself refused; a wrong step comes back with the stepper's time written and half its bond to
whoever answered; a statement of one kind shown as another refused by each generic script; wrong objects in
the account's place; a hand-over with an output changed after both signed; no line a twin dropped refuses an
attack the twin takes.

**The longest hold within the bound**: a right take of 0.1 KAS of one's own surplus, landed at the end of its
lateness, holds the other side's close 150 DAA of every 400 (a life is 200), for fees. Without a bound: the
hand-over (T29-2), every exit of a side without the coins of the bond (T29-1), any statement under a silent
committee (decision 4).

Not checked: a node; the commands were read, not run; whether T29-1 is true of the forms of 138 and 171 bytes
of the default 75.

## 13. T29's findings corrected (2 December 2026; at the engine; read by no reviewer yet)

Behind the feature `two`, as section 12 asked; the default build is as it was (879 tests passed, none failed), and
with `--features two` 964 passed and none failed (961 before: three tests more in `auditT29_two.rs`). Two
scripts changed, `KpfTChange2` (1,568 bytes compiled, now 1,842) and `KpfTPass2` (665, now 678), pinned again under
`contracts/artifacts/two/` (`kpf-artifacts --features two check` passes); none of the 75 and no other script of the
ten. **Where this section and the sections above differ, this section holds.**

| | What changed | Where |
|---|---|---|
| **T29-1** | **The bond of a statement on an account of two is twice the lesser of the two margins** at the bond rate, rounded down, 0.2 KAS at the least (it was the pot's). A dispute posts the claimer's bond (`KpfTPoint` 142-143, unchanged) and every end reads it from the statement's hash, so the dispute follows with no change to the 75 | `KpfTChange2`; `two_bond(a_margin, b_margin, rate)` |
| **T29-2** | **A hand-over waits for the side's own time** (at 166 for A, 175 for B) **and writes it**: the later of it and the account's input's landing and the lateness. It no longer reads or writes the time at will, which is the additions' alone (option c; `KpfTAdd2` unchanged: not option b) | `KpfTPass2`; `Two::passed`; `two_pass` |
| T29-3 | The reviewer's tests kept; the one it asked added: two accounts of one id in one transaction (`t29_3_two_accounts_of_one_id`) | tests |
| T29-4, T29-5 | The tool: a typed `--price` held to the tick or the statement; `--do dispute` at the tick alone; `two-cosign --price` | `twocmds.rs` |
| **T29-6** | **A take's outputs are held when stated** to those its end holds it to: a first flag of 1 is refused, and so is any first entry other than this account as the take writes it | `KpfTChange2`; `change_refusal`, `take_outs_of` |

**The bond's base (T29-1), as reasoned.** The bond is one number: `KpfTPoint` makes a disputer post the claimer's,
so a base of its own for each (the other side's margin for the stater, the stater's for the disputer) would need a
twin of `KpfTPoint` and of every end. With one number, each side should state (its exits: a close alone, a take) and
dispute what the other states for no more than a rate of its own stake, whatever the other adds to its own margin.
Any base above the lesser margin is above the rate of one side's own margin, and the other side raises it by adding
to itself: the side with less is priced out of its disputes (the pot's base: T29-1) or of its exits (the other
side's margin as the stater's base: B adds 900 KAS and A's close posts 184). A floor that follows what a statement
pays out fails the same way: the larger entry of an honest close is the swollen side's due. So the lesser margin is
the largest base that prices no side out, and twice it keeps a balanced account's bond as it was (4 KAS on 20 a
side). The reviewer's attack is harmless (`t29_1_bond_follows_a_pot_either_side_raises`): after B adds 900 KAS to
itself A closes alone for 4 KAS, the pot's 94 is refused, and B's false close alone is disputed for 4 KAS and
answered wrong. **What it leaves**, the adversarial case asked: a side lowers the bond only by lowering its OWN
margin, by a right take down to its floor (the cushion the other asked of it, and the maintenance with the
tolerance; the take writes its time two lives on) or by losing. Measured (`t29_1_small_bond_by_a_take`): A at its
floor, 5.5 KAS against B's 20, states for 1.1 KAS where the pot's rule asked 2.55, and a false close paying itself
B's 20 KAS stakes 1.1 KAS (near bust, the floor of 0.2). Against a B that watches this is no worse: a disputed
falsehood is answered wrong whatever the bond, and B posts less to dispute it. Against a B that does not watch no
bond ever helped: an undisputed statement is applied and its bond goes back. It is worse in one way only: a stater
that gambles on not being watched risks less, about a twentieth of what it could take here where it was a tenth.
The least it can bring the bond to by a take is set by the cushion the other side asked of it: a user that wants a
larger stake of its counterparty asks a larger cushion. Built: the lesser.

**What the hand-over's time protected (T29-2).** A hand-over posts no bond and says no price. Held to no time, a
side would hand its side between two of its own keys in every block, and the other side's statements, a step among
them, would race a new output in every block: the covered form's N1 (`ARCHITECTURE-CLEARING.md` 15.1: "it waits a
lateness after the last thing done at will") and F104 (15.10 and 15.11: an output's age is no clock, a time
written in the object is). Dropping the check was not safe; replacing it is: (i) N1's bound is kept on a clock only
the side moves (its statements and its hand-overs): twice in a row at the most, then a lateness between two
(`t29_2_hand_overs_in_a_row`: a third a DAA early refused by the script); (ii) no addition moves it, so the race is
lost by the one that adds: after B's second addition the time at will holds B's third, and the hand-over signed
again lands at once (`t29_hand_over`, `two2_pass_raced`); (iii) the other side's time is not written, so the one that
stays states, and steps the newcomer's side, as before; (iv) what one party can respend in a burst is three (two
additions and a hand-over, or the reverse: each after the first finds the account freshly landed), where it was two;
the stayer's statement, one signature signed again at once, lands between. What it costs: a side that has stated
hands on no earlier than its statement's time (two lives after it at the most); a newcomer of an account that landed
less than a lateness ago states from a lateness after that landing (`two2_pass_then`: 7,100 where the take's time was
6,900). Not built, an alternative: the earlier of the side's time and the time at will, both written, which waits
after a statement only while the other side keeps adding.

**T29-6, what a right take may change, read first.** Its leg's entry (the fixed part's root becomes the last row's
second chain), both margins (A's gain moved, the amount out), what the account holds (less the amount), and the
stater's time (already in the account the statement binds). The rule as asked ("the same fixed part ... legs ... the
taker's margin less the amount") would refuse every right take at a price other than the entry's, so it was not
built. Built: the take's first entry is exactly the one `KpfTStepEnd2` writes from the statement's own last row (its
lines 220-223, 241-249 and 270), holding what the account held less the amount, and the second is the amount to the
claimer;
a take has a row (a take of none was answered wrong at its end, and is now refused when stated). A false take nobody
disputes lies of its amount and its last row alone (the price, the gain, the legs re-struck) and writes this account
and nothing else (`t29_unwatched_false_statements`: the reviewer's anchor and replaced key, a cushion, either time and
the time at will moved: each refused; a take at 12 KAS where the committee says 10 still moves B's 20 KAS to A and
takes it out, as a false close alone takes it). The stack: no run asked more than before (106 of 244).

**The tool (T29-4, T29-5).** `two-take`, `two-leave`, `two-liq` hold a `--price` to the feed's last tick
(`--tick-log`) within the account's tolerance, and refuse one with no tick to hold it to; `two-watch` and
`two-dispute` hold it to the tick, or to the statement's own price; each is taken past with `--force` (a switch of the
build with the feature `two`, `args.rs`). `two-watch --do dispute` disputes at the tick alone. `two-cosign` refuses to
sign for a key that leaves a side unless `--price` says the price agreed, and refuses where that key is paid less, net
of what it spends (`two2_cli`: a typed 11.5 against a tick of 11, 454 basis points; 13 against a statement of 11;
the leaver asking 2.5 and paid 2). The tick log is now run at the command line, and `--do dispute` too.

| Transaction | bytes | storage mass |
|---|---|---|
| a take stated, a close alone stated | 3,407 (3,133 before) | 4,683 |
| a step stated | 3,448 (3,174) | 4,683 |
| a hand-over | 1,921 (1,908) | 14,774 |

The other transactions of section 11 are as they were. **The code lines changed** (`tools/check-sil-comments.py`
reports them by rule 7 until they are committed; no other rule is broken, no warning): `KpfTChange2`, the check of
the first flag (five lines) taken out, the bond's two lines become four, the bound account (one line, which was
`position`), the take's outputs (seventeen lines) and `becomes` (one line); `KpfTPass2`, `WILL_AT` become `ATIME_AT`
and `BTIME_AT`, two lines of `tAt`, the time read (one line) and the account written (one line).

**Left.** No reviewer has read this section at the engine; nothing of step 2 has run on a node. T29-1's residual
above (a stater that lowers its own margin gambles cheaper). T29-5 holds the leaver through its tool alone: no script
holds a price. **The forms of the default 75, read only** (section 12's "not checked"): the covered account (171) is
not open to T29-1's attack. Its bond is of the user's margin alone (`KpfTChange` 176-190: the pot is the two numbers,
the second being what the account owes its shard, and for kinds 7 to 15 but 11 with anything owed, the first
alone), and only side A's key, the user's, adds to it (`KpfTAddC` 125-131), never while it owes its shard (107-111);
the shard holds no margin in the account. A step (9) and a call (11) on it post a rate of the user's margin (a call
at most a hundred keepers' fees, 192-199); a dispute posts the claimer's bond (`KpfTPoint` 142-143; `KpfTCEnd` reads
it from the hash, 163). Nobody but the user moves the base. Its mirror remains, for a reviewer: the user may raise
its own margin, and so the bond a disputer of the user's own statements posts, by the rate of what it adds.

## 14. The corrections read at the engine (review T29, second round; 2 December 2026; the same reviewer; `auditT29_two.rs` now of eighteen tests)

**Verdict: step 2 may go to testnet-10 for the founder's own trials.** T29-7, T29-8 and T29-10 are to be
corrected before anyone meets a counterparty it does not control.

**Found sound.** The attack of T29-1 and its variants are dead (a dispute posts the statement's own bond, held
in its hash; nothing is added while a statement stands; over 700 accounts with additions to either side no bond
is above twice the rate of either margin, the least aside). A hand-over never shortens a side's time (it
writes the later of the old time and its landing and a lateness), is barred for two lives after the side's own
statement, and leaves the other side's time alone; the longest hold of a step by one owner's two keys is one
life in two, by its own wrong statement, for its bond. 700 takes, model against engine, with no disagreement:
124 right takes all taken (both sides of the entry, at the floor, after additions, after a hand-over, holding
more than the pot). Each new test fails with its check removed, two aside (T29-11).

| | | What goes wrong | Done, or to do |
|---|---|---|---|
| **T29-7** | medium | The lesser margin can be written down by the WINNER's own take: B wins and takes 0.1 KAS, A's margin is written to 0.3, every bond falls to 0.2 KAS (the pot's rule asked 3.99), and B's take wrote B's time, so B does not step A for two lives. A, with nothing to lose, states a false close for 0.2 KAS that takes B's 39.6 where nobody disputes. A false close staked 1.0 % of what it takes at margins of 0.3 and 20 (5.5 % at 5.5 and 20; 20 % at 20 and 20) | **Corrected** (by the author; `KpfTChange2` 1,952 bytes; the reviewer's test turned to assert it): the bond is of twice the GREATER of the lesser margin and the lesser cushion. The cushions are written at the match and nothing moves them: the false close above stakes 1 KAS, and the least bond is refused. Not read by a reviewer. To do in the tool: `two-take` refuses, unless forced, a take that leaves the other side to be stepped (step it instead) |
| **T29-8** | medium | Additions alone respend an account every half lateness without end (eight additions 50 DAA apart all taken): a hand-over is valid over each account between them, but both parties must sign again and land within 50 DAA (five seconds), which a file passed from one to the other does not do. About 98 KAS of fees a day at a lateness of 100 DAA, and 3,456 KAS parked. Statements, of one signature, still land: exits are not held. A cap on additions does not help (the holder's own hand-overs between them) | **Open**: a hand-over in two steps (the one that leaves states its intent by one signature; the newcomer's completion or a lapse alone spends it), on paper with step 3; or tools on both sides that sign again by themselves. Section 13's "no addition holds a hand-over" is true of a burst alone |
| T29-9 | low, as designed | A false take nobody disputes still takes all of the other side's margin (39.8 of 40 out, 0.2 left), and can strike the leg again: a root nobody can open (then only a close by both ends the account), or another size, way, market or committee. Keys, cushions, prices promised, times and the count are carried | Said here and in section 8: an account of two is watched, by its sides or by one they leave it with |
| T29-10 | low to medium, by reading | `two-watch` judges a statement at the feed's last tick, not at the statement's own: where the price moved beyond the tolerance between the two, `--do dispute` disputes a right statement and loses its bond | To do: the log's line whose tick is the statement's `t0`; refused where there is none |
| T29-11 | low | No test fails for the count of outputs under the id alone (both variants of `t29_3` are refused by the count of inputs) | To do: a test |

**What a side that does not watch loses**, as built: all of its margin, to a false statement of any kind that
nobody disputes within the dispute period. **What one that watches pays**: at the least bond, a right dispute
answered by its disputer nets it 0.081 KAS of half a bond of 0.2 (fees 0.015, copies 0.004).

## 15. On a node (live run 34, testnet-10; `docs/LIVE-34.md`)

The founder's own keys on every side, after section 14's correction of T29-7 (a library of 85 at 7 KAS a
copy). Each as the engine had it: a gain taken by a statement of the feed's tick (5.0 s), its end disputed by
the other side (4.2 s) and answered right by `KpfTStepEnd2` (5.2 s), applied (3.5 s); a side handed to a
newcomer, partly signed and landed by the one that leaves (9.1 s, 2,281 bytes); a close alone and its payment
of both (5.0 s and 3.8 s); a step by the other side's key on a side made thin, applied (4.3 s and 3.3 s). A
statement is 3.5 to 3.9 kB, its application 2.7 kB.

Not run on a node: a step disputed; a price answered with the committee's citation; a statement late, lapsed,
dismissed; `two-watch`. Open before anyone meets a counterparty it does not control: T29-8 (additions against
a hand-over), T29-10 (the watch's tick), a reviewer's reading of T29-7's correction.

## 16. T29-7's correction read at the engine (review T29, third round; 2 December 2026; `auditT29_two.rs` of twenty tests)

**Built as section 14 says, and nothing new to take, lock or hold.** Over 600 forged accounts (margins and
cushions each above and below the other, cushions of nothing among them) the engine took the model's bond and
refused a sompi more or less (the least bond in 402, the cushion's in 90, the margin's in 108). No cushion
moves after the match: an addition, a hand-over or a take that writes either a sompi up or down is refused. A
loser left with 0.3 KAS, the lesser cushion 1.6, 2.5 or 5 KAS, posts 0.32, 0.5 or 1.0 KAS to close alone or to
dispute (returned where it is right), and has exits that post nothing: a hand-over, a close by both, to be
stepped.

| | | | To do, with the design (`DESIGN-OPEN.md`, matter D) |
|---|---|---|---|
| T29-12 | low | The LESSER cushion sets the floor for both sides: where B asked 20 KAS of A and A asked 5 of B (a worth of 100), A's false statements stake 1 KAS, not 4 | The floor is of the cushion asked OF THE STATER by the other side (for a step, of the stepper): a disputer posts twice the rate of its own ask at the most, a stater twice the rate of what it agreed to bring. Not of the side that could lose: the stater set that ask itself |
| (of T29-7) | | A take that leaves the other side below its maintenance less the tolerance only bars the taker from stepping for two lives; the tool's refusal can be gone round | `KpfTStepEnd2` answers such a take wrong: the row holds what the comparison needs |

