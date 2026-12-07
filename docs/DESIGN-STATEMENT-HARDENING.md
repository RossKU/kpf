# What a statement nobody disputes can take from a reserve, bounded (on paper; a model; nothing built)

> The 171-byte family this page describes as live (side A always in the position, side B always behind a reserve) moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; nothing of it is live (`docs/PRINCIPLES.md`).

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

2 December 2026. Asked after an outside reader's note on X13 (`ARCHITECTURE.md`, the open rows X11 to X13,
lines 7359-7361) and the founder's direction of the day: the main path is a bilateral position; a reserve supports
bilateral positions and serves whoever wants everything netted, so **a reserve must be safe to fund by somebody who does not watch
every second**. This paper answers X13 with X12 and X11 (all three are of statements on reserve-backed positions). The
model is `crates/kpf-protocol/tests/research_statement_stakes.rs` (standard library alone; nine tests, all pass:
`rustc --edition 2021 --test -O FILE -o OUT && OUT --nocapture`). Read by no reviewer. No script, builder or
command is changed by it.

**In one paragraph.** Today a false statement nobody disputes within its period is applied as it says, and
`KpfStmtApply` writes **any state under the registry's id** for it: a ledger note that **any** reserve of the registry
pays, a reserve rewritten, a position with legs nobody entered. A reserve is therefore as safe as the watching of every
position of its registry, and the cheapest lie costs 0.2 KAS. Five changes break that: who states (c); every object
a statement writes held, when stated, to the object's own reserve and user, so that what it takes from the reserve is
said in clear (b); a bond of a tenth of that (a); a least dispute period (e); and a payout limit on what a reserve pays
out (d). **The bound reached: with nobody disputing at all, a reserve loses to false statements no more than 10 % of
what it holds at once and 2 % an hour after (the model: 11.6 % in an hour, 23.2 % in eight, 44.2 % in a day;
today all of it in one dispute period); and where its own watchers dispute ten statements in eleven in time, no
lie pays its maker.**

## 1. What a statement nobody disputes writes today (read from the scripts)

`KpfStmtState` (`state`, 123-330) checks the stater's signature (163-167), the kind, the lengths of what is said and
the flags of `outs` (310-323), and computes the bond (176-224). `KpfStmtApply` (88-195) applies it after a
dispute period (107-117): its first entry is any state at the object's place (129-144), each other entry a payment
to any key or **an object of any state under the object's id** (163-177), and the stater has its bond back
(189-194). Nothing of the rule is read in either.

| Kind | On | Who may state it today | Bond | Its rule checks the stater | An undisputed lie writes |
|---|---|---|---|---|---|
| 5, a withdrawal | a reserve | any key | held at the rate, 1 KAS at the least | only when disputed (`KpfResAnswerWithdraw` 184-188) | the reserve as it likes, every coin paid where it likes |
| 11, a call | a reserve | any key (14.6) | held at the rate, at most 100 keeper's fees, 0.2 at the least | anyone's by design | the reserve called at its prices, every position liquidated at them |
| 7, 8, 12 to 14 | a reserve-backed position | any key | the pot at the rate, 0.2 at the least, 5 KAS more for 8 and 13 | only when disputed (`KpfBackedAnswerWithdrawClose` 311-312, 337-340) | the position's coins to any key; ledger notes; any objects |
| 9, 15 | a reserve-backed position | any key (by design) | the same; a sale's a hundredth of what it pays | anyone's | the same |

Beyond X13's row, four things follow, each read from the scripts and none run:

- **H1, the registry, not the reserve.** Every position, reserve and ledger note of a library is under one registry's id
  (4028; 4162: "every object of the library is under it"). `KpfResApplyLeft` asks of a ledger note only that it names the reserve
  that applies it (117) and that the leg's row keeps its gross above nothing (158). So a lie on a position of reserve
  S1 writes a ledger note that reserve S2 pays, and S2's watcher, told its own reserve (Z5, 2300), need not see it. An IOU
  minted so takes nothing (`KpfResPayIou` 109-121 pays no ledger note above what the reserve owes): the channel is the
  ledger note of legs and of a mark.
- **H2, a withdrawal by any key.** Kind 5 has no stater check where it is stated; undisputed, it is the whole reserve for
  max(1 KAS, held x rate).
- **H3, laundering through the position.** The position a statement writes (flag 0) is any state: a lie that asks
  nothing can write legs nobody entered (a root of its choosing) or a debt below nothing (X9 gives a debt below
  nothing a meaning). The close that later takes them out is right by the rule and is answered right. **So no
  rule that reads only what a statement says it takes bounds a lie**: it is gone round in two statements.
