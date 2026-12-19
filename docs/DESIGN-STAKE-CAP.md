# Design: a committee's stake against what its prices decide, and a lie held until its judge speaks (20 December 2026)

Status: a design on paper, by one protocol designer, from `main` at `38fe9547` (the library of 90, decisions up to 180
of `docs/DESIGN-SILENCE.md`). Nothing of scripts is built by it and nothing is run. `docs/PRINCIPLES.md` holds over
this page. It answers CJ16 of `docs/THREAT_MODEL-WHOLE.md` with X-5 and CJ1, and reads CJ2, CJ3, CJ13, CJ15 and X-10
beside them. Decisions continue the numbering from 200 (section 11).

Reviewed on 20 December 2026 by one reviewer, on paper, given this page and the code's paths and not the author's
conclusions (the last section): where the review and the body differ, the review holds.

Words are the glossary's and the statement machinery's. A statement **stands again** where a point of it was disputed
and answered RIGHT, or a late dispute of it was dismissed: its change carries the mark beside its max delay
(`contracts/KpfStmtDisputePoint.sil` 47-51). New here: a statement that stands again is **frozen** by a bond; a
refuted charge's slash writes a **struck record**; a frozen statement is **voided** by a struck record or **thaws**
after W_max. Marks on numbers as in `docs/DESIGN-SILENCE.md`: **(m)** measured or read, with where; **(e)** estimated;
**(c)** computed here (`python` arithmetic of the formulas given, nothing compiled); **(a)** assumed. The reference
terms are `docs/ECONOMICS-AS-BUILT.md`'s: maintenance 500 bp, tolerance g 50 bp, bond rate 1,000 bp, dispute period
600 DAA, max delay 100 DAA, `P_PRICE` 1,800 DAA; P183 (one leg of 100 KAS of notional, 10 KAS a side, a statement's
bond 2 KAS) and P249-1 (one side behind a reserve of 100 KAS, bonds of 1 KAS). The committee's, testnet: epochs 3,000
DAA, exit 72,000 (2 h), quorum 6,700 bp, spread 10 bp (`crates/kpf-protocol/src/committee.rs` 448-449). The judge's: lead
at 1.25 times, rounds of 432,000 DAA (12 h), stake aged 6,048,000 (7 days), a tenth of the losing side burned, 100 KAS
the least stake (`judge.rs` 122-126); a charge's bond 10 KAS, contested within 36,000 DAA (`committee.rs` 236-240). Ten
DAA a second.

## 0. The answer first

1. **What a lie reaches, as built.** On the live forms only a position's two keys state; a stranger states only a
   close of a side behind a called reserve, whose note is rebuilt from the position (`docs/ECONOMICS-AS-BUILT.md` 1.1,
   row 1). So a lying quorum takes through accomplices that are sides: **the other side's margin** in a position of
   183 bytes, **the whole reserve behind the other side** in one of 249 (no payout limit is built: row 7), and from
   any right statement its note answers WRONG, half that statement's bond (X-10). An accomplice is a side of every
   order it takes, so what a lie reaches is what the accomplices face, which grows with the gross and is held against
   no stake.
2. **Its cost** is the quorum's stake, and only where the judge refutes charges (a verdict takes no more than its NO
   side brought). Testnet: three of four members of 12 KAS, 36 KAS, where one reserve holds 56 to 100 KAS. A plausible
   mainnet committee of seven at 100,000 KAS (a lie needs five: 500,000) is out-taken above 5 million KAS of notional
   faced at margins of a tenth (section 3).
3. **No cap on the gross, in any form.** No script sees a sum without an object every match and every end spends
   (`docs/GOAL.md`, "Not goals"), tickets every position carries through every end script, or allotments (refused as
   written: `docs/DESIGN-COMMITTEE-STAKE.md` S1). A cap an object bounds each object and not their number; a payout
   limit paces and, with no verdict a script reads, pays the rest later (`docs/DESIGN-BOND-BEHIND.md` B2). A cap
   that held would need stake of a tenth of the notional faced, 1 % of it a year at 10 % (section 4).
4. **Chosen: nothing a committee's price decides is paid before its judge can speak.** Every path by which a lie's
   note moves a coin goes through a statement that stands again (1.2), so:
   1. a statement that stands again is applied no sooner than its position's dispute period after it stood (as built:
      at once where it is late, which it always is after an answer);
   2. in that period anyone **freezes** it with a bond equal to the statement's bond; frozen, it waits W_max = 11 days
      (9,504,000 DAA);
   3. a refuted charge's slash writes a **struck record** under the committee's id: the charged market, the charged
      price's time t_first and the verdict's time t_end;
   4. anyone **voids** a frozen statement of a position with a leg of that committee and market whose time lies in
      [t_first, t_end]: the position as it was, every bond back;
   5. with no record a frozen statement **thaws** at W_max and is applied, the freezer's bond to the stater;
   6. the answers keep the disputer's bond in the statement that stands again (0.1 KAS to whoever answers), so a side
      that disputes a lie loses nothing once the statement is voided.
