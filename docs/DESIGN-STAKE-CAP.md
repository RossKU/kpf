# Design: a committee's stake against what its prices decide, and a lie held until its judge speaks (20 December 2026)

Status: a design on paper, by one protocol designer, from `main` at `38fe9547` (the library of 90, decisions up to 180
of `docs/DESIGN-SILENCE.md`); decision 216, the statement's side of the hold (the library of 91: "As built", at the end,
decisions 217 to 226), the committee's record and the tool are built ("As built, the committee's side and the tool",
decisions 227 to 235), 10.5 is run on testnet-10 (`docs/LIVE-56.md`, `docs/LIVE-57.md`, `docs/LIVE-58.md`) and what
the runs found is built ("As built, after live run 56", decisions 236 to 245; "As built, after live run 57", 246 to 249;
"As built, after live run 58", 250 to 254; "As built, after live run 59", 255 to 261; "As built, after live run 60",
262 to 265; "As built, after review A24A", 352 to 359). **The record as first built could be escaped by any liar**
(`docs/DESIGN-PQ.md` 2.3): it now hangs on the
verdict, in a new committee family ("As built, the record on the verdict", decisions 330 to 340, numbered there). Where
5.3, 5.8, 9 and the older "As built" sections say that only a slash that empties a member writes a record, that section
holds.
`docs/PRINCIPLES.md` holds over this page. It answers CJ16 of `docs/THREAT_MODEL-WHOLE.md` with X-5 and CJ1, and reads
CJ2, CJ3, CJ13, CJ15 and X-10 beside them. Decisions continue the numbering from 200 (section 11).

Reviewed on 20 December 2026 by one reviewer, on paper, given this page and the code's paths and not the author's
conclusions (R1 to R13, the last section). The body carries the amendments, marked with their finding's id; where the
review section and the body differ, the review section holds.

Words are the glossary's and the statement machinery's. A statement **stands again** where a point of it was disputed
and answered RIGHT, or a late dispute of it was dismissed: its change carries the mark beside its max delay
(`contracts/KpfStmtDisputePoint.sil` 47-51). New here: a statement that stands again is **frozen** by a bond; a
refuted charge that empties its member writes a **struck record**; a frozen statement is **voided** by a struck record
or **thaws** after W_max; the **kept bond** is the disputer's bond an answer RIGHT keeps in the statement. Marks on
numbers as in `docs/DESIGN-SILENCE.md`: **(m)** measured or read, with where; **(e)** estimated; **(c)** computed here
(`python` arithmetic of the formulas given, nothing compiled); **(a)** assumed. The reference terms are
`docs/ECONOMICS-AS-BUILT.md`'s: maintenance 500 bp, tolerance g 50 bp, bond rate 1,000 bp, dispute period 600 DAA, max
delay 100 DAA, `P_PRICE` 1,800 DAA; P183 (one leg of 100 KAS of notional, 10 KAS a side, a statement's bond 2 KAS) and
P249-1 (one side behind a reserve of 100 KAS, bonds of 1 KAS). The committee's, testnet: epochs 3,000 DAA, exit 72,000
(2 h), quorum 6,700 bp, spread 10 bp (`crates/kpf-protocol/src/committee.rs` 448-449); a committee that writes day
tables keeps an exit of 30 days and two epochs at the least (`KpfCommitteeDay.sil` 513-517). The judge's: lead at 1.25
times, rounds of 432,000 DAA (12 h), stake aged 6,048,000 (7 days), a tenth of the losing side burned, 100 KAS the least
stake (`judge.rs` 122-126); a charge's bond 10 KAS, contested within 36,000 DAA (`committee.rs` 236-240). Ten DAA a
second. A **round trip** is one close of a faced position and its entry again.

## 0. The answer first

1. **What a lie reaches, as built.** On the live forms only a position's two keys state; a stranger states only a
   close of a side behind a called reserve, whose note is rebuilt from the position (`docs/ECONOMICS-AS-BUILT.md` 1.1,
   row 1). So a lying quorum takes through accomplices that are sides: **the other side's margin** in a position of
   183 bytes, **the whole reserve behind the other side** in one of 249 (no payout limit is built: row 7), from any
   right statement its note answers WRONG half that statement's bond (X-10), and, by a false day note alone, **an
   option leg of a merged position dropped with no statement** (`KpfBiMergeOption.drop`) **[R2]**. An accomplice is a
   side of every order it takes, so what a lie reaches is what the accomplices face, which grows with the gross and is
   held against no stake.
2. **Its cost** is the quorum's stake, and only where the judge refutes charges (a verdict takes no more than its NO
   side brought). Testnet: three of four members of 12 KAS, 36 KAS, where one reserve holds 56 to 100 KAS. A plausible
   mainnet committee of seven at 100,000 KAS (a lie needs five: 500,000) is out-taken above 5 million KAS of notional
   faced at margins of a tenth (section 3).
3. **No cap on the gross, in any form.** No script sees a sum without an object every match and every end spends
   (`docs/GOAL.md`, "Not goals"), tickets every position carries through every end script, or allotments (refused as
   written: `docs/DESIGN-COMMITTEE-STAKE.md` S1). A cap an object bounds each object and not their number; a payout
   limit paces and, with no verdict a script reads, pays the rest later (`docs/DESIGN-BOND-BEHIND.md` B2). A cap that
   held would need stake of a tenth of the notional faced, 1 % of it a year at 10 % (section 4).
4. **Chosen: nothing a committee's price decides is paid before its judge can speak.** Every path by which a lie's
   note moves a coin goes through a statement that stands again, once the option leg's drop asks for a statement
   (1.2), so:
   1. a statement that stands again is applied no sooner than its position's dispute period after it stood, and is
      not disputed again **[R7, R10]** (but at its price, once, where no price was answered: decision 354);
   2. in that period anyone **freezes** it, once, with a bond F of at least the statement's bond; frozen, it waits
      W_max = **30 days** (25,920,000 DAA) **[R5; decisions 355, 356]**;
   3. **every refuted charge** ends its member's place and writes a **struck record** under the committee's id: the
      charged market, the charged price's time t_first and t_end, the last time the member's signature counts (decision
      261); a contest of a charge brings at least what the member joined with **[R4, R12; decisions 330 to 340]**;
   4. anyone **voids** a frozen statement of a position with a leg of that committee and market whose time lies in
      [t_first, t_end]: the position as it was, the stater's bond to the stater, **the kept bond to the side the
      statement was against**, F to the freezer **[R1]**;
   5. with no record a frozen statement **thaws** at W_max and is applied, F burned (decision 355);
   6. an answer RIGHT pays 0.1 KAS to whoever answers and keeps the rest of the disputer's bond in the statement; at
      the apply a quarter of the bond goes to the stater and the rest to the copy, as built less the answerer's
      quarter; at a void all of it to the side the statement was against **[R1, R9]**;
   7. an option leg is dropped from a merged position only once a statement has entered it again at its day **[R2]**.
5. **What a lie then takes** from a side that watches: **nothing**, wherever **one** of the liars that signed it is
   charged and refuted within 30 days, **whatever the gross** and whatever the liars do with their stakes; they lose
   what the verdicts slash. **This is true of a committee of `committee create --struck` made from 23 December 2026 on,
   and of no other.** Of every committee before it, those the live runs 56 to 60 used included, it was not: a liar left
   no record by a proof against itself, a second charge, a charge of its own or a contest of its own, and its lie was
   paid after 30 days (`docs/DESIGN-PQ.md` 2.3; run at the engine). The condition is the judge's, as in every design:
   the honest side opens a charge of one liar with one aged judge stake of at least what that member joined with, and
   above 0.8 of what the liars bring against it **[R6]**; that voids the lie. To end the lying, as many are emptied as
   5.8 counts. What is left: (i) a side that does not watch, which any lying counterparty reaches, committee or not;
   (ii) the band (CJ2): a price within g is never charged, up to about g more a close, 50 bp of the notional; (iii) a
   judge the liars outweigh, or liars that each joined with more than any aged judge stake there is: all of it 30 days
   later, and the freezers' bonds; (iv) under a speaking committee, a side's own shield of 1.2, as built **[R3]**.
6. **What the honest pay**: a statement disputed and answered RIGHT waits up to one dispute period more (60 s; nothing
   more where the answer landed early, as built) **[R10]**; a griefer holds an honest winner 30 days for its dispute
   bond and a freeze bond, the first then the winner's and the copy's, the second burned; a side that freezes a lie has
   its bond locked 13 to
   25 hours.
7. **What a participant is shown**: `market risk` rebuilt for the live forms (as built it is refused whole with the
   171 family): the quorum's fewest members and least stake, the judge block's aged stake now against what emptying
   the liars would take, the gross under the committee from a folder, the committee's notes against the feed (the
   band), and the hold's lines (section 7).
8. **Scope** (e): one new library script, `KpfStmtHold` (about 2,500 bytes); 24 answers, 4 applying scripts and
   `KpfStmtDisputePoint` changed by tens of bytes each; `KpfBiMergeOption` and the option states for the drop. A library
   of 91 names. A new committee: `KpfStruck` (about 300 bytes, as `KpfDayNote`), the slashes of `KpfCommitteeDay`,
   `KpfCommittee` and `KpfExit` (about 250 each). The tool: the loop's freeze, charge, decide and void, the "lie seen"
   mark, `market risk`.
9. **Seventeen decisions** (200 to 216), each with one choice.

## 1. The question

### 1.1 The rows

| Row | As the threat model has it | Read here |
|---|---|---|
| CJ16 | nothing caps the gross a committee prices against its stake; answer proposed `market risk` | the command is refused on the live forms (`docs/DESIGN-RESERVE-SOUND.md`, "As built, the 171 family to legacy"); 1.2 says what "priced" reaches |
| X-5 | one quorum's lie reaches every reserve and every bilateral position of its markets | every position and reserve its accomplices face, the bonds of every statement anyone disputes, and the option legs of merged positions (1.2) |
| CJ1 | a quorum signs a false price; accomplices state or answer with it; depends on a payout limit a reserve | the payout limit is not built and would pace, not bound (3.2) |
| CJ3 | a verdict held off: 13 h at least, about 10.5 days for 100 to 10,000 KAS | 1.3; W_max is sized on it (5.8) |
| CJ2 | a lie within the tolerance, never charged | the residual of 5.9 (ii) |
| X-10 | a right statement answered wrong with a false note pays half its bond to the answerer | unchanged; the tool's "lie seen" mark holds it to one bond a position (decision 208) |
| CJ13 | three equal members: one refusal is a silence | testnet's four: one key holding three is the quorum (9.12) |
| CJ15 | tickets respent every block block attestations | a silence, not a lie; nothing here uses a ticket (9.12) |

### 1.2 What a lie reaches, as built

| The path | Who | What it takes | Bounded by |
|---|---|---|---|
| A side states a close, a liquidation or a mark at the false price; the other side disputes its price point; the side answers with the false note, RIGHT; the statement stands again and is applied at once where the answer landed past `t0 + lateness + disputePeriod`, after a period where it landed before (`KpfStmtApply.sil` 111-115) | an accomplice that is a side | P183: the other side's margin (10 KAS); P249: the note asks the reserve behind the other side, up to all it holds (`either.rs` 1040-1055, no cap on what a note asks; ECONOMICS row 7) | the pot; the reserve |
| **The shield**: the same side disputes a right row of its own statement at once and answers it RIGHT by arithmetic, in the next block if it likes (as this paper first had it, "just before the last time to dispute": review A24A-1; no sooner than 1,200 DAA since decision 352). The other side cannot dispute meanwhile (one dispute at a time); it can answer the price point WRONG while that dispute is open (an answer may answer another point WRONG), but only with a true price, which a lying quorum does not sign and a silent one does not either. The statement stands again with no price answered, and its price is then disputed once more (decision 354) | the same | the same | the same; as built under a speaking committee the other side's remedy is that WRONG answer (`docs/DESIGN-IR-CORRECTIONS.md`, item 2 of its last list: the shield stays as built) **[R3]** |
| A right statement of an honest side, disputed by anyone and answered WRONG with the false note | anyone | half its bond to whoever answers (`KpfBiAnswerPrice.sil` 109-119); the statement ended | the bond |
| A statement of no price answered with a false price (`KpfBiAnswerNoPrice`) | anyone | half its bond | the bond |
| An option closed at its day, its price answered with a false day note (`KpfBiAnswerPriceOption`) | an accomplice that is a side | as a close | as a close |
| **An option leg of a merged position dropped by anyone** with a day note of its day whose price equals the leg's entry (`KpfBiMergeOption.sil` 385-400). An unsettled leg's entry is its strike K (`docs/DESIGN-OPTIONS.md` 2.3): a false day note at K drops an option in the money, its holder's claim with it, and no statement is made **[R2]** | anyone | the holder's payoff | nothing |
| Anyone's close of a called reserve's side | anyone | the claimants' shares, to the counterparty (ECONOMICS N12) | the called reserve |

Two rows matter for the design. **What a lie decides is had by standing again, not by a price answer**: a bound placed
on the price answers (option (f) of section 4) is passed by the shield. **And one path moves value with no statement at
all**: the drop, which decision 216 closes so that it, too, follows a statement.

An accomplice faces any order it takes: a side's order on the book, and a reserve's order once it has stood a minute
in the clear (the exposure rule). So X-5 holds as "every position and reserve the accomplices face", which is as much of
the gross as they are willing to trade into before the lie.

### 1.3 How long a lie lasts (CJ3)

| | Time | From |
|---|---|---|
| a charge made | while the member's stake is in the committee or in its exit: 72,000 DAA (2 h) after it leaves on testnet's plain committee; 30 days and two epochs on one that writes day tables | 5a ("the unbonding time U is the time a false signed price can be charged in"); `KpfCommitteeDay.sil` 513-517 |
| contested | within 36,000 DAA (1 h), by a judge stake aged 7 days on NO | `committee.rs` 236-240; `judge.rs` 122-126 |
| the verdict | a round of 12 h after the last change of lead: **13 h** where nobody retakes it | `judge.rs` 91, 107-109 |
| the honest side opening with all it has | 13 h where it holds more than 0.8 of the liars' aged stake; else the liars lead at 1.25 times it and the charge is upheld at **25 h** | (c), `need()`: 1.25 times |
| both escalating at the least, from 100 KAS | to 1,000: 11 changes, 145 h (6.0 days); to 10,000: 21, 265 h (11.0 days); to 100,000: 31, 385 h (16.0 days); to 1,000,000: 42, 517 h (21.5 days); within 30 days: 58 changes, to about 42 million KAS | (c), `JudgeParams::need` |
| a slashed member | signs until its epoch ends | 5a |

## 2. What was decided before, and what is built