- **H4, the cheapest lie.** A liquidation (kind 9) is anyone's on any reserve-backed position at a bond of 0.2 KAS.

The reader's sum, in the model (`the_readers_sum_and_the_cheapest_lie_today`): a lie of a reserve of 60 against a
bond of 0.5 pays unless disputed in time with a probability above **0.9917**; by a liquidation at 0.2, **0.9967**; of a
reserve of 600, **0.99967**. Live run 27 disputed 1 lie of 3 at a period of 20 s (15.18).

## 2. Bounding what one lie takes: the candidates

The question is what makes "a shard is as safe as the watching of every account" untrue. Two quantities: `p`, the
chance that a lie is disputed in time, and what a lie takes where it is not. A lie pays its maker where
`(1 - p) T > p B` (T taken, B its bond; a price point that lapses costs the stater its bond less the ledger note's part,
half to the disputer, `KpfStmtDisputePoint` 178-200).

### 2.1 (c) Who states

| Option | Change | What remains |
|---|---|---|
| as today | none | H2, and a stranger's lie on any position |
| **the object's A key for its own kinds** | `KpfStmtState`: kind 5 by the reserve's holder (`mv` 1..33, as `KpfResAnswerWithdraw` 188 asks); kinds 7, 8, 12, 13, 14 by the position's user (as `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerMark`, `KpfBackedAnswerSplit`, `KpfBackedAnswerTokenOut` ask when disputed) | 9, 11, 15 stay anyone's |
| liquidations by the owner alone | kind 9 by the user or the reserve's holder | an owner that is gone leaves losers unliquidated: the reserve's loss |

CHOSEN HERE: kind 5 by the reserve's holder; kinds 7, 8, 12, 13 and 14 by the position's user; kinds 9, 11 and 15
stay anyone's (whoever liquidates when the owner is away is the reason a liquidation is anyone's). A comparison and two
`require`s, some 20 bytes. What remains: a stranger's liquidation or sale on any position, and the user's own lies.

### 2.2 (b) What a statement writes, held when stated

`KpfBiState` shows the way (168-179: the stater's key; 236-252: a withdrawal's outputs held to its own last row). On a
reserve-backed position the end that computes what is due is `KpfBackedAnswerWithdrawClose` (5,871 bytes) and its rows `KpfBackedAnswerRow` (8,061): the
rule cannot be moved into the stating script. What can be held without the rows is the **shape** of every object
written, and that closes H1, H3 and the stranger's profit from H4:

| Kinds | Held when stated |
|---|---|
| 1 to 5 (objects of 138 bytes, which no reserve covers; a withdrawal) | **no entry of flag 2**: their rules write no ledger note (`KpfResAnswerWithdraw` 264-267 writes the reserve and a payment; to be confirmed for `KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`) |
| 11, a call | the reserve as it goes on (its fixed part and moving part but the call's time and what it pays) and the call's object of the reserve's own id, as `KpfResAnswerCall` writes them: a false call lies of its prices alone |
| 7 to 9, 12 to 15 (a reserve-backed position) | the position as it goes on keeps its keys, its reserve, its terms, its periods, its rate and its position cooldown; **its legs are its legs folded from the legs shown**, less those that close, the marked one at the price said, the split one alone in the new position, and its count of legs the fold's; its coins no more than before; its debt not below nothing; the ledger note (kinds 8, 9, 13) of the position's own reserve, kind and user, rebuilt with what it asks **shown in clear** |

With it, what a reserve-backed statement can take from its reserve is one number in clear, **T = what its ledger note asks above
nothing + what it lowers the position's debt by + a withdrawal's amount** (a withdrawal that leaves the position short of its
margin puts its legs' later loss on the reserve). A lie is of its prices and of T; its payee is the user, so a
stranger's false liquidation gains it the fee it states at most, out of that position's coins (the user's loss, bounded by
its pot). And a reserve's own watcher need watch only its own positions and itself.

Where: in `KpfStmtState`, the kinds 1 to 5 refusal (a line) and the call's two objects (some 150 bytes, estimate).
For the reserve-backed kinds, **a twin, `KpfTChangeC`**, as the bilateral position has `KpfBiState`: `KpfStmtState` then
refuses kinds 7 to 9 and 12 to 15 and loses their branch. The twin writes the same change hash (`KpfStmtState` 65-67),
so `KpfStmtApply`, `KpfStmtDisputePoint`, `KpfStmtVoid`, `KpfBackedAnswerWithdrawClose` and `KpfBackedAnswerRow` read it as they read
`KpfStmtState`'s. Its size: 1,907 bytes (`KpfStmtState` today) less some 300 of the reserve kinds, the fold of six legs
unrolled (some 500), the position and the ledger note rebuilt (some 250), the bond and the time (some 100): **about 2.4 to
2.6 kB, an estimate**. Arguments: `KpfStmtState`'s twelve and the legs, the next moving part (171 bytes) and the
amount asked: fifteen. **Its stack is not known**: no document records `KpfStmtState`'s; `KpfBiState`, twelve
arguments and a loop of four, asked 106 of 244 (`DESIGN-BILATERAL-STEP2.md` 11); the twin is to be compiled and
measured before anything else of this paper. A statement shows its legs (111 bytes each) and the position it
writes: some 0.3 to 0.9 kB more, and the twin's script 0.6 kB more (estimates).

Not chosen: one registry a reserve (the engine would keep a lie under its own reserve's id, as the bilateral position has
a registry of its own, `DESIGN-BILATERAL-STEP2.md` 1) closes H1 without a twin but not H3 or H4, and parts the
book by reserve.

CHOSEN HERE: every object a statement writes is held, when stated, to the object's own reserve and user: in
`KpfStmtState` no ledger note for kinds 1 to 5 and a call's objects held; in a twin `KpfTChangeC` for a reserve-backed position's
kinds, the position folded from its legs shown and the ledger note rebuilt with T in clear.

### 2.3 (a) The bond against what is taken

A bond of a share `s` of T makes a lie lose for `p > 1 / (1 + s)`, whatever T (`the_share_a_bond_must_be`):

| p, a dispute in time | s | Beyond the rule's bond, an honest winner posts for a gain of 1 / 10 / 100 KAS |
|---|---|---|
| 50 % | 1 | 1 / 10 / 100 |
| 90 % | 0.111 | 0.11 / 1.1 / 11.1 |
| 99 % | 0.0101 | 0.01 / 0.1 / 1.0 (a sale's hundredth, `KpfStmtState` 211-216) |

CHOSEN HERE: **a statement's bond is no less than a tenth of T** (the rule's bond and `NOTE_BACK` beside it); a
lie then loses where more than ten in eleven are disputed in time (`under_the_paper_no_lie_pays_...`, asserted for
pots of 0.5 to 500 KAS and T up to 100,000). On a position of 5 KAS a close that takes 1, 10 or 100 KAS posts
5.5, 6.0 or 15.0 KAS (today 5.5), all of it back at the application, some 90 s after it lands (15.18). It is the
twin's alone and is **meaningless without (b)** (H3 goes round it). A dispute posts the same bond (`KpfStmtDisputePoint`
140-143), so a watcher holds T/10 free for each lie it disputes; whoever disputes a lie that lapses is paid T/20.

### 2.4 (e) The dispute period

A dispute must land by `t0 + max delay + period` (`KpfStmtDisputePoint` 132-138). The model's watcher: a round of 17 to 35
s at a time the statement does not know, a statement seen 6 s into it, its dispute landing 4 to 10 s after it is
sent (15.18; live run 26) (`a_watcher_against_the_dispute_period`):

| Period | 20 s | 30 s | 40 s | 50 s | 60 s |
|---|---|---|---|---|---|
| one watcher that runs, disputes in time | 0.28 | 0.68 | 0.94 | 1.00 | 1.00 |

(Live run 27: 1 of 3 at 20 s, 3 of 3 at 60.) At 60 s, `p` is what watchers are up: one up 90 % of the time 0.90;
two such, apart, 0.99. The feed reading (one every 20 DAA, 15.23) asks nothing of the period.

| Option | What it costs an honest user | What it does |
|---|---|---|
| **a least period of 600 DAA**, held in `KpfResOpen` (an id hashes the periods, 140; every position under the reserve has them, `KpfBackedOpenLeg` 204) | at most 40 s more a statement where an opener chose 20 | makes `p` a matter of whether a watcher runs, not of its round |
| a period that grows with T (the twin alone: the change hash binds the period it states, and every later script reads it there) | a large statement exit waits (the book does not) | a single large lie waits for a look; the twin sees no number of the reserve, so the threshold would be of the position's coins |

CHOSEN HERE: a least dispute period of 600 DAA in `KpfResOpen` (some 40 bytes), and in the tool first. A
period that grows with T is not chosen: (d) bounds what a large lie takes in an hour, and the book is the way
out that waits for nothing.

### 2.5 (d) A payout limit on what a reserve pays

Every coin a lie takes leaves through a script that pays out of a reserve and spends it already (15.29): the ten that
apply a ledger note of legs or of a mark (`KpfResApplyLeft`, `C`, `D`, `DC`, `KpfResApplyLeftMany`, `C`, `D`, `DC`, `KpfResApplyMark`,
`C`), `KpfResPayIou`, `KpfResCallPay`, and `KpfBackedExpireLeg` (an ended option's gain paid into its position). 15.29's bucket,
built for a lying quorum, is built here a reserve: two numbers, the level and the time it was counted at. A payment is
no more than the level filled again by the time since (shown by an input that landed at or after it, 15.10); what
it does not pay is an IOU, as what a reserve does not hold is today (`KpfResApplyLeft` 225-235). What a ledger note pays
in fills it again, up to the burst: a maker that pays in to withdraw gains nothing.

The reserve's moving part has no place free (`forms.md` 18-30, `reserve.rs` 244-268: owner, owed, time, periods,
rate, basis, called, id). The two numbers go in the ledger beside the claims' three (`reserve.rs` 270-285): the 27
bytes that 21 scripts show in `gbook` (9..36) become 45. Those 21 change a constant (the payers among them more);
`KpfBackedOpenLeg` a constant and no name (its stack has no place to spare: 5716, 7033-7036), to be compiled to confirm;
`KpfResApplyMark` and `C` open the ledger's parts where they take their hash. Some 80 bytes a payer (estimate). Not a
separate object: an object under the registry's id is what a lie wrote before (b); in the ledger it is the reserve's.

On the feed's 56.7 hours (`run/feedlog`, 680 epochs of 300 s, a range of 8.2 %; the worst way: every gain taken
out in its epoch; the reserve at its requirement; `the_allowance_against_honest_payouts_on_the_feed`):