5. **What a lie then takes** from a side that watches: **nothing**, wherever one charge of the market is refuted within
   11 days, **whatever the gross**; the liars lose what the verdicts slash. The condition is the judge's, as in every
   design: the honest side opens a charge with aged judge stake above 0.8 of what the liars bring (a verdict at 13
   h; at 25 h where the liars retake the lead once, and then upheld). What is left: (i) a side that does not watch,
   which any lying counterparty reaches, committee or not; (ii) the band (CJ2): a price within g is never charged, up
   to about g more a close, 50 bp of the notional; (iii) a judge the liars outweigh: all of it 11 days later, and the
   freezers' bonds.
6. **What the honest pay**: a statement disputed and answered RIGHT waits one dispute period more (60 s); a griefer
   holds an honest winner 11 days for its dispute bond and a freeze bond, both then the winner's; a side that freezes a
   lie has its bond locked 13 to 25 hours.
7. **What a participant is shown**: `market risk` rebuilt for the live forms (as built it is refused whole with the
   171 family): the quorum's fewest members and least stake, the judge block's aged stake now against 0.8 of the
   largest the liars could bring, the gross under the committee from a folder, the committee's notes against the feed
   (the band), and the hold's three lines (section 7).
8. **Scope** (e): one new library script, `KpfStmtHold` (about 2,400 bytes), 24 answers and 4 applying scripts changed
   by tens of bytes each: a library of 91 names. A new committee: `KpfStruck` (about 600 bytes), the slashes of
   `KpfCommitteeDay`, `KpfCommittee` and `KpfExit` (about 250 each), its exit time a day. The tool: the loop's freeze,
   charge and void, the "lie seen" mark, `market risk`.
9. **Fifteen decisions** (200 to 214), each with one choice.

## 1. The question

### 1.1 The rows

| Row | As the threat model has it | Read here |
|---|---|---|
| CJ16 | nothing caps the gross a committee prices against its stake; answer proposed `market risk` | the command is refused on the live forms (`docs/DESIGN-RESERVE-SOUND.md`, "As built, the 171 family to legacy"); 1.2 says what "priced" reaches |
| X-5 | one quorum's lie reaches every reserve and every bilateral position of its markets | every position and reserve its accomplices face, and the bonds of every statement anyone disputes (1.2) |
| CJ1 | a quorum signs a false price; accomplices state or answer with it; depends on a payout limit a reserve | the payout limit is not built and would pace, not bound (3.2) |
| CJ3 | a verdict held off: 13 h at least, about 10.5 days for 100 to 10,000 KAS | 1.3; W_max is sized on it (5.8) |
| CJ2 | a lie within the tolerance, never charged | the residual of 5.9 (ii) |
| X-10 | a right statement answered wrong with a false note pays half its bond to the answerer | unchanged; the tool's "lie seen" mark holds it to one bond a position (decision 208) |
| CJ13 | three equal members: one refusal is a silence | testnet's four: one key holding three is the quorum (9.12) |
| CJ15 | tickets respent every block block attestations | a silence, not a lie; nothing here uses a ticket (9.12) |

### 1.2 What a lie reaches, as built

| The path | Who | What it takes | Bounded by |
|---|---|---|---|
| A side states a close, a liquidation or a mark at the false price; the other side disputes its price point; the side answers with the false note, RIGHT; the statement stands again and is applied at once (`KpfStmtApply.sil` 111-115: landed past t0, its lateness and its period, it waits nothing) | an accomplice that is a side | P183: the other side's margin (10 KAS); P249: the note asks the reserve behind the other side, up to all it holds (`either.rs` 1040-1055, no cap on what a note asks; ECONOMICS row 7) | the pot; the reserve |
| The same side disputes a row of its own statement first and it is answered RIGHT by arithmetic. The other side cannot dispute meanwhile (one dispute at a time), and an answer may answer another point WRONG only with a true price (`KpfBiAnswerPrice.sil` 166-169), which a lying quorum does not sign: the statement stands again with no price answered at all | the same | the same | the same |
| A right statement of an honest side, disputed by anyone and answered WRONG with the false note | anyone | half its bond to whoever answers (`KpfBiAnswerPrice.sil` 109-119); the statement ended | the bond |
| A statement of no price answered with a false price (`KpfBiAnswerNoPrice`) | anyone | half its bond | the bond |
| An option closed at its day, its price answered with a false day note (`KpfBiAnswerPriceOption`) | an accomplice that is a side | as a close | as a close |
| Anyone's close of a called reserve's side | anyone | the claimants' shares, to the counterparty (ECONOMICS N12) | the called reserve |