| Where | Decided | Here |
|---|---|---|
| `DESIGN-COMMITTEE-STAKE.md`, "Decided" 1 | a member's weight capped at a number the committee names, when its scripts are next opened | not changed; the new committee of decision 207 is that opening, and this page asks nothing of the cap |
| the same, 3 | a refuted charge does not empty the member: `min(stake, NO)` | kept; **only a slash that empties the member writes a record** (5.3), so a record costs a whole member **[R4]** |
| the same, 4 | allotments: not now; to be designed again with a price and a fall back to the payout limit | **closed for this threat** (decision 200): what they bounded (a reserve's own coins, a season) the hold bounds wholly |
| the same, 5 | who pays the judge's standing stake: nobody yet; the tool shows the committee's and the judge's stake against what stands under the committee | kept; the hold gives a side its own reason to stand judge stake (5.8) |
| the same, 6 | a slashed stake burned | kept, but 1 KAS of it for the record (5.3) |
| `DESIGN-WHOLE.md` "Decided" 7 (its 2.3 still reads 10 % at once) | a payout limit of 5 % at once and 2 % an hour, decided, not built (`crates/kpf-cli/src/entrance.rs` 109) | not reopened; not the answer to this threat (decision 210) |
| `DESIGN-WHOLE.md` 2.1 row 4; `DESIGN-IR-CORRECTIONS.md` item 5 of its last list | an answer RIGHT: a quarter of the disputer's bond to the stater, a quarter to whoever answered, half to the copy; a probe that disputes its own right statement loses three quarters | **changed** (decision 206): the answerer's quarter becomes 0.1 KAS at once and the rest goes to the copy at the apply, so a probe still loses about three quarters; at a void the whole bond to the side the statement was against **[R9]** |
| `DESIGN-BOND-BEHIND.md` B2 | a window does nothing against a lying committee until a script reads a verdict; that reading to be designed first | designed here (5.3, 5.4) |
| `DESIGN-JUDGE-FROM-SEATS.md` J3 and line 9 | to slash eleven members the honest side needs about 47,500 KAS ready against a defence of 22,000; with one committee, stand judge stake and build none | the hold needs the liars emptied below the quorum: one member where the quorum is held exactly (5.8) |
| `DESIGN-COMMITTEE-LIMITS.md` 3d | d1 alone (the payout limit); 5a stands, no suspension | 5a stands; d1 replaced by the hold for this threat |
| `DESIGN-SILENCE.md`, built | kind 6, the statement of no price, is never disputed and never stands again | untouched by the hold |
| `DESIGN-OPTIONS.md` 2.3, O2 | an ended option leg, entered again at its day note's price, dropped by anyone | **changed** (decision 216): dropped only once a statement entered it again at or after its day **[R2]** |

## 3. The numbers as built

### 3.1 The cost of a lie against what it reaches

| | Testnet now | `DESIGN-COMMITTEE-STAKE.md`'s base | A mainnet point (a) |
|---|---|---|---|
| The members | four of 12 KAS, 48 KAS (m: `docs/LIVE-43.md`, "four joins") | fifteen at a cap of 2,000 | seven at 100,000 (the author's count of seven: STAKE, "the number of members") |
| A lie needs | three: 36 KAS (a price needs 32.16) | eleven: 22,000 | five: 500,000 |
| What a charge needs | a contest of 100 KAS aged 7 days (none is known under the live committees' judge block: no live run after `docs/LIVE-4.md` shows one) | as testnet | as testnet |
| A position faced gives | P183: the other side's 10 KAS; P249-1: the reserve, 56 to 100 KAS (m: `docs/LIVE-53.md`, `-55.md`; ECONOMICS) | a reserve at its requirement, 2,132 KAS for 40,000 of gross | a tenth of the notional faced (a: the honest side's margin, or the reserve behind it) |
| Out-taken above | **one reserve faced**: 1.6 to 2.8 times the stake (c) | 22,000 of reserves faced: about ten base reserves, 413,000 of gross (c) | **5,000,000 of notional faced** (c) |
| With N = 50 M of notional open, faced at a share f of 0.1 / 0.25 / 1 | | | 1.0 / 2.5 / 10 times the stake (c) |

So with nothing built a lie pays at the testnet's sizes on a single reserve, and on mainnet wherever the accomplices
trade into a few percent of the open notional.

### 3.2 With the payout limit as decided (not built)

What a reserve lets out at 5 % at once and 2 % an hour, `1 - 0.95 x 0.98^h` (c; the STAKE model's epochs give 26.6
% at 13 h):

| Hours | 1 | 13 (the earliest verdict) | 25 (upheld after one retake) | 72 | 252 (CJ3's 10.5 days) |
|---|---|---|---|---|---|
| Let out | 6.9 % | 26.9 % | 42.7 % | 77.8 % | 99.4 % |

It covers a reserve's payers and nothing of a position of 183 bytes (whose pot leaves by no payer); and what a reserve
owes beyond its limit is a note that waits and is paid after the verdict as well, since no script reads one (B2). So it
**paces and does not bound**, and makes honest winners wait on a bad day (61 % of epochs at the requirement:
`DESIGN-WHOLE.md` 2.7 (d)).

## 4. The options

| | The option | Where checked | What it bounds | Against it | Verdict |
|---|---|---|---|---|---|
| (a) | one counter of the gross a market or committee, spent by every match and every end | `KpfOrderMatch`, `KpfOrderMatchBehind`, the takes, every end, merge and net | the open gross | the object every trade touches (`GOAL.md`, "Not goals"; `ARCHITECTURE.md` 15.27); one spend a block a counter; about 40 of the 90 scripts return capacity | no |
| (b) | capacity tickets minted against stake, a part carried in every position | the match writes it in; every end, merge, net, hand-over and offer carries it | the open gross, without one object | every position's layout and about 60 scripts; a stake that leaves cannot call capacity back, so tickets need seasons (STAKE S1's freeze); bounds the gross open, not what a lie takes | no |
| (c) | allotments a reserve (STAKE 2 (a)) | a reserve's payers | a reserve's own coins in a season | S1 (critical); positions of 183 bytes not covered; margins liquidated in pass through | closed (decision 200) |
| (d) | a cap an object: a note asks a reserve no more than k floors; a leg no larger than X | the payers; the match | each object | the number of objects is free (keys are cheap) | no |
| (e) | the payout limit a reserve | thirteen payers (the 171 family's count; the 249 form's five) | a reserve's pace | 3.2: paces; the sum over reserves free; pots untouched; B2; winners wait | not for this threat (decision 210) |
| (f) | a committee's answer budget: one object that only price answers spend, refilled by its stake an hour | the seven price answers | committee-decided value an hour | touched only at disputes, so not a pool of every trade; but the shield (1.2) stands a statement with no price answer; self-dealing spends it for half a bond and silences everyone; every price answer must show what its statement moves | no |
| (g) | **the hold until the judge** | the four applying scripts, one new script, the committee's slash | what a lie is paid before a verdict: nothing | the judge must empty the liars below the quorum within W_max; 24 answers changed | **chosen** |
| (h) | shown only | the tool | nothing | binds nobody | kept beside (g) (section 7) |

**What a cap would have to be.** To hold the cost above the take, the quorum's stake would stand at a tenth of the
notional its liars could face: 5 million KAS for 50 million faced, 0.5 million a year at 10 %, 1 % of the notional a
year of rent (c), and no script could hold it (a, b). The hold needs no stake in proportion to the gross; it needs a
judge.

## 5. The design

### 5.1 A statement that stands again waits a dispute period, and is not disputed again

(Changed by review A24A: an answer RIGHT waits 1,200 DAA, and a statement no price of which was answered is disputed once
more, at its price. "As built, after review A24A" holds where this section differs.)

As built a statement that stands again waits `ageb >= disputePeriod` where its answer landed before `t0 + lateness +
disputePeriod`, and is applied at once where it landed after (`KpfStmtApply.sil` 111-115; `KpfBiApplyWithdrawBehind.sil`
108-111, and its legs and option twins). A price answer lands about 40 s after a dispute (`docs/LIVE-26.md`): 45 to 75
s after t0 by 5.7's times, against a last time to dispute of 70 s, so either way. New: **a change that carries the mark
waits `ageb >= disputePeriod`, always**; a change without it waits as built. The cost is a period more (60 s) only for
an answer that landed late **[R10]**.

And **a change that carries the mark is not disputed again** (`KpfStmtDisputePoint.dispute`, which as built takes one
that stood again before its last time, 146-148). With the kept bond in the object (5.6), a second dispute's lapse, a
WRONG answer or a dismiss would leave the first disputer's bond in the position's pot, where the next statement's
`held` (`KpfBiState.sil` 223, 327) lets it be claimed **[R7]**. What was lost with it: a second dispute after the shield's
answer. This paper said that the shield lands that answer just before the last time to dispute anyway (R3). It did not
have to: answered in the next block it left the other side neither a dispute nor the time for the WRONG answer (review
A24A-1).

The spenders of a change that stands again are then the four applying scripts, their `back` entries ("one grid step
after the statement could first be applied", `KpfBiApplyWithdrawBehind.sil` 446-479 and its twins) and the freeze.
`KpfResSettleBilateral` runs beside `KpfBiApplyWithdrawBehind` and reads no time (its header).

### 5.2 The freeze

`KpfStmtHold.freeze`: anyone, signing nothing but its own coin. The input is a change with the mark; **a change
without it is refused**, so that a fresh statement is disputed and not held 30 days in place of a dispute. A coin of F,
at least the statement's bond (the change's `bond`), is added; the output is the object again under
`blake2b(push8(HOLD_TAG) + push(change) + push(back) + push8(F))`, holding everything. `back` is the key the freezer
names for F alone **[R1]**. No upper time is checked (a script proves only that the present is past a time): the freeze
and the apply race, and the apply waits the period of 5.1. A stater that freezes its own statement holds the other
side too, which can do nothing on the position meanwhile (review A24A-2; "only holds itself" stood here): so F is burned
at the thaw and a statement is frozen once (decisions 355, 356). The kept bond does not follow `back` (5.4).

### 5.3 The struck record

(As first built, 20 to 21 December 2026. "As built, the record on the verdict" replaces "where the slash empties the
member", the cut to W_max, and the burn the record comes out of.)

A refuted charge is settled by the committee's `slash` (or its exit's) with `KpfCharge.settle`. The charge's state holds
the signed price's committee, market and time (`KpfCommitteeDay.sil` 405-407); the slash reads it (420). New: **where
the slash empties the member** (`s == w`, 425; in the exit `s == amount`) it writes, out of what it burns (432), 1 KAS
into a **`KpfStruck`** output under the committee's id; a slash that takes a part writes none **[R4, R12]**. Its state:

| Field | Bytes | What |
|---|---|---|
| market | 32 | the charged market |
| t_first | 8 | the charged signed price's time, or t_end less W_max where that is later |
| t_end | 8 | the last time the emptied member's signature counts: the end of the epoch tables of the committee's last roll before the slash, `from + epochDaa - 1` (decision 261; an exit's: the decided charge's landing, its key signing no more) |

`KpfStruck` is written as `KpfDayNote` is, and read as it is: `read` (anyone; spent and written again as it was, beside a
void) and `copy` (two of it, so that voids in one block each read one), kept for good (`contracts/committee/KpfDayNote.sil`
11-21) **[R12]**. The slash's `require(OpCovOutputCount(rid) == 1)` (`KpfCommitteeDay.sil` 416) becomes two, and the
exit's `== 0` where it empties (`KpfExit.sil` 291) becomes one. The record is the committee's word that a member's
price of that market was false at t_first, and that it signed until t_end.

**Why a whole member.** A charge needs one member's signature (`KpfCommitteeDay.sil` 399-400), of any time: a member
that signs an outlier, has itself charged and contests with the least stake would buy a record for about 90 KAS (the
least stake of 100 taken, nine tenths burned, the tenth its own) and void honest frozen statements across a span it chose (R4). Asking the member emptied prices a record at the
member's whole stake, nine tenths burned: 12 KAS on testnet, a cap on mainnet. The cost to the honest side of a real lie
is that its NO stake must reach the member's stake (5.8).

**Why the window and not the note.** A false note at a time holds the quorum's signatures within the spread, so one
member's refuted price makes the market's notes untrustworthy from that time to the member's end, whoever else signed;
the liars sign through the dispute (a charge does not suspend). Every liar signed the lie's first false note, so the
charges of every liar may name the same t_first, and their records together cover the lie to the last emptying (5.8).

### 5.4 The void

`KpfStmtHold.void`: anyone. Inputs: the frozen object, and a `KpfStruck` input whose covenant id is the committee of a
leg of the position and whose script is the pinned template (as `KpfBiMergeOption` pins the day note's, `NOTE_PRE`,
`NOTE_SUF`); the leg is shown as the answers show one (`prev`, `leg`), its market the record's. The statement's t0 lies
in [t_first, t_end] (an option leg: its day D in place of t0, since a close long after D is priced by D's note).
Outputs: **the position as the change binds it** (`position`, holding `held`); the stater's bond to the stater; **the
kept bond to the side the statement was against** (the other key of the position than the side `said` names); F to
`back` **[R1]**. Nothing is burned and the sender is paid nothing: the side that froze voids its own.

The position comes back as the statement found it, with the stater's side cooldown already past. Where the committee
then lacks a quorum, its markets are in a silence and `docs/DESIGN-SILENCE.md` holds: a statement of no price, the
fallback close after Q.

### 5.5 The thaw

`KpfStmtHold.thaw`: anyone, at an age of W_max: the change written again (so 5.1's period again), F burned. It is not
frozen again (decisions 355, 356; F to the stater and any number of freezes until review A24A).

### 5.6 The disputer's bond, kept

As built an answer RIGHT pays a quarter of the disputer's bond to the stater, a quarter to whoever answered and keeps
half in the copy, which the fee pool pays to the members (`KpfBiAnswerPrice.sil` 90-108). In a lie the side that
disputes thus pays its liar up to half its bond and the liars' pool the rest: on P183 2 KAS a round, 2 % of the
notional faced, which at mainnet sizes is a tenth to twice the stake a round (section 6).

New, in every answer: **0.1 KAS to whoever answers** (where the bond holds 0.2 KAS or more; as built a quarter below 0.1
KAS is paid to nobody), **the rest stays in the object**. At the apply, of what the object holds above `held` and the
bond, a quarter of the bond goes to the stater and the rest to the copy beside the operation's fee; at a void, all of it
to the side the statement was against. So a probe that disputes its own right statement still loses about three
quarters of its bond (the IR corrections' item 5), the pool keeps about half, an answerer is paid 0.1 KAS (a citation
costs about 0.02 KAS: `DESIGN-COMMITTEE-LIMITS.md` 3a), and a victim of a lie is made whole at the void **[R9]**.

### 5.7 A lie, step by step

| When | What | Who |
|---|---|---|
| t0 | three of four members sign a false price for a grid time of market M | the liars |
| within 10 s | a side states a close at it (max delay 100 DAA) | the accomplice |
| 5 to 35 s after | the other side's loop disputes its price point (m: a loop that listens 4.9 s, `docs/LIVE-36.md`; one that polls 17 to 35 s, `docs/LIVE-27.md`) | the victim |
| about 40 s after the dispute | the members post, the false note is written, the statement answered RIGHT (m: `docs/LIVE-26.md`); it stands again holding both bonds | the accomplice |
| within the next 60 s | the victim's loop sees the note beyond its feed by more than g and freezes the statement, F = 2 KAS on P183 | the victim |
| at once | the loop charges every member that signed the first false note, at that time (10 KAS each), and contests each within the hour with judge stake of at least that member's stake | the victim, or anyone |
| 13 h (25 h where the liars retake once) | the verdicts | the judge |
| at the round's end | `charge decide` (anyone's), `charge settle` with the slash: a record (M, t_first, t_end) for each emptied member | the loop |
| then | every frozen statement of M in a record's window voided: positions back, bonds and F back | the victims' loops |

What the accomplice was paid: 0.1 KAS a statement. What the liars lost: the emptied members' stakes, nine tenths burned.

### 5.8 The judge's timing, W_max, and what the honest side must bring

W_max = **25,920,000 DAA (30 days)**, the judge's own longest age (`AGE_MAX`, `judge.rs` 71) **[R5]**. Eleven days, as
first written, was shorter than CJ3's own minimal escalation to 10,000 KAS (265 h), and the mainnet point's stakes ask
16 to 22 days at the least escalation; 30 days hold 58 changes of lead, to about 42 million KAS (c). The tool opens a
charge with all the stake it is given (decision 208), which ends it at 13 h where the honest side holds more than 0.8 of
what the liars bring, and at 25 h (upheld) where it does not: the deadline matters only where the honest side brings its
stake in pieces.

**How many members must be emptied** **[R6]**: the lie ends where the unemptied liars hold less than 6,700 bp of the
weight that remains, `(L - k) x 10,000 < 6,700 x (N - k)` for N equal members of which L lie (c):

| N members, L liars | 4, 3 (testnet) | 7, 5 | 7, 6 | 15, 11 | 15, 12 | 15, 13 |
|---|---|---|---|---|---|---|
| members to empty | 1 | 1 | 4 | 3 | 6 | 9 |

Each needs a charge refuted by NO of at least its stake (aged a week, simultaneous: a stake that wins returns with its
age begun again, 5a) and above 0.8 of the YES the liars put against it. So the condition is **the honest side's aged
judge stake at least the k emptied stakes and above 0.8 of the liars' aged judge stake**: on testnet the least stake of
100 KAS (a member holds 12); 100,000 at the mainnet point with five liars of seven. Each record covers [t_first, its t_end]; with
the same t_first the last one covers the lie. Before this paper, slashing a lying quorum took a charge a member (J3:
about 47,500 KAS ready against eleven defences). That condition is the judge's limit in every design
(`DESIGN-COMMITTEE-STAKE.md` 5; `DESIGN-JUDGE-FROM-SEATS.md`, "What no condition fixes"): a judge the liars outweigh
upholds the lie, and no stake in proportion to the gross changes it.

What the hold gives the judge: a side that wants its positions back has its own reason to stand judge stake aged a week
(nobody else pays for it: STAKE "Decided" 5), and the verdict decides coins that still wait, where before it came 13 h
after they left.

### 5.9 What it does not hold

| | What | How large | Why left |
|---|---|---|---|
| (i) | a side that does not watch: a statement nobody disputes is applied after its period, as built | its margin, or its reserve | any lying counterparty takes it, committee or not; the watch is the side's |
| (ii) | **the band** (CJ2, D11): a note within g of the feed is never charged; a statement up to g from it is RIGHT; a closer takes g by itself (X12), the lying committee adds up to g more | up to 50 bp of the notional a round trip; at the mainnet point f = 0.25, 62,500 KAS (50 bp of 12.5 million faced), 0.12 times the stake (c) | the judge's claim is "within g of the feed" (5a); changing it is the committee's own paper. Shown (section 7) |
| (iii) | a judge the liars outweigh | everything faced, 30 days later, and the freezers' bonds | in every design; the end state's price carried in blocks is what changes it |
| (iv) | a right statement answered WRONG with the false note (X-10) | half its bond, once a position (decision 208) | holding a WRONG answer would hold every honest exit; bounded by the bond |
| (v) | a statement of no price answered with a false price | half its bond | the same |
| (vi) | **the shield under a speaking committee** (1.2): no false note, so no record; a freeze only delays it 30 days | closed by decisions 352 and 354 for a position of one market; of several markets, a leg's price of which the committee said nothing while it spoke of another's | not a committee's lie **[R3; review A24A]** |

## 6. The numbers with the design

| | As built | The payout limit (decided, not built) | The hold, answers as built | **The hold (chosen)** |
|---|---|---|---|---|
| A watched side of P183 | its 10 KAS | its 10 KAS (no payer) | its dispute bond, 2 KAS a round: 0.5 to the stater, 0.5 to the answerer, 1 to the pool | 0.1 KAS a round (the answerer's pay, out of its bond; the void returns the rest); F locked 13 to 25 h |
| A watched side of P249-1, its reserve of 100 KAS | 100 KAS | 26.9 by 13 h, 99.4 by 10.5 days, the rest later (B2) | 1 KAS a round | the same as above |
| Testnet: the liars' net on one reserve | up to +100, less up to 36 slashed | the same, paced | +1 to +2 a position | **less than nothing**: one member of 12 KAS emptied |
| Mainnet point, f = 0.1 / 0.25 / 1: the take against 500,000 of stake | 1.0 / 2.5 / 10 times | reserves paced; pots whole | 0.1 to 0.2 / 0.25 to 0.5 / 1 to 2 times a round | **nothing from a watched side**; the band 0.05 / 0.12 / 0.5 times a round trip, never charged |
| With a judge the liars outweigh | everything | everything, paced | everything 30 days later | everything 30 days later, and F |

All (c) from 3.1's terms; "a round" is one false statement a position, and a position holds one statement at a time,
so one round lasts until its verdict.

## 7. What a participant is shown

`market risk` is refused on the live forms (`docs/DESIGN-RESERVE-SOUND.md`, its list of 32 commands). Rebuilt for
them, by the market's file, the committee's object and a folder (`--dir`, the live registry's), it prints before an
order is signed and on demand:

| Line | What |
|---|---|
| the quorum | the members, each stake and weight; the fewest members that make a quorum and their least stake (STAKE "Decided" 1, 5) |
| the judge | the judge block the committee names; its stake aged a week now and its largest holder; for each count of liars, the members to empty (5.8) and the stake that takes; "a lie is held only where the honest side brings at least that and more than 0.8 of what the liars bring" |
| the gross | the notional and the reserves under the committee's markets that the folder holds, each once, against the quorum's least stake |
| the band | the committee's notes of the last day against the market's feed: the most and the median distance, against g |
| the hold | "a statement disputed and answered RIGHT waits a dispute period; a frozen one waits a verdict or 30 days; a record of an emptied member gives every frozen statement of its market and span back"; the records that stand |
| the exit time | the committee's: 2 h on testnet's plain committee, 30 days and two epochs on one that writes day tables |

No script reads any of it.

## 8. Duties

| Who | What | Where |
|---|---|---|
| a side's loop (`executor run --dir`), and an Executor's for others | dispute as built; **freeze**, at once, a statement of its own position (or one it watches) that stood on a note beyond its feed by more than g, where the feed's venues agree (TK6) **[R11]**; **charge** every member that signed the first such note, at its time, with the judge stake it is given (`--judge-stake`), each charge opened with at least that member's stake; send `charge decide` at the round's end; **void** when a record stands; mark the committee and market "lie seen" for the positions it holds and state no priced statement on them until a charge of it is decided, or a day **[R11]** | the tool |
| the stater's loop | apply a statement that stands again a period after it stood; **thaw** its frozen statement at W_max | the tool |
| the members | nothing new; a member charged answers as 5a asks | |
| a judge staker | stake aged a week under the committee's judge block; nothing pays it (STAKE "Decided" 5) | `charge stake` |
| the operator, on testnet | judge stake under the live committees' block, aged a week before the live run (decision 213) | |

## 9. Attacks and limits

1. **A griefer freezes an honest statement.** It disputes it (its bond kept: a quarter to the stater, the rest to the
   copy at the apply), then freezes (F, burned at the thaw). The winner waits 30 days, once, and is paid a quarter of a
   bond for each dispute; its time is worth 0.25 KAS on 10 KAS at 30 % a year (c). Meanwhile the
   position is the frozen object: no addition, no close by both, no hand-over, and the other side is not paid for it
   **[R12]**.
2. **A stater freezes its own statement**, a liar or not: it costs it F, burned, and once (review A24A-2: until then F
   came back to it and it froze again without end). Frozen is frozen; any record voids it, and the kept bond goes to the side the
   statement was against, not to `back` **[R1]**.
3. **A forged record**: refused by the covenant id (the leg's committee) and the pinned template. **A bought record**:
   it costs what a member joined with, nine tenths burned (eight, of a stake of 10 KAS), the least stake at the least,
   and then 1 KAS for each further market of that membership; none of a time before the epoch that begins next at the
   join, as the committee was last rolled (a roll at the boundary: decision 351) **[R4; decision 335]**. **A
   real record read as something else** (STAKE S8): `KpfCharge.settle` names the committee by an input of its id whose
   signature script has a `slash`'s or a `clear`'s length and tag (`KpfCharge.sil` 254-261); `KpfStruck`'s entries take
   lengths and tags no `slash` or `clear` has (decision 207), and every reader of the committee's id (`KpfFeePay`, which
   pins the epoch table's template; `KpfPriceWrite`; the epoch and day tables; `KpfDayNote`'s readers; `KpfCharge`) is
   listed and checked before it is built.
4. **One record, many voids**: each void spends a record and writes it again; with `copy`, several a block. A spender
   that respends a record every block to starve voids meets the same answer as the day notes' (`DESIGN-OPTIONS.md`
   decisions 68 and 69): copies **[R12]**.
5. **A liar that leaves**: a charge needs a member or an exit. A committee that writes day tables keeps an exit of 30
   days and two epochs; the plain committee's is raised to a day at the least (decision 207) **[R8]**.
6. **A partial slash** (as first built it wrote no record and the member kept signing): every refuted charge now ends the
   membership and writes its record (decision 332).
7. **A judge the liars outweigh**: everything at W_max, and the freezers' bonds go to the liars' staters. Shown.
8. **The band**: 5.9 (ii).
9. **Honest statements in a record's window**: one frozen there is voided too and restated; only a frozen one, so only
   where somebody paid F, and only in the span of an emptied member's lie.
10. **Throughput**: the hold adds no object a trade touches; a record is spent only by voids.
11. **The order of a void and a thaw**: a void needs a record, which comes within 25 h where the judge works; a thaw
    waits 30 days. A record that comes after a thaw finds the statement standing again, frozen again or applied.
12. **CJ13, CJ15**: on testnet one key holds three of four members, so the quorum is one party and the record is the
    only bound. Tickets respent to block attestations make a silence; the hold, the record and a charge use no ticket.
13. **"Lie seen" as a halt** **[R11]**: one note off by a broken venue would stop a loop's priced statements on a
    market; narrowed to the positions the loop holds, to venues that agree, and to a day or the charge's verdict.
14. **The legacy forms**: not covered; nothing of them is live.

## 10. Scripts, sizes, the command line, tests, the live run

### 10.1 Scripts

| Script | | What changes | Now (m) | After (e) |
|---|---|---|---|---|
| `KpfStmtHold` | new, library | `freeze`, `void` (a leg and a position's keys shown, a record read), `thaw` | | about 2,500 |
| `KpfStmtApply` | changed | a change with the mark waits its period; of what it holds above `held` and the bond, a quarter of the bond to the stater and the rest to the copy | 1,206 | about 1,280 |
| `KpfBiApplyWithdrawBehind`, `...LegsBehind`, `...OptionBehind` | changed | the same, in `stood` and `back` | 4,324; 8,949; 3,445 | about +80 each |
| `KpfStmtDisputePoint` | changed | `dispute` refuses a change with the mark **[R7]** | 1,974 | about +10 |
| the 24 answers: `KpfBiAnswerClose` and its seven twins (2,025 to 3,311), `KpfBiAnswerPrice` and its six (1,453 to 1,938), `KpfBiAnswerRowHoldingFee` (1,775), `KpfBiAnswerRowOption` (1,978), `KpfBiAnswerWithdraw` and its five with the compiled `...OptionLegs` (2,000 to 2,810), `KpfStmtAnswerRow` (1,791) | changed | the RIGHT branch: 0.1 KAS to whoever answers, the rest kept (5.6) | as listed | about -40 to +10 each |
| `KpfBiMergeOption` | changed | `drop` takes only a leg entered again at or after its day (decision 216) **[R2]** | | about +20 |
| the option states that enter a leg again (`KpfBiStateOption`, and any other that writes an option leg's entry) | changed | a withdrawal at a t0 at or after D writes the leg's line 2, "entered again at its day"; every reader of the line (0 worthless, 1 exercised) listed and checked first **[R2]** | | about +40 each |
| `KpfBiAnswerNoPrice`, `KpfStmtVoid`, the other states | unchanged | | | |
| `KpfStruck` | new, committee family | `read`, `copy`, as `KpfDayNote` (202) | | about 300 |
| `KpfCommitteeDay`, `KpfCommittee` | changed (a new committee) | `slash` writes the record where it empties; two outputs of the id | 17,305; 16,796 | about +250 each |
| `KpfExit` | changed | the same; one output where it empties | 4,639 | about +250 |

The library of 91 names, at about 9 KAS a copy as the library of 90. A new committee by a genesis; the present
ones stay as they are and their markets are not covered.

### 10.2 Transactions (e)

| | Size | As |
|---|---|---|
| a freeze | about 3.0 kB | a dispute (the change shown) |
| a void | about 4.2 kB | an answer of a row with the leg and the keys shown and the record read |
| a thaw | about 2.5 kB | an apply |
| a slash with the record | about +0.3 kB | |

### 10.3 The command line

`statement freeze --statement S.json [--back KEY]`, `statement void-struck --statement S.json --record R.json`,
`statement thaw --statement S.json`; the loop's jobs `freeze`, `void`, `thaw` and its flag `--judge-stake ST.json`;
`charge create` and `charge decide` from the loop; `market risk` for the live forms (section 7).

### 10.4 Tests to write (at the engine)

1. Three of four members sign a false price; a side of P183 and one of P249-1 dispute; answered RIGHT; frozen; a charge
   refuted with NO at the member's stake; the slash empties it and writes the record; the void gives each position
   back with the stater's bond, the kept bond to the side the statement was against, and F; the reserve pays nothing.
2. The shield: the statement stands again with no price answered, is frozen and voided the same.
3. No record: the thaw at W_max, the apply a period later, a quarter of the kept bond to the stater and the rest to the
   copy, F to the stater.
4. A statement that stands again applied before its period: refused; after it: applied. Disputed again: refused.
5. A fresh statement frozen: refused. The accomplice's own freeze naming itself: the void pays it F alone.
6. A record of another committee, another market, a t0 outside its window, another template, another covenant id:
   refused. A refuted charge that slashes a part: no record.
7. `KpfCharge.settle` beside a `KpfStruck` input: refused (S8); every reader of the committee's id with a record in
   the same transaction.
8. An option leg closed at its day after t_end, voided by a record of its day; `drop` of a leg at its strike with a day
   note at K: refused; after the withdrawal at its day: taken.
9. The sizes of 10.1 and 10.2.

### 10.5 The live run on testnet-10

A new committee of four (the operator's keys); judge stake of 100 KAS or more staked a week before; a position of 183
bytes and one of 249; three members sign a false price at one grid time; the loops dispute and freeze; a charge with NO
at a member's stake, its contest, the verdict at 13 h; `decide`; the slash empties the member and writes the record; the
voids. The thaw is run at the engine only (30 days).

### 10.6 The order

1. `market risk` for the live forms and the "lie seen" mark: the tool alone, now.
2. The library of 91 and the new committee together, with 10.4.
3. The judge stake staked; a week later, 10.5.

## 11. Decisions (200 to 216), each with its choice

| | The question | Decided |
|---|---|---|
| 200 | Is the gross a committee prices capped or counted by a script? | **No**: by time, not by size. No counter, no tickets, no allotments; STAKE "Decided" 4 closed for this threat |
| 201 | When is a statement that stands again applied? | **No sooner than its position's dispute period after it stood**, in the four applying scripts and their `back` entries |
| 202 | Who freezes, with what, and what? | **Anyone, with F at least the statement's bond, naming a key `back` for F alone; only a change with the mark** |
| 203 | How long does a frozen statement wait without a record? | **W_max = 25,920,000 DAA (30 days)**; then anyone thaws it (as reviewed: R5). Since review A24A F is burned and it is frozen once (355, 356; F to the stater, and again, before) |
| 204 | What does a refuted charge leave that a script reads? | **A `KpfStruck` under the committee's id, only where the slash empties the member: market, t_first (cut to t_end less W_max), t_end (the last time its signature counts: decision 261)**; 1 KAS of what it burns; read and copied as `KpfDayNote`, kept for good (as reviewed: R4, R12) |
| 205 | What does a record void? | **Every frozen statement of a position with a leg of that committee and market, t0 (an option leg: its day) in [t_first, t_end]**: the position back, the stater's bond to the stater, the kept bond to the side the statement was against, F to `back`; nothing burned, nobody paid (as reviewed: R1) |
| 206 | What happens to the disputer's bond at an answer RIGHT? | **0.1 KAS to whoever answers; the rest kept**; at the apply a quarter of the bond to the stater and the rest to the copy; at a void all of it to the side the statement was against (24 answers; as reviewed: R9) |
| 207 | What of the committee family? | **A new committee**: the record in `slash` of `KpfCommitteeDay`, `KpfCommittee` and `KpfExit`; `KpfStruck`'s signature scripts of lengths and tags no `slash` or `clear` has; every reader of the committee's id listed and checked before building; **its exit time a day at the least** (one that writes day tables keeps its 30 days and two epochs: as reviewed, R8) |
| 208 | What do the loops do? | **Freeze** a stood statement of a position they hold or watch on a note beyond agreeing venues by more than g; **charge** every member that signed the first such note, each opened with at least its stake from `--judge-stake`; **decide** at the round's end; **void** on a record; "lie seen" on their own positions until a decision or a day; the stater's loop applies a period after standing again and thaws at W_max (as reviewed: R6, R11) |
| 209 | What is shown? | **`market risk` rebuilt for the live forms** (section 7) |
| 210 | Is the payout limit this threat's answer? | **No**; its decision (5 % and 2 % an hour) is not reopened for watch gaps |
| 211 | Is the band (CJ2) bounded here? | **No: shown.** The judge's claim stays "within g" |
| 212 | Is W_max tied to the judge? | **Yes: the judge's longest age, 30 days**; the tool opens all-in so that verdicts come at 13 or 25 h |
| 213 | Testnet | **The operator stands judge stake under the live committees' block, aged a week before 10.5** |
| 214 | What is built? | **The library of 91 and a new committee, together**; the present committees and libraries stay as they are, uncovered |
| 215 | Is a statement that stands again disputed again? | **No** (`KpfStmtDisputePoint`), so that a kept bond never reaches a pot (as reviewed: R7). Since review A24A: once more, at its first price, where no price of it was answered (354) |
| 216 | May a day note drop an option leg with no statement? | **No**: `drop` takes only a leg a withdrawal at or after its day entered again, marked in its line; if the line's readers cannot take the mark, `drop` is taken out of the library (as reviewed: R2) |

## 12. Not known

- The stack of the 24 answers with the RIGHT branch changed (`THREAT_MODEL-WHOLE.md` NC7); every size of 10.1 and 10.2.
- Whether the slash fits a second output under its id beside its holds' arithmetic.
- Whether any judge stake stands under the live committees' block; who stands it on mainnet, where one emptying asks a
  cap.
- The band's real size: no committee's notes have been compared with the feed over a day.
- Congestion within a dispute period (NC2: 9 s spare at 600 DAA) for the freeze as for a dispute.
- Every reader of an option leg's line, before it may hold a 2.

## 13. For the reviewer: places to attack first

1. Any path by which a committee's price moves a coin without a statement standing again (the drop, closed by 216).
2. The record's genuineness, its price and its readers (S8).
3. The freeze and thaw as a hold of honest exits: its price, its repetition.
4. The window [t_first, t_end]: lies before it, after it, on several markets, by members slashed in part.
5. The value an apply pays above `held` and the bond.
6. Whether the hold's period changes anything the silence paper, the marks or the sort rely on.
7. The judge: whether k emptyings at 0.8 of the liars' stake are had given C6-F3 (whoever contests first sets what a
   verdict takes).

## The review of this paper, and what it changes (20 December 2026; one reviewer, on paper; R1 to R13)

**Where this section and the sections above differ, this section holds.** The reviewer was given the paper and the
paths of the scripts, the Rust model and the papers, not the author's conclusions; it read the scripts, recomputed the
numbers of 1.3, 3 and 6 (all reproduced) and ran the word check (0).

**Verdict.** The direction holds: what a lie decides can be held until a verdict a script reads, at no stake in
proportion to the gross, and no other option of section 4 bounds a sum without an object every trade touches. As first
written it had four holes a liar or a griefer could use: the kept bond paid to whoever froze first, a day note that
moved value with no statement, a record bought for about 90 KAS, and a deadline shorter than the judge's own
escalation.

| | | What was wrong | Amended |
|---|---|---|---|
| **R1** | high | The kept bond went to `back`, the freezer's key; an accomplice froze its own statement first naming itself, and at the void took its victim's dispute bond | the kept bond goes to the side the statement was against, read from the position; `back` takes F alone (0.4, 5.2, 5.4, 205) |
| **R2** | high | `KpfBiMergeOption.drop` (385-400) drops an option leg whose entry equals a day note's price; an unsettled leg's entry is K, so a false day note at K drops an option in the money with no statement | `drop` only a leg a withdrawal at or after its day entered again (216); 1.2 lists the path |
| R3 | medium | The shield is no committee's path: under a speaking committee there is no record, and a freeze only delays it | 0.5 and 5.9 (vi) say so; the shield stays as built (IR corrections, item 2) with its WRONG answer as the remedy |
| **R4** | high | A charge needs one member's signature of any time; a member's outlier, self-charged and contested with the least stake, bought a record of a span it chose and voided honest frozen statements | a record only where the slash empties the member: it costs a whole member; the span cut to W_max (5.3, 204) |
| **R5** | high | W_max of 11 days was below the paper's own 265 h, and the mainnet point's stakes ask 16 to 22 days | 30 days, the judge's longest age (203, 212) |
| R6 | medium | Partial slashes leave the liars a quorum; one record does not end a lie with liars to spare | the count of members to empty, by liars and members (5.8), and the honest stake it asks; a record only of an emptied member |
| R7 | medium | A kept bond in the object reached the position's pot through a second dispute's lapse, a dismiss or a WRONG answer | a change with the mark is not disputed again (215); `KpfStmtDisputePoint` changed |
| R8 | medium | An exit of a day disables the day tables (`KpfCommitteeDay.sil` 513-517: 30 days and two epochs) | a day at the least; a day committee keeps its 30 days (207) |
| R9 | medium | Keeping the bond and paying it to the stater made a probe's self-dispute cost 0.1 KAS, against three quarters decided | at the apply a quarter to the stater and the rest to the copy (206); 2 records the change |
| R10 | medium | As built an answer landing before the last time already waits a period; most of 5.7's land there; `back` entries omitted | 5.1 reworded; 0.6's cost "up to" a period; `back` among the spenders |
| R11 | medium | "Lie seen" halted every priced statement of a market for up to 11 days on one off note | narrowed to the loop's own positions, agreeing venues, a day or a decision (208, 9.13) |
| R12 | low | The record funded from a bond could leave the reporter dust; one record respent each block starves voids; a frozen position cannot be closed by both | funded from the burn only (an emptied member's burn exceeds 1 KAS); `copy` as the day notes'; 9.1 says what a frozen position cannot do |
| R13 | low | Citations: the burn at 432, the answer of another point at 171-172 (168-172 with its comment); `DESIGN-WHOLE.md` 2.3 reads 10 % where its "Decided" 7 reads 5 %; "round trip" undefined | corrected; defined in the words above |

**What stands** (checked by the reviewer): the only readers of a committee's price or day note in the live library are
the seven price answers, `KpfBiAnswerNoPrice` (a bond only) and `KpfBiMergeOption.drop`; `KpfFeePay` pins the epoch
table's template; `KpfCharge.settle` refuses any length but the committee's and the exit's; a record under the
committee's id passing a pinned template cannot be forged; `ageb` is bound to the input's age by `KpfObject`; the 24
answers (with the compiled `KpfBiAnswerWithdrawOptionLegs`) and the four applying scripts are the readers named; every
number of 1.3, 3.1, 3.2 and 6 and the threshold of 0.8 (1 / 1.25).

**What the founder is asked**: nothing; each decision is the author's under the standing word "the recommendations,
for now". Three trade-offs to know: an honest winner a griefer disputes and freezes waits 30 days for two of its
bonds; one emptying asks the honest side a whole member's stake of week-old judge stake, a cap on mainnet; and a judge
the liars outweigh still takes everything, 30 days later.

## As built (20 December 2026)

Built from this page as its review amended it (R1 to R13), in the order the brief set: decision 216 first, in a commit
of its own; then the statement's side of the hold, the library of 91. The committee's side (the record written by a
slash, a new committee), the tool's commands and jobs, and `market risk` are not built yet ("Not built, still", below).
No script of a present committee moved, and the live run of 10.5 waits (the node is stopped). Decisions 217 to 226 close
what the amended text left open, each by the smallest safe choice.

### Decision 216: the drop (its own commit)

| Script | Bytes (m) | What changed |
|---|---|---|
| `KpfBiAnswerRowOption` | 1,978 to 2,023 | on a position of both margins a row of an option at or after its day writes the leg's line 2, "entered again at its day", in its second chain and nothing else; before its day a leg whose line is above 1 makes the row WRONG |
| `KpfBiMergeOption` | 3,990 to 4,001 | `drop` takes only a leg whose line is 2 |

Every reader of the line was listed first (`KpfBiAnswerRowOption`, the companions `KpfBiRiskOption` and
`KpfBiRiskOptionLegs`, which read it only of an unended option, `t0 + T < D`; `KpfBiApplyWithdrawOptionBehind` and the
249 statements, whose one leg is never dropped and whose rows keep the line as built): none reads the line of an ended
option, so the mark is taken and `drop` stays in the library (the other branch of 216 not needed). At the engine
(`auditO2_merge.rs`, `drop_only_after_a_statement_at_the_day`): the protective put in the money at its day (its holder
owed 5 KAS at 9 against K = 9.5) is not dropped beside a day note at K, nor beside the true note before a statement; the
settlement at the day writes it entered again at 9, its option row RIGHT, the same row with the line left worthless
WRONG; then the drop beside the note at 9 is taken and beside the note at K refused. The loop drops only an option
entered again at its day and settles any other first (`options_loop_cli.rs`).

### The scripts (the library of 91)

| Script | Bytes (m) | What changed |
|---|---|---|
| `KpfStmtHold` | 1,989 (new; the paper's estimate 2,500) | `freeze`, `void`, `thaw` (decisions 202 to 205), pinned in `contracts/artifacts/hold/` with the record's script; the library's 91st name |
| `KpfStruck` | 225 (new, committee family; the estimate 300) | the record: `read` and `copy` as `KpfDayNote`'s, its state `push(market) + push8(first) + push8(end)`; pinned beside `KpfStmtHold`, its script before and after the state (1 and 173 bytes) `KpfStmtHold`'s build constants |
| `KpfStmtApply` | 1,206 to 1,279 | a change with the mark waits a dispute period from its standing again (201); of what it holds above `held` and the bond, a quarter of the bond to the stater in its bond's output and the rest to the copy (206) |
| `KpfBiApplyWithdrawBehind`, `...LegsBehind`, `...OptionBehind` | 4,324 to 4,485; 8,949 to 9,108; 3,445 to 3,597 | the same in `stood`, `apply` and `back` |
| `KpfStmtDisputePoint` | 1,974 to 1,984 | `dispute` refuses a change with the mark (215) |
| the 24 answers (23 sources and the compiled `KpfBiAnswerWithdrawOptionLegs`) | each 35 bytes fewer (`KpfStmtAnswerRow` 1,791 to 1,756; `KpfBiAnswerWithdraw` 2,701 to 2,666; `KpfBiAnswerClose` 3,014 to 2,979; `KpfBiAnswerPrice` 1,453 to 1,418) | the RIGHT branch: `ANSWER_PAY` (0.1 KAS) to whoever answered where the bond holds 0.2 KAS, the rest kept in the object (206) |

`KpfStmtAnswerPrice`, `KpfStmtAnswerWithdraw` and `KpfStmtAnswerClose`, which only the 171 family's and the thin
family's objects reach, are unchanged. The library of the live forms writes `KpfStmtHold` after the four of the silence:
91 names, 101 outputs at its genesis (8,966 bytes, 363,606 grams at 11 KAS a copy), still 9 KAS a copy (8
no longer fits a block). A library of 90 or fewer is read and freezes nothing (`lib_has_hold`); one with the hold and
not the silence is refused. The deepest stack any changed script asked at the engine: `KpfBiRiskOption` 67,
`KpfStmtApply` 25 (23 before), `KpfStmtHold` 29, of 244.

### The transactions (m, at the engine, `crates/kpf-protocol/tests/auditSC_hold.rs`, P183-O)

| Transaction | Bytes | Compute mass | Storage mass |
|---|---|---|---|
| A freeze | 2,962 | 5,062 | 5,064 |
| A void (the record read and written again) | 4,119 | 7,769 | 55,921 |
| A thaw | 3,014 | 5,474 | 8,633 |
| An answer RIGHT of P183-O's end beside its companion, its pay the answerer's change | 22,313 | 25,843 | 8,734 |
| The same, its pay an output of another key's | 22,313 | 25,843 | 108,706 |
| The apply of a statement that stands again, its kept bond shared | 2,369 | 5,189 | 18,293 |

The paper's 10.2 estimated a freeze at 3.0 kB, a void at 4.2 kB and a thaw at 2.5 kB.

### What is built

- **The model and builders** (`kpf_protocol::hold`): `Frozen` (the hold's state, its void's split, its thaw's time),
  `Struck` (the record, its window from a slash: `of_slash`, its script and whether it voids a statement shown a leg),
  `against`, `opens`; `freeze_tx`, `void_tx` and `thaw_tx` and their forgeries. `Statement::stands_again`,
  `applies_from` (201) and `kept_split` (206); every builder of an apply (`stated_apply`, the three marks' applies and
  their give-backs) pays the split; every builder of an answer of the live library pays `ANSWER_PAY` and keeps the
  rest (`thin_build::answer_keeps`, `right_pay`); `point_dispute` refuses a statement that stands again. The library of
  91 (`hold_artifacts`, `bilateral_lib_names`, `lib_has_hold`, `bilateral_lib_check`: the hold only beside the silence).
- **Tests at the engine** (`auditSC_hold.rs`, 3): an answer RIGHT pays 0.1 KAS and keeps the rest; a second dispute
  refused (model and engine); the apply a DAA short of its period refused, then taken with the stater's quarter and the
  copy's rest, each a sompi short refused; a fresh statement frozen refused, F a sompi below the bond refused; the
  void beside the record (the position as bound, the stater's bond, F to `back`, the kept bond to the side it was
  against), and refused beside a record of another committee, another market, a window that begins after t0 or ends
  before it, under another id, or a day note in its place; the kept bond a sompi short refused; the stater's own freeze
  paid F alone; the thaw a DAA short of `W_MAX` refused, at it taken, the apply a period later, and frozen again.
  The older suites hold the new sizes, the library's 91 names and digests, and the new rules (a second dispute refused
  in `auditT29_bilateral`, `auditPP_price_lapse`, `auditIR3_watch` and `thin_position`; the mark applied a period after
  it stood again in `auditM1_mark`).
- **The loop** (no new job): applies a statement that stands again a dispute period after it stood again (`bwatch`,
  `bwatch_either`, `bwatch_option`, `bwatch_token`, `statement apply`'s words); answers a shield's wrong point WRONG
  within the shield's own dispute where it is an end or a row, as an answer may answer another point WRONG, and says
  a price for a hand with the committee's note, in place of answering it right and disputing again (Z7 under 215,
  decision 224), in all three of its loops. Tests: `bilateral5_cli`, `token_loop_cli`, `bilateral2_cli`, `size_v23_cli`
  and the library of 91 in every suite that creates one.

### Decisions 217 to 226

217. **The answerer's pay is its change where it funds its answer.** An output of 0.1 KAS weighs 100,000 grams of
     storage mass, the whole of a standard transaction's (the answer above, 108,706); where the key that answers funds
     it, the pay is the funder's change, the last output (8,734), as a late void's ender's pay is
     (`thin_build::VOID_FOLD_ROOM`). The tool's answers are funded by the key that answers.
218. **The kept bond is what the object holds above `held` and the bond, read only of a change with the mark.** Coins
     anyone adds to such an object are shared as the kept bond is; a change without the mark is applied as built.
219. **A stood-again statement dismissed late keeps nothing**: `dismiss` shares the late disputer's bond at once as
     built, so its apply shares nothing more.
220. **The stater's quarter is paid in its bond's output**, not an output of its own (a quarter of 0.2 KAS, 0.05 KAS,
     would weigh 200,000 grams).
221. **The side a statement was against** is the position's key that is not the stater's; where the stater holds
     neither key (anyone's close of a side behind a called reserve), the side `said` names. A kept bond below 0.1 KAS
     stays in the copy at a void.
222. **The leg a void shows is one of the trace said** (row i's chain opens to the leg), not refolded to the position's
     root: a leg of the stater's own making voids only the stater's own statement, to the other side's profit.
223. **The record's state is its fields, not a hash** (`push(market) + push8(first) + push8(end)`), so its template is
     its own and no `KpfDayNote` reader can take it, nor it a day note (refused at the engine).
224. **The shield under 215**: the loop answers the shield's wrong point WRONG within the shield's dispute (the paper's
     R3 remedy) where it is an end or a row; where it is a price, which only the committee's note of its time answers,
     the loop says so (`statement answer --point P --price-note NOTE` by hand before the dispute lapses). It no longer
     answers the right point first and disputes again, which 215 refuses; a statement that stands again given to the
     loop by `--resume` is said not to be disputed again.
225. **Older libraries** (90 and fewer) are read by the tool of their own bytes, as at every change of a shared script
     (decision 180): this tool builds the 216 line, the kept bond and the period of 201 for the scripts it pins.
226. **The day committee alone gets the record** (to build): every live market moved to the committee that writes day
     tables (`docs/DESIGN-OPTIONS.md`, O2), so the new committee of decision 207 is a `KpfCommitteeDay` whose slash and
     whose exit's slash write the record; the exit's window ends at the decided charge's landing (its key signs no more).

### As built, the committee's side and the tool (20 December 2026)

Built from `main` at `77ac89db` (the library of 91): the new committee of decisions 207 and 226 with its record, a bug
of the void that the record's own engine test found, the tool's commands, the loop's jobs, `market risk` of the live
forms, the registry's reading of a hold, and the shield's wrong price answered by the loop. Decisions 227 to 235 close
what the brief left open. No script of a present committee moved; nothing is run on testnet-10 (the node is stopped).

**The scripts** (pinned in `contracts/artifacts/committee-struck/`, compiled to a fixed point of each other's
constants as the day family's; the day table, the day note and the epoch table are the day family's and the committee
family's, the record `contracts/artifacts/hold/`'s):

| Script | Bytes (m) | What |
|---|---|---|
| `KpfCommitteeStruck` | 17,646 (`KpfCommitteeDay` 17,305; the paper's estimate +250); 17,647 since decision 261 | `KpfCommitteeDay` whose `slash` that empties a member writes `KpfStruck` as the second output of its id, 1 KAS of the burn, its window the charged price's time to the end of the epoch tables of its last roll (decision 261), cut to `W_MAX` (204, 228); its roll refuses an exit below a day (207, 229) |
| `KpfExitStruck` | 4,964 (`KpfExit` 4,639) | `KpfExit` whose `slash` that takes the whole amount writes the record as the one output of the id, its window ending at the landing (226) |
| `KpfCharge` | 1,819 | the same source compiled again with the two scripts' lengths and the tags of their `slash` and `clear` (227) |
| `KpfStmtHold` | 1,989 (unchanged length) | a void takes a leg of 111 bytes or more (230) |

The deepest stack any of them asked at the engine: the committee's slash 100 (as the day committee's), the exit's 70,
the record's read 10 and its copy 13, `KpfStmtHold` 29, of 244.

**The transactions** (m, at the engine, `crates/kpf-protocol/tests/auditSC_struck.rs`):

| Transaction | Bytes | Compute mass | Storage mass |
|---|---|---|---|
| The new committee's roll (four epoch tables of 1 KAS) | 24,968 | 30,978 | 160,742 |
| A charge of a member | 19,838 | 25,938 | 8,742 |
| The slash that empties a member and writes the record | 20,453 | 25,883 | 43,488 |
| A slash that takes a part (no record) | 20,366 | 25,426 | 2,614 |
| The day committee's slash that empties a member, as built (no record) | 20,025 | 24,985 | 3,393 |
| The exit's slash that writes the record | 7,684 | 10,544 | 42,397 |
| The record's copy | 726 | 2,826 | 79,923 |
| A freeze (P249-1) | 2,962 | 5,062 | 4,742 |
| The void of a lie on P183 beside a real record | 4,093 | 7,743 | 51,754 |
| The void of a lie on P249-1 beside a real record | 4,159 | 7,809 | 55,194 |

The record of 1 KAS weighs about 40,000 grams of storage mass in the slash that writes it, within a standard
transaction's 100,000 (the paper's 10.2 estimated the slash at +0.3 kB: +428 bytes).

**What is built**:

- **The model** (`kpf_protocol::committee`): `ChargeParams::struck` and `Family` (plain, day, struck: no byte of a state
  says which, the template does), `STRUCK_EXIT_MIN`, `writes_record`; `Committee::ctor_struck`, `Exit::ctor_struck`;
  `CWhich::{CommitteeStruck, ExitStruck, ChargeStruck}`, `CObj::Struck` (the record, its committee the id it is under:
  `Struck::of_script`); `charge_settle_record` (the record a slash writes: out 2 after the payKey's of a member, or for
  an exit the one output of the id), `struck_copy`; `create_committee` of the family. `kpf-artifacts` writes
  `committee-struck/` from the day table and the record as the same compile writes them.
- **Tests at the engine** (`auditSC_struck.rs`, 5): 10.4 (1), a false price signed by three of four members of the new
  committee, a close at it on P183 and one on P249-1, each disputed at its price and answered RIGHT with the false note,
  frozen, the member charged and refuted with NO at its stake, the slash that empties it writes the record, both voids
  beside that record (each position back, the stater its bond, the kept bond to the side the statement was against, F
  back, no reserve an input); 10.4 (2), the shield frozen and voided by the same record; 10.4 (6), a partial slash
  writes none and one added is refused, a slash that empties with its record left out, of another window or market,
  below 1 KAS or under no id refused, an exit emptied writes one, the day committee's slash none; 10.4 (7), `KpfCharge.settle`
  beside the record in place of its committee refused by the charge, the committee's slash and roll and an exit's
  withdrawal beside a record refused, a price note written from the record in place of an epoch table refused by the
  writer (the record's own read taken); the family pinned and every object decoding to its family.
- **The command line**: `committee create --struck`; `charge settle` writes the record's file where the slash writes
  one; `statement freeze --statement S [--back KEY] [--f KAS]`, `statement void-struck --statement F --record R`,
  `statement thaw --statement F`, of either live form; `show` of a frozen statement and of a record; `market risk
  --market M --committee R [--dir DIR] [--judge-stake FILE...] [--feed-log FILE]` (no longer refused: the quorum, the
  judge and the members to empty for each count of liars, the gross of the folder, the band of the last day's notes
  against the feed log, the hold and the records that stand, the exit time).
- **The loop** (`bwatch_hold.rs`, jobs freeze, void, thaw, charge and decide, on by default; decision 234): a lie that
  stood again frozen at once and its committee and market marked "lie seen" (no liquidation of the loop's own there
  for a day or until a charge of it is settled); every member whose post or note's attest of it lies beyond the feed
  charged once (the committee followed on chain), each charge contested with a `--judge-stake` file, decided after its
  round and settled (the record's file written); a frozen statement voided beside a record of the folder or of
  `--sync-dir`, or thawed at `W_MAX`. The shield's wrong price answered WRONG by the committee's price note within the
  shield's dispute (decision 233, `bilateral_answer_price_at`).
- **The registry and the Indexer**: `registry sync` reads a freeze (the frozen statement from its copy's arguments), a
  void (the position) and a thaw (the statement) of either form (`bwatch::hold_candidates`); `DIR/listing.json` lists
  the frozen statements (time, F, when each thaws) and the records the folder keeps.
- **Tests of the tool**: `bilateral5_cli`, `the_hold_at_the_command_line_and_in_the_loop` (the freeze of a fresh
  statement refused, of one that stands again built and shown, its thaw refused before `W_MAX` and built at it, its void
  beside a record of the committee's id and the market built and beside one of another market refused; the loop
  freezing a lie that stood again and marking it, and voiding a frozen statement beside the folder's record; `market
  risk`); `help_cli` (the commands and flags).

### Decisions 227 to 235

227. **The record's script before and after its state are build constants** of the committee and its exit
     (`STRUCK_PRE`, `STRUCK_SUF`, as `KpfStmtHold`'s), not arguments of the slash: its signature script keeps the shape
     `(cb, ib, a, later)`, so the committee's own `KpfCharge` is `KpfCharge.sil` compiled again with the new lengths
     and tags, S8 held by the same lengths and tags as built (decision 207), and the slash checks no template's hash.
228. **A slash writes the record only where it empties the stake, burns its value (1 KAS) or more, and its window is
     not empty** (a charged time after the window's end writes none, so that every record is readable); a
     slash that takes a part writes none and burns what it burns as built.
229. **The new committee is a day committee whose exit is a day at the least**, checked by its roll (decision 207);
     `committee create --struck` implies `--days` (its exit thirty days and two epochs by default, decision 226).
230. **`KpfStmtHold.void` takes a leg of 111 bytes or more** (a futures leg without a holding fee), where it took 120:
     the void as built refused every futures leg without a fee, which the engine test of a lie on P183 found. The same
     length, another template: the library of 91 changes its 91st script before any library of 91 stood on chain.
231. **A frozen statement's file is the statement object it holds, the key F goes back to and F** (`BilateralObj::Frozen`,
     tag 41), of either live form; what it voids or thaws to is read from it. An option's and a token's frozen statement
     is a file of its own family, of the same tag (decision 265).
232. **The records the tool reads are files**: `charge settle` and the loop's job decide write the record's file, each
     void writes it again (another outpoint), and the loop reads those of its folder and of `--sync-dir` that stand at
     the node. A record another key wrote is not found on chain by the tool: its window's end is the decided charge's
     landing, which the slash's transaction does not show; its file is given (`statement void-struck --record`).
233. **The loop answers the shield's wrong price WRONG with the committee's price note** on the 183 form: cited where
     the folder holds one, else written from the members' prices that prove it WRONG and cited a round later, within
     the shield's own dispute (an answer may answer another point WRONG). The 249 form's loop counters no shield as
     built; options and tokens still say it for a hand.
234. **The loop's jobs of the hold are on by default**, a delegate's too (its funder pays F). Freeze: a statement that
     stands again on a position of the loop's keys, the other side's, judged WRONG by the loop's own judging (beyond the
     tolerance and `--margin-bps` at the feed), bound to land before its stater may apply it. "Lie seen": a file of the
     folder (committee, market, time, a day), which holds the loop's own liquidations on that market. Charge: a member
     whose post or note's attest of a lie seen lies beyond the feed by the tolerance and `--margin-bps`, once, its author
     the funder; contested with a `--judge-stake` file that is free, of the charge's block, aged before the charge and
     at least the member's stake, each file once (which members, and with which stakes: decisions 251 and 252). Decide
     at the round's end; settle against the committee followed on
     chain where the member is held for that charge alone (else by hand with `charge hold-witness`; an exit by hand).
235. **`market risk` reads what it is given and binds nobody**: the members to empty for each count of liars take the
     heaviest liars, emptied heaviest first; the band is the folder's notes of the last day against the feed log's
     reading of each time. Nothing more is printed before an order is signed than the committee line as built.

### Not built, still

- **Options and tokens in the tool**: the 249 form's loop counters no shield; the shield's wrong price of an option or a
  token is said for a hand (`statement answer --point P --price-note NOTE`). (Their statements frozen, voided and thawed
  by the tool, at the command line and in the loop: built, decision 265.)
- **The loop's settle of an exit, or of a member held for several charges** (said for a hand), and the record of a
  slash another key sent, found on chain (decision 232).
- **The live run of 10.5** is `docs/LIVE-56.md` (a trial judge of 1,200 DAA in place of the testnet's week); the thaw
  at the engine and in the tool's tests only (30 days). What it found: "As built, after live run 56", below.

## As built, after live run 56 (20 December 2026)

Built from `main` at `21f32cb9`: what `docs/LIVE-56.md` found ("What the run found", 1 to 8), each with a test that
fails on the code before it. No script changed: the library of 91 and the committee family's pins are as they were
(the fee is the builders', the rest the tool's).

| Finding | What is built | Decision |
|---|---|---|
| 1. the loop does not read its own freeze | a frozen statement watched as its statement, `KpfStmtHold` walked, a file of no landing read at the node | 236 |
| 2. the settle bound a landing one DAA late, never in a block | a decided charge settled, and a charge contested, a minute after its landing; a stuck send of the loop's replaced; `charge settle --replace` | 237, 238 |
| 3. the committee family paid on compute mass; the same roll sent 25 times | the family's builders pay on the mass a block counts; no roll while one waits | 239, 240 |
| 4. a member's tables carry no DAA | the member's loop writes their landing | 244 |
| 5. charges nobody contested hold their members | the loop settles them, lapsed | 245 |
| 6. the loop's committee sends write to `--out-dir` alone | `--out-dir` is `--dir` for the loop; the runbook says so | 241 |
| 7. the feed's reading of a lie's time not found | the log read back to the time judged | 242 |
| 8. `market risk` lists records that do not stand; "aged a week" | the records the node lists; the judge's own age | 243 |

### Decisions 236 to 245

236. **The loop watches a frozen statement as the statement it holds, and walks the hold's script.** `KpfStmtHold` is
     among the scripts whose copies the loop walks (fifty), and a frozen statement is a watched object where its
     statement is one: its address listed each round, its landing written, its void or thaw followed to what it wrote,
     its thaw a time the loop waits for. A frozen statement whose file says no landing is read at the node before it is
     voided or thawed; one the node does not list is said, not passed over. (Finding 1: the frozen statements' files
     never got their landing, the job void passed them over, and the statements they spent were "not found" every
     round.)
237. **A send of the committee family that binds an object's landing waits until that landing is a minute deep**
     (`LANDED_DEPTH`, 600 DAA). The landing a node lists is the DAA score of the chain block that accepted the
     transaction, which a reorganization of the chain's tip may move; a settle binds the decided charge's
     (`KpfCommitteeStruck.slash` reads it by `OpTxInputDaaScore` for the record's end), a contest the pending charge's.
     The loop settles a decided charge 600 DAA after its landing, read at the node in that round, and contests a charge
     600 DAA after its landing, or at once where less than 600 DAA of its window would be left. (Finding 2: the loop's
     settle, sent the round after its decide, bound 654,208,045; the node then listed the charge, and the settle by hand
     that landed bound it, at 654,208,044. Read: the decided charge was listed at a chain block whose place a
     reorganization moved; the node took the settle and no block could.)
238. **A send of the loop's committee family that the node holds and no block takes is replaced a minute after it was
     sent.** The loop keeps its own sends of the family (`DIR/csent/`: the id, the DAA it was sent at, the rate it paid,
     the funder's coins and the objects it spent). Where the node refuses a send as spending what one of them spends,
     waiting ("already spent by transaction ... in the memory pool"), the send is the same act built again (it spends
     every object that one spent, and it is no charge, whose id its first coin authors: the settle of another charge of
     the same committee replaces nothing, and waits), and that one was sent 600 DAA before or more (`REPLACE_DAA`), the
     send goes as its replacement (`submitTransactionReplacement`), at twice its rate and one more of the mass a block
     counts, held to `--fee-max`; an input that spends the change of the one replaced (a round's sends go on the change
     of the one before) is taken from the coins that one spent, which the replacement frees. A waiting transaction not
     of the loop's is said, not replaced. `charge settle --replace --fee-rate N` replaces one by hand. (Finding 2: the
     loop built the right settle each round and the node refused it as a double spend of the stuck one, replaced by
     hand.)
239. **The committee family pays its rate on the mass a block counts** (`FeeMode::Priority`: the largest of the compute,
     storage and transient masses), in every builder of `committee_build.rs`; one whose compute mass is the larger pays
     as before. At the relay floor the run's roll would pay about 0.24 KAS where it paid 0.050284, its contest about
     0.119 where 0.024492, the settle that wrote the record about 0.047 where 0.040906, and `committee create --struck`
     0.04 where 0.002083 (c: the storage masses of `docs/LIVE-56.md` at 100 sompi a gram). (Finding 3: the roll paid 21
     sompi a gram of its storage mass and waited 1,144 DAA for a block; the contest 21.)
240. **A member's loop rolls nothing while a transaction waiting at the node spends the committee's output**, said once
     an output. (Finding 3: member 3's loop followed the committee back to the output its waiting roll spends and sent
     the same roll 25 times more, each refused.)
241. **The loop's sends write their files where it reads them: `--out-dir` is `--dir` where the loop is given
     none**, for every send of the loop and every command it runs. (Finding 6: the committee family's charge, contest,
     verdict and settle wrote their files to `--out-dir` alone, `kpf-out` where none was given, as the runbook's loop
     gives none; there the charge would be neither contested, decided nor settled by the loop.)
242. **The loop reads a feed's log back to the time it judges** (`reserve_cmds::tick_readings_to`): the newest 200
     lines, and the older ones while their times are no older than two grid times before the time judged; the band of
     `market risk` is read back to a day before the present. A lie seen is charged up to a day after it, and a statement
     that stands again is judged a dispute and an answer after its time. (Finding 7: thirty minutes after the lie the
     loop found no reading of its time, line 424 of a log of 772, in the newest 200.)
243. **`market risk` lists the records that stand and says the judge's own age.** With a node a record is listed where
     the node lists it (one that never landed, or one a void spent, is passed over and counted); without one, where its
     file says its landing. The line of each count of liars says the stake is "aged N DAA (D days) before the charge",
     the age of the committee's judge. (Finding 8.)
244. **A member's loop writes the landing into the files of the tables its rolls wrote**: each round, a table of its
     rolls (its journal beside its key) whose file in the out dir says no DAA is looked for at the node and its landing
     written, so that `price write --from-chain --epoch-table FILE` takes it with no `node status --update`; a table
     whose retire is due is not looked for. (Finding 4.)
245. **The loop settles a charge of its own that nobody contested once its window has passed**: lapsed, its bond burned
     (as the charge's rule burns it, whoever settles), the member's hold for it ended; a minute after the charge's
     landing (237), against the committee followed on chain where the member is held for that charge alone. Which
     members the loop charges: decision 252. (Finding 5: two of three charges, uncontested with one judge stake, held
     members 0 and 2 until someone settled them; nobody did.)

**Tests** (each fails on `21f32cb9`): `crates/kpf-cli/tests/live56_cli.rs`, on a node of a chain run in the process or
over a folder: the loop's freeze read and voided beside the folder's record (236), thawed thirty days after (236), a
decided charge listed one DAA late settled only once a minute deep and, listed late past that, its stuck settle
replaced by the right one a minute after (237, 238), the loop's uncontested charge settled lapsed (245), the loop's
contest with no `--out-dir` written into its folder and nothing into `kpf-out` (241), a lie's reading behind 300 newer
lines of the log read and the lie frozen (242), `market risk` (243); `auditIR13_posts_cli.rs`: a member's round while
its roll waits rolls nothing (240, in `w3_a_member_given_a_file_many_rolls_old_rolls_the_newest_and_answers`), the
roll's tables say their landing at the next round (244, `live56_a_members_roll_writes_its_tables_landing`);
`crates/kpf-protocol/tests/auditSC_struck.rs`: the new committee's roll and a contest, heavier in storage than in
compute, pay their rate on the mass a block counts (239); `help_cli`: `charge settle --replace`.

**Not built, still** (of the run): a reorganization deeper than a minute moves a landing after the send, which only the
replacement of 238 answers; the thaw on testnet-10. (The loop's charges with no regard to its judge stakes: built,
decision 252.)

## As built, after live run 57 (20 December 2026)

Built from `main` at `db4a1574`: what `docs/LIVE-57.md` found (1, 2 and 5 of "What the run found"), each with a test
that fails on the code before it. No script changed: the library of 91 and the committee family's pins are as they
were; the tool alone.

| Finding | What is built | Decision |
|---|---|---|
| 1. the stop of an answer right outlived its record and held every new position of the same keys and terms | an answer right stops no dispute; it is marked by the statement that stands again, for a day at the most | 246 |
| 2. `market risk --judge-stake` stopped at a stake a contest spent | the stake said and counted as none, the rest read | 247 |
| 5. a round every 20 DAA between a dispute and its answer; 8,085 requests by round 320 | the wait paced to the answer's deadline, a member's post wakes a round; the charges, stakes and records listed in one request a round | 248, 249 |

### Decisions 246 to 249

246. **An answer right of the loop's dispute stops no dispute.** What the loop's `stopped` held, and why: from
     `DESIGN-STEP3-OFFERED.md` 3.3, every dispute of a position's id (its two keys and its fixed terms), in the four
     loops (futures of either live form, options, tokens), from any answer right of a dispute of the loop's until
     `--resume FILE`, so that a feed parting from the committee lost one bond a position; it alarmed and held nothing
     else. Under the hold it does the opposite of what this paper needs: the freeze takes only a change with the mark
     (202), so a lie the loop does not dispute is applied with no remedy, while a disputed one is frozen and given back;
     and the stop outlived the slash, the record and the voids and held every new position of the same keys and terms,
     so the first lie of live run 57 stood undisputed. This paper halts the loop's own priced statements alone (its
     liquidations, "lie seen", 208), narrowed to its positions, agreeing venues, and a day or a decision (R11, 9.13); it
     halts no dispute. So: an answer right is marked by the statement that stands again (its hash), never by the
     position, so that no new position, nor the same position once that statement is applied, voided or thawed,
     carries it; the mark holds nothing and alarms each round; it ends where that statement leaves the folder (applied,
     or voided beside a record: a frozen statement keeps it), where the loop settles a charge of its market and time,
     or a day after it was read (`LIE_DAA`). The statement that stands again is not disputed (215; the builder refuses
     it) and is held back from the apply as one judged wrong: the job freeze is its remedy. A state written before
     drops its stops, said once; `--resume FILE` ends what is said of that position. The cost, as
     `DESIGN-STEP3-OFFERED.md` 3.3 (iii) now says: where the loop's feed parts from an honest committee, a bond each
     statement it disputes, where the stop risked a lie's margin each statement after the first; the alarm says to mend
     the feed or raise `--margin-bps`. This paper does not change (208 and 9.13 hold as written); the stop of
     `DESIGN-STEP3-OFFERED.md` 3.3, the rule it replaces, is deleted there.
247. **`market risk` says a judge stake the node does not list and reads on**: "spent (a contest made it a receipt in
     the charge's dispute, which the pool pays back as a free stake after the verdict: `charge settle-pool`; or its
     owner withdrew it), or not landed yet: counted as none" (worded so by decision 251, which builds what the words
     say). (Finding 2: with the stake the loop's contest spent, the command stopped after the quorum.)
248. **The loop waits for an owed answer at the pace its deadline needs.** Where a disputed price the loop would answer
     waits for the committee's price (the members' posts reach no quorum, no note), it is looked at again a quarter of
     what is left before the answer's room (`ANSWER_ROOM`, 100 DAA) after, and at least `RETRY_DAA` (20) after:
     nineteen rounds over 1,800 DAA, the last ones every 20 DAA; the slow round reads the chain as before. While its
     posts are owed, the members' addresses of the epoch table of its time are among what a loop that listens watches,
     so that a member's post wakes a round at once (a lie seen's members are read for its charges, not watched).
     (Finding 5: a round every 20 DAA until the deadline, 281 rounds in the run.)
249. **The folder's charges and judge stakes are listed at the node in one request a round**, shared by the jobs charge
     and decide, and the records in one request where a frozen statement waits; each file was asked alone, the charges
     and stakes twice a round (sixteen files in the run's folder: thirty-two requests a round).

**Tests** (each fails on `db4a1574`): `crates/kpf-cli/tests/live57_cli.rs`:
`a_right_answer_stops_no_dispute` (246: B's lie on P183 disputed and answered right; B's lie on a new position of the
same keys and terms disputed in the round that reads the answer, the statement that stands again not; the mark said,
ended a day after and where its statement leaves the folder; before, "not disputed: the position is stopped");
`market_risk_says_a_stake_in_a_contest_and_goes_on` (247); `the_loop_waits_for_an_answer_at_its_deadlines_pace` (248,
249: a dispute of the loop's waiting 1,800 DAA for posts that never come, sixteen charge and stake files the node does
not list: **3,000 requests (getUtxosByAddresses 2,898) in 90 rounds before, 78 (42) in 24 rounds after**);
`crates/kpf-cli/src/bwatch.rs`: `decision_246_an_answer_right_ends_at_its_verdict_or_a_day`,
`decision_248_an_owed_answer_is_paced_and_a_post_wakes_the_loop` (the nineteen times, the members' addresses watched).
The older suites hold the new words: `bilateral5_cli` (j), `auditIR3_watch_cli` (IR3-3).

**Not built, still** (of the run): finding 7, the thaw on testnet-10, which needs a library of another `W_MAX`; finding
8, not reached. (Findings 3 and 4, a round's second charge of one committee and second void of one record refused:
built, decision 253.)

## As built, after live run 58 (21 December 2026)

Built from `main` at `87b9649f`: what `docs/LIVE-58.md` found (2, 3, 6 and 7 of "What the run found", and the bonds the
first lie's uncontested charges burned), each with a test that fails on the code before it. No script changed: the
library of 91 and the committee family's pins are as they were; the judge's `KpfStake.settle` and `close` are run as
built (`kpf_protocol::oracle_build::pool_settle`, `pool_close`); the tool alone.

| Finding | What is built | Decision |
|---|---|---|
| 2. `market risk` counted a contest's receipt as aged judge stake; the loop said only "no --judge-stake FILE is free" | a free stake alone counted, a receipt said and summed apart; the loop says each file it cannot open a contest with | 250 |
| 3. a contest's stake left its receipt only by `legacy settle-pool` by hand | `charge settle-pool`; after a verdict the job decide pays the loop's receipts back as free stakes and closes the paid pool; the job charge contests with them | 251 |
| (the first lie) three charges and no stake to contest them: 3 KAS of bonds burned | a member charged only where a free stake of the loop's is left to contest it, the heaviest first, the stake held for that charge | 252 |
| 6. a round's second charge refused for the committee's output, sent 214 and 230 DAA later; the void's alarm while its own send waited (live run 57: 3 and 4) | the round's charges and settles go one on another, so do its voids beside one record; what waits is said in a plain line | 253 |
| 7. P183c's freeze 189 DAA after its answer; the third lie's 2 | a statement that stands again judged at the feed alone | 254 |

### Decisions 250 to 254

250. **`market risk` counts as aged judge stake only a free stake, the one the loop contests with; a contest's receipt
     is said and summed apart.** Each `--judge-stake` file that is no free stake is said (a receipt of a contest, a stake
     leaving, a dispute, a pool) and counted as none, the receipts of the committee's judge summed on a line of their
     own; a free stake of another judge block, held by a member's key or not aged by the present is said too. The
     loop says in its first round each `--judge-stake` file it cannot open a contest with (an alarm), and the alarm of a
     charge it does not contest says why each file given is none. (Finding 2: given live run 57's receipt, `market risk`
     said 12 KAS of aged judge stake; the loop said "no --judge-stake FILE is free" each round, and the first lie's three
     charges lapsed.)
251. **After a verdict the pool pays the loop's receipts back, and the paid pool is closed: the job decide, and
     `charge settle-pool` by hand.** `charge settle-pool --pool P.json [--receipt R.json]...` of the live family runs
     the judge's `settle` (up to seven receipts) or, with no receipt, its `close`, paying on the mass a block counts
     (239). The job decide: each pool of the folder (a charge's dispute resolved, output 0 of `charge decide`) pays the
     receipts that won of keys the loop signs with, each a free stake of its owner again, its value and its share of the
     losers', its age begun again at that landing (`KpfStake.settle` as built); a pool of a charge the loop contested or
     authored whose receipts are all paid is closed, its base (the 0.5 KAS the contest funded) back to the funder. The
     job charge contests with the free stakes of its folder beside those of `--judge-stake`, once aged (a contest asks a
     stake `ageDaa` before the charge: 1,200 DAA of the trial judge on testnet-10, a week of the testnet's). So decision
     247's line holds as written: a contest holds the stake in the charge's dispute and the verdict gives it back. A
     receipt that lost is left (it pays the winners), and so is a receipt of another's key. As the tool builds them
     (the test `a_pool_pays_a_receipt_back_at_the_command_line`, a stake of 20 KAS): the settle of one receipt 19,887
     bytes, compute mass 25,587, storage mass 80,500 (its fee 0.0805 KAS at 100 sompi a gram of the mass a block counts);
     the close 9,882 bytes, compute mass 10,342, 0.019764 KAS of its 0.5 KAS base. (Finding 3: the run's two `legacy settle-pool`, 20,247 bytes, 0.040494 KAS each,
     by hand.)
252. **The loop charges a member only where a free judge stake it holds is left to contest it.** Of the members whose
     signed price of a lie seen lies beyond the feed, the heaviest first (the members whose emptying ends the lie, 5.8:
     emptied heaviest first), each with the least free stake that fits it: of the charge's judge block, aged by the
     round, at least the member's stake, of a key the loop signs with, taken by no contest of the loop's and held for no
     other of its charges; the stake is then held for that charge (a mark of the folder, until the charge is contested,
     or its window and two minutes have passed) and its contest takes it. A member left uncharged is said, an alarm once
     a process and a plain line after: who, how many emptied members end the lie, how many were charged, and why each
     file given is none; it is charged in a later round while the lie is marked (a day, or until a charge of it is
     settled: 208) once a stake is free and aged for it (a receipt paid back, 251; a stake added). Why not every liar,
     as 245 had it: a charge nobody contests lapses and burns its bond (the charge's rule, whoever settles); it holds its
     member only until then, slashes nothing and writes no record, so its bond buys nothing. Decision 208 asks each
     charge "opened with at least its stake from `--judge-stake`": this keeps that, where 245 had charged beyond it;
     245's sentence is replaced. (The run: the first lie's three charges, no free stake, 3 KAS burned; the third lie's
     two charges beyond its one stake, 2 KAS.)
253. **The sends of one round that spend one committee or one record go one on another; an object a transaction
     waiting at the node spends is left to it, said in a plain line.** A charge or a settle of the loop's writes the
     committee again (its output 0); the round's next charge or settle of that committee spends that output, waiting at
     the node: `KpfCommitteeStruck.charge`, `slash` and `clear` read no age and no landing of the committee's input (a
     slash or a clear reads the charge's, `OpTxInputDaaScore(c)`), so the round's charges land together. A void writes
     the record again at its input's index; the round's next void beside it reads that output (`KpfStruck.read` reads no
     age). In a later round, a statement that stands again, or a frozen one, that a transaction waiting at the node
     spends (the loop's own freeze, void or thaw, as the loop's record of its sends or the node's list of waiting
     transactions says it, so after a restart too) is not built again: said "is spent by ... waiting at the node", no
     alarm. A decide, a settle or a pool's send of the loop's own, waiting less than a minute (`REPLACE_DAA`), is not
     built again before decision 238 may replace it, said; a charge or a contest refused for the loop's own waiting
     transaction is said and tried in a later round. No script changed. (Live run 58's finding 6, live run 57's 3 and 4:
     members 2 and 1 refused three and four times, sent 214 and 230 DAA after the first; the void's alarm "no copy of
     the script KpfStmtHold ... is at the node" for the two rounds its own send waited.)
254. **A statement that stands again is judged at the loop's feed alone.** Its answer RIGHT was proved by the
     committee's price of its time, so that price, which the loop holds where its folder holds a note of the time or it
     read the members' posts of the time this round (for another dispute of the same time that waits for them), proves
     it right and says nothing of a lie. The job freeze (234: "judged WRONG by the loop's own judging, beyond the
     tolerance and `--margin-bps` at the feed") and the round's list of what it judged wrong, which the loop never
     applies, ask the feed; they asked the committee's price wherever the loop held one. Of the futures of either live
     form, the statements the hold's jobs serve, and of an option and a token since decision 265. (Finding 7, read in
     `run/w3/sc/a/loop58.txt`: P183c's answer landed at DAA 654,378,288; in the rounds of 654,378,294 to 471 the loop
     held the members' posts of 654,377,100, read for P249b's dispute still waiting for its answer, and judged P183c's
     statement right at them, saying nothing; once P249b was answered no post was read, the statement was judged at the
     feed and frozen at 654,378,477, 189 DAA after its answer, of the 600 before its stater may apply it. The third lie,
     alone, 2 DAA after. Had the second answer come 600 DAA later, or the loop's folder held the note, the lie would
     have stood unfrozen, and the loop's job keep, which applies the counterparty's statements too, could have applied
     it.)

**Tests** (each fails on `87b9649f`): `crates/kpf-cli/tests/live58_cli.rs`, the loop run as the command one round a
run on a node served on this machine that refuses a transaction spending what a waiting one spends:
`market_risk_counts_a_receipt_as_none` (250); `a_pool_pays_a_receipt_back_at_the_command_line` (251);
`the_loop_pays_its_receipt_back_and_contests_the_next_charge_with_it` (251: the receipt paid back and the pool closed
in two rounds, the next charge contested with that stake, no `--judge-stake` given; before, no pool paid and the next
charge "not contested"); `the_loop_charges_only_what_it_can_contest` (252: three liars and one stake, one charge
contested; before, three charges); `a_rounds_charges_and_settles_go_one_on_another` (252, 253: three liars and two
stakes, two charges in one round, the second on the committee the first wrote, both landed in one block, each
contested with its own stake, decided, the pools paid and closed, the round's settles one on another; before, the
round's second and third charges refused); `a_rounds_voids_go_one_on_another_and_a_waiting_void_is_quiet` (253: two
voids in one round beside one record, and the next round, while they wait, no alarm of them; before, the second
refused); `a_lie_that_stands_again_is_frozen_whatever_the_committee_said` (254: the folder holding the committee's note
at the lie's price; before, judged right and not frozen). `help_cli`: `charge settle-pool`.

**Not built, still** (of the run): the thaw on testnet-10 (live run 57's finding 7); a send of the committee family
that finds the committee spent by the loop's own transaction of an earlier round, still waiting, goes a round later
(said), not on that one's output. The live run of 250 to 254 is the next one. (Options and tokens frozen by the tool:
built, decision 265.)

## As built, after live run 59 (21 December 2026)

Built from `main` at `f907c5b6`: what `docs/LIVE-59.md` found (3 (a) to (c), 5 to 8 of "What the run found"), each with
a test that fails on the code before it. One script changed, `KpfCommitteeStruck` (decision 261), and with it the
committee family's pins; the library of 91 and the judge are as they were.

| Finding | What is built | Decision |
|---|---|---|
| 3 (a) the round after the loop's own freeze or void landed: "its spender is not read yet" | the object read from the files of its spender the folder holds | 255 |
| 3 (b) a lapse built again while the loop's own waited, refused as spent and then as an orphan (8 alarms) | no job builds on an object a waiting transaction spends, the loop's own landed and not read yet among them | 256 |
| 3 (c) a verdict built a DAA before its lock time | built once the lock time has passed at the node's score | 257 |
| 8 an emptied liar alarmed each round with "charge its exit by hand" | said once, by what holds the lie | 258 |
| 6 two closes of one key pair at one grid time on one copy of `KpfBiState` | a copy another command of this machine took is passed over; a refusal for a copy built again at once of the same reading | 259 |
| 7 lapses 347 and 535 DAA after they could be | lapsed in the round it may be | 260 |
| 5 a record voids statements 2 to 4 DAA after their freeze, an epoch past its verdict | its window ends where the member's signature counts no more | 261 |

### Decisions 255 to 261

255. **An object of the folder whose spender the walk of the chain has not read, and that a file of the folder says its
     landed transaction spent, is read from that file, said in a plain line, and goes to `spent/` that round.** The
     loop's own freeze or void lands; the node lists what it wrote (its file's output) before any chain block of its
     landing is given, so the walk has the copy it wrote "ahead"; the folder holds that send's files, whose `spends`
     name the object (decision 41's map, `folder_spends`). (Finding 3 (a): lie 1's freeze and void and lie 5's second
     freeze each alarmed once "its spender is not read yet: 1 copy or anchor output(s) the node lists were written by
     transactions no chain block gives at their landing yet".)
256. **No job builds on an object that a transaction waiting at the node spends; decision 253's rule, for every job.**
     In the loop's process: an object a send of the loop's own of an earlier round spends, waiting, or landed and not
     read with the chain yet (`landed_in`: what the round's look at its own sends found landed, until the chain is read,
     which the next round does), is built on by no duty of the round's (said once a round: "is spent by the loop's own
     transaction ... no duty builds on it"), and no send of the 183, 249, option or token loops goes out on it (two
     sends of one round on one object stay the node's to refuse, as built); a void of a late statement that waits is
     counted each round as before (review T36-2: said after three); where every copy of a script the node lists is
     spent by the loop's own waiting sends, said, not alarmed. After a restart, from the node: a lapse or a dismiss asks
     the node first (as the freeze, void and thaw: 253), and a send of any job the node refuses because a waiting
     transaction spends an object of the folder among its inputs (the output the refusal names, else the one the node
     says is spent) is said, "left to it", not alarmed and not moved to `gone/`. A copy so held is not this: its send
     takes another copy, as built (review IR3-4). Each is tried again in a round soon.
     (Finding 3 (b): each of four lapses built again in the next two rounds, "already spent by transaction ... in the
     mempool", then "an orphan where orphan is disallowed" once it landed, its statement then moved to `gone/`: two
     alarms each.)
257. **A send of the committee family whose lock time has not passed at the round's score is not sent; the verdict is
     built from the score after its round's close.** A lock time t passes once the score is above t (`usable_from`):
     `charge decide` locks to the round's close, a lapsed charge's settle to its window's end; both were built at that
     score and refused. Every send of the family (`sent_c`) is held to its lock, said, and the round is woken at it.
     (Finding 3 (c): "the verdict ... was not delivered: not submitted, the node would refuse it: usable from DAA
     654460280 (now 654460279)".)
258. **A key that signed a lie seen and holds no member of the committee followed is said once a process.** Where a
     record of the folder (or of `--sync-dir`) of the lie's committee and market stands and holds the lie's time, a
     plain line: that record voids the lie's frozen statements, and an emptied member has nothing more to take. Else an
     alarm, once, that says both cases: emptied, nothing to take, and a record of this lie is had by charging its other
     signers that hold a member; left, its exit charged by hand. (Finding 8: member 1, emptied in lie 1 and still in its
     epoch's table, signed lie 4; the loop alarmed each round "charge its exit by hand", which an emptied member has
     not.)
259. **Two commands of one machine take different copies of a script, and a statement refused for a copy a waiting
     transaction spends is built again at once, of the same reading.** A copy (or any output `tcmds::found` takes) a
     command takes is written down for 30 s in the system's temporary folder (the output, the process, the second); a
     command of another process passes it over where another is free, and takes it where none is (nothing refused by
     it). A statement of `--next-grid` refused for an output a waiting transaction spends, nothing sent, is built again
     at once, twice at the most, of the same reading, on what is free at the node then (the node's waiting spends asked
     at the moment): the statement's own bound refuses one that would land late. Of different machines the second
     still loses its race; it keeps its grid time where its max delay allows. (Finding 6: lie 4's second close took the
     first's copy, was refused, waited for that one in a block, then for the next reading, and gave up after 35 s, no
     statement; in lie 5 `--script` named two copies by hand.)
260. **A disputed point nobody answered is lapsed in the round it may be; items 6 and 14's drawn time is deleted.** Why
     it was drawn (review IR3-7's rule for the apply, carried to the lapse): a lapse at a fixed delay from an event the
     other side chose shows whether the loop is up. A lapse is had only where nobody answers; for a price, where no
     committee's price is had. There the prober's own wrong statement, disputed within seconds by a loop that is up,
     both bonds back at its lapse, tells the same, sooner, at a time of its choosing, for its statement's fee: the drawn
     time hid nothing (IR3-7's probe of an apply has no such twin, and its drawn time stays). What it cost: the watched
     side's position frozen up to a dispute period (60 s) after a lie failed, its own close and liquidation held back
     unless due. What the drawn time gave besides: a liar that wanted its position back sooner lapsed it itself, for its
     own fee (IR3-8's asymmetry, a watch paying a dispute and a lapse to a lie's statement, about 0.019 KAS against
     0.0095); lapsed at once the cycle of a lie is its lapse age and a round (1,800 DAA for a price), against about 2,100
     on average before, a seventh more lies a day at the most. IR3-8's "lapse only when needed" stays not built. The
     loop's start says so; `lapse_at`, `lapse_now` and `funder_short` are gone, and the lapse of each loop (183, 249,
     options, tokens) is sent from `lapse_from`, its landing and its age. (Finding 7: lie 2's lapses came 347 and 535
     DAA after they could be, lie 3's 31: the draws.)
261. **A member's record ends at the last time its signature counts, the end of the epoch tables of its committee's
     last roll before the slash (`from + epochDaa - 1`), in place of the decided charge's landing and an epoch.** The
     analysis (finding 5):
     - *What the window is for* (5.3): the liars sign through the dispute, and every note of the market needs the
       quorum, the emptied member among it, while a table lists it. Every roll before the slash lists it (a charge
       does not suspend a member) and none after (the slash takes it out); the last roll's tables end at `from +
       epochDaa` (`KpfEpochTable`: `t0 < until`). The landing and an epoch was that end only where the last roll came
       before the verdict. Where a roll came between the verdict and the slash (the slash a minute after at the
       soonest, decision 237; any later where nobody settles), its tables carried the member's signature past the
       window, and lies signed with them stood uncovered: a gap as long as the slash was late. Where the last roll
       came before, the window ran up to an epoch past the member's tables, over notes its slashed stake never signed:
       in the run lie 5, signed in the next epoch by members joined again with fresh stakes, was voided by lie 4's
       record (to 654,514,353), whose slashed stakes signed nothing after 654,479,999.
     - *Honest statements in a window.* Anyone freezes a statement that stands again and anyone voids one with a
       record. A statement stands again only where it was disputed and answered RIGHT, so an honest one is voided only
       where the side it is against disputed it and its stater answered: at the void that side gets its dispute bond
       back as the kept bond (R1) and F back as `back`. Its cost: the answerer's 0.1 KAS and about 0.03 KAS of fees; the
       honest statement (a close, a liquidation, a mark) undone, its position frozen meanwhile, to be stated again, and
       in the window again the same. Outside a window the same grief costs three quarters of the dispute bond at the
       apply and F at each thaw (9.1). No script tells it from a lie's void: in the window the market's notes are not
       to be trusted, whoever signed them, and a lie's victim is the disputer too. So the window is where a market's
       honest statements may be undone for 0.1 KAS, and it must be no longer than the slashed stake's signature
       counted. From the lie to the slash (13 to 25 h on mainnet's terms) it cannot be shorter without leaving the
       lie's own frozen statements, and the later lies of the same quorum, standing; after the slash, with this
       decision, the rest of the last roll's epoch at the most (an hour at the most, `epochDaa <= HOUR`), nothing where
       those tables ended first; before it, up to an epoch more. What the honest stater pays: the delay of its statement,
       and a liquidation's delay its counterparty's market risk beyond its margin; the griefer 0.1 KAS a statement.
     - *A liar and a known window:* a lie in a standing record's window is voided by that record at once (lies 4 and 5
       of the run, 2 to 4 DAA after their freezes); a lie after it needs signers whose stake was not slashed, each to
       be charged. Knowing the window gives a liar nothing; the cheap grief above is the side's, not the liars'.
     - *The change:* `KpfCommitteeStruck.slash` writes `tEnd = from + epochDaa - 1` in place of `OpTxInputDaaScore(c) +
       epochDaa` (17,646 to 17,647 bytes; the slash that writes the record 20,453 to 20,454 bytes, compute mass 25,883
       to 25,884, storage mass 43,488 as it was, its stack 100 of 244; the roll 24,968 to 24,969 bytes, m at the
       engine); `KpfCharge` and `KpfExitStruck` compiled again against it (1,819 and 4,964
       bytes as they were, their templates new: decision 227's fixed point), pinned in
       `contracts/artifacts/committee-struck/` (the templates of the committee `3211ff3e...`, the charge `3f604127...`,
       the exit `8ac2774d...`). The model (`charge_settle_record`, `Struck::of_slash`) writes the same window. A
       member's slash no longer reads the decided charge's landing, so a reorganization that moves it no longer makes
       a settle no block takes (decision 237's case); the depth of 237 stays, for the exit's.
     - *The exit's window stays the decided charge's landing* (`KpfExitStruck`): its key signs no more after the tables
       of the last roll before it left, an end its state does not hold (its `release` adds the committee's exit time,
       which it does not keep). On the mainnet's terms the landing comes after that end (a round of 12 h against an
       epoch of an hour at the most), so its window is too long by up to the verdict's time, never short; with a judge
       whose round is shorter than an epoch (the live runs' trial judge: rounds of about 1,200 DAA, epochs of 36,000)
       it can end before. Not built: the exit holding its last epoch's end (its state and the committee's leave).
     - *The committees written before:* a committee of `committee create --struck` written before this is of another
       template, and this tool operates it no more (decision 225's rule: the tool of its own bytes, a build of
       `f907c5b6` or before, does). The next live run makes a new committee, its judge stakes and its markets.

**Tests** (each fails on `f907c5b6`): `crates/kpf-cli/tests/live59_cli.rs`, the loop run as the command on a node served
on this machine that also accepts a transaction into the virtual block alone:
`decision_255_the_loops_own_freeze_that_landed_is_read_from_its_file` (255);
`decision_256_what_a_waiting_send_spends_is_left_to_it` (256 and 260: a lapse and an apply sent at 32,830, nothing
built again in a second round of the process, and a process begun again says both, no alarm; before, no lapse at
32,830 and the apply alarmed); `decision_257_a_verdict_is_built_once_its_lock_time_has_passed` (257);
`decision_258_an_emptied_liar_is_said_once` (258: two rounds of one process, a plain line once with a record, one
alarm with none; before, the alarm each round); `decision_259_a_second_close_takes_another_copy` (259);
`crates/kpf-cli/tests/par_tool_cli.rs` `decision_260_the_lapse_is_sent_in_the_round_it_may_be` and
`either_watch_cli.rs` (260, both forms); `crates/kpf-cli/src/bwatch.rs`
`decision_260_a_lapse_is_at_the_time_it_may_be`; `crates/kpf-protocol/tests/auditSC_struck.rs`
`decision_261_the_window_ends_where_the_members_signature_counts_no_more` (a roll between the verdict and the slash: the
record to 11,999, the window of the landing and an epoch refused; with no roll, to 8,999) and the record that ends a
DAA later, or at the landing and an epoch, refused in `a_partial_slash_writes_no_record` (261). The older suites hold
the new words and windows: `live56_cli` (the replaced settle's record the committee's), `live57_cli`.

**Not built, still** (of the run): the exit's window (261); of different machines, two closes at one moment still race
(259, the second built again at once); the thaw on testnet-10; a send of the committee family that finds the committee
spent by the loop's own transaction of an earlier round goes a round later (said). The live run of 255 to 261 is the
next one, on a new committee (261). (Options and tokens frozen by the tool: built, decision 265.)

## As built, after live run 60 (21 December 2026)

Built from `main` at `d4236d14`: what `docs/LIVE-60.md` found (8, 9 and 10 of "What the run found") and the line left
open since decision 231 (options and tokens frozen by the tool), each with a test that fails on the code before it. No
script changed: the library of 91 and the committee family's pins are as they were; the tool alone.

| Finding | What is built | Decision |
|---|---|---|
| 8. the other side's close or answer that landed in the round: "its spender is not read yet", an alarm (17 on 14 objects), read the next round | a plain line; an alarm only past three readings and 100 DAA | 262 |
| 9. a new committee's first table came at the end of the epoch that held its creation, said nowhere | `committee create` and `committee show` say from which DAA, and how to have it at once (`--from` an epoch earlier) | 263 |
| 10. "answered right ... Nothing is stopped" alarmed every round (96) | an alarm once a statement that stands again, then a short plain line every 20 rounds | 264 |
| (231) options and tokens not frozen by the tool | the loop's freeze, void and thaw of an option's and a token's statements, both live forms; the three commands of their files; their reading from the chain | 265 |

### Decisions 262 to 265

262. **An object whose spender is not read yet is said in a plain line, and alarmed only past `follow::OWED_ROUNDS`
     (three) readings and `follow::AHEAD_DAA` (100 DAA) since it was first so.** The loop's place keeps each such object
     with the DAA it was first unread and the readings since (`unread` in `DIR/watch-place.json`); the line says both.
     Where the node lists a copy that the other side's statement or answer wrote and no chain block of its landing is
     given yet (the virtual block accepted it), the next reading reads it (5 DAA later in the run); where the walk is cut
     at its bound, a round soon goes on. A copy is ahead only within 100 DAA of its landing (`follow::AHEAD_DAA`); after
     that the object is one whose spender was not found, alarmed as before. Decision 255's reading from the folder's
     files stays for the loop's own sends. (Finding 8: 17 alarms on 14 objects, B's closes and answers, each read 5 DAA
     later.)
263. **A new committee's first roll is said, with how to have it at once; no script changes.** A roll takes the epoch to
     a later one (`roll_steps`; the script's roll asks `m >= 1` and a lock time at or past `from + m * epoch`), so a
     committee whose `from` is the present epoch's start (the default) has no epoch table until that epoch ends.
     `committee create` says "the first roll, and with it the first epoch table, is possible from DAA F + E, in N DAA",
     once members hold the least total and someone rolls, and, where that is still to come, "`--from F - E`": a
     committee an epoch earlier rolls first to F, the present epoch's start, as soon as its members join. `committee
     show` says the same of a committee never rolled (`last` zero), and of every committee the DAA of its next roll. A
     first table of the present epoch from F itself would need a roll by m = 0 where `last` is zero: a branch of tens of
     bytes in `KpfCommittee`, `KpfCommitteeDay` and `KpfCommitteeStruck` (e), and with them new pins and a new committee
     (decision 261's rule). Not made: `--from` an epoch earlier does the same with no script changed. What it changes:
     the first table's window reaches one epoch back, as every roll's does (`[F - E, F + E)`), over an epoch before the
     committee existed, whose times no statement of its markets can have; a member that leaves before the first roll is
     released an epoch sooner (`from + epoch + exit`), having signed in no table. The default `--from` stays (the tests
     and runs before count on it); the runbook says to give it. (Finding 9: lie A moved to the second epoch, an hour
     more, and the loop alarmed 130 times, as it should, that the disputed prices had no table.)
264. **An answer right of the loop's dispute is alarmed once a statement that stands again, then said in a short plain
     line every `ANSWERED_EVERY` (20) rounds**, until that statement leaves the folder, a verdict of its lie, or a day
     (246). The loop's state keeps it (`alarmed` and `quiet` of each `answeredRight`), so a loop started again does not
     alarm it again; a state written before alarms each once more. The alarm says what to do (mend the feed, or raise
     `--margin-bps`); a second statement that stands again is alarmed once of its own. Decision 246's "alarms each round"
     is replaced. (Finding 10: 96 alarms of three answers, each from its answer to the void of its statement.)
265. **The tool freezes, voids and thaws an option's and a token's statements, of both live forms, by the scripts as
     built.** `KpfStmtHold` reads a statement object by its change hash, which an option's and a token's statements
     share; its void takes a position shown of 216 or 282 bytes, which an option position and a token position are
     (`OptionBilateral::shown`, `TokenPosition::shown`), and a leg of 111 bytes or more that a row of the trace opens: an
     option leg of 138 bytes (its day stands for the time at or after it), and a token leg of 144, the last row, the
     other legs' root the chain before it. So no script changes; what was missing was the tool's:
     - *The objects*: `OptionObj::Frozen` and `TokenObj::Frozen` (kind 41, the hold's tag: the key F goes back to, F,
       the statement object), each a file of its own family (`option`, `token`); `hold::void_shown_option` and
       `hold::void_shown_token` read from them what a void shows.
     - *The command line*: `statement freeze`, `statement void-struck` and `statement thaw` take a file of any of the
       three families (`hold_cmds::HeldFile`) and write the frozen statement, the position or the statement again as its
       family writes its files; `show` of a frozen option statement.
     - *The loop*: the jobs freeze, void and thaw of the option loop and of the token loop, as the futures' and by the
       same code (`bwatch_hold::freeze_one`, `held_voids_and_thaws`): the other side's statement that stands again on a
       position of the loop's keys, judged WRONG at the feed alone (254: a futures leg's feed, an option's, the token's
       log), frozen before its stater may apply it, F of its bond back to the funder, its legs' committees and markets
       marked "lie seen" (the token's too); a frozen one voided beside a record of the folder or of `--sync-dir` of a
       leg's committee and market, else thawed at `W_MAX`, a time the loop waits for. A frozen statement's statement
       stands for an answer right's mark (246).
     - *The reading*: the loop's reading of the chain, `registry read-tx` and a registry's folder read a freeze of an
       option's or a token's statement (F and its key from the freeze's arguments), its void and its thaw
       (`bwatch_option::hold_candidates`, `bwatch_token::hold_candidates`, as `bwatch::hold_candidates` of the futures).

     F, the void's payments and the thaw's are the futures' (decisions 202 to 206, 221). The sizes (m, the loop's dry
     runs, each verified in the engine before its files are written, `live60_cli.rs`):

     | Transaction | Bytes | Compute mass | Storage mass |
     |---|---|---|---|
     | The freeze of an option's statement (183; 249) | 2,962 | 5,062 | 5,872; 5,819 |
     | Its void beside a record of the option leg (183; 249) | 4,120; 4,187 | 7,770; 7,837 | 56,729; 56,598 |
     | Its thaw (183; 249) | 3,014 | 5,474 | 9,441; 9,372 |
     | The freeze of a token's end (183; 249) | 2,963 | 5,063 | 4,764; 5,089 |
     | Its void beside a record of the token leg (183), of the futures leg (249) | 4,240; 4,274 | 7,890; 7,924 | 47,715; 49,574 |
     | Its thaw (183; 249) | 3,015 | 5,475 | 5,767; 6,523 |

     (The futures': a freeze 2,962 bytes, a void 4,093 to 4,159.) Not built: `market risk`'s hold lines and the
     registry's `DIR/listing.json` count the futures' frozen statements alone; the shield's wrong price of an option or a
     token is said for a hand (233).

**Tests** (each fails on `d4236d14`): `crates/kpf-cli/tests/live60_cli.rs`:
`the_other_sides_landing_is_a_plain_line` (262: B's close accepted by the virtual block alone, A's loop on a node served
on this machine says it in a plain line, and reads and disputes it the round the chain block is given; before, an
alarm); `a_new_committees_first_roll_is_said` (263: the DAA said by `committee create` and `committee show`, and a
committee of `--from` an epoch earlier rolled at once); `an_option_statement_is_frozen_voided_and_thawed` (265: B's lie
on an option position of 183 bytes and of 249 (the holder behind), standing again: frozen, voided beside a record of the
option leg's committee and market and thawed by A's loop; `statement freeze` and `void-struck` of the option's files by
hand; `registry read-tx` of the freeze and the void); `a_token_statement_is_frozen_voided_and_thawed` (265: B's
liquidation stating A's token below its log, standing again, on 183 bytes and on 249: frozen, voided beside a record of
the token leg (183) or the futures leg (249), thawed); `crates/kpf-cli/src/bwatch.rs`
`decision_264_an_answer_right_is_alarmed_once` (one alarm in 41 rounds, kept in the state; before, one a round) and
`decision_262_an_unread_spender_is_alarmed_past_its_bound`; `crates/kpf-protocol/tests/auditSC_hold.rs`
`decision_265_an_option_statement_frozen_as_its_object` (the frozen option object read back, its hash the hold's, what
its void shows taken by the engine).

**Not built, still** (of the run): the exit's window (261); of different machines, two closes at one moment still race
(259); the thaw on testnet-10; a send of the committee family on the committee the loop's own earlier send spent goes a
round later (said); a first roll by m = 0 (a script change, 263: not made); `market risk` and `DIR/listing.json` of
frozen options and tokens (265). The live run of 262 to 265 is the next one.

## As built, the record on the verdict (23 December 2026)

Built from `main` at `d11f9b8c`: decision 309 of `docs/DESIGN-PQ.md` as its attack changed it (3.7 there, decisions 330
to 340, which are numbered and argued there). A new committee family in the place of the one of 20 December: no
committee is moved over, and no older form of it is kept (a committee of `--struck` made before is operated by a build
of `d11f9b8c`: decision 225's rule). The library, the epoch tables, the day tables and the record's own script are as
they were, so the libraries that stand read this committee's prices and its records. **Not run on testnet-10.** Decision
310 (a committee's end) is not built: it waits for the founder.

**What was wrong**, run at the engine on the scripts as they were (`auditSC_struck.rs` in the commit `e0e3eea8`, one
test each): the four ways past the record and its price (`docs/DESIGN-PQ.md` 2.3), all five as read; and three more (A1
to A3 there): a member emptied on another market before the lie, a stake topped up after it, a window that begins after
a lie of an old day. So 0.5 was not true of any committee that ran.

**The scripts** (pinned in `contracts/artifacts/committee-struck/`; the committee and its exit are shorter than before,
the chain of hashes, its witness of 288 bytes and the two kinds of slash gone):

| Script | Bytes (m) | What |
|---|---|---|
| `KpfCommitteeStruck` | 17,647 to 15,172 | a member's 32 bytes hold its stake's terms in the place of its holds (`first`, `born`, `base`, `open`); `charge` writes the seal and refuses a time its signature does not count at; `slash` ends the membership, writes the exit and the record, always; `forfeit` leaves an exit; `topUp` to twice `base` |
| `KpfExitStruck` | 4,964 to 3,567 | the terms and `until` in its state (200 bytes, 191 before); it goes on after a forfeit and a slash with 1 KAS at the least, to its release |
| `KpfChargeStruck` | 1,859 (`KpfCharge` as compiled for it 1,819) | a source of its own: `KpfCharge` whose contest asks an opener of at least `atStake` and whose settle knows the new signature scripts by length and tag |
| `KpfChargeSeal` | 210 (new) | the committee's seal of a charge: spent beside the charge's settle alone |

| Transaction (m, at the engine, `auditSC_struck.rs`, bonds of 5 KAS) | Bytes, before | Bytes | Compute mass | Storage mass |
|---|---|---|---|---|
| a roll (four epoch tables of 1 KAS) | 24,969 | 22,494 | 28,204 | 160,742 |
| a charge of a member, its seal with it | 19,838 | 17,491 | 23,561 | 48,742 |
| a charge of an exit (of 1 KAS, what a liar left) | | 5,885 | 10,055 | 87,923 |
| the contest | | 12,286 | 18,956 | 89,191 |
| the slash of a member: its exit and the record | 20,454 | 21,474 | 27,674 | 83,153 |
| the slash of an exit: the record | 7,684 | 6,402 | 9,932 | 82,058 |
| a forfeit, its exit with it | | 19,289 | 26,459 | 41,376 |
| an upheld charge cleared; a lapsed one of an exit | | 17,876; 6,263 | 22,266; 9,063 | 2,030; 41,193 |
| a member leaves; an exit withdrawn | | 19,112; 3,947 | 24,912; 5,667 | 4,075; 756 |

A slash of a member carries the exit's script (3,366 bytes) where it carried the witness of the holds. Its two outputs
of 1 KAS under the committee's id weigh 40,000 grams of storage mass each; the last member's slash, with a third, weighs
121,000, which a node of v2.3.0 relays (it refuses only what passes a block's 500,000). The deepest stack: the
committee's slash 110, its exit's 57, the charge's contest 58, of 244.

**What is built**

- **The model** (`kpf_protocol::committee`): `StakeTerms`, `Seal`, `Taken`, `forfeit_struck`, `Committee::{charged_at,
  slash_struck, clear_struck, forfeit_exit, join_at}`, `Exit::{charged_at, slash_struck, clear_struck, held}` and
  `until`; the plain and the day family as they were. **The builders** (`committee_build`): `charge` writes the seal;
  `charge_end` settles beside it (`charge_settle` stays the other families'). The sender of a slash makes a burn of less
  than 0.1 KAS that much: a liar cannot choose a stake whose slash weighs more than a block takes. **The readers**
  (`committee_read`): a step's exit and record, `exit_step`, `records_again`, and `charge_step` (what a contest, a
  deposit or a verdict of anybody's made of a charge).
- **The loop** (`bwatch_hold.rs`, `cfollow.rs`; decision 339): the committee's exits and records known from the chain by
  its id; a liar charged at the stake its price was signed with, its exit where it holds no member and no record holds
  the lie; a charge somebody else contested, answered or decided followed by its covenant id, and an alarm where YES
  leads; a charge settled beside its seal against the member or its exit, whatever else is open; a record another's
  slash wrote read from the chain for a frozen statement (closes decision 232's gap); no forfeit sent of an exit of 1
  KAS.
- **The command line**: `charge create` (the seal's coin, the times it takes), `charge contest` (the bar), `charge
  answer` and `charge settle` (the seal found at the node, or `--seal FILE`), `member forfeit`, `member join`, `member
  top-up`, `committee show` (each member's terms), `market risk` (the bar of a contest, the price of a record, a judge
  stake too small for a member).
- **Tests**: `auditSC_struck.rs` (24, at the engine): each way past the record above, run and here refused or a record
  that voids the frozen lie; each output of a slash and of a forfeit changed and refused; the seal of another charge, of
  another stake or under another id, and the seal spent beside the contest, the verdict, the judge's pool closing or a
  record read; the honest paths. `record_cli.rs` (4): the loop charging liars that all forfeited themselves, the loop on a charge its liar
  contested first and charged twice after, a frozen lie voided beside a record another key's slash wrote, and the
  command line. The older suites hold the new scripts (`live56_cli` to `live60_cli`, `bilateral5_cli`).

**What stays open, and what it costs**: a judge the liars outweigh; a member that joined with more than any aged judge
stake (`market risk` warns); a record a standing member buys for its least stake (CJ19); an exit held past its release
at 1.3 KAS an hour (11 as first said here: review SC2-6); an ex-member's lie about a day signed in the last two epochs before its exit's release. The 90 KAS an
hour that held a slash off is gone.

**Not built, still** (the loops' answers were first here: built since, decision 349): the loop's settle of an exit whose transaction the node no longer gives (by hand, `--exit FILE`); decision 310.

## Review SC2: the record on the verdict (23 December 2026; one reviewer, at the engine; SC2-1 to SC2-8)

Of `main` at `98e36d89`. The reviewer wrote none of it and read the scripts before the papers. No script was changed.
Tests: `crates/kpf-protocol/tests/auditSC2_struck.rs` (10, at the engine) and `crates/kpf-cli/tests/auditSC2_loop_cli.rs`
(4, the loop as a command on a served node, which runs no scripts). Each finding's test shows it as it is today, and
fails once it is closed.

**Closed since, all eight and the one suspected: "As built, after review SC2" below.** The tests named here run the same
attacks and hold what closes them, under other names.

**Verdict.** In the scripts no order of acts leaves a refuted charge without its record, or a signature that counts
without a stake to charge before that stake's release. **Between a lie and its record stands the tool, and there four
cheap acts of a liar stop it today** (SC2-1 to SC2-3, SC2-8). Four statements of the papers are off (SC2-4 to SC2-7).

| | Severity | What | Reproduced | Costs the attacker | Loss |
|---|---|---|---|---|---|
| **SC2-1** | **high** (builders; the scripts allow it) | **A contest whose dispute is dust.** `KpfStake.open` and `KpfChargeStruck.contest` bind the dispute's script and id, not its value. Whoever contests first (the loop waits a minute: decision 237) writes 0.037 KAS into it, with forty small coins so that a block takes it (412,756 grams). `charge_decide` and `deposit` write the dispute and the pool again with that value: 1,081,081 grams, refused | yes, engine and loop | 0.41 KAS of fee a charge, and a judge stake of the bar: a griefer's back at its own verdict, a liar's locked while nobody delivers one | **A liar's**: the loop alarms and delivers no verdict, of each liar it charges in turn, so no slash and no record; every frozen lie is paid at 30 days. **A griefer's**: an honest member charged with its true price cannot be answered with the tool; it is emptied (11 of 12 KAS), a tenth to the griefer, and the record undoes honest frozen statements |
| **SC2-2** | **high** (loop) | **A charge that is dropped is never sent again.** The mark `charge-KEY-T0.sent` is written at the send. Any spend of the committee's output that lands first (a top-up of a liar's own stake, a replacement at a higher fee; a roll or another victim's charge by accident) drops the loop's charges, which hang on one another | yes, loop: three charges gone, seven rounds, nothing sent, **no alarm** | 1 KAS into its own stake, and the fee | no charge from that loop, so no record: the frozen lie is paid at 30 days unless another key charges |
| **SC2-3** | **high** (loop) | **A lie on two markets at one grid time is charged on one.** The same mark names no market (nor committee) | yes, loop: six judge stakes for six charges, three sent, all on one market, no alarm | nothing more than the lie | the frozen statements of the other market |
| **SC2-4** | low | **A day table does not retire by itself.** 3.7 of DESIGN-PQ releases an exit "two epochs after the last day table that lists it retires". Its attest has no upper time, and a member's loop retires the tables of its own rolls alone. A quorum that rolled the day's epoch itself leaves, withdraws whole at the release, and signs any price of that day afterwards | yes, engine: a day note of the committee's a day after the last exit went | nothing | an option position still open thirty days after its day; no stake is left to charge |
| **SC2-5** | medium | **A record on another's emptied exit.** The bar on an exit is what is left (1 KAS), so the judge's least stake contests it, whatever the member joined with. A stranger, never a member, charges a true price that key signed | yes, engine: an honest statement undone; joined with 30, contested with 20 | **1 KAS** where nobody answers in a round (the papers: 8 KAS and a membership at the time); at risk the judge's least stake | the honest frozen statements of any market over that membership |
| **SC2-6** | low | **An exit is held for 1.3 KAS an hour, not 11.** The griefer contests its own charge and answers it itself, again in the round's last DAA | yes, engine, testnet's judge: 24 h for 31 KAS on an exit of 12 | 31 KAS a day, and 450 KAS of aged judge stake, returned but for a tenth of NO's 200 | the time of an exit. From about 1,600 KAS joined with, 11 an hour is the cheaper again (c) |
| **SC2-7** | low | **A record after the fact.** `first` is `from` and an epoch, which is past where an epoch began and nobody rolled yet. A stranger joins after a statement of that gap, is in the table the roll writes, and can be charged for it | yes, engine: a join that asks DAA 9,150 undoes a statement of 9,100 | as any bought record: 8 KAS | frozen statements of the time between an epoch's begin and its roll |
| **SC2-8** | medium (loop) | **One upheld charge ends the lie.** A settle of any outcome removes the lie's mark (`decides`, `unmark_lie`). A liar answers one charge on YES with 1.25 times the loop's NO, and the loop, which raises no NO (known), charges the other signers no more | yes, loop: a second judge stake given after it, no charge | nothing: its stake comes back with nine tenths of the loop's | the frozen lie is paid at 30 days unless another key charges |

**The smallest fixes, none made.**

| | Fix | What it costs |
|---|---|---|
| SC2-1 | `charge_decide`, `oracle_build::{deposit, decide, pool_settle}` write the dispute and the pool with 0.5 KAS at the least; the scripts take it (shown). And in the next template `KpfChargeStruck.contest` asks `tx.outputs[d].value >= 50,000,000` | the builders: up to 0.46 KAS of the sender's, burned at the pool's close where the verdict adds it. The script: one line, but new templates of the charge, the seal, the exit and the committee (none runs yet). Until then by hand: `charge decide` on some forty coins of 0.05 KAS (shown) |
| SC2-2 | the mark ends where nothing stands under the charge's id and nothing of it waits at the node; the same for `contest-CID.sent` | some lines and one listing a round while a charge waits |
| SC2-3 | the market and the committee in the mark's name | one line |
| SC2-4 | the loops retire every day table they know from its thirty days on, whoever rolled it; the sentence of 3.7 says "may be retired" | 0.01 KAS a table |
| SC2-5 | `KpfExitStruck.charge` charges at `base`, whatever is left | a shorter script and new templates. A victim then brings against a liar that forfeited itself what it would have brought before. It raises what the buyer risks, not what it pays: only an answer closes that, and the loops send none |
| SC2-8 | the mark ends where a record holds the lie, or at its day | one condition |
| SC2-6, SC2-7 | the sentences of 3.7 and of section 9 (3.) corrected; the loops roll at the boundary | nothing. No script can know that the present is before a time |

**Suspected, read and not run.** A key with two places is charged at its lowest bar alone (`stake_of`), so a liar with a
second place of the least stake loses that one to the loop, and its large one only to somebody else's charge.

**What was attacked and held** (at the engine unless said):

- Every order of charge, contest (in time, late, answered), verdict, settle, forfeit of a member and of an exit,
  top-up, leave, join again (the same key, in two places at once, and as the last table had it), roll by one to three
  epochs and withdrawal: eight random walks. After each act every signature a table counts had a stake to charge until
  its release, every open charge one stake, and each of 44 refuted charges wrote its record to its stake's last table.
- A refuted charge put, with and without its seal, beside a leave, a top-up, a roll, a withdrawal, both forfeits, a
  table's retire, a record's copy, the clear of another charge and the slash of another: refused.
- A seal of another place of the same key; the slash named to that place. By reading: a seal made by a genesis, of
  another committee, or spent without its charge; two committees in one transaction (each its own burn and payout).
- The edges: a contest 299 DAA after its charge is refuted, at 300 it lapses, and neither verdict passes for the other.
- A table of fifteen with six charges open on the member slashed: 21,474 bytes, 80,549 grams, a stack of 110 of 244.
- By reading: every output under the committee's id is written by an act that counts the id's outputs, and none of the
  other scripts' signature scripts has a slash's or a clear's length, tag and first push; `KpfStmtHold`'s three
  payments a hold, its tag (41, no other script's), its leg, window and side.

**Not covered**: a judge the liars outweigh; the library's answers and applies; the day note's readers and an option
position settled on SC2-4's note; `KpfStake` by itself beyond what a charge asks of it; the plain and the day families;
the command line beyond the loop's jobs charge and decide; testnet-10.

## As built, after review SC2 (24 December 2026)

Built from `main` with the library of 132. Two scripts of the struck committee family changed, so its four templates did;
no committee of it is on chain. The library, the epoch and day tables, the record, `KpfStake`, and the plain and the day
family are as they were, byte for byte. **Not run on testnet-10.** Each finding was run by its own test before anything
was changed; all eight held.

| | What closes it | Decision | Test |
|---|---|---|---|
| SC2-1 | the contest asks 0.5 KAS in the dispute; the builders write no dispute or pool of less, of any family | 341 | `a_contest_of_dust_is_refused`, `an_honest_member_answers_whoever_contests`, `an_ordinary_dispute_of_dust_is_answered_decided_and_paid`; the loop: `the_loop_delivers_the_verdict_of_a_contest_of_dust` |
| SC2-2 | a mark ends where its act was dropped, and the act is sent again | 343 | `a_charge_the_committees_next_spend_drops_is_sent_again`, `a_contest_the_node_drops_is_sent_again`, `a_loop_that_goes_on_sends_the_dropped_charges_again_on_its_coin` |
| SC2-3 | the committee, the market and the stake in the mark's name | 344 | `a_lie_on_two_markets_at_one_time_is_charged_on_both` |
| SC2-4 | every loop retires every day table it knows; the sentence corrected | 345 | `a_day_table_retired_at_its_time_is_nobodys_word_after`, `every_loop_retires_a_day_table_it_knows_whoever_rolled_it` |
| SC2-5 | an exit is charged at what its member joined with | 342 | `a_record_on_anothers_emptied_exit_asks_what_the_member_joined_with`, `a_charge_of_an_emptied_exit_settles_and_costs_its_author_the_record_alone` |
| SC2-6 | the number corrected (1.3 KAS an hour) | | `an_exit_is_held_past_its_release_at_the_price_said` |
| SC2-7 | the sentences corrected; the member's loop rolls at the boundary | 351 | `a_join_after_the_roll_buys_nothing_of_the_time_before_it` |
| SC2-8 | a lie ends at a record that holds it, or at its day | 346 | `a_lie_outlives_a_charge_of_it_that_was_upheld` |
| suspected | every place of a lying key charged | 348 | `a_lying_key_is_charged_in_every_place_it_holds` |
| not built until now | the loops answer | 349 | `the_loop_raises_a_charge_answered_on_yes_until_its_cap`, `a_members_loop_answers_the_charge_of_a_true_price`, `a_members_loop_answers_nothing_its_feed_does_not_agree_with` |

The tests of the scripts are in `crates/kpf-protocol/tests/auditSC2_struck.rs` (12), of the loops in
`crates/kpf-cli/tests/auditSC2_loop_cli.rs` (11; the loop as a command on a served node, which runs no scripts, each
transaction run by the tool in the engine before it is sent).

| Script (m) | Bytes, before | Bytes |
|---|---|---|
| `KpfChargeStruck` | 1,859 | 1,870 |
| `KpfExitStruck` | 3,567 | 3,548 |
| `KpfCommitteeStruck`, `KpfChargeSeal` | 15,172; 210 | the same lengths, other templates in them |

| Transaction (m, bonds of 5 KAS) | Bytes, before | Bytes | Compute mass, before | Compute mass | Storage mass |
|---|---|---|---|---|---|
| a charge of a member | 17,491 | 17,502 | 23,561 | 23,572 | 48,742, the same |
| a charge of an exit | 5,885 | 5,877 | 10,055 | 10,047 | 87,923, the same |
| the contest | 12,286 | 12,297 | 18,956 | 18,967 | 89,191, the same |
| the verdict | 12,106 | 12,117 | 16,506 | 16,517 | 87,765, the same |
| the slash of a member | 21,474 | 21,466 | 27,674 | 27,666 | 83,153, the same |

### Decisions 341 to 351

341. **A dispute holds 0.5 KAS at the least.** `KpfChargeStruck.contest` asks it. `KpfStake.open` binds no value and
     stands on chain with other families' stakes, so for the disputes of those the builders bound it: `deposit`, `decide`,
     `charge_decide` and `pool_settle` write what the dispute or the pool held, or 0.5 KAS, the sender's; what is added is
     burned at the pool's close. A pool whose base is dust is closed with a coin of the closer's (`pool_close_funded`).
342. **An exit is charged at `base`, whatever is left of it.** A refuted charge of an exit of 1 KAS settles as before: it
     takes nothing, writes its record, pays the author its bond, and the judge stake comes back whole. The author is short
     of the record's 1 KAS, as it was before this change. What a victim brings against a liar that emptied itself is what
     it would have brought before the liar did.
343. **A mark says which transaction it is of, and ends where that one was dropped.** The node is asked first whether it
     still waits, then what stands. A charge landed where an output stands under its id, or where the committee's own steps
     show it (kept with what the loop knows of the committee), and is never sent again; else it is sent again, the judge
     stake held for it free. A contest was dropped where its charge still stands pending; its judge stake stays held for
     that charge. A forfeit is asked the same. Dropped a second time is an alarm. A dropped send also gives back its coin
     and takes back its change, in a process that goes on.
344. **The mark of a charge names the committee, the market, the key, the time and the stake** (`born`), each by sixteen
     digits: eight can be ground.
345. **Every loop retires each day table it knows once its thirty days are over**, whoever rolled it: a member's loop each
     round, a participant's (jobs `decide` or `days`) in its first round and every twentieth. The tables are read from the
     rolls on chain and kept with the committee's record until they stand no more. About 0.01 KAS a table, the retirer's;
     the table's KAS goes to its roller.
346. **A lie's mark ends where a record of the committee's, a minute deep, holds the lie, or at its day.** While it stands
     the loop charges the lie's other signers as judge stake comes free, and states no priced statement on that market.
347. **An open charge is found by its seal**, which stands under the committee's id until the charge is settled: a reader
     of the committee knows every charge open on a key, whoever filed it, against a place or an exit.
348. **Every place of a lying key is charged**, the heaviest first; its exits too, where no record holds the lie.
349. **The loops answer.** A member's loop (`member run --answer --judge-stake FILE --feed-log FILE`) answers on YES a
     contested charge on its key and market where its own feed, read again, agrees with the price the key signed (within
     the committee's spread and the loop's margin of 16 basis points); it then delivers the verdict, settles, and has its
     stake paid back. It never delivers a verdict against its member. The loop that brought a charge raises NO where it
     was answered on YES and its own feed still says that the price was a lie. Neither joins a side it does not take the
     lead with. **The cap**: `--answer-max KAS`, 500 where it is not said: judge stake put into answers in the last thirty
     days that did not come back; a member's is counted beside its key's file, for every loop of that file. An alarm where
     the cap, the stake or the feed stops it, with the command by hand. **Never two**: each answer spends the dispute's
     one output, so of two loops of one key one lands and the other finds its side leading; one that waits and takes the
     lead is left to land; another's that waits and does not is replaced, within `--fee-max`.
350. **A pool forfeits what lost before it pays what won**: a winner's share comes out of the losers' receipts, and after
     an answer the loop's payment was refused until somebody forfeited them.
351. **A member's loop wakes at the end of the epoch** and rolls then, not up to five seconds after. No script can know
     that the present is before a time, so the gap between an epoch's begin and its roll cannot be closed there.

### The same trick on every other output, checked by reading

What an adversary writes and a later act must write again, with the least the scripts ask of it:

| Output | Least | |
|---|---|---|
| the dispute of a charge of the struck family | 0.5 KAS | 341 |
| the dispute of a plain or a day charge, or of any other claim of `KpfStake.open` | none | bounded by the builders (341) |
| the pool | what the dispute held; between two payments less, down to nothing | bounded by the builders (341) |
| a receipt; a free or a leaving stake | what the stake held, 10 KAS at the least | holds |
| a charge, contested or decided | its bond, 1 KAS at the least | holds |
| a seal; a record and its copy | 1 KAS | holds |
| an exit | what is left, 1 KAS at the least | holds |
| the committee | its members' stakes and the 1 KAS of its genesis, which nothing takes | holds |
| an epoch table, a day table, a day note | 1 KAS, and never less than it held | holds |
| a statement, disputed or not, frozen or not | the position (0.2 KAS at the least) and the bond (0.2 at the least) | holds |
| an order behind a reserve, a reserve | 1 KAS | holds |
| an order in the position | its margin, any amount above nothing | its owner's own: a match of it is refused by whoever would send it, and nobody else waits on it |
| an exit note, an offer | 0.2 KAS and its gift | holds |
| a price note; a library's copy | 1 KAS; what it held | holds |

**What stays open.** A judge the liars outweigh, and a member that joined with more than any aged judge stake (now of its
exit too). A record a standing member buys (CJ19), and one bought on another's exit where nobody answers in a round: the
buyer now risks what that member joined with, and the member's own loop answers where it still runs with aged judge stake.
A day table no loop knows. An answer is only as good as the feed the loop reads: a loop whose feed is wrong spends up to
its cap on the wrong side. A charge of a plain or a day committee is not answered by a loop: it has no seal to find it by.

## As built, after review A24A (24 December 2026)

`docs/audit/REVIEW-A24A-statements.md` found that a stater could make its own lie final a second after it landed (critical)
and hold a position for good with a freeze whose bond came back to it (high). Both are closed in 24 answers,
`KpfStmtDisputePoint` and `KpfStmtHold`. A new library; positions of the older ones keep the holes. **Not run on
testnet-10.**

| | What closes it | Decision | Test (`auditA24A_statements.rs`, at the engine) |
|---|---|---|---|
| A24A-1 | an answer RIGHT waits 1,200 DAA, a WRONG one nothing, at any point | 352 | `a24a_1_*`: the shield refused 2 and 1,199 DAA after it; the lie answered WRONG a DAA after the shield's dispute (both forms) |
| A24A-1 where nobody has a price of that time | the price is disputed once more after the shield, and lapses | 354 | the same three: the position again, holding what it held, both bonds back |
| A24A-2 | F burned at the thaw, one freeze a statement, none while the price is open | 354 to 356 | `a24a_2_a_stater_holds_the_position_once_and_burns_its_bond` |
| the times | a DAA before and at each, every point, both kinds of answer, every answer's source | 352, 353 | `edges_every_point_waits_alike`, `edges_every_answer_waits` |
| the loops | a shield answered WRONG at the wrong price; a second dispute in a silence; RIGHT when due | 357, 358 | `crates/kpf-cli/tests/posts_cli.rs`: `a_lie_shielded_*`, `a_right_close_disputed_at_its_row_is_answered_when_due_and_its_note_written_before` |

### Decisions 352 to 359

352. **An answer RIGHT asks the dispute to be 1,200 DAA old** (`RIGHT_AGE`, a number of the library, in each of the 24
     live answers); an answer WRONG, at the point disputed or another, asks no age. The slowest measured price note took 69
     s from the dispute to its answer (`RESEARCH-COMMITTEE-ONCHAIN.md` 3): 51 s are left for a watch that polls.
353. **Every disputed point lapses at 1,800 DAA** (`P_PRICE`, or the period where that is longer), whichever it is. 2,400
     was the starting value, and the numbers refuse it: a statement disputed at its last time (`t0 + 700`) must lapse before
     its stater may state again (`t0 + 2,601`: `KpfBiState` and ten more scripts write that time), or the stater states
     again as its lapse lands and the other side never has its turn. 1,800 gives `t0 + 2,500`; it is also what the life of
     a statement in an option's line counts (`KpfBiRiskOption`) and what a committee's epoch is held above. An answer RIGHT
     has the 600 DAA between the two, the time a watch is given for a dispute everywhere else.
354. (Its rule is now 364's: each price once.) **A statement that stands again with no price answered is disputed once more,
     at the price of its first row (point 2) alone.** The mark beside the max delay counts: an answer by a price note writes two, any other answer one (a token's
     row and its price of nothing among them), a dismiss two; `dispute` takes one mark at point 2 and refuses more. Within that
     dispute any point is answered WRONG. Why the age of 352 alone is not enough: **it asks the committee to speak within
     120 s.** A stater's own tool can leave the position's legs out of its statement, and then no member knows which market
     to post; a time can have no quorum; the committee can be silent (CJ4), and it need not be a liar for it. In each the
     shield of a right row stood, and the lie with it, where a price disputed and unanswered lapses. The kept bond of the
     first dispute goes to the copy at the lapse, not to the pot (R7's reason for 215).
355. **A thaw burns F.** Whoever freezes loses F where no record comes, as before; what changes is that no stater has it
     back. The stater a griefer freezes is no longer paid F for its thirty days; it has a quarter of a bond for each dispute.
356. **A statement is frozen once, and not while its price is open** (now: not before half a dispute period, 365). The thaw
     adds four marks, which `freeze` refuses. The
     thaw then leaves one thing to do, the apply, a dispute period later; a void is before it alone. While the price is
     open its dispute is the remedy: a freeze there would take a true statement's price past the thirty days in which a note
     of its time can be cited, and a lie's past its judge. So a frozen or thawed statement always ends: a void, or the
     thaw and the apply.
357. **The loops judge a disputed statement at every point**, on every form: whoever disputed it and whichever point it
     named, it is answered WRONG at the point it is wrong at, a price by the committee's note, which the loop writes from
     the posts. A member's loop posts upon a dispute of any point of a statement on a position, for each leg of its market.
     (It read no statement of an option position with a side behind, so no price of one was ever posted: it does now.)
     While another point of the loop's own statement is disputed, it writes the notes of its prices, so that a second
     dispute is answered while the epoch tables of that time stand.
358. **The loop sends its RIGHT when it is due and not before**, and wakes for it; `statement answer` refuses one sooner.
359. **`statement answer --at N` of options and tokens too**, and of a price that is not the point disputed.

### A24A-3: a point nobody can answer (critical; found on paper in `docs/DESIGN-H3-H4.md` 4.1, decisions 418 and 423, and by its search)

A row's answer marked a cut out of its bounds wrong, then took it from the leg's size all the same: `size - u` of a cut
near -(2^63 - 1) passes 64 bits, and the script fails whichever verdict it is given. Two ways to state such a cut:

- **A part of a token position** (`KpfBiStateTokenWithdraw`): the scale -(2^63 - 1) / 7 and the cut -(2^63 - 1) make a
  piece of 7 units. Its end is RIGHT and its row nobody's, and that row writes the leg of the position after: units and
  entry of the stater's choosing. Taken at the engine.
- **A close of a position of any live form without a token** (`KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`,
  `KpfBiStateOption`, `KpfBiStateOptionBehind`): it named no leg and said a cut, which was left to its answers. With a gain
  near 2^63 in the same row the end failed too. The price, true, was answered RIGHT, and the statement paid what its
  stater wrote: 39.5 of 40 KAS. Taken at the engine on the form of both margins; on the other four by reading.

An age or a second dispute (352, 354) helps against neither: there is no WRONG to send.

360. **The scale said is 1 to 1,000,000,000 and the cut above nothing in `KpfBiStateTokenWithdraw`** (decision 418, the guard
     of review IR24-1 the other five state scripts have).
361. **A close, or a liquidation of the whole, that names no leg says no cut**, in the five state scripts, a ticket's
     close too. It was stated and answered WRONG; no tool writes one.
362. **`size - u` is computed only of a cut in its range**, in `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee` and
     `KpfBiAnswerRowOption` (decision 423). After 360 and 361 no state script takes a cut below 1, so none of the three needs
     it today. All three have it: it costs next to nothing, and a state script written later cannot open the hole again.
363. **A statement every point of which can be answered: held where it is stated, not at the RIGHT** (354 is unchanged). No
     script sees all points: an answer opens one row by its leg, and a RIGHT would have to open them all. Whoever wants the
     lie also acts first. So the rule is two halves: a state script bounds each number a later script computes with, and an
     answer of a row fails on nothing but what the row before it says.

**Why every false statement then has a point that is WRONG** (by reading; the first line by the test below on the form of
both margins). Take the first wrong row. The rows before it are right, so its sums start from bounded numbers, its leg is
one the match bounded, its price is held to the leg's limit before any product, and its cut is 362's: its answer gives
WRONG. If every row is right, the end's numbers are sums of at most six bounded legs, and its answer gives a verdict. A
last row whose chain is not the legs' root is read by no end answer, which is WRONG (IR26-3); a row before it whose chain
is not the leg's makes the next row WRONG.

| Numbers | Written by | Bounded where |
|---|---|---|
| side, `t0`, the rows' count, the max delay | the stater | each `KpfBiState*`: 1 or 2; the grid, 0 to the lock limit; six rows; below `LATE_AGAIN` |
| the amount | the stater | a payment or nothing where the state script computes with it; an end's is compared with the fee alone |
| the scale and the cut | the stater | `KpfBiState`, `...Behind`, `...LegsBehind`, `...Option`, `...OptionBehind` (IR24-1, 361), `...TokenWithdraw` (360); `...Token`, `...TokenBehind` take none |
| a leg out's units | the stater | not in the state script; compared with the leg's at the row before any is used |
| rows: prices, gains, notionals | the stater | not in the state script; the row's answer (above); an end reads a last row of the root's chain alone |
| what a note asks, a token's units to the other side | the stater | not below nothing; `KpfBiStateToken*`: 0 to the leg's amount |
| `KpfBiStateNoPrice*`: leg, day, market | the stater | shown with every leg: compared, nothing left to an answer but the silence |
| units, limit, margin, tip, counter margins, min fill, expiry, fee | an order's owner | `KpfOrderPlace`, and again at each `KpfOrderMatch*` (an object anyone can write) |
| a new leg: units, scale, limit, strike, day | the two orders, the terms | each `KpfOrderMatch*`: scale 1 to 10^9, limit to `PRICE_CAP`, `n / sc` within `MARGIN_MAX / limit`, an eighth of it with a fee |
| margins after a merge, a deposit, a taking; a net's or a leg out's new leg | its parties | `MARGIN_MAX`; `KpfBiNet*`, `KpfBiOut`: the limit and the notional, as at a match |
| an offer's base, price, gift, expiry; what a taker adds | the offerer, the taker | `KpfOfferPlaceBilateral`, `KpfOfferTake*`: 0 to `MARGIN_MAX` |

| | Test, at the engine |
|---|---|
| the token part, eleven scales and cuts | `auditTK3_token.rs` `a24a_3_a_part_whose_cut_passes_64_bits` |
| the close with a cut | `auditA24A_statements.rs` `a24a_3_a_close_*`; `steplegs_w3.rs` `the_whole_of_several_legs`; `auditO1_statements.rs` and `auditO3_options_249.rs` `a24a_3_a_close_says_no_cut_of_an_option` |
| the three rows, whatever the cut | the token's and the option's above; `auditL_layout.rs` `a24a_3_a_fee_legs_row_is_answered_whatever_the_cut` |
| what `KpfBiState` takes of a close, a part and a step, 12 fields at 16 edges with every cut: some point WRONG, or all RIGHT | `a24a_3_whatever_is_stated_is_answered` (6 with no answer before; one leg, no fee) |

### The times, by numbers (DAA after `t0`, at a max delay of 100 and a period of 600)

| | Before | Now |
|---|---|---|
| A right row or end disputed: applied, at the soonest, after the dispute | 600 | 1,800 |
| A right price disputed | 980 to 1,290 (the note, then the period) | 1,800 |
| Disputed twice (a row, then the price) | not possible | 3,600 (six minutes) |
| The latest lapse of a first dispute | 1,300; of a price 2,500 | 2,500 |
| The latest lapse of a second | | 4,300 |
| An honest statement applied at the latest, a griefer disputing every point | | 4,300 with one price, 1,800 more a price; and the loop's own delay `d`, twice a dispute (its landing seen, its answer landed) and once at the apply: `(2 (prices + 1) + 1) d`. At `d` = 100: 4,800, 6,800 with two prices, 8,800 with three (review A24E, its model) |
| The stater states again | 2,601 | 2,601 |

- **A side that holds off its own liquidation** disputes it itself: 1,800 DAA (three minutes) for 0.725 of a bond, and
  3,600 for 1.45, where the statement is answered. It wins nothing by it: the statement keeps the price of its time. The
  freeze adds thirty days for one bond more, burned, once: 2.45 bonds, 9.8 KAS on a position of 20 KAS a side.
- **A stater that holds its own position** past its own next time (4,300 against 2,601) pays 0.725 of a bond every seven
  minutes, and only where nobody answers its price.
- **Reserves**: a note is written at the apply, so a call and its claims come later by the same; no window of theirs counts
  a statement's life (a claim's thirty days count from the claim). A mark's grid step counts from when it stood.
- **Options at their day**: a price at or after the day is answered by the day's note, which stands for thirty days. The
  line's life counts 2,500, the latest lapse of a first dispute.
- **Congestion**: a RIGHT that misses its 60 s can be raced by a lapse, both bonds back, the statement made again. A WRONG
  has 120 s, and the error that costs a margin so the longer time; but one that misses them has a second dispute only
  where a price of the statement was not disputed yet. Where the shield was the statement's one price, there is none: the
  end stands, and is applied (review A24E-1). The loop's fees and replacements keep that time (decisions 370 to 373).
- **A second price dispute** can land 2,500 DAA after `t0` and its note later than an epoch: the tables of `t0` may be
  retired by then. The stater's loop has the note written in the first dispute (357); a hand must do it too.

### The same pattern elsewhere: an act that closes others' remedy, done early by whoever gains by it

| Act | Holds? |
|---|---|
| `dismiss` of one's own late dispute | yes: it lands after the last time to dispute, when nobody else could; the statement may still be frozen |
| `lapse` of one's own dispute | yes: 1,800 DAA, in which anyone answers either way; both bonds back is the known price of a silence |
| `void` of one's own late or early statement | yes: anyone may at once, and the split is the same whoever sends it |
| `freeze` before others | closed here (354 to 356); a void beside a record does not ask who froze |
| `give back` and `apply` of a stood mark | yes: `first` counts from the standing again, the apply is open a grid step sooner to the stater |
| the ending of a statement of no price by a later price | yes for the position. **Low, left**: a stater whose statement was false saves half its bond where nobody showed a price of the first 1,800 DAA before it cites a later one itself |
| a claim ended or counted whole; the end of a call | yes: a part is final only where the level cannot rise (every row empty and the last claim, or thirty days), the level never falls, and a call ends only on what is asked |
| **a part of a claim paid before anyone brings the reserve back** | yes: `back` counts every claim whole after a part too (found by `docs/audit/REVIEW-A24C-reserves.md`, A24C-3; closed there, decision A24C-F4) |
| a claim ended by its own key | yes: its own loss |
| a ticket placed, replaced, cancelled | yes: its side's key alone; a fired one is a statement, disputed as any (now also 354). What a ticket's own fee and legs may do: A24C-4 and A24B-2, closed in `docs/audit/REVIEW-A24C-reserves.md`, "The fixes, as built" |
| an order's cancel, refund, end; an offer's refund | yes: the owner's or from the expiry; an order behind a reserve is firm |
| `drop` of an option leg | yes since decision 216 |
| a contest of one's own charge, a charge of oneself | closed by decisions 330 to 350 for a committee of `--struck`; of the older ones known (CJ18) |
| a roll or a retire of an epoch's tables | yes: a roll reaches one epoch back, a retire waits one; the limit above |

By reading, but for the dismiss, the lapse and the freeze, which the tests above run.

### What stays open

- **Six legs of one market** give a griefer seven disputes where one would do (366): a dispute script sees no leg.
- The three shared answers no live library holds (`KpfStmtAnswerPrice`, `KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`) and
  `KpfStmtAnswerWithdrawTwoLegs` are as they were: they ask no age.

Sizes: `docs/SIZE-V23.md`, "After review A24A": the library is 336,762 bytes, from 336,887; with A24A-3's 336,826; with
each price disputed once 336,518, and with 367 336,533.

## One price spoken of, one silent: each price disputed once (24 December 2026)

What decision 354 left open. A statement of two prices whose committee spoke of one market at `t0` and not of the other:
the stater lies on the silent one, disputes the right one itself and answers it RIGHT by its note. The statement carried two
marks and was disputed no more. A token position always has two sources (its futures' market and its token's); so have
futures of two markets and an ended option (priced by its day's note) beside a live leg.

### The ways compared, on paper

A lie on a silent price can be answered by nobody: only a lapse ends it. So **each price needs a dispute of its own that can
lapse, whatever was disputed before**. The ways differ in where that is kept.

| | What | Bytes | An honest closer's time | A staller |
|---|---|---|---|---|
| A | each answer by a price note writes the mark of its price | about 20 more in each of 7 price answers, 25 in the dispute, by estimate; and a point beyond the trace, answered by the row's answer, must write none, or it carries into a price's mark | as D | as D |
| B | once a price is disputed the statement falls at the lapse unless every price was shown | an entry more in each price answer that writes a dispute again, 60 to 90 each by estimate | every price's note and an answer each, in one transaction after another, inside one lapse of 1,800 DAA, of which 1,200 are the wait: with six legs it does not fit | **one bond undoes a true statement whenever one source is silent, and forces n notes always** |
| C | the prices disputed in order: after the k-th, the next | about 60, by estimate | as D | as D; but whoever disputes a silent third price first loses a bond on each right one before it, to the liar's profit |
| **D** | **the dispute itself writes the mark of its point, and no answer writes any** | **308 fewer** (28 scripts: 24 answers -21 to -38 each, the dispute +178, 38 of them for 366, the lapse +52, the dismiss +49, the hold -1; measured) | nothing where nobody disputes; 1,800 DAA a dispute, as today | a bond a dispute, each price once |

D is taken. No transaction is added; a second dispute is longer by the statement's words (some 230 bytes of one leg, 112 a
leg more), an answer shorter.

### Decisions 364 to 366

364. **A dispute marks its point; a statement that stands again is disputed at each price not marked, once.**
     `KpfStmtDisputePoint` writes the disputed statement with one bit more beside its max delay: 2 to 64 for the prices of
     rows 1 to 6 (points 2 to 12), 1 for any other point. An answer RIGHT gives back the statement it was shown, so the 24
     answers write no mark, whatever proved the point: a note, a day's note, a token at nothing. One that stands again takes a
     dispute of a price whose bit is not set, and of nothing else; within it any point is answered WRONG, as before. So no
     order of a liar's own disputes closes a silent price: each spends a right one, and when none is left the silent one is
     still open for a dispute period. This replaces 354's "point 2 alone" and its counts of marks. A late dispute dismissed
     leaves every bit of a dispute (127), a thaw adds 128: neither is disputed.
365. **A freeze waits half a dispute period from the standing again (300 DAA).** 356 asked that the price be answered, which
     no script can tell of several prices without the statement's words. Were a freeze taken at once, a liar would close its
     silent price with it, for F. The other side has the first half to dispute, and a side that wants to freeze a lying
     committee's answer the second, before the apply. Asking instead that every price be answered first would have cost that
     side a bond for each other price. Thirty seconds is less than the sixty a watch has elsewhere, and is enough because
     nothing in it comes as a surprise: the answer RIGHT cannot land before 1,200 DAA of its dispute, whose point is on chain. The loop wakes
     at each time.
366. **A second dispute shows the statement's words, and names the price of a row of them.** The script counts the rows by
     their length; a first dispute shows their hash, as before. Without it a griefer could dispute the prices of rows that
     are not there, five times more, on a statement of one price too: found by review PP's test of a griefer on a right
     liquidation, and never kept. **What a griefer buys** is so 1,800 DAA (three minutes) a dispute for a bond, as before:
     one for a row or the end, and one for each price. On a position of one price that is two, as it was (354). On one of
     two prices, a token position's among them, it is three, and on six legs seven: 21 minutes for seven bonds. It cannot be
     fewer than the prices, for each must be able to lapse. Where a price's source is silent one dispute of it undoes the
     statement and both bonds go back: as before.

### By kind of position

| Position | Two sources | Where | Test, at the engine (`a24a_1_one_price_silent_*`) |
|---|---|---|---|
| futures of several markets, both margins in | yes | 183 | `..._of_both_margins`: either silent, and one of three |
| a leg with a holding fee | as its market | 183 and 249, their own price answers | the same two tests, the fee leg silent and spoken of |
| futures of several markets, a side behind | yes | 249 | `..._behind_a_reserve` |
| a token position | always | 183 and 249 | `..._of_a_token_position`: the futures silent, the token silent |
| an ended option beside a live leg | yes | 183 | `..._beside_an_ended_option` (`auditO2_merge.rs`) |
| an option facing a reserve | no: one leg | 249 | |

Each states the lie, spends every right price, is refused a second dispute of any, a row, the end and a freeze a DAA early,
and has the silent price disputed and lapsed: the position holding what it held, both bonds back. On the library before,
the last step is refused by the script on each of them, and the lie stands with one right answer. `a24a_1_each_price_is_disputed_once` runs a griefer to its end on two prices: three
disputes, no point beyond, then the apply.

### Decision 367: a false "no day note of D"

`docs/audit/REVIEW-A24D-committee.md` (low): a side that says "no day note of D" where it stands holds the position until
somebody shows the note, for 0.1 KAS, where any other false statement costs half its bond.

367. **`KpfBiAnswerNoPrice` takes the day note for proof that the statement was false where its output landed 600 DAA or
     more before t0.** The review proposed the statement's own landing. That is not safe for an honest stater: a
     statement held up for more than a minute, and a note written while it waited, would cost it half its bond for a note it
     could not have seen. Against `t0`, the time the stater names, every note that counts stood a minute before it, and
     a later landing changes nothing. The tool names a time of the present; one who signs ahead of
     `t0` by more than a minute looks again before it sends. A stater who names an older `t0` to escape lands
     late, and anyone voids it.

     **What it does not do: it stops nobody who tries.** `KpfDayNote.read` is anyone's, alone, and writes the note again
     with a new landing. A liar who reads every standing copy just before it states pays a fee a copy, and the note is then
     younger than a minute. Older copies kept by others are read the same way, for they are all on chain. So the cost
     falls on a careless loop or a stater that did not look. What bounds the loss stays the answer itself, which each side's loop now sends at
     once (decisions 440 to 447). To close it the note would carry the time it was first written, in the day table's attest
     and in every script that rebuilds the note: a new committee family, not worth it for a hold of one answer's time.

     949 to 964 bytes. Test: `auditS1_no_price.rs` `answer_by_day_note`, a DAA before and at the minute, and a statement
     that landed late.

### Beside the fixes of audits B and C (the same day)

- **A24C-F5** (a script that pays counted from the last takes no input it does not know) is asked by the 24 answers, the
  lapse, the dismiss, the void and the thaw. The dispute and the freeze pay nothing so counted and ask nothing. An answer needs
  its object, the copies, a price's citation or a day note, and coins: all taken. So no point became one that nobody can
  answer: `a24a_3_whatever_is_stated_is_answered` was run on both together, and every transaction of
  `auditA24A_statements.rs` that pays, a second dispute's lapse among them, refuses a stranger's input.
- **Sizes together**: the library is 340,618 bytes, from 340,910 with the fixes of B and C alone.

## What a send with a deadline meets on a busy node (24 December 2026, after review A24E)

The scripts give each move its time; the loops did not keep it. `docs/audit/REVIEW-A24E-statement-fixes.md`, E1 to E5. No
script is changed. The code is `crates/kpf-cli/src/bwatch_ladder.rs`, one ladder for the four families, and `fees.rs`.

370. **A copy that a waiting transaction holds stops no send that has a deadline.** Every dispute, answer, price note,
     citation, freeze, lapse and statement of the loop's goes, refused, on the copy the loop's own transaction writes; else on
     another copy nothing waiting spends; else as the replacement of the transaction that holds it, over that one's rate, at
     the node's estimate or more, `--fee-max` at the most. A copy is a script of the library, a committee's epoch table or
     a day note: whatever goes on as it is, so that another output of the same script and id serves. No wait in the round.
     A price note is priced for landing within half a minute, for its answer waits for it.
371. **Nor does a slow transaction on the object itself.** A liar can send its own answer WRONG, or its own dispute, at the
     relay floor of a busy node, and replace it in time by the answer RIGHT or the apply; the loop left the object to it
     (256). A dispute, an answer, a freeze or a lapse now replaces a stranger's transaction that pays less than what the
     estimate asks for landing in time. One that pays as much is left to land, and so is every one of the loop's own.
372. **An answer WRONG inside a shield is bound to the dispute's landing + `RIGHT_AGE`** (1,200 DAA), not to the lapse. Past
     it, it pays the fastest. An answer of the point disputed races a lapse alone, as before.
373. **An answer, a freeze or a price note that waits is raised.** The loop keeps what it is signed again from
     (`watch-state.json`, `raised`), in a loop started again too; a round that finds the node's estimate above what it paid
     signs it again, its change alone paying, and sends it as its own replacement. The folder's files follow. A dispute is
     raised so on every family; the option and the token loops could not before. Where the estimate asks more than
     `--fee-max` (1 KAS), an answer, a lapse, a freeze or a price note pays that, and is not left out: it loses nothing
     where it lands late. A price note weighs 83,000 grams, so that is 1,200 sompi a gram.
374. **A second dispute is bound to its statement's standing again + `freezeAge`** (300 DAA) while that is ahead, for the
     freeze shuts its price out; past it, to its last time, as before. It is never refused for the first of the two.
375. **On 183 bytes a price with no reading holds back its own leg alone**, as on the three other families.
376. **`library create` writes three more copies of `KpfPriceWrite`**, by `library copy` after the genesis: every market of
     the library writes its notes through it. One transaction, three outputs of 13 KAS each: 39 KAS put away in the library
     for good, and its fee.
377. **`--post-max` is 30 KAS a day a market unless said, in three purses**: three quarters for the disputes (22.5 KAS: 8,640
     posts at 0.0026), a sixtieth for the days of its options (0.5 KAS), the rest for the statements of no price (7). None
     pays for another. An alarm where a tenth of one is left. It is a bound: with nobody attacking, a member pays for
     the disputes there are.
378. **Two copies held by two transactions: all but one are taken from their holders and let go.** A node replaces one
     waiting transaction at a time for whoever submits to it (rusty-kaspa `RbfPolicy::Mandatory`,
     `mining/src/mempool/replace_by_fee.rs`). An option's end spends its answer and its companion, a price's answer its
     script and `KpfPriceCite`, a price note `KpfPriceWrite` and an epoch table. Of a held script of the library the loop
     sends a `library copy`, one copy more, as the holder's replacement, a sompi a gram over it; and at once a payment of
     that transaction's coin to its own key, as the replacement of that. Both are signed before the first is sent. The held
     copy is then spent by nothing, and nothing entered the library. `KpfLibCopy`'s own copy, where it is held by a third,
     is let go first by the same. Then the send has one holder left and replaces it (370). One copy of each script
     is enough, however many are held.
     - **What it costs**: the payment's fee, 1,626 grams: 0.0017 KAS at the floor, 0.016 at 1,000 sompi a gram. It asks for
       a copy's worth in free coins for a moment, 14.5 KAS; without them the loop says so.
     - **What it risks**: the first gets into a block before the second replaces it. Then a copy more stands in the library
       for good, 13 KAS. The time between is one answer of the node, and the first pays a sompi more than a hold that
       was not getting in. Not measured on a node.
     - **The time**: none of it is a chain that must land. Where the funder has other coins the answer is chained on nothing;
       on one coin it waits for the payment's block, since a node offers a block only what has no parent waiting: one
       block, a few DAA of the 1,200.
     - **Open**: two held things that are no script of the library, by two holders: a day note and the disputed point
       itself, under a day's price of an option. The loop says it.
379. **What another transaction took the place of is sent again at twice what it paid.** A holder may come back by a
     replacement of the answer. Each round (20 DAA) then asks twice the rate of it, up to `--fee-max`: from 100 sompi a gram
     past 1,200 in four rounds, against some 60 rounds in the window. A holder that outbids is at the head of the queue, so it
     lands and pays, and the copy is free or written again. It keeps the loop out of the whole window only by outbidding
     `--fee-max`'s rate each round: an answer weighs 12,600 to 18,200 grams, so 1 KAS is 5,500 to 7,900 sompi a gram, and
     the least hold, `KpfLibCopy`'s 5,800 grams, pays 0.3 to 0.5 KAS at that beside the 13 KAS of its copy; some 55 times (c).
     Below that the answer lands.

**A `copy` of no copies (k = 0) was looked at for 378 and not taken.** `KpfLibCopy.copy` and `more` with k = 0 would write a held
copy again for a fee, nothing put away. The mempool takes it: an output that waits may be spent by a replacement
(`populate_mempool_entries`), a block a step. Two things speak against it.

- **It makes every copy cheap to spend, for anyone.** Today a copy of a script whose own operation one cannot do is spent only
  by `copy` with one more, 13 KAS a time. With k = 0 it is 0.0078 KAS (0.002 and 5,811 grams at the floor; c). A match of a
  side behind a reserve holds its copies to 20 DAA unspent (review IR10-1): both copies of `KpfOrderMatchBehind` spent every
  two seconds hold back every such match of the library, at 780 KAS a minute today, at 0.47 with k = 0. `KpfBiOut`'s signed
  outs, each bound to a copy's outpoint, all die for 0.03 KAS where it is 52.
- **The counts stop telling `copy` apart.** Nearly every script asks as many outputs under the library's id as inputs and no
  number, so with k = 0 each entry passes beside `copy` as beside any other operation; today none does.

With 378 as built the scripts, the library's 132 names and its bytes are as they were.

### After review A24I (25 December 2026)

450. **What a send wishes to pay for what it lost is held to `--fee-max`, and is forgotten** (review A24I-1). Twice the lost
     rate (379) is a wish: a send of any bound, a dispute too, pays it as far as `--fee-max` lets it, and is never refused for
     it. The node's estimate and the rate of what it replaces are refused above `--fee-max` as before. What was lost is kept by
     the object alone, not by the copies, which are everybody's; it ends when a send stays in its place from one round to
     the next, and 300 DAA after the loss. The two other factors kept so, twice the rate of a charge's own waiting send (238)
     and four times an answer's to a charge, now stop at `--fee-max` too instead of being refused past it.
451. **A copy taken again twice in a round is not let go a third time** (review A24I-3). The `library copy` that takes it stays, at
     the fastest, and the answer goes on the copy it wrote, which nobody could hold before it is known. That is a copy more in
     the library, 13 KAS, once an answer. What letting go pays in fees is held to one `--fee-max` a round and four a
     send, kept over a loop's restart, and said each time.
452. **Whoever buys a side is asked the same, whatever the form and the command** (review A24I-2): `side_cmds::side_bought`, one
     function. The library and the registry read; the committee of every leg, a token's among them; how the side and the one
     against it stand at the market's price; the reserve that would owe its gains; the tokens in their vault.

     | How a person comes to a position | Asked |
     |---|---|
     | `offer take`, of the four families; `buy` and `sell` where they take an offered side (they run it) | `side_bought`, the price by `--price` |
     | `position hand-over` without the leaver's key, of the four families | `side_bought`, the price by `--mark` |
     | `key sign` as the newcomer of a side, whoever wrote the file | `side_bought`, the price by `--mark` |
     | `key sign` as the side that stays, or against a deposit of tokens | its own terms: `--least-margin`; `--token`, `--cap`, `--haircut`, `--depth` |
     | `order place`, `buy`, `sell`, an order that a match fills | the market is its owner's own `--market`, and the committee with it: shown with `--committee`, else a note |

453. **A folder is one's own where its `place.json` names the object's library and registry, and both genesis files were read with a
     key at hand** (review A24I-4). `registry sync` writes the two names. Names alone do not do: whoever sends a folder writes
     that file as well. So a command that reads both files writes a line beside each key file given (`KEY.registries.jsonl`),
     as a member's journal of posts stands beside its key. The first command on a registry asks `--lib` and `--registry`,
     the next do not. A loop's `watch-state.json` no longer counts.