| Burst, a hour | A lie nobody disputes takes at most, 1 / 8 / 24 h | Honest payouts wait (epochs; longest): all one way, users long / short | Set off by half, long / short |
|---|---|---|---|
| 5 %, 1 % | 6 / 13 / 29 % | 57 %, 9.4 h / 92 %, 42 h | 33 %, 5.5 h / 89 %, 41 h |
| 10 %, 1 % | 11 / 18 / 34 % | 20 %, 2.7 h / 88 %, 36 h | 6 %, 1.2 h / 70 %, 12 h |
| **10 %, 2 %** | **12 / 26 / 58 %** | **6 %, 1.7 h / 61 %, 11 h** | **1 %, 0.4 h / 40 %, 4.8 h** |
| 15 %, 3 % | 18 / 39 / 87 % | 1 %, 0.4 h / 35 %, 5.3 h | 0 % / 12 %, 2.8 h |
| 25 %, 5 % | 30 / 65 / 100 % | 0 % / 9 %, 2.8 h | 0 % / 1 %, 0.2 h |

The path fell 5.3 % in its worst day: a reserve all one way with its users short paid 70 % of its reserve. No
payout limit tells an honest payment from a false one: what an owner away for a day lets out is what its honest users
could take in a day, and on such a day that is most of a reserve. The dial is the owner's risk against its winners'
wait; a winner that will not wait sells its position on the book, where the reserve pays nothing.

CHOSEN HERE: a payout limit a reserve of **10 % of what it holds at once and 2 % an hour**, filled again by what ledger notes
pay in, library constants, in the ledger beside the claims, checked in the thirteen payers.

### 2.6 The set, and the bound reached

(c), (b), (a), (e) and (d), all chosen. Each buys a different thing: (d) the bound where nobody watches; (b) that a
reserve's own watcher is enough, and that T is the lie's size; (a) that a watcher that disputes ten in eleven makes
lies lose, and is paid for it; (e) that a watcher that runs disputes in time; (c) that no stranger withdraws a reserve or
states for a user.