The second row matters for the design: **what a lie decides is had by standing again, not by a price answer.** A
bound placed on the price answers (option (f) of section 4) is passed by a dispute of a row.

An accomplice faces any order it takes: a side's order on the book, and a reserve's order once it has stood a minute
in the clear (the exposure rule). So X-5 holds as "every position and reserve the accomplices face", which is as much of
the gross as they are willing to trade into before the lie.

### 1.3 How long a lie lasts (CJ3)

| | Time | From |
|---|---|---|
| a charge made | while the member's stake is in the committee or in its exit: 72,000 DAA (2 h) after it leaves | 5a ("the unbonding time U is the time a false signed price can be charged in") |
| contested | within 36,000 DAA (1 h), by a judge stake aged 7 days on NO | `committee.rs` 236-240; `judge.rs` 122-126 |
| the verdict | a round of 12 h after the last change of lead: **13 h** where nobody retakes it | `judge.rs` 91, 107-109 |
| the honest side opening with all it has | 13 h where it holds more than 0.8 of the liars' aged stake; else the liars lead at 1.25 times it and the charge is upheld at **25 h** | (c), `need()`: 1.25 times |
| both escalating at the least, from 100 KAS | to 1,000: 11 changes, 145 h (6.0 days); to 10,000: 21, 265 h (11.0 days); to 100,000: 31, 385 h (16.0 days); to 1,000,000: 42, 517 h (21.5 days) | (c), `JudgeParams::need` |
| a slashed member | signs until its epoch ends | 5a |

## 2. What was decided before, and what is built

