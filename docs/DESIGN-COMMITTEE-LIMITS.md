# The committee's limits: a silence and a lie, exit by exit (on paper; 2 December 2026)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Matter C of `DESIGN-OPEN.md`. Nothing here is built or run. Each claim names the script and its lines, or the
section of a document; what could not be read is said where it stands. Statements nobody disputes, bonds and a
payout limit on what a reserve pays out are matter A (`DESIGN-STATEMENT-HARDENING.md`, written beside this one): what
this paper takes of A is listed at its end, and nothing of A is designed here.

## 0. What a committee is asked for, and when it is silent

- **Only a price point needs it.** A statement shows a trace; its rows and its end are answered by scripts that
  compute (`KpfBackedAnswerRow`, `KpfBackedAnswerWithdrawClose`; `KpfStmtAnswerRow`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`). A row's price (point 2i) is
  answered by `KpfStmtAnswerPrice` (or `KpfBiAnswerPrice`) and by nothing else: a citation (`KpfPriceCite`) of the committee's
  price note for the leg's market at the statement's own time t0 (`KpfStmtAnswerPrice.sil` 232-275). A wrong statement can be
  answered wrong at any point (187), so a statement wrong in its sums falls without the committee; one whose only
  fault is a price beyond the tolerance does not.
- **So a silence matters only where somebody disputes a price point.** A statement nobody disputes is applied
  whatever the committee does (`KpfStmtApply`): that is A's matter.
- **Silent means unanswered within a dispute period.** `KpfStmtDisputePoint.lapse` is anyone's once the disputed object is a
  period old (`KpfStmtDisputePoint.sil` 161-162). A third of the weight unsigned stops a market (`DESIGN-COMMITTEE.md` 7); a
  committee slower than the period is the same for that point. Measured: a price answered about 40 s after its
  dispute (`LIVE-26.md`: the members' signatures 4.7 s, the price note 20 s with its wait for a block, the answer 11.5 s).
  At the period of 60 s that 15.18 runs by, a committee 20 s late is silent. And a price of a time is attested
  within one or two epochs of it or never (`ARCHITECTURE-CLEARING.md` 17.8g, D4): a point whose time passed that
  is unanswerable for good, even after the committee comes back.

## 1. Under a silence, exit by exit

### 1.1 What a point nobody answers does, as built

| | the stater's bond | the disputer's | the position after | a time written | stated again |
|---|---|---|---|---|---|
| a reserve-backed position's own kinds (7 withdraw, 8 close, 9 liquidation, 12 split, 13 mark, 14, 15) and a reserve's (5 withdraw, 11 call) | **lost whole**: half to the disputer, half to the script's copy; of kinds 8 and 13 the 5 KAS `NOTE_BACK` back (`KpfStmtDisputePoint.sil` 178-200) | back | as it was (170-175) | none (14.2: "a statement that is ended writes no time") | at once, for a bond each time |
| an entry (10) | back | back | the marked position, then undone (14.3) | none | at once |
| a bilateral position (2, 3, 4 on 183 bytes) | back (`KpfStmtDisputePoint.sil` 201-212) | back | as the statement bound it: **with the stater's time written** (`KpfBiState.sil` 224-228, 256) | t0 and twice the max delay and two periods | after that time: two lives |
| the frozen thin position family (kind 1) | back (`KpfStmtDispute.sil` 135-149) | back | as it was | none | at once |

The stater's loss on kinds 5 and up is 14.1's fourth rule ("for kinds 5 and up at the claimer's cost: its prices
are the claimer's to show"). Its reasons were a withdrawal's and an entry's (reviews 38 and 45: "a market nobody prices
would else let a leg in at any price, or count a row as equity at any price": `docs/spec/scripts/KpfStmtDisputePoint.md`
91-95); the reserve-backed position's kinds 7 to 15 fall under it by their numbers. `DESIGN-BILATERAL-STEP2.md` 10 and
open row X11 say "half a bond": that is what a user loses disputing its own statement by a second key, which is
paid the other half. Against anybody else the stater loses all of it, and the disputer is paid half.

### 1.2 A reserve-backed position (a user against a reserve)

The user is paid as far as that reserve holds.

| Exit or change | Asks a price | Disputed, no citation ever | An attacker that knows the committee is silent |
|---|---|---|---|
| a withdrawal (7); a close (8); a mark (13); a split (12); tokens out or sold (14, 15) | yes: each row's price | ended; the user's bond lost, half to the disputer; the position as it was; no time; stated again at once | disputes each, and is **paid** half the user's bond a round. No exit by a statement is left that does not pay it |
| a liquidation (9), anyone's | yes | ended; the liquidator's bond lost, half to the disputer | the loser disputes every liquidation and is paid for it: never liquidated (D10, now at a profit) |
| a call (11), anyone's | yes: the caller's to show (14.6) | ended at the caller's cost | the owner disputes every call and is paid: no reserve is called |
| a call close (`KpfResCallClose`) | no: the call's prices, answered when it was applied | not a statement; it ends the position's statements that landed after the call, bonds back (header 12-22) | cannot hold it once a call stands |
| a withdrawal (5), the owner's | yes | ended; the owner's bond, a KAS at the least (`KpfStmtState.sil` 206-208), lost | anyone holds every withdrawal, for profit, to the users' good |
| a ledger note applied (`KpfResApplyLeft`, `KpfResApplyMark`, `KpfResVoidWithdrawByNote`, ...) | no: it pays what an applied statement wrote | not held | cannot |
| an option's expiry (`KpfResWriteExpiry`, `KpfBackedExpireLeg`) | the committee's price note of the expiry, or "none" | no dispute: after the fallback's time "none" is written and the leg ends at its entry; a held option's premium back, a written one's stays its user's (17.8g C: "silence of the committee the owner named pays the owner nothing") | cannot hold it past the fallback's time (the expiry, the max delay and three periods twice; two epochs at the least: 7294-7296) |
| a hand-over (`KpfBackedHandOver`) | no (header 12) | | only by keeping the position under statements: a liquidation a round, its bond lost to the user under a silence |
| an offer taken, a bid hit, a match (`KpfOfferTake`, `KpfBidHit`, `KpfBidMatch`) | no (headers 9, 6, 5) | | as a hand-over |
| an order cancelled (`KpfOfferCancel`, `KpfBidCancel`) | no | | cannot |
| a position of no leg ended (`KpfBackedCloseEmpty`) | no; its withdrawal states no row (14.2) | | cannot |
| an entry (10) | yes | ended at nobody's cost (14.3) | either signer ends any entry for fees (14.7) |
| a close by both | no such script: what two sign together is an offer, a bid or a hand-over (15.17's table) | | |

### 1.3 A bilateral position

| Exit or change | Asks a price | Disputed, no citation ever | An attacker that knows the committee is silent |
|---|---|---|---|
| a withdrawal (2), the side's own key | yes | ended; both bonds back; the position with the stater's time written; the stater states again two lives after t0 (`KpfBiState.sil` 168-179, 224-228) | anyone disputes each, for fees; the stater loses two lives a round and its fees |
| a close (4) | yes | the same | the same |
| a liquidation (3), the other side's key alone | yes | the same; the liquidator's time written | the loser disputes every liquidation for fees: never liquidated while the silence lasts (STEP2 2.4) |
| a hand-over (`KpfBiHandOver`) | no (header 13) | | not by disputes. Refused under a statement (88-91) and held to the side cooldown (111-121), so a side that stated waits two lives. Additions respend the position every half max delay (T29-8, open): **the other side holds it** for about 98 KAS of fees a day at a max delay of 100 DAA (STEP2 14) |
| a close by both (`KpfBiCloseBoth` 77-86) | no | | the other side refuses |
| an order cancelled (`KpfOrderCancel`) | no | | cannot |
| a ledger note, a mark, a withdrawal, an expiry | none exists: no ledger note of a bilateral position is applied (STEP2 2.5); no option leg | | |

### 1.4 The reader's "worse", verified

- **A reserve-backed position: true, both halves.** (i) An honest statement disputed loses its bond: its whole bond, half
  to the disputer (1.1), since the reserve-backed position's own kinds were numbered 7 to 9 and 14.1 put "kinds 5 and up"
  at the stater's cost (26 November 2026). Before it the thin position family's withdrawal lapsed with both bonds back. So
  a silence does not only hold a user: it pays whoever disputes, and a slow committee is a silence. (ii) No exit
  a user makes alone without a price: the thin position family had "no price since S" (`contracts/legacy/positions/
  KpfTExit.sil` 3-12, `KpfTExitEnd`, `KpfTExitRefute`: unrefuted by a signed price of a time at or after S within
  the exit time, the position settled at its entries), and the committee family a lease that unwound at the
  entries (`DESIGN-COMMITTEE.md` 3, "The lease"; its table in 0: "silence: exits without a price stay"). E6 left
  the fallback close out with the thin position family ("another rule: no script of its own": `ARCHITECTURE-CLEARING.md`
  15.17, line 2354; 29 November 2026). What stays asks a taker (a hand-over, the book) or comes by itself (a
  ledger note, a call close, an option's expiry).
- **A bilateral position: half true.** No exit without a price but by a second signature (the other side's or a
  newcomer's), and the other side holds the hand-over by additions (T29-8). But the bond comes back: step 2 refused
  "the stater paying on a lapse" because "it would punish an honest stater for a silent committee" (STEP2 10, U2).
  It loses time instead: one statement in two lives.
- **"No exit without a price is left" is too strong as written**: in each form the ways that ask no price stand
  and no silence holds them. Each needs somebody to take the other side, and under a silence that somebody prices
  the silence in.

## 2. Under a lie, exit by exit

The lie: a quorum signs a false price for a time T, is charged, judged and slashed. A charge does not stop a member
(`DESIGN-COMMITTEE.md` 5a: "Anyone could otherwise silence a roster for the bonds"), so the liars sign through
the dispute. Its accomplice is whoever states or answers with the false price note.

### 2.1 A reserve-backed position and its reserve

| Exit or change | What the accomplice takes, from whom | Bounded by |
|---|---|---|
| a withdrawal (7) | nothing of another's: a withdrawal moves its own coins above its withdrawal floor (15.29's table) | |
| a close (8), a mark (13), a split (12), tokens out (14) | the gain at the false price, in a ledger note the reserve pays | what the reserve holds; **A's payout limit a period** |
| a liquidation (9) of an honest position at the false price | the position's coins into the reserve; the fee to the liquidator | the position's coins; the fee once a leg |
| a call (11) at false prices, and its call closes | every position closed at the call's prices: losses into the reserve, gains as claims at one share | the positions' coins; the reserve; the payout limit on claims |
| a withdrawal (5) | out of the reserve to its owner, counted at false prices | the reserve; the payout limit, where A's covers withdrawals |
| an option's expiry | the expiry's price note at the false price: expired legs close at it, their ledger notes paid by the reserve | the payout limit |
| a ledger note applied | what the false statement wrote | the payout limit |
| a dispute answered with the false price note | a right statement answered wrong: half its stater's bond to whoever answered; a false one answered right: the disputer's bond | the bond |
| a hand-over, the book, an order cancelled, a position of no leg ended | nothing: no price is read (15.29: "no false price moves another's coins there") | |

So on the reserve-backed form a lie leaves through the reserve, and only a payout limit on what a reserve lets out bounds it
(15.29: "what a shard lets out over the time a lie lasts"). What an honest position loses to a liquidation at the false
price stays in the reserve, to be made whole from the slashed stake (15.29's third part; not built).

### 2.2 A bilateral position

| Exit or change | What the accomplice takes, from whom | Bounded by |
|---|---|---|
| a withdrawal (2) or a close (4) by the side that is the accomplice | the other side's margin (T29-9: 39.8 KAS of 40) | **the pot**: nothing beyond the other side's margin |
| a liquidation (3) by the accomplice on the honest side | the honest side ends at the false price, less the fee | the pot |
| the honest side's own statement, answered wrong | half its bond; its time written two lives on, so its exits are held through T | the bond |
| a hand-over, a close by both | nothing | |

A third party that is no side takes bonds and nothing else. "A quorum that lies takes every pair it faces"
(`DESIGN-BILATERAL.md` 13, decision 4) is of every bilateral position where the liar is a side or holds a side's key; no
payout limit bounds it, as nothing pays out of a reserve. What a bilateral position loses is its margin and its bonds.

### 2.3 How long T is

| | Time | From |
|---|---|---|
| a charge contested | within 1 h (36,000 DAA) of it | `committee.rs` 228-231 |
| a judge's round | 12 h (432,000 DAA) | `judge.rs` 122-126 |
| **the earliest verdict** | **13 h** | `DESIGN-BILATERAL.md` 10.3 |
| a slashed member | signs on until its epoch ends, its epoch's tables being copies: 5 min more at the most | `DESIGN-COMMITTEE.md` 5a (said of a forfeit) |

**Not bounded above.** Each change of the lead in a judge's dispute begins its round again, and the lead changes
when the trailing side brings 1.25 times the leader's stake (`judge.rs` 91, 107-109): from the least contest of
100 KAS to 10,000 KAS is 21 changes, ten and a half days, for whoever will stake that much. More than eight
charges made after a charge hold its slash off while unsettled (5a, "Holds"; D8). A lie within the committee's
tolerance is never charged (5a: the claim judged is "within `g` of the feed"; D11), and a statement may stand a
tolerance from a price note that is itself a tolerance off. And the judge is a vote of another stake (7).

## 3. What can be done: options, and one choice each

### 3a. Exits that ask no price and that no silence holds

| | The option | For it | Against it |
|---|---|---|---|
| a1 | nothing more | no script | under a silence a user leaves only to a taker that prices the silence in; the other side of a bilateral position holds every exit (T29-8) |
| a2 | **"no price since S"**, the frozen family's rule made again: a user (either side of a bilateral position) states it with a bond; anyone ends it by a citation of the position's committee and market for a time at or after S, half the bond to whoever ends it, half to the other party; unended for Q, the position pays each side its margin as it stands (the entries as last struck) | a hold with an end; reviewed in its first form (T1b: "nobody shows one for the account's quiet time: settled at the entries, which is what the claim is for"; live run 4, its runs 8 and 10); an option's expiry already ends this way (1.2) | whoever prefers the stale price |
| a3 | a point unanswered for N periods ends the position at its last strike | no new statement | one third party's dispute and N silent periods end anyone's position: a2 with a worse trigger |

**Against a party that prefers the stale price.** That party is whoever lost since the last strike. Under a
silence it disputes the other's statements (1.3: fees) and fallback closes; after Q it is paid as of the last strike, and
the other loses the move since: in a bilateral position at most the pot, on a reserve-backed position the reserve's (as the
option's fallback puts a silence on the owner that named the committee). Bounded by Q; by anyone who holds a later
price note (one member's signature is no price note: a quorum's is); and by how recent the strike is, which the winner keeps
recent (a withdrawal moves the entry: `KpfBiState.sil` 249; a mark on a reserve-backed position). Without a2 the same party
holds the other for as long as the silence lasts, and if the committee never comes back, for good.

**CHOSEN HERE: a2 in both forms**, Q no less than a day (the frozen exit time's default, 864,000 DAA, and the
committee family's `idleDaa`); on a reserve-backed position the user's alone (the owner has the call), on a bilateral position either
side's. A stated fallback close that is ended writes the stater's time, as a bilateral statement does (3b), so that it is
not a way to hold a liquidation: under a speaking committee it holds one for a price note and a citation (about 40 s), for half
its bond.

- *Scripts*: three a form: the fallback close (a kind of `KpfStmtState` and `KpfBiState`, which `KpfStmtDisputePoint` does not take);
  its end by a citation (`KpfPriceCite` read as `KpfStmtAnswerPrice` reads it, for any time at or after S); its settlement
  after Q (a bilateral position pays both margins, as `KpfBiCloseBoth` with its outputs fixed; a reserve-backed position: every leg
  closes at its entry, with the ledger note of a close of nothing gained, an option's premium as the expiry's "none"). Q is
  a term (the 138 form's exit time is the bilateral position's position cooldown now: STEP1 1.1). A library of 78, and of
  91 with `bilateral`.
- *What it costs an honest user*: nothing while the committee speaks; ending a false fallback close costs a price note and a
  citation (about 11 kB, some 0.02 KAS) and pays half the stater's bond.
- *What remains*: the move since the last strike goes to whoever prefers the stale price; a day's wait; on a
  reserve-backed position the reserve pays a user's stale close (an option of X12's kind: the owner prices it).

### 3b. Who loses the bond when no citation comes

| | The rule | For it | Against it |
|---|---|---|---|
| b1 | both bonds back, the statement ended, the stater's time written (a bilateral position today) | an honest stater loses fees and time only | a liar under a silence states for fees; a disputer holds for fees |
| b2 | the statement **stands** if no citation comes in a period | the honest stater leaves | a third of the weight silent makes any disputed false statement stand: a lie at a third of the weight where it asks two thirds. Refused |
| b3 | the stater pays (the reserve-backed position today) | a statement false in its price alone costs its liar even under a silence | a silence pays every disputer; a slow committee is a silence; A's larger bonds raise what an honest user loses |
| b4 | **by the kind**: the stater pays where the statement is a reserve's (5, 11: the reasons of reviews 38 and 45); b1 where it is a position's (7 to 9, 12 to 15; 2 to 4) | each rule where its reason holds | a reserve-backed loser holds its liquidation for fees under a silence, as a loser of a bilateral position does |

**CHOSEN HERE: b4.** `KpfStmtDisputePoint.lapse`'s line 182 (`kind >= 5 && kind != 10`) becomes kinds 5 and 11; the
reserve-backed position's time is written when a statement is stated (X11's rule (i), which `KpfStmtState` and the ends
must carry: a change to the 75, and to A's paper if A builds it). What it costs: under a silence a reserve-backed
user's try costs fees and two lives, not a bond. What remains: a liar on either form states under a silence for
fees, and a disputed false statement is still not applied; a call and a withdrawal still cost their stater under a
silence (a call that nobody can answer must not stand: 14's Q8); a reserve-backed loser is liquidated under a silence only
by a call close or by a2.

### 3c. A second source, for a silence only

| | The source | For it | Against it |
|---|---|---|---|
| c1 | a second committee named in the terms, answering a point the first left a period | the market goes on | a market is then as safe as the weaker against a lie wherever the first is silent; 15.26's set of committees: "not to be built" (the founder) |
| c2 | the miners' price of the end state | not a committee that can fall silent | "What a miners' source needs is not established" (`DESIGN-COMMITTEE.md` 8a's note, 1025-1059: a proof over a chain block's payload looks computable, about twelve hours back; nothing run) |
| c3 | a price both sides signed: the position's own last strike | asks nobody | stale; it serves only as a2's settlement |

**CHOSEN HERE: c3, through a2; no second committee.** A mark by both signatures of a bilateral position (none is
built) would keep the strike fresh with no committee: for D's paper. **The rule where two sources meet**: a
citation of the committee for a time at or after S, shown before Q, always ends a fallback close; the last strike is paid
only where none was shown; what was paid is not undone (D9). The miners' price, once established, becomes a
second ender and answerer: only the scripts that read a citation change (`KpfStmtAnswerPrice`, `KpfBiAnswerPrice`,
`KpfResAnswerPrice`, `KpfResWriteExpiry`, a2's ender), as `DESIGN-COMMITTEE.md` 1027-1030 said of the first form.

### 3d. Bounding a lie's take a period, and its time

| | The option | For it | Against it |
|---|---|---|---|
| d1 | A's payout limit on what a reserve pays out a period, sized to the quorum's stake (4.3) | bounds a lie's take, a period at a time, with nothing a user touches | nothing for bilateral positions; it bounds only where its period is hours (4.3) |
| d2 | a charge **suspends** the member, bonded: a false charge loses its bond to the member | a lie lasts until it is charged | it buys a silence: with fifteen members of one weight, five charged leave ten (66.7 %, under 67 %), 50 KAS of bonds for a silence of at least 13 hours, and a silence holds every exit that asks a price (part 1). A bond lost after 13 hours is no price for that |
| d3 | a shorter round where two independent citations contradict | a verdict sooner | two price notes that differ say that somebody lies, not who; a shorter round is less time for an honest member to answer (5a: aged judge stake of 1.25 times the contest, 125 KAS); it needs c1 |

**CHOSEN HERE: d1 alone; 5a stands** (no suspension). What remains: T is unbounded above (2.3), and a lie longer
than the stake was sized for takes the payout limit a period more, without end; bilateral positions are bounded by the
pot and nothing else.

### 3e. What users can do themselves

- **The committee.** A reserve's id hashes its committee (`KpfStmtAnswerPrice.sil` 250-257); a bilateral position's leg
  names its committee and market (258-261). Two users choose a market whose committee both trust. A committee of
  three equal members is no help: at 67 % every member must sign (two are 66.67 %), so either party alone is a silence.
- **The dispute period**: no shorter than a citation and a watch's round (60 s against 40 s and 17 to 35 s:
  15.18). Longer is safer from a slow committee and makes every exit slower (two lives a statement).
- **The tolerance**: 25 basis points hold two readers of a feed reading (12.2); a wider one lets a lie within it go further
  uncharged (D11).
- **Strike often** (a withdrawal; a mark): with a2, the stale price is the last strike.

**CHOSEN HERE: the tool's.** Before an order or a position is signed it prints the committee's stake against the
gross under it (15.27), its quorum, its spread, and part 5's three sentences; it refuses, unless forced, a dispute
period below the committee's answer and a round. No script; the least the scripts hold is A's.

## 4. The numbers

### 4.1 The terms and the measures

| | Value | From |
|---|---|---|
| a judge's round; a charge's hour; its bond | 432,000 DAA (12 h); 36,000 (1 h); 10 KAS | `judge.rs` 124-125; `committee.rs` 230-231 |
| an epoch; a member's unbonding; the quorum; the spread | 3,000 DAA (5 min); 72,000 (2 h); 67 %; 10 bp | `committee.rs` 428-429 |
| the dispute period; the max delay; the tolerance | 600 DAA (60 s); 100 (10 s); 50 bp | 15.18 |
| a statement's life; two | 130 s; 260 s | 14.1; 15.18's last table |
| the bond: rate; least | 10 % (1.2 KAS on margins of 6: `LIVE-34.md`); 0.2 KAS | `KpfStmtState.sil` 202-210; `KpfBiState.sil` 209-222 |
| an operation landed; a citation answered; a watch's round | 3 to 5 s; about 40 s after its dispute; 17 to 35 s | `DESIGN-OPEN.md`; `LIVE-26.md`; `LIVE-27.md` |
| a statement's fee; the copy's | about 0.007 KAS for 3.5 kB (`LIVE-34.md`); 0.002 KAS an operation | `ORACLE_FEE` |

### 4.2 Held under a silence

Each priced exit is held as long as the silence lasts and somebody disputes; the table is one round of it. "At the
least" is a bond of 0.2 KAS; "at 10 %" a bond of 10 KAS (10 % of a margin of 100 KAS).

| Exit | A round | The honest side, a round | The attacker, a round |
|---|---|---|---|
| reserve-backed: a withdrawal, a close, a mark, a liquidation (today) | about 75 s (a period and three landings) | 0.21 KAS at the least; 10.01 at 10 % | **gains** 0.08 KAS; 4.98 (half the bond less two transactions) |
| reserve-backed, with b4 | 260 s | about 0.01 KAS and two lives | about 0.02 KAS (0.28 an hour, 6.6 a day) |
| bilateral position (today) | 260 s | about 0.01 KAS and two lives | about 0.02 KAS (0.28 an hour, 6.6 a day) |
| bilateral position, a hand-over, against the other side | half a max delay, without end | | about 98 KAS of fees a day (T29-8) |
| reserve-backed, a hand-over, against a stranger | about 75 s | | a liquidation's bond a round, lost (half to the user): 9.6 KAS an hour at the least, 480 at 10 % |
| an option's expiry | the fallback's time: 380 s at these terms, two epochs (10 min) at the least | | cannot |
| with a2, any position | Q, a day | a bond, back where nobody ends the fallback close | ends it only with a price note it cannot have |

The bond's size changes nothing on a bilateral position (it comes back); on a reserve-backed position today it is what the
honest side pays and half of it what the attacker earns, each round.

### 4.3 A lie of thirteen hours against a reserve of 1,000 KAS

A payout limit of 5 % a period is taken as 50 KAS a period. Thirteen hours touch at most `ceil(13 h / P) + 1` periods.

| Payout limit | Periods touched | A lie of 13 hours takes |
|---|---|---|
| none | | all it holds: 1,000 KAS, and what honest positions liquidated at the false price paid into it |
| 5 % a dispute period (60 s) | 781 | 1,000 KAS: all |
| 5 % an epoch (5 min) | 157 | 1,000 KAS: all |
| 5 % an hour | 14 | 700 KAS |
| **5 % a period of 4 h 20 min** | **4** | **200 KAS** |
| 5 % a day | 2 | 100 KAS |

**What size makes 15.29's stake enough.** A quorum's stake S, as a share of the gross under it, covers a lie of T
where `a x (ceil(T / P) + 1) <= S`. With 15.29's corrected S of a fifth and T of 13 hours: 5 % a period of at least
4 h 20 min; 10 % a period of at least 13 hours; 1.4 % an hour. 15.29 measured an honest reserve paying up to 15.7 %
of its gross in the worst thirteen hours of its path: 5 % in 4 h 20 min lets 15 % through, so an honest payment
would rarely wait (an estimate, not modelled). A payout limit whose period is seconds or minutes bounds nothing in
13 hours. A bilateral position of 20 KAS a side loses at most its 20 KAS and the bonds of its statements answered
wrong (4 KAS each at 10 %), whatever T is.

## 5. What stays true whatever is done

A committee that you choose can, if two thirds of its weight sign a false price, take what your position can lose
(all your margin against a counterparty, and from a reserve what it lets out for as long as the lie lasts, which is
thirteen hours at the least and has no upper limit), and its stake bounds what lying costs it, not what you lose.
If a third of its weight stops signing, nothing that needs a price happens: no gain is taken, nobody is liquidated,
and every exit you make by a statement waits as long as the silence and somebody's disputes last, so only the
ways that ask no price stay (a close or hand-over that someone else signs, the book, and a fallback close
that pays you at your position's last struck price after a day, if it is built). Choose a committee whose stake is
large against what it prices, a dispute period longer than it takes that committee to answer, and keep your
position struck often.

## Open for the reviewer

1. Is the stater's whole bond lost on an unanswered point of kinds 7 to 9 and 12 to 15 (`KpfStmtDisputePoint.sil` 182) what
   14.1 meant, or did "kinds 5 and up" take them in by their numbers? STEP2 10 and X11 say "half a bond".
2. 15.26 (lines 3590-3592) says a point no price note answers lapses with both bonds back: true of kinds 2 to 4 and 10
   alone. To be corrected there?
3. With b4, a reserve-backed loser holds its liquidation under a silence for fees. Is a call close, which goes over, enough
   for a reserve's holder, or must a2 end a loser's position too?
4. a2's Q: a day, a term with a least the scripts hold (as A's least dispute period), or two epochs as the day's
   fallback?
5. a2 on a reserve-backed position: is a user's stale close after a day worth more to it than X12's choice of time and
   price, and is it the owner's to price?
6. A fallback close ended by a citation holds a liquidation about 40 s for half a bond: acceptable beside X11?
7. Is 5 % in 4 h 20 min (or 15.29's bucket) compatible with honest flow? 15.29's honest numbers are of 40 calm
   hours and one path.
8. Is 2.3's "21 changes of lead, ten and a half days" the right way to say that T has no upper bound?
9. A lie within the tolerance and a statement's (D11: up to about twice the tolerance from the feed) is never
   charged: does A's payout limit have to count it, or only 15.29's?
10. Under a silence the hand-over is a bilateral position's last exit, and T29-8 lets the other side hold it: should
    D's two-step hand-over come before anyone meets a counterparty it does not control?

## Assumed of DESIGN-STATEMENT-HARDENING

- **A payout limit a period** on what a reserve pays out by ledger notes (a close, a mark, a liquidation's and an expiry's notes, a
  claim under a call), held in the reserve's state and checked by each script that pays out of a reserve (15.29's
  "two numbers in a shard's state and a line in each of the twelve scripts"); what is not paid waits as an IOU.
  Assumed to cover a withdrawal as well; if it does not, 2.1's withdrawal is bounded by the reserve alone. Part 4 takes
  5 % of 1,000 KAS, 50 KAS, a period of A's choosing.
- **A reserve-backed position's time written when a statement is stated** (X11's rule (i)). b4 rests on it; if A does not
  carry it, b4 must.
- **A least dispute period the scripts hold** (X13). This paper asks that it be no less than a citation's answer
  and a watch's round, about 60 s on the testnet.
- **A bond no less than a share of what a statement's ledger notes ask** (X13's first remedy). Under today's lapse rule
  that larger bond is what an honest reserve-backed user loses to a disputer under a silence; b4 removes the loss.
- **A close and a mark stated by the position's user alone** (X13); a2's fallback close on a reserve-backed position is the user's
  too.
- **The watch** (matter B): under a silence a watcher that disputes in time helps nobody; nothing of B is assumed
  here but that it exists.
- **Nothing of A changes the bilateral position's lapse** (both bonds back, the stater's time written).

## The review of this paper, and what it changes (2 December 2026; one reviewer, on paper; K1 to K10)

**Where this section and the sections above differ, this section holds.** Verdict: the factual core stands,
and what is built is worse than the paper said (K1, K2); the recommendations do not go into the whole design
as written: b4 as written opens a hold by strangers for almost nothing (K3), a2 leaves a shard's owner with
nothing under a silence and lets a third of the weight move value unchargeably (K6), and the numbers of d2 and
of the allowance conflict with `DESIGN-COMMITTEE.md` 5a and with `DESIGN-STATEMENT-HARDENING.md` (K4, K5).
With K3 to K7 changed they can go in. Part 4's numbers were recomputed and are right.

| | | What is wrong | Corrected |
|---|---|---|---|
| **K1** | **high, OF WHAT IS BUILT** (`ARCHITECTURE-CLEARING.md` open row X14) | On a covered account a RIGHT statement whose price point is disputed and not answered in time loses its whole bond: half to the disputer, half kept in the copy, swept to the fee pool and paid to the committee's members by weight (`KpfTPoint` 178-200; `KpfTSweep`; `KpfTPay`). The stater cannot rescue its own price point: only a citation of the statement's exact `t0` answers it. A round of about 75 s at the least bond: the user loses 0.21 KAS, the disputer gains 0.08, the pool 0.10; at a bond of 10 KAS: 10.01, 4.98 and 5. The loser of a step does it to its stepper, an owner to every leaving that gains. **It is the default state, not an outage**: the loop does not answer disputes ("by hand still: `stated-answer`", 15.17) | b4 for the user's own kinds (K3), and the copy's half on a lapse goes to the other party or is burned, never to the pool |
| **K2** | **high, OF WHAT IS BUILT** | A citation must be of the statement's own `t0`, so five seats of fifteen refuse chosen times: the silence is aimed, not an outage. Refusing to sign cannot be charged (5a judges a signed price alone), and it pays them twice: through an accomplice that disputes, and through the pool | as K1 |
| **K3** | high, of the paper | b4 gave kinds 9 and 15 both bonds back, and the hardening paper writes no time for those kinds: under a silence a stranger states a false step every 75 s for about 0.009 KAS; the user disputes each (about 23 KAS a day) or the step is applied (X13), and `KpfTPass` refuses the account meanwhile. Today the same costs the stranger 9.6 KAS an hour | b4 for kinds 7, 8, 12, 13 and 14 only; kinds 9 and 15 stay at the stater's cost as 5 and 11, or a lapsed step writes a step's time of the account |
| K4 | medium | The two papers conflict: the hardening paper's watcher is paid "T/20 when a lie lapses" and its p is "disputed in time", where under b4 a watcher is paid only where a citation comes in time; it lists `KpfTPoint` as not changed, and b4 changes it; its allowance (10 % at once and 2 % an hour) lets 36 % out in 13 hours, above this paper's 20 %; it leaves draws out of the allowance, this paper assumes them in | one model of the two papers together, before either is built |
| K5 | medium | d2's numbers: a charge nobody contests within an hour ends; thirteen hours ask a stake of NO of 100 KAS or more, seven days old, for each of five charges, lost to 125 of YES: about 550 KAS at risk, and 50 KAS buy an hour at the most | refusing a suspension still stands |
| K6 | medium | "The owner has the call" fails under a silence (a call is kind 11 and lapses at the caller's cost): a user that never claims locks the shard's reserve. And a2 turns a silence of Q by a THIRD of the weight, which nobody can charge, into a transfer to whoever lost since the last strike (a lie asks 67 % and is slashed) | the owner may claim a2 on its own accounts; part 5 says the transfer as a limit |
| K7 | medium | a2 is refuted by a citation, and members sign for disputes alone: in a quiet market a claim succeeds under a working committee | members sign for a2's refutations too; a claim that lands before its own S is ended (the first form's rule) |
| K8 | medium | "A take takes nothing of another's" is wrong: `KpfTCEnd` 317-320 counts the requirement and the losses at the STATED prices, so a false price lets a user take out the margin that covers its losses; a later step pays the shard "as far as they go", and that loss leaves by no payer, so no allowance bounds it (15.29's table repeats the error) | said in the table of lies; to the hardening paper |
| K9, K10 | low | Two notes of one tick more than twice the spread apart name the overlapping seats and `KpfCommittee.forfeit` removes them with no judge: a bonded suspension on equivocation adds nothing. 15.26 to be corrected; the library would be 79 with the hardening paper's twin; "15 % through" is below 15.29's 15.7 % | |

**The ten questions, as the reviewer answered them**: 1 a defect (the covered kinds came in by their numbers;
the reasons given were of a draw and an entry); 2 yes; 3 no: under a silence nothing can be called, so the
owner is given a2; 4 a term with a floor the scripts hold, a day or more; 5 it is worth more to a user the more
it lost since the last mark: the owner prices it by how often it marks; 6 acceptable (about 40 s in every 260);
7 not shown; 8 "bounded by log to the base 1.25 of the stake over 100 KAS, rounds of twelve hours"; 9 the
allowance bounds it as any outflow; the stake never pays for it; 10 yes.