A liar nobody disputes, asking everything every epoch (`a_liar_nobody_disputes_...`; asserted under the burst and
the hours' refills, of what the reserve held, for every hour of a day): **11.6 % in the first hour, 23.2 % in eight, 44.2 % in a day; today
100 % in one dispute period.** A day of ten positions of 5 KAS each lying once in two lives (260 s), the mean of 200
days (`a_day_of_an_attacker`; under the paper no lie is stated at `p` of 0.95 and above, asserted):

| p | Reserve 60: today, the attacker's net / the reserve's loss | Under the paper | Reserve 600: today | Under the paper |
|---|---|---|---|---|
| 0 | 60.0 / 60.0 | 26.5 / 26.5 | 600 / 600 | 265 / 265 |
| 0.5 | 59.5 / 60.0 | 6.6 / 26.4 | 600 / 600 | 116 / 265 |
| 0.9 | 55.0 / 60.0 | 0.6 / 15.1 | 595 / 600 | 29 / 265 |
| 0.95 | 50.9 / 60.0 | 0 / 0 | 591 / 600 | 0 / 0 |
| 0.99 | 7.3 / 60.0 | 0 / 0 | 551 / 600 | 0 / 0 |

What remains: the user's own lies within (d); a stranger's liquidation taking its stated fee from a position's coins; a
false call liquidating every user of a reserve at its prices (what moves into the reserve is bounded by nothing, what
leaves it by (d)); an owner's false withdrawal against its users (by its own key); a token's vault note (kinds 14, 15), paid
by a vault and not by the reserve; and every lie of a lying committee (below).

## 3. X12: a leaving's price

A close is checked on both sides (`KpfStmtAnswerPrice` 277-293: within the tolerance of the committee's price either
way): a loser states its loss the tolerance less the safety in its favour, and a user that chooses when it closes
gains 23.8 basis points a leg at the runs' terms, 8.0 at a hundred times (`RESEARCH-PASSIVE-SHARD.md`, W1).

| Option | What an honest user pays | What is left of the edge |
|---|---|---|
| **a losing leg's price checked on one side**: of a close (kind 8), a leg that closes at a loss at its price is right only at or below the committee's price for a long, at or above it for a short | its price the safety worse than its reading: **7.4 basis points (the 99th of a hundred, 15.23) to 15.5 (the most of two processes)**, on losing closes alone: 0.074 to 0.155 KAS a close of a leg of 100 KAS; 3.7 to 7.8 a leg where half the closes lose | the better of the feed readings within a max delay: some 1.35 basis points a close at 10 s (`RESEARCH-PASSIVE-SHARD.md` 106) |
| a holding fee (15.19) | by the day, from every leg | the edge is a close's, not a day's: a fee by the day prices a leg held an hour at a twenty-fourth of it |
| a spread at entry above 24 | 24 basis points on every entry, winners' and losers' | none |

CHOSEN HERE: a losing leg's price checked on one side, in `KpfStmtAnswerPrice` for kind 8 (it is shown the leg, its
way and entry, and `said` with the leg named; some 60 bytes, estimate), the model's `price_right_at` the same, and
the tool's watch disputing a loser's price above the committee's. A winner keeps paying the band (14.9). Until it is
built an owner prices it (`--fee-bps`, the spread of `executor run --jobs take`), as X12's row says.

## 4. X11: the position's time written when stated

`KpfBackedAnswerWithdrawClose` checks the user's side cooldown and writes it only where a statement is applied (291-303); one answered wrong or
lapsed writes none, so the user states again at once and holds its own liquidation off for half a bond a round. Today
a position of 5 KAS held off all day costs 240 KAS, of 30 KAS 1,440 (`a_user_that_holds_off_its_own_liquidation`).

CHOSEN HERE: **the twin binds the statement to the position with the user's side cooldown already written** (`t0` and twice
the longest a statement lives), for the user's kinds 7, 8, 12, 13 and 14, as `KpfBiState` does (224-228); it
checks `t0` against the time there. `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerMark`, `KpfBackedAnswerSplit` and `KpfBackedAnswerTokenOut` (for kind 14) stop
checking the time and carry the bound position's as it is: a check at the end would read a max delay above its mark
once a point was answered right, and answer a right statement wrong (`DESIGN-BILATERAL-STEP2.md` 11, departure 1).
Kept: a liquidation (9) and a sale (15) are anyone's and held to no cooldown written by the user; a call close goes over
statements (14.6). Then a user holds its position at most half the time (one statement in two lives: 130 s of 260 at
these periods), and a liquidation lands in the other half.

What a user loses: after a statement that ended without being applied (wrong, lapsed, late), 260 s before its next
statement at a period of 60 s and a max delay of 10 (100 at 20 s), where today it states again at once. A griefed
honest statement costs that wait.

## 5. The watch as a paid service

| Who | Is paid today | Under the paper |
|---|---|---|
| disputes a price that nobody answers (it lapses) | its bond back and half the stater's, the ledger note's part aside (`KpfStmtDisputePoint` 178-200): 0.1 KAS at the least bond, 0.25 on the reader's position | half the stater's: T/20 where T is above ten times the rule's bond |
| answers an end that is wrong | half the stater's bond to whoever answers (`KpfBackedAnswerWithdrawClose` 123-133): anyone, a race | the same |
| keeps watch where nobody lies | nothing | nothing |

A catch pays for itself (a point disputed weighs 4,607 of storage mass, 3,658 bytes in the bilateral form's
measures, `DESIGN-BILATERAL-STEP2.md` 11: some thousandths of a KAS); keeping watch does not: where lies lose, none
is stated, and a watcher that is paid by catches is paid nothing. A standing reward in a script is not chosen: no
script can tell a watcher that was there from one that was not (a watcher shows itself by a dispute, and there is
none). CHOSEN HERE: no script; a reserve's holder runs or hires two watchers on two machines (two up 90 % of the
time: `p` 0.99); the scaled bond pays each catch; (d) bounds what a day with none costs.