| Where | Decided | Here |
|---|---|---|
| `DESIGN-COMMITTEE-STAKE.md`, "Decided" 1 | a member's weight capped at a number the committee names, when its scripts are next opened | not changed; the new committee of decision 207 is that opening, and this page asks nothing of the cap |
| the same, 3 | a refuted charge does not empty the member: `min(stake, NO)` | kept: the record is written by whatever a refuted charge slashes, nothing included (5.3) |
| the same, 4 | allotments: not now; to be designed again with a price and a fall back to the payout limit | **closed for this threat** (decision 200): what they bounded (a reserve's own coins, a season) the hold bounds wholly |
| the same, 5 | who pays the judge's standing stake: nobody yet; the tool shows the committee's and the judge's stake against what stands under the committee | kept; the hold gives a side its own reason to stand judge stake (5.8) |
| the same, 6 | a slashed stake burned | kept, but 1 KAS for the record (5.3) |
| `DESIGN-WHOLE.md` 2.3, "Decided" 7 | a payout limit of 5 % at once and 2 % an hour, decided, not built (`crates/kpf-cli/src/entrance.rs` 109) | not reopened; not the answer to this threat (decision 210) |
| `DESIGN-BOND-BEHIND.md` B2 | a window does nothing against a lying committee until a script reads a verdict; that reading to be designed first | designed here (5.3, 5.4) |
| `DESIGN-JUDGE-FROM-SEATS.md` J3 and line 9 | to slash eleven members the honest side needs about 47,500 KAS ready against a defence of 22,000; with one committee, stand judge stake and build none | the hold needs one refuted charge a market, not eleven (5.8) |
| `DESIGN-COMMITTEE-LIMITS.md` 3d | d1 alone (the payout limit); 5a stands, no suspension | 5a stands; d1 replaced by the hold for this threat |
| `DESIGN-SILENCE.md`, built | kind 6, the statement of no price, is never disputed and never stands again | untouched by the hold |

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
| (f) | a committee's answer budget: one object that only price answers spend, refilled by its stake an hour | the seven price answers | committee-decided value an hour | touched only at disputes, so not a pool of every trade; but 1.2's row dispute stands a statement with no price answer; self-dealing spends it for half a bond and silences everyone; every price answer must show what its statement moves | no |
| (g) | **the hold until the judge** | the four applying scripts, one new script, the committee's slash | what a lie is paid before a verdict: nothing | the judge must speak within W_max; 24 answers changed | **chosen** |
| (h) | shown only | the tool | nothing | binds nobody | kept beside (g) (section 7) |

**What a cap would have to be.** To hold the cost above the take, the quorum's stake would stand at a tenth of the
notional its liars could face: 5 million KAS for 50 million faced, 0.5 million a year at 10 %, 1 % of the notional a
year of rent (c), and no script could hold it (a, b). The hold needs no stake in proportion to the gross; it needs a
judge.

## 5. The design

### 5.1 A statement that stands again waits a dispute period

As built a statement that stands again is applied at once where it landed past `t0 + lateness + disputePeriod`
(`KpfStmtApply.sil` 111-115; `KpfBiApplyWithdrawBehind.sil` 108-111, and its legs and option twins), which an answer
always is: it lands about 40 s after a dispute (`docs/LIVE-26.md`) of a statement 10 s and a period from its t0. New:
**a change that carries the mark waits `ageb >= disputePeriod`, always**; a change without it waits as built. The
readers of the rule are the four scripts that apply a statement, and their `back` entries ("one grid step after the
statement could first be applied"); `KpfResSettleBilateral` runs beside `KpfBiApplyWithdrawBehind` and reads no time
(its header). Nothing else spends a change that stands again but a second dispute, which lands only before the last
time to dispute (`KpfStmtDisputePoint.sil` 146-148), as built.

What it costs: a statement disputed and answered RIGHT is applied one dispute period later, 60 s at the reference
terms. An undisputed statement waits as built.

### 5.2 The freeze

`KpfStmtHold.freeze`: anyone, signing nothing but its own coin. The input is a change with the mark; **a change
without it is refused**, so that a lie of a side alone is still caught by a dispute answered with a true price under a
speaking committee, and a fresh statement cannot be held 11 days in place of being disputed. A coin of F, at least the
statement's bond (the change's `bond`), is added; the output is the object again under
`blake2b(push8(HOLD_TAG) + push(change) + push(back) + push8(F))`, holding everything. `back` is a key the freezer names,
paid on a void (5.4). No upper time is checked (a script proves only that the present is past a time): the freeze and
the apply race, and the apply waits the period of 5.1.

### 5.3 The struck record

A refuted charge is settled by the committee's `slash` (or its exit's) with `KpfCharge.settle`. The charge's state holds
the signed price's committee, market and time (`KpfCommitteeDay.sil` 405-407); the slash reads it (420). New: where it
burns `s - reward` (433), it writes 1 KAS of it (of the charge's bond where it burns less than 1 KAS) into a
**`KpfStruck`** output under the committee's id, its state:

| Field | Bytes | What |
|---|---|---|
| market | 32 | the charged market |
| t_first | 8 | the charged signed price's time |
| t_end | 8 | the landing of the decided charge as the slash spends it, plus the committee's epoch (the slashed member signs until its epoch ends) |

`KpfStruck` has two entries: `read` (anyone; spent and written again as it was, beside a void) and `drop` (anyone, at an
age of twice W_max: its coin to the sender). The slash's `require(OpCovOutputCount(rid) == 1)` (`KpfCommitteeDay.sil`
416) becomes two. The record is the committee's word that a quorum's price of that market was false at t_first, and
that its liars signed through to t_end.

**Why the window and not the member.** A charge is of one member's one signed price (5a). A false note at a time
holds the quorum's signatures within the spread, so one false signature refuted makes every note of that market from
that time to the verdict untrustworthy, whoever signed it; the liars sign through the dispute (a charge does not
suspend). A lie before t_first, or past t_end by members not yet slashed, needs a record of its own: the loop charges
the earliest false price it saw of each committee and market, and each member that signed later.

### 5.4 The void

`KpfStmtHold.void`: anyone. Inputs: the frozen object, and a `KpfStruck` input whose covenant id is the committee of a
leg of the position and whose script is the pinned template (as `KpfPriceCite` pins the note's, `NOTE_PRE`,
`NOTE_MID`, `NOTE_SUF`); the leg is shown as the answers show one (`prev`, `leg`), its market the record's. The
statement's t0 lies in [t_first, t_end] (an option leg: its day D in place of t0, since a close long after D is priced
by D's note). Outputs: **the position as the change binds it** (`position`, holding `held`); the stater's bond to the
stater; the disputer's bond held (5.6) and F to `back`. Nothing is burned and the sender is paid nothing: the side that
froze voids its own.

The position comes back as the statement found it, with the stater's side cooldown already past. Where the committee
then lacks a quorum, its markets are in a silence and `docs/DESIGN-SILENCE.md` holds: a statement of no price, the
fallback close after Q.

### 5.5 The thaw