What a user asleep for a day loses, at worst:

| | Today | Under the paper |
|---|---|---|
| a reserve-backed position | all its coins and its legs' gains, by any key's withdrawal or close (a bond of its pot's rate, 0.2 KAS at the least); its gains unpaid where any position of the registry drains its reserve | its coins at the most, by a stranger's false liquidation (its fee and a loss at a false price); its gains wait where its reserve's payout limit is spent (a day of lies: 44 % of the reserve) |
| a bilateral position | its margin, by the other side's false liquidation or withdrawal (`KpfBiState`: only the two keys state; a withdrawal's outputs held) | not changed |

## 6. What changes, and what an honest user pays

| Script (of the 75, and one new) | Change | Size (estimates) |
|---|---|---|
| `KpfStmtState` | (c) kind 5 by the owner; (b) no ledger note for kinds 1 to 5, a call's objects held; the reserve-backed kinds go to the twin | 1,907 bytes today; less some 300, more some 170 |
| **`KpfTChangeC`** (new) | the reserve-backed kinds: (c), (b) with the fold, (a), X11 | about 2.4 to 2.6 kB; stack to be measured |
| `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerMark`, `KpfBackedAnswerSplit`, `KpfBackedAnswerTokenOut` | X11: the time is not checked at the end | smaller |
| `KpfStmtAnswerPrice` | X12: a losing leg of a close on one side | some 60 more |
| `KpfResOpen` | (e) a period of 600 DAA at the least; (d) the payout limit written full | some 100 more |
| the 13 payers (2.5) | (d) the payout limit | some 80 more each |
| 10 more that open the ledger (`KpfBackedOpenLeg`, `KpfBackedOpenLegOption`, `KpfResAnswerRow`, `D`, `KpfResAnswerPrice`, `KpfResPutRowOption`, `KpfResRemoveRowOption`, `KpfResVoidLeft`, `D`, `KpfResWriteExpiry`) | (d) the claims' bytes 27 to 45: a constant | none |

Not changed: `KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDisputePoint`, `KpfBackedAnswerRow` (they read the bond and the period from
the change hash), `KpfBackedOpenLeg`'s logic, the ledger notes' forms, the bilateral position. A library of 76. Beside them the
model (`backed.rs`: `c_bond_for`, the position and ledger note a statement writes; `price_right_at`), the builders and the
commands.

| Rule | An honest user pays, in KAS | In seconds |
|---|---|---|
| (c) | nothing | none |
| (b) | a statement 1 to 1.5 kB larger, its fee by its size (a leaving cost 0.011 KAS in all in live run 29, 15.21) | none |
| (a) | posts the larger of the rule's bond and T/10, back at the application: 0.5, 1.0, 10 KAS for a gain of 1, 10, 100 on a position of 5 (and 5 KAS of `NOTE_BACK`, as today) | the period and a round, some 90 s, as today |
| (e) | nothing | up to 40 s a statement, where an opener chose 20 s |
| (d) | nothing while the payout limit holds | waits on days like the path's worst: the table of 2.5 |
| X12 | 7.4 to 15.5 basis points of a losing leg's worth, a close | none |
| X11 | nothing | 260 s after a statement that was not applied |

## 7. Order and migration