`KpfStmtHold.thaw`: anyone, at an age of W_max: the change written again as it stood (so 5.1's period again), F to the
stater. It may be frozen again, for another F.

### 5.6 The disputer's bond, kept

As built an answer RIGHT pays a quarter of the disputer's bond to the stater, a quarter to whoever answered and keeps
half in the copy, which the fee pool pays to the members (`KpfBiAnswerPrice.sil` 90-108). In a lie the side that
disputes thus pays its liar up to half its bond and the liars' pool the rest: on P183 2 KAS a round, 2 % of the
notional faced, which at mainnet sizes is a fifth to twice the stake a round (section 6). New, in every answer: **0.1
KAS to whoever answers** (where the bond holds 0.2 KAS or more), **the rest stays in the object**; an apply pays what
the object holds above `held` and the bond to the stater; a void pays it to `back`. What it changes beside the lie: a
false disputer pays the stater whole; the fee pool loses the half; an answerer is paid 0.1 KAS (a citation costs about
0.02 KAS: `DESIGN-COMMITTEE-LIMITS.md` 3a).

### 5.7 A lie, step by step

| When | What | Who |
|---|---|---|
| t0 | three of four members sign a false price for a grid time of market M | the liars |
| within 10 s | a side states a close at it (max delay 100 DAA) | the accomplice |
| 5 to 35 s after | the other side's loop disputes its price point (m: a loop that listens 4.9 s, `docs/LIVE-36.md`; one that polls 17 to 35 s, `docs/LIVE-27.md`) | the victim |
| about 40 s after the dispute | the members post, the false note is written, the statement answered RIGHT (m: `docs/LIVE-26.md`); it stands again holding both bonds | the accomplice |
| within the next 60 s | the victim's loop sees the note beyond its feed by more than g and freezes the statement, F = 2 KAS on P183 | the victim |
| within 2 h | the loop charges one member at the earliest false time (10 KAS) and contests it within the hour with its judge stake | the victim, or anyone |
| 13 h (25 h where the liars retake once) | the verdict | the judge |
| then | `charge decide`, `charge settle` with the slash: the record (M, t_first, t_end) | anyone |
| then | every frozen statement of M in the window voided: positions back, bonds and F back | the victims' loops |

What the accomplice was paid: 0.1 KAS a statement. What the liars lost: what the verdict slashed.

### 5.8 The judge's timing and W_max

W_max = **9,504,000 DAA (11 days)** is CJ3's 10.5 days and a margin: two sides escalating at the least from 100 KAS to
10,000 take 21 changes and 265 h (c). The tool opens a charge with all the stake it is given (decision 208), which ends
it at 13 h where the honest side holds more than 0.8 of what the liars bring, and at 25 h (upheld) where it does not:
the deadline matters only where the honest side brings its stake in pieces.

**One refuted charge a market is enough**, where slashing a lying quorum took a charge a member (J3: about 47,500 KAS
ready against eleven defences). The liars must uphold every charge to keep a record from being written; the honest side
may put all its aged stake on one. So the condition is one dispute's: **the honest opening above 0.8 of the liars'
aged judge stake**, `JudgeParams::need` read backwards (c). Undefended, 100 KAS aged a week refutes. That condition is
the judge's limit in every design (`DESIGN-COMMITTEE-STAKE.md` 5; `DESIGN-JUDGE-FROM-SEATS.md`, "What no condition
fixes"): a judge the liars outweigh upholds the lie, and no stake in proportion to the gross changes it.

What the hold gives the judge: a side that wants its positions back has its own reason to stand judge stake aged a week
(nobody else pays for it: STAKE "Decided" 5), and the verdict decides coins that still wait, where before it came 13 h
after they left.

### 5.9 What it does not hold

| | What | How large | Why left |
|---|---|---|---|
| (i) | a side that does not watch: a statement nobody disputes is applied after its period, as built | its margin, or its reserve | any lying counterparty takes it, committee or not; the watch is the side's |
| (ii) | **the band** (CJ2, D11): a note within g of the feed is never charged; a statement up to g from it is RIGHT; a closer takes g by itself (X12), the lying committee adds up to g more | up to 50 bp of the notional a close; at the mainnet point f = 0.25, 62,500 KAS a round trip of the faced notional, 0.12 times the stake (c) | the judge's claim is "within g of the feed" (5a); changing it is the committee's own paper. Shown (section 7) |
| (iii) | a judge the liars outweigh | everything faced, 11 days later, and the freezers' bonds | in every design; the end state's price carried in blocks is what changes it |
| (iv) | a right statement answered WRONG with the false note (X-10) | half its bond, once a position (decision 208) | holding a WRONG answer would hold every honest exit; bounded by the bond |
| (v) | a statement of no price answered with a false price | half its bond | the same |

## 6. The numbers with the design

| | As built | The payout limit (decided, not built) | The hold, answers as built | **The hold (chosen)** |
|---|---|---|---|---|
| A watched side of P183 | its 10 KAS | its 10 KAS (no payer) | its dispute bond, 2 KAS a round: 0.5 to the stater, 0.5 to the answerer, 1 to the pool | 0.1 KAS a round; F locked 13 to 25 h |
| A watched side of P249-1, its reserve of 100 KAS | 100 KAS | 26.9 by 13 h, 99.4 by 10.5 days, the rest later (B2) | 1 KAS a round | 0.1 KAS a round |
| Testnet: the liars' net on one reserve | up to +100, less up to 36 slashed | the same, paced | +1 to +2 a position | **less than nothing**: what is slashed |
| Mainnet point, f = 0.1 / 0.25 / 1: the take against 500,000 of stake | 1.0 / 2.5 / 10 times | reserves paced; pots whole | 0.1 to 0.2 / 0.25 to 0.5 / 1 to 2 times a round | **nothing from a watched side**; the band 0.05 / 0.12 / 0.5 times a round trip, never charged |
| With a judge the liars outweigh | everything | everything, paced | everything 11 days later | everything 11 days later, and F |

All (c) from 3.1's terms; "a round" is one false statement a position, and a position holds one statement at a time,
so one round lasts until its verdict.

## 7. What a participant is shown

`market risk` is refused on the live forms (`docs/DESIGN-RESERVE-SOUND.md`, its list of 32 commands). Rebuilt for
them, by the market's file, the committee's object and a folder (`--dir`, the live registry's), it prints before an
order is signed and on demand:

| Line | What |
|---|---|
| the quorum | the members, each stake and weight; the fewest members that make a quorum and their least stake (STAKE "Decided" 1, 5) |
| the judge | the judge block the committee names; its stake aged a week now, its largest single holder; "a lie is held only where the honest side brings more than 0.8 of what the liars bring" |
| the gross | the notional and the reserves under the committee's markets that the folder holds, each once, against the quorum's least stake |
| the band | the committee's notes of the last day against the market's feed: the most and the median distance, against g |
| the hold | "a statement disputed and answered RIGHT waits a dispute period; a frozen one waits a verdict or 11 days; a refuted charge gives every frozen statement of its market back"; whether a struck record stands |
| the exit time | the committee's, against the 2 h within which a leaving liar must be charged (decision 207) |

No script reads any of it.

## 8. Duties

| Who | What | Where |
|---|---|---|
| a side's loop (`executor run --dir`), and an Executor's for others | dispute as built; **freeze** a statement of its own position (or one it watches) that stood on a note beyond its feed by more than g, at once; **charge** the earliest such signed price of each committee and market, and each member seen signing later, with the judge stake it is given (`--judge-stake`), opening with all of it; **void** when a record stands; mark the committee and market "lie seen" and state no priced statement there until a record or W_max | the tool |
| the stater's loop | apply a statement that stands again a period after it stood; **thaw** its frozen statement at W_max | the tool |
| the members | nothing new; a member charged answers as 5a asks | |
| a judge staker | stake aged a week under the committee's judge block; nothing pays it (STAKE "Decided" 5) | `charge stake` |
| the operator, on testnet | judge stake under the live committees' block, aged a week before the live run (decision 213) | |

## 9. Attacks and limits

1. **A griefer freezes an honest statement.** It disputes it (its bond kept and paid to the stater at the apply, 5.6),
   then freezes (F, paid to the stater at the thaw). The winner waits 11 days; its time is worth 0.09 KAS on 10 KAS at
   30 % a year against a freeze of 2 (c). Each further 11 days costs another F.
2. **A liar freezes its own statement**: frozen is frozen; any record voids it.
3. **A forged record**: refused by the covenant id (the leg's committee) and the pinned template. **A real record read
   as something else** (STAKE S8): `KpfCharge.settle` names the committee by an input of its id whose signature script
   has a `slash`'s or a `clear`'s length and tag; `KpfStruck`'s entries take lengths and tags no `slash` or `clear`
   has (decision 207), and every reader of the committee's id (`KpfFeePay`, `KpfPriceWrite`, the epoch and day tables'
   readers, `KpfDayNote`, `KpfCharge`) is listed and checked before it is built.
4. **One record, many voids**: each void spends and writes the record again, one a block; ten a second, as a note is
   read in turn. A lie over a thousand positions is voided in under two minutes (c).
5. **A liar that leaves**: its exit is withdrawn 72,000 DAA (2 h) after it leaves, and a charge needs a member or an
   exit. The new committee's exit time is a day (decision 207).
6. **A partial slash**: a verdict takes `min(stake, NO)` (STAKE "Decided" 3); a member slashed in part keeps signing.
   The record is written all the same; a later false price needs its own.
7. **A judge the liars outweigh**: everything at W_max, and the freezers' bonds go to the liars' staters. Shown.
8. **The band**: 5.9 (ii).
9. **Honest statements in a record's window**: one frozen there is voided too and restated; only a frozen one, so only
   where somebody paid F and only in the span the committee lied.
10. **Throughput**: the hold adds no object a trade touches; a record is spent only by voids.
11. **The order of a void and a thaw**: a void needs a record, which comes within 25 h where the judge works; a thaw
    waits 11 days. A record that comes after a thaw finds the statement standing again, frozen again or applied.
12. **CJ13, CJ15**: on testnet one key holds three of four members, so the quorum is one party and the record is the
    only bound. Tickets respent to block attestations make a silence; the hold, the record and a charge use no ticket.
13. **The legacy forms**: not covered; nothing of them is live.

## 10. Scripts, sizes, the command line, tests, the live run

### 10.1 Scripts

| Script | | What changes | Now (m) | After (e) |
|---|---|---|---|---|
| `KpfStmtHold` | new, library | `freeze`, `void` (a leg shown, a record read), `thaw` | | about 2,400 |
| `KpfStmtApply` | changed | a change with the mark waits its period; what it holds above `held` and the bond to the stater | 1,206 | about 1,260 |
| `KpfBiApplyWithdrawBehind`, `...LegsBehind`, `...OptionBehind` | changed | the same, in `stood` and `back` | 4,324; 8,949; 3,445 | about +60 each |
| the 24 answers: `KpfBiAnswerClose` and its seven twins (2,025 to 3,311), `KpfBiAnswerPrice` and its six (1,453 to 1,938), `KpfBiAnswerRowHoldingFee` (1,775), `KpfBiAnswerRowOption` (1,978), `KpfBiAnswerWithdraw` and its five (2,000 to 2,810), `KpfStmtAnswerRow` (1,791) | changed | the RIGHT branch: 0.1 KAS to whoever answers, the rest kept (5.6) | as listed | about -40 to +10 each |
| `KpfStmtDisputePoint`, `KpfStmtVoid`, `KpfBiAnswerNoPrice`, the states | unchanged | | | |
| `KpfStruck` | new, committee family | `read`, `drop` | | about 600 |
| `KpfCommitteeDay`, `KpfCommittee` | changed (a new committee) | `slash` writes the record; two outputs of the id | 17,305; 16,796 | about +250 each |
| `KpfExit` | changed | the same | 4,639 | about +250 |

The library of 91 names, at about 9 KAS a copy as the library of 90. A new committee by a genesis; the present
ones stay as they are and their markets are not covered.

### 10.2 Transactions (e)

| | Size | As |
|---|---|---|
| a freeze | about 3.0 kB | a dispute (the change shown) |
| a void | about 4.0 kB | an answer of a row with the leg shown and the record read |
| a thaw | about 2.5 kB | an apply |
| a slash with the record | about +0.3 kB | |

### 10.3 The command line

`statement freeze --statement S.json [--back KEY]`, `statement void-struck --statement S.json --record R.json`,
`statement thaw --statement S.json`; the loop's jobs `freeze`, `void`, `thaw` and its flag `--judge-stake ST.json`;
`charge create` from the loop at the earliest false time; `market risk` for the live forms (section 7).

### 10.4 Tests to write (at the engine)

1. Three of four members sign a false price; a side of P183 and one of P249-1 dispute; answered RIGHT; frozen; a charge
   refuted; the slash writes the record; the void gives each position back with both bonds and F; the reserve pays
   nothing.
2. The row of 1.2's second line: the statement stands again with no price answered, is frozen and voided the same.
3. No record: the thaw at W_max, the apply a period later, F and the disputer's bond to the stater.
4. A statement that stands again applied before its period: refused; after it: applied.
5. A fresh statement frozen: refused.
6. A record of another committee, another market, a t0 outside its window, another template, another covenant id:
   refused.
7. `KpfCharge.settle` beside a `KpfStruck` input: refused (S8); every reader of the committee's id with a record in
   the same transaction.
8. An option leg closed at its day after t_end, voided by a record of its day.
9. The sizes of 10.1 and 10.2.

### 10.5 The live run on testnet-10

A new committee of four (the operator's keys), its exit a day; judge stake of 100 KAS or more staked a week before; a
position of 183 bytes and one of 249; three members sign a false price at one grid time; the loops dispute and freeze;
a charge, its contest, the verdict at 13 h; the slash; the voids. The thaw is run at the engine only (11 days).

### 10.6 The order

1. `market risk` for the live forms and the "lie seen" mark: the tool alone, now.
2. The library of 91 and the new committee together, with 10.4.
3. The judge stake staked; a week later, 10.5.

## 11. Decisions (200 to 214), each with its choice

| | The question | Decided |
|---|---|---|
| 200 | Is the gross a committee prices capped or counted by a script? | **No**: by time, not by size. No counter, no tickets, no allotments; STAKE "Decided" 4 closed for this threat |
| 201 | When is a statement that stands again applied? | **No sooner than its position's dispute period after it stood**, in the four applying scripts |
| 202 | Who freezes, with what, and what? | **Anyone, with F at least the statement's bond, naming a key `back`; only a change with the mark** |
| 203 | How long does a frozen statement wait without a record? | **W_max = 9,504,000 DAA (11 days)**; then anyone thaws it, F to the stater; it may be frozen again |
| 204 | What does a refuted charge leave that a script reads? | **A `KpfStruck` under the committee's id: market, t_first, t_end (the verdict's landing and an epoch)**, 1 KAS of what the slash burns, dropped by anyone after twice W_max |
| 205 | What does a record void? | **Every frozen statement of a position with a leg of that committee and market, t0 (an option leg: its day) in [t_first, t_end]**: the position back, the stater's bond to the stater, the disputer's bond and F to `back`; nothing burned, nobody paid |
| 206 | What happens to the disputer's bond at an answer RIGHT? | **0.1 KAS to whoever answers; the rest kept** and paid to the stater at the apply, or to `back` at a void (24 answers) |
| 207 | What of the committee family? | **A new committee**: the record in `slash` of `KpfCommitteeDay`, `KpfCommittee` and `KpfExit`; `KpfStruck`'s signature scripts of lengths and tags no `slash` or `clear` has; every reader of the committee's id listed and checked before building; **its exit time a day** (864,000 DAA) |
| 208 | What do the loops do? | **Freeze** a stood statement on a note beyond the feed by more than g; **charge** the earliest false price of each committee and market and each later signer, opening with all of `--judge-stake`; **void** on a record; mark "lie seen" and state no priced statement there until a record or W_max; the stater's loop applies a period after standing again and thaws at W_max |
| 209 | What is shown? | **`market risk` rebuilt for the live forms** (section 7) |
| 210 | Is the payout limit this threat's answer? | **No**; its decision (5 % and 2 % an hour) is not reopened for watch gaps |
| 211 | Is the band (CJ2) bounded here? | **No: shown.** The judge's claim stays "within g" |
| 212 | Is W_max tied to the judge's parameters? | **Yes, as a library constant over CJ3's 10.5 days**; the tool opens all-in so that verdicts come at 13 or 25 h |
| 213 | Testnet | **The operator stands judge stake under the live committees' block, aged a week before 10.5** |
| 214 | What is built? | **The library of 91 and a new committee, together**; the present committees and libraries stay as they are, uncovered |

## 12. Not known

- The stack of the 24 answers with the RIGHT branch changed (`THREAT_MODEL-WHOLE.md` NC7); every size of 10.1 and 10.2.
- Whether the slash fits a second output under its id beside its holds' arithmetic.
- Whether any judge stake stands under the live committees' block; who stands it on mainnet.
- The band's real size: no committee's notes have been compared with the feed over a day.
- Congestion within a dispute period (NC2: 9 s spare at 600 DAA) for the freeze as for a dispute.

## 13. For the reviewer: places to attack first

1. Any path by which a committee's price moves a coin without a statement standing again: day notes, the statement of
   no price, a called reserve's closes, the three withdrawal applies, `KpfResSettleBilateral`, a dismissed dispute,
   a close by both, a hand-over, an offer.
2. The record's genuineness and its readers (S8).
3. The freeze and thaw as a hold of honest exits: its price, its repetition.
4. The window [t_first, t_end]: lies before it, after it, on several markets, by members slashed in part.
5. The value an apply pays the stater above `held` and the bond.
6. Whether the hold's 60 s changes anything the silence paper, the marks or the sort rely on.
7. The judge: whether "one refuted charge a market" is had at 0.8 of the liars' stake given C6-F3 (whoever contests first
   sets what a verdict takes).