**The tool alone, first** (any library; on the testnet's objects as they are):
1. `reserve open` refuses a dispute period below 600 DAA; `position open` and `leg open` refuse such a reserve and say
   why; the loop's round and 10 s to land are held inside the period (15.18).
2. The loop disputes, on **every** reserve-backed position and reserve of the registry and not its own reserve's alone (H1):
   any statement whose objects it cannot rebuild, a withdrawal, close, mark, split or tokens' leaving of a key that is
   not the user's (answered wrong, `KpfBackedAnswerWithdrawClose` 312, 339), and a withdrawal of a key that is not the owner's
   (`KpfResAnswerWithdraw` 188). Each wins half a bond.
3. Every command that shows a reserve says what it can lose in one period where nobody watches: today all it holds.
4. X12 stays priced by the owner meanwhile; X11 and (d) wait for scripts.

**Then one new library of 76**, built in this order, each at the engine: the twin first, compiled and its stack
measured, with (c), (b), (a) and X11 (it closes the stranger, the registry-wide ledger note, laundering and the hold); then
X12's line and (e)'s; then (d), the largest (thirteen payers and the ledger of ten more). One review at the engine of
the whole, then a live run. **One library, so the testnet's objects end once**: no object of the 75 is carried
over; owners close their reserves, users leave by a hand-over or a statement, and open again under the new library.

CHOSEN HERE: the tool's four first; then the one library in the order above.

## Open for the reviewer

1. H1: does any script bind a ledger note to the position that wrote it, or a reserve to accept ledger notes of its own positions
   alone? This paper found none (`KpfResApplyLeft` 117, `KpfStmtApply` 163-177).
2. Do the rules of kinds 1 to 5 write no ledger note (so that refusing flag 2 there breaks nothing)?
3. Is T (a ledger note's ask above nothing, a debt lowered, a withdrawal's amount) all a reserve-backed statement takes from its reserve
   once (b) holds, with the coins no more than before and the debt not below nothing?
4. Does the twin fit the stack with six legs folded and fifteen arguments?
5. Is a call held enough by its two objects, given that its prices liquidate every position?
6. The payout limit as shares of what a reserve holds, filled by what ledger notes pay in: can anything fill it without paying
   in? Is a withdrawal to be under it too (15.29 counted a withdrawal; here a withdrawal is the owner's alone)?
7. Does a longer `gbook` cost `KpfBackedOpenLeg` no place of its stack?
8. The one-sided check against a day of news: the safety of 7.4 to 15.5 was measured over three hours (one machine)
   and twenty minutes (two processes) of an ordinary day (15.23).
9. Should a liquidation's T (a liquidation that asks the reserve) carry the tenth, or does it make a liquidation costly where it is due?
10. A period that grows with T: is (d) alone enough against one large lie?

## What this does not answer

**A lying committee.** A statement at a false price that a quorum signed is answered right: (a), (b) and (c) do
nothing to it. (d) does: it is 15.29's bucket built a reserve, without its cap object, its seasons, its rent or its
pot, so a lie that lasts the thirteen hours 15.29 corrected to takes at most some 30 % of each reserve's holding
(the model's liar: 23.2 % in eight hours, 44.2 % in a day), and the sum over reserves is held against no quorum's
stake. Those who did not lie are not made whole.

**A silent committee.** (a) raises what silence costs an honest user: a price point nobody answers lapses at the
stater's cost (`KpfStmtDisputePoint` 178-200), so a griefer is paid T/20 of an honest winner's statement for each round the
committee is silent (0.1 to 0.25 KAS today), and X11 makes the winner wait two lives between rounds. The book asks
no committee. Losers left unliquidated under a silent committee (`RESEARCH-PASSIVE-SHARD.md` 11) are not touched.

**Not measured**: the twin's size and stack; a statement's bytes; a day of news (the log's 56.7 hours have none,
and moved 2.2 % at the most in an hour); the honest flow is the worst one (every gain out in its epoch), what users do is not known; the
model's attacker is rational, and an irrational one is bounded by (d) alone.

## The review of this paper, and what it changes (review T30; 2 December 2026; one reviewer; at the engine: `auditT30_statements.rs`, five tests)

**Where this section and the sections above differ, this section holds.** Verdict: not into the whole design
as written; with H1 to H8 changed it can go in. What stands: who states (c); outputs held when stated (b) as
the core; a least dispute period of 600 DAA, now held in `KpfTChange` (H1); X11 and X12 (the safety on a losing
leaving is not counted twice with the band: the band charges winners, the safety losers); an allowance, at
10 % at once and 2 % an hour; and the scale of what is exposed today, which the engine confirms and which is
larger than the paper said.

### What is built, shown at the engine (each test passes while it asserts the defect)

| | What the test does | Taken | Bond (given back) | Time the victim has | |
|---|---|---|---|---|---|
| (i) | The attacker opens a covered account with a seed of its own and signs as both keys (`KpfTOpenC` asks no shard to exist), **with a dispute period of nothing**. It states a take whose second entry is a note naming shard S2; the take lands at its time and the lateness, so no dispute can be stated (`KpfTPoint` 138), and it settles at once. `KpfTLeft` on S2 pays the note | S2's 100 KAS at once and 50 more owed by a note of the rest; an honest user's leg is struck from S2's books, so that user's own note no longer applies | 0.2 KAS | **none: no watch stops it** | **critical** |
| (ii) | A stranger states a draw (kind 5) on a shard, and nobody disputes it | 100 KAS, or the shard written again with the stranger as its owner | 10 KAS (a tenth of what the shard holds; 1 KAS at the least) | the shard's dispute period | high |
| (iii) | A user's take writes its own account with a leg nobody entered (long 10 units at 1); a later leaving at 10 is right by the rule (the model says so and `KpfTCEnd` answers it right) | 89 KAS of the shard's 100 | 0.2 KAS, then 5.2 | the first statement's dispute period alone | **critical** |
| (iv) | A stranger states a step (kind 9) on a user's account of 2 KAS: the first entry pays the stranger the account's coins, the second is a note of the user's own leg asking all the shard holds | 2 KAS of the user's and 100 of the shard's | 0.2 KAS | the account's dispute period | **critical** |

None was run before: live run 27's lies were users' own leavings 5 % over the feed (0.85 KAS each); the test
`thin_draw` states a stranger's draw and only ever disputes it. **So, of the testnet as it stands: any shard
of a registry is emptied by anyone, at no risk, whatever its owner watches.**

### The paper's design

| | | What is wrong | Corrected |
|---|---|---|---|
| **H1** | critical, of what is built | An account's dispute period is its opener's. An account of a period of nothing makes a watch of the whole registry useless, and a least period in `KpfTShardOpen` never reaches such an account. "One registry a shard" does not close it (anyone opens from that registry's anchors with a seed of its own) | `KpfTChange` refuses an object whose dispute period is below 600 DAA (one line) |
| **H2** | high | A liar has half its bond back by answering its own lie wrong (`KpfTCEnd` 119-133 pays half to whoever answers): the share truly at stake is T/20, so a lie stops paying only where more than 20 in 21 are disputed, not 10 in 11 (the model at that share: 7.9 KAS a day at p = 0.95 on a reserve of 600 where the paper had none; 55 at 0.9 where it had 29); and an honest watcher earns nothing | The answer's half is paid to the disputer, and the share is set so that the half that cannot come back meets the aim: T/5 |
| **H3** | high (at the engine, the fifth test) | A mark whose note asks below nothing fits every line of (b)'s table with T of nothing; it moves the leg's entry, and a later right leaving takes 89 KAS | The twin refuses a mark whose ask is not above nothing |
| **H4** | high | The bound ("10 % at once and 2 % an hour with nobody disputing") is false as said: false takes (kind 7), tokens out (14) and understated losses (8, 9) leave the shard through no payer (`DESIGN-COMMITTEE-LIMITS`' K8), so the users' coins and the collateral bound them, not the allowance; a call's bond is capped at a hundred keeper's fees (10 KAS on the testnet's terms), so a false call pays even at p = 0.99 against a shard of a few thousand | The bound is of payouts alone, said so; a token's worth counted in T; a call's bond no less than a hundredth of what the shard holds |
| H5 | medium | (b) as worded refuses right statements: a sale raises the account's coins and writes a ticket and a note; a step pays its stepper a fee; a split writes a second account; a leaving of every leg ends the account. And a stranger's sale at a false price takes any token leg for 0.2 KAS | The objects each kind writes listed; a sale held to a price read in clear |
| H6 | medium | The refill is to count coins received (`KpfTLeft` 182-189), not the size of an ask below nothing; the draw is left outside the allowance | Both in (d); draws inside |
| H7 | medium | Two accounts hedged against each other spend the allowance (leave the winner, keep the loser), for spreads | Said; the board is the way out |
| H8 | medium | The honest wait is as the paper said: at the requirement, on a day all one way with users short, payouts wait in 61 % of epochs, up to 11.3 h, 37 % of the reserve queued. At twice the requirement: 10 % and 2.8 h | The tool advises a multiple of the requirement |
| H9 to H12 | low | An allowance as an object of its own is the fallback if the largest payers (`KpfTLeftAllD` 11,922 bytes, `KpfTLeftAllDC` 12,629) or `KpfTEnterS` do not fit; none of the model's nine tests can fail; 600 DAA leaves nine seconds against the worst watch measured (51 s): it holds on the testnet, not under congestion | |

The watch's p of 0.99 is an assumption (two watchers each up nine tenths), not a measure. With H2 corrected
the paper's numbers stand: at p = 0.9 an attacker nets 0.6 or 29 KAS a day (a reserve of 60 or 600), at 0.99
nothing.

### Conflicts with the other papers, and which rule holds (the reviewer's)

- Who loses a bond where no citation comes: `DESIGN-COMMITTEE-LIMITS`' b4 as its review corrected it (both
  bonds back on kinds 7, 8, 12, 13, 14 alone); "a lapse costs the claimer T/20 to the watcher" goes; what
  deters is H2's correction.
- The allowance: this paper's 10 % and 2 % an hour of what the shard holds (the committee's 5 % a period of
  4 h 20 min makes honest payouts wait in 51 to 91 % of epochs, up to 42 h); the committee's stake recomputed
  on that base; refilled by time, not by season; draws inside.
- "No price since S" becomes a kind of the twin `KpfTChangeC`; one library of 79.
- Accounts of two: `DESIGN-RESERVE-BEHIND-PAIRS` runs at 50 DAA where `DESIGN-BILATERAL-REST` asks 600.

