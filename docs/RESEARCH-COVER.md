# Research: a cover bought of a reserve, for a bilateral position (on paper and in a model; 2 December 2026)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: research. A model, `crates/kpf-protocol/tests/research_cover2.rs` (fifteen tests, standard library only;
compiled and run alone with `rustc --test -O`: all pass), and a replay of the feed's log (`run/feedlog/oracle.jsonl`:
17,845 readings, 50.9 hours, XAG/KAS; a script of the author's, not in the repository). No script, no command.
Read by no reviewer. Decision 5 of `DESIGN-BILATERAL.md` 13 ("no cover for now") stands until the founder says
otherwise; this paper is what that decision would rest on.

## 1. The question

The founder's words (`DESIGN-BILATERAL.md`, head): "What a winner is not paid: a guarantee bought of a shard
looked clean. For 100 %, so many percent." In a bilateral position what a side is due is held within the pot,
`due = clamp(margin + gain, 0, pot)` (4): a price that passes the loser's margin between two visits leaves the
winner short. A cover is a reserve's promise to pay that rest. Asked: can it be sound and worth having, in what
form; or is it not worth it.

## 2. What the reviews found

- **B1, B2 (critical; 8)**: a cover was paid on numbers the two holders choose: "their entry, their margins,
  their committee and periods, the moment a cover is taken, a loser nobody steps". No file holds the review's
  text; this paper reads B1's four cases as the first four of that list and B2 as the fifth.
- **B3**: the requirement on covers is on both ways together, not the larger. **B12**: a cover spent into its
  account, or covering two. **B13**: a cover is what the research of 25 November called a reserve an account,
  which saves nothing against asking the other side for that margin.
- **9.5** (stood in the second review, unmodelled): taken by a statement at a committee price showing both sides
  at their maintenance; naming its committee and terms; paying the loss beyond a deductible counted from the
  price it was taken at, less the band; the requirement on the sum of both ways; the seller may state the end of
  an account whose loser stands below nothing.
- **10.2, D5 to D7**: a step may hand the loser's side on (one futures leg); "a cover fits best where it pays
  whoever steps"; whoever steps gains the fee and the band, brings the rate of the worth, and is left short by a
  cover that pays less a band and a deductible. **D8**: no hold of a payment outlasts a judge's dispute.
  **D13**: the first model's numbers are its jump law's; a step waits its lateness and its dispute period.
- **`RESEARCH-UNIFIED-MARGIN.md` 8a**, exactly: "a covered amount reserved in a shard for one account is
  capital exactly as a margin of that amount in the account is"; the saving of section 8 came from re-marks, and
  a clearing party's real saving is netting across its own accounts, long with some and short with others. Its
  assumptions: an amount reserved account by account, against a clearing party posting the same as an ask.
- **`DESIGN-BILATERAL-STEP1.md` 10, S2**: an order or an account of 183 bytes can stand under a registry with no
  placement behind it (`KpfTChangeSettle` writes any state a statement nobody disputed says). S3 plans a
  registry of their own.
- **`GOAL.md`**: "one bond behind many accounts, touched only at its default"; not goals: an insurance fund
  shared by everyone, one pool that every trade touches.

## 3. The six topics

### 3.1 B13, the economics

**What keeps a reserve able to pay.** A cover pays at most its cap, and once. A jump moves every market quoted in
KAS the same way at once (`ARCHITECTURE-CLEARING.md` 15.23, last table), and a season may have one each way
(B3). So no sum below the caps alive is safe, and holding the caps is: the requirement is **every cap of a cover
alive, in coins**. In the model (`what_the_reserve_must_hold`: three markets, per market twenty covers of longs,
twenty of shorts and twenty of positions, 100 KAS each capped at 4 KAS; terms for a hundred times; 2,000 seasons
of 30 days; a cover spent at its first payment):

| the reserve holds (of 720 KAS of caps) | L1: seasons a winner unpaid | L2 | L3 | owed a season, L1 / L2 / L3 |
|---|---|---|---|---|
| every cap, 720 | 0 | 0 | 0 | 76 / 135 / 102 KAS |
| the larger way (4(c)'s first writing), 480 | 3 | 26 | 6 | |
| what a jump of 3 % takes from a loser at its stop, 360 | 23 | 98 | 25 | |

(L1, L2, L3: section 3.5. The winners were short 183, 278 and 242 KAS a season before any cover: the band and
the cap are theirs.)

**One saving, by construction.** A position ends once. One cover **of the position**, paying whichever side wins,
is paid at most once (`b12_once_and_one_position`: 2,000 positions, twenty end prices each) and is counted once.
That is the only place a cover holds less than the protection it gives; it is not pooling, which a jump that
comes in every market at once does not allow.

**The coins.** A bilateral position has one maintenance rate, its template's (`DESIGN-BILATERAL-STEP1.md` 1.4); an
ask is a counter margin a withdrawal's floor reads (1.1), and a side is liquidated at the maintenance less the tolerance whatever
it asked (3.2). So "asking the other side for c more" protects nothing after a walk to its stop; protection that
holds at the stop is a shallower stop, both sides at once. Both sides protected, at a hundred times
(`b13_the_coins_and_the_condition`; coins of the worth; the premium of one side a week, fair, under L1):

| paid to a jump of | cap | a shallower stop | two side covers | one position cover | premium | carry of the cap at 10 % a year, a week |
|---|---|---|---|---|---|---|
| 2 % | 1 % | 4.0 % (50 times) | 4.0 % | 3.0 % (100 times kept) | 0.117 % | 0.002 % |
| 5 % | 4 % | 10.0 % (20 times) | 10.0 % | 6.0 % | 0.158 % | 0.008 % |
| 10 % | 9 % | 20.0 % (10 times) | 20.0 % | 11.0 % | 0.164 % | 0.017 % |

At 18 times a jump of 5 % is already held by the stop and the band; to 10 % (cap 4.5 %) a shallower stop asks
20 % and a position cover 15.5 %, at a premium of 0.005 % a week against a carry of 0.009 %.

**Who pays what.** Under a cover the two sides pay the premium and are paid what the reserve pays: their net cost is
what the seller keeps, its carry of the reserve and its load. Under a shallower stop the loser's extra margin
pays the winner, a transfer between the two: their cost is the carry of the extra margins and the leverage they
give up. The premium's actuarial part cancels out; carry is against carry. **Time** counts: a cap is held until
it lapses or pays. A line at a hundred times is liquidated 43 times a day on the log (one re-struck at each liquidation:
the replay), so a position lives about half an hour; a cover that lapses with its position and is held a season
of 30 days carries 360 times what the position would. A cover must be freed at its position's end (3.3, R5).
**Who bears the rest**: beyond the cap and the band, the winner, as the bound said (4(b)). With every cap held,
a lie or a jump that pays other covers takes nothing of this one's cap: it can only make it wait (the bucket).

**B13 in one line.** Holding every cap alive is the only requirement that keeps a reserve able to pay; so held, a
cover locks, per side protected, what the other side holding the same at its stop would, and one cover of the
position half of what a shallower stop of both asks; it is cheaper for the two together only where
`r_s * R * T_R + k < r_u * E * T_a` (R the reserve held for `T_R`, E the margin the same protection asks of them
for `T_a`, k the seller's load), so at equal costs of capital **never per side protected**, and for a position
cover by one cap's carry at most: at a hundred times about 5 % of its premium (0.008 % against 0.158 % of the
worth a week, cap 4 %, L1). (Where one side alone wants it, the position's one maintenance rate makes a shallower
stop protect both at 2c, so a side cover is half of that too, for a protection the other side did not ask.)

### 3.2 B1 and B2: a rule that pays of the price's move

**The rule** (9.5's corrections, made exact):

- **R1, names.** The seller writes in each cover: its committee and market; the least maintenance rate, the most
  tolerance, max delay and dispute period of the positions it may be taken onto; the most units; its kind (a side's
  way, or the position); a cap in KAS; a deductible; its season's end.
- **R2, taken** by a statement on the position at a price `P0` within the tolerance of the committee's, at which
  both sides stand at their maintenance; the position's one place for a cover must be empty. It writes in the
  cover the position's keys and fixed part, `P0`, the units and what each side held at `P0`. Live from its
  application (a max delay and a dispute period).
- **R3, paid** at an end stated at a price where the loser is below nothing: the smaller of what the winner is
  short and the units times the move from `P0` its way less what the loser held at `P0`; less the band (two
  tolerances of the worth at `P0`) and the deductible; up to the cap; to a key the cover wrote; then spent.
  So it pays at most `min(cap, n_max (|P - P0| - (mmr_least + 2 tol + d) P0))`: **of its seller's fields and two
  committee prices, and of nothing the two choose** but the moment, which the liquidation and R4 bound.
- **R4.** Anyone liquidates a loser below its maintenance (13, step 2: a liquidation stated over a statement of the side
  liquidated, 12.1); the seller may state the end of a position whose loser stands below nothing.
- **R5.** A cover follows a hand-over that carries it (its keys written again), is freed by an end that carries
  it, and lapses at its season's end otherwise.

| Case | What refuses it | In the model |
|---|---|---|
| B1, their entry | an entry far off leaves a side below its maintenance at `P0`: not taken; where margins absorb it, the cover counts from `P0` | `b1_the_entry`: two positions of the same holdings at `P0`, entries 8 and 10, paid alike at 200 prices |
| B1, their margins | below maintenance at `P0`: not taken; above, or a loser's margin taken down after: no more than the bound | `b1_the_margins`: 8,733 refused, 11,267 taken, 10,104 paid, none above |
| B1, committee and terms | R1: another committee, market, a lower maintenance, a wider tolerance, a longer max delay or dispute period, more units | `b1_the_committee_and_terms`: each of seven refused |
| B1, the moment | from `P0`, so a move before it pays nothing; `P0` off the committee's refused; nothing before it is live | `b1_the_moment` |
| B2, a loser nobody liquidates | **not the rule**: a liquidation, anyone's for the fee (R4), or the seller's end | `b2_...`: a day's walk at a hundred times, 300 paths: liquidated, 0 paid; ended at the first visit below nothing, 0; left alone, 9.3 KAS a path of 1,000 of worth, on 179 paths |
| S2, a forged position | the payee must be a key the cover wrote; it is paid once and within the bound | `s2_a_forged_position`: 8,858 refused by keys; 5,616 paid within the bound, once |

**Attacks on the rule.**
- *A false price nobody disputes*: at a taking (a stale `P0`) a cover pays at once; at an end, up to its cap.
  The seller watches the takings and ends of its covers, as any statement asks a watcher (10.3, first row).
- *A lying or silent quorum*: a cover pays up to its cap at a lie; the bucket of 15.29 (3 % at once, 0.15 % an
  epoch) let a lie take 26 % of the caps in thirteen hours and all of them in 54 (`a_lying_quorum_and_the_bucket`).
  A silence holds an honest payment off as long as it is kept (D8), and holds the seller's liquidations off, so a walk
  is paid (the B2 row). Not closed: decision 4 of 13 says it as it is.
- *Two positions of the same two users, one each way*: at a jump either way both covers pay (at 9,022 of 10,000
  end prices), each within its bound, the two together exactly their bounds. Two keys of one user are not seen
  (`DESIGN-BILATERAL-STEP1.md` 8, hazard 5), so **a seller prices every cover as the capped option its bound is**,
  with a loser at the least maintenance named; a flat pair then buys two options at their price.
- *A position handed on*: carried, the newcomer is paid; not carried, nobody (the leaver is no side).
- *The seller refusing to act*: a payment needs no signature of its; its only act is a dispute, which costs its
  bond when wrong (14.1). A reserve kept busy by its owner (F103, 15.9) is held off by a time written at each of
  the owner's acts, as a withdrawal writes one (14.5). A seller that does not liquidate pays the walk.
- *The band*: at stated prices at the tolerance's edge a cover pays no more than the winner is short at the
  committee's price (`the_band_is_what_statements_may_be_off`, 20,000 cases).

### 3.3 The form on chain

**Objects.** *A reserve of covers*: its owner's key; two sums of the caps of covers alive (this season, the next);
what it owes by claims; a bucket (level and time: 15.29); a time before which its owner acts on it again (14.5).
No rows and no legs, so no price is ever read. *A cover*: an output under the reserve of covers' own id, written
only by its owner (no statement spends that reserve, so S2 forges none); its serial is the hash of the writing's
input outpoint and its place (scripts read an input's outpoint: `KpfBackedDepositToken` line 159; 15.22 (c)); the fields
of R1, a holder key, and after R2 the fields it writes. *A bilateral position with a cover's place*: a length of its
own, as B17 asks (the layout of 183 has no free place: `DESIGN-BILATERAL-STEP1.md` 1.1).

| Transaction | Inputs | Outputs | Signs |
|---|---|---|---|
| write | the reserve | the reserve (a season's sum plus the caps; it holds every sum and claim); the covers | the owner |
| sell | a free cover | the cover with a new holder; the premium to the seller | the holder (an offer, as `KpfOfferPlace`) |
| take (R2) | the position under a statement of the taking, applied; the free cover | the position with the serial; the cover with keys, `P0`, units, holdings | the holder; nobody else (the statement was disputable) |
| hand-over, end (R5) | the position; the cover beside | the position; the cover with new keys, or free to its holder | as the hand-over or the end |
| pay (R3) | the position under a statement of its end, applied; the cover; the reserve | the pot to the sides; the payment to the winner (what the bucket lets out; the rest a claim); the reserve | nobody |
| write back | a free cover the owner holds; the reserve | the reserve, a sum less the cap | the owner |
| season | the reserve, after the season's end and a statement's life (14.1) | the reserve, that sum dropped | anyone |

**Not paid twice nor on two positions (B12)**: one output a cover, attached only when free; one place a position;
spent at its payment; paid only to the keys it wrote, so a forged copy pays one of the same two, once.
**The requirement**: coins at least the caps of covers written and not paid, written back or lapsed, and the
claims; held at every write and withdraw (`the_requirement_holds_whatever_the_owner_does`: 200 reserves, 400 random
acts each); a taking changes nothing of it; a payment lowers both sides of it. **The bucket** bounds the flow of
a lie (3.2) and makes honest winners wait at a true jump, since every cover of a way pays at once: with 15.29's
numbers a jump paying half the caps pays the last winner after 314 epochs, 26 hours.

### 3.4 Paying whoever steps, or the winner at the end

What is missing past nothing is the same X either way. Paying **whoever liquidates** (10.2) asks more: the fee (the
loser past nothing has none: 0.25 % of the worth at terms for a hundred times, 15.23), the band (D6, D7), the rate
of the worth free at the jump (1 %), when liquidators' capital is shortest; and the liquidator carries the side its
dispute period. What that wait costs (the replay; a side at 1 % liquidated once it lost 0.5 %, the liquidation's price the
dispute period's last; of the worth):

| the wait | a liquidation that leaves the winner short | short a liquidation, at the mean | most | a line's 43 liquidations a day |
|---|---|---|---|---|
| 20 s (a visit and a max delay: a liquidation that ends the line at its stated price) | 0.77 % | 0.0003 % | 0.10 % | 0.013 % a day |
| 70 s (a max delay and a dispute period of 60 s: a liquidation that hands on) | 2.5 % | 0.006 % | 0.59 % | 0.25 % a day |
| 140 s | 5.7 % | 0.012 % | 0.58 % | 0.52 % a day |

At 70 s, 103 of the 118 short liquidations are of one fall (29 November 13:22 UTC, 1.04 % in 70 s, 1.43 % in ten
minutes): four moments in 51 hours. At the runs' terms nothing. The band (0.5 %) absorbs all of it at 20 s and
all but 0.09 % at 70 s. The pay-the-liquidator cover is also refreshed at each liquidation (`P0` and holdings written
again), and a second jump finds it spent with a fresh 1 % on the other side. What it buys is the winner's line
going on: a re-entry, which costs a maker a minute late about 25 basis points (15.23). **Paying the winner at
the end is sounder and cheaper** (one transaction, no liquidator's capital, no second exposure), by about the fee
and the band a payment; what the liquidator would need is the fee and the band paid by the cover, the rate free,
and the cover rewritten at its liquidation. The liquidation that hands on stands without a cover (10.2).

### 3.5 The price

A jump law: jumps of `j0` and more come `lambda` a day in a market, half each way, `P(J > x) = (j0/x)^alpha`. A
cover of one side, a loser holding `h` at the jump (uniform between its stop `l` and its margin `m`: the first
model's assumption), band `b`, deductible `d`, cap `c`, all of the worth:

`premium a week = 7 (lambda / 2) E_h[ integral from k to k + c of min(1, (j0 / x)^alpha) dx ]`, `k = h + b + d`;
for `k >= j0` and whole, `j0^alpha k^(1 - alpha) / (alpha - 1)`. A cover of the position is twice it. The seller's
carry `r c / 52` and load come on top; the formula agrees with two million draws to 0.3 %.

| a side, a week, of the worth | cap 1 % | 2 % | 5 % | whole | whole and the band |
|---|---|---|---|---|---|
| 100 times; L1: a jump of 1 % or more a week, thinning as the cube | 0.117 % | 0.143 % | 0.160 % | 0.167 % | 0.375 % |
| 100 times; L2: one a week, as the square | 0.182 % | 0.251 % | 0.325 % | 0.406 % | 0.625 % |
| 100 times; L3: one a day, as the cube | 0.817 % | 1.000 % | 1.122 % | 1.167 % | 2.625 % |
| 18 times; L1 | 0.002 % | 0.003 % | 0.005 % | 0.007 % | 0.010 % |
| 18 times; L2 | 0.012 % | 0.021 % | 0.038 % | 0.084 % | 0.100 % |
| 18 times; L3 | 0.013 % | 0.022 % | 0.035 % | 0.049 % | 0.071 % |

- **At a hundred times the band is most of the loss**: a jump its way leaves the winner short 0.75 % of the worth
  at the mean under L1, of which a cover less the band pays 0.33 %. "For 100 %" is had only where the seller
  pays the band too (the last column), bearing what statements may be off by.
- The feed's log has no jump of these sizes (its largest move over 70 s is 1.04 %, over 300 s 1.43 %): the law
  is the seller's to choose, and L1 to L3 differ by seven. A deductible of 1 % cuts L1's whole cover to 0.050 %.
- The wait is in 3.4: at a hundred times on this log, at 20 s about half of L1's whole cover a day, at 70 s ten
  times it; the band takes nearly all of it, so a cover less the band pays almost none.

### 3.6 Against the alternatives

| A user at a hundred times wanting a jump of 5 % paid | coins of the worth (both sides) | leverage | cost | short at a jump | exists |
|---|---|---|---|---|---|
| the bound said (4(b)) | 2 % | 100 | nothing | all past the loser's margin (4(a): every jump over 1 %) | yes (step 1) |
| a shallower stop (terms) | 10 % | 20 | carry of 8 % | nothing to 5 % | yes (terms) |
| a reserve as the counterparty (a reserve-backed position) | 1 % and the reserve's 1 % of its net (15.23) | 100 | a holding fee (15.19), the spread | the reserve's holder first; users on 13 paths of 1,000 at a jump of 5 % (15.23) | yes, built |
| a cover of the position | 6 % | 100 | 0.32 % a week (L1, two sides), and the band | the band, beyond the cap | no |

A cover is the best of the four only for **two users who both want to keep a hundred times and be paid to a
jump of some percent, against each other**, where a seller's capital is cheaper than theirs. For one user alone
the reserve-backed position serves better: it is built, asks less, and pays first out of the reserve, as far as that reserve holds.

## 4. A reserve on call

Every service a bilateral position could call a reserve for, none of it a fund shared by everyone:

| | Service | What the reserve does; who signs | Paid | Must hold | Read by a review | Breaks on | Builds |
|---|---|---|---|---|---|---|---|
| 1 | the cover (3) | writes covers; its owner signs at writing only | a premium | every cap alive | B1, B2 (8); 9.5 stood unmodelled; this paper | a lie or silence (D8); a seller that does not liquidate | new scripts, after step 2 |
| 2 | liquidator of last resort | takes the loser's side at a liquidation (10.2) where no user does; the owner signs | the fee and the band (D6) | the rate of the worth at the liquidation, then the side | 10.2 stands for one leg (D5 to D7) | past nothing (nobody takes it for nothing); free capital in a jump | the owner's key as a user: the tool, after step 5; into the reserve's ledger: a script that makes the position reserve-backed |
| 3 | counterparty of last resort for a side that leaves | takes the leaver's side; the leaver and the owner sign | the price it takes at; a holding fee | as 2 | B5 (a hand-over, the key alone changing); B4 is the other direction | a stayer's promised price carried (11.1's conditions) | as 2: the tool after step 2's hand-over, or a script |
| 4 | an order nobody matched | takes it into a reserve-backed position; the owner signs | spread, holding fee | its requirement (12; an entry stated with it, 14.3) | 13, step 3, planned; B11 (two fills on one book; not at once) | the entry's dispute period (B11) | a script spending a bilateral order into a reserve-backed position |
| 5 | lending margin to a side due a liquidation | adds to its margin; anyone may (`KpfBiDeposit`, at least 0.2 KAS: S5) | a fee only off chain, or a lien | what it lends, lost past the margin | none | a loan senior to its side needs a place and a script; a cure of a stated liquidation is not built (STEP1 4) | the tool for a gift; a script for a lien |
| 6 | the middle of two positions, so a user's legs are counted together | both positions become reserve-backed positions under it | holding fees; a set-off book asks 1.75 % of its gross (12) | its requirement on its net | 8 and 9 (a hub: 13.7 % in coins, nothing unpaid at 10 %); decision 2 | the owner's signature at every entry; reviews 37 to 41 (12 answers them) | the tool: closed by both, two reserve-backed entries; one transaction would ask the script of 2 twice |

The services that move a side into a reserve's ledger (2, 3, 6) want one script, a bilateral position made reserve-backed;
until it, the owner's key acting as a user with its own coins does 2 and 3 with the tool alone, after step 2's
hand-over, and 6 is closing by both and entering reserve-backed positions. **First**: 4, since it is the founder's base
("a shard is brought in where there is nobody on the other side") and step 3 already. Then 2 and 3 by the tool.
The cover last of the six: it is the one that needs a new object, a new layout and a seller's watching.

## 5. A form, or none

**Sound in one form, and not worth building now.** Decision 5 stands; what to build if it is ever revisited is
below, and what to tell the founder is at the end.

*Why not now.* A sound cover holds its cap in full: it is capital split position by position, which 8a found saves
nothing, and B13 holds for a cover of one side. Its one saving, a cover of the position counted once, is worth one
cap's carry, about a twentieth of its premium at a hundred times. At a hundred times the band is more than half
of what a jump leaves short, so "100 %" costs twice the premium (0.375 % a week under L1). The premium is a jump
law's, between 0.17 % and 1.17 % of the worth a week for a side (L1 to L3), and the log cannot choose. And a
user that wants to be paid in full at a hundred times has the reserve-backed position, built.

*The form, if revisited.* The rule R1 to R5 (3.2); a reserve of covers with no rows, held to every cap alive and
its claims, with no price read (3.3); covers as outputs under its own id; a cover **of the position**, paying the
winner at the end, less the band or with it as the seller prices; freed at the position's end; the bucket of
15.29. To build, in `DESIGN-BILATERAL.md` 13's order: after step 2 (statements on bilateral positions, the hand-over)
and step 6 (a node), as a seventh: a layout of a bilateral position with a cover's place; the reserve of covers
(write, withdraw, write back, season); the cover (sell, take, carry, free, pay); a statement of a taking and one of an
end with a cover; every end and hand-over script carrying the cover beside; the seller's watcher (liquidations, ends,
disputes of takings). After the services 4, 2 and 3 of section 4.

*What to tell the founder.* "For 100 %, the reserve holds 100 % of the cap, for as long as the cover lives. The
percent is a jump law's: at a hundred times about 0.2 % to 1.2 % of the worth a week for one side, twice for both,
and twice again if the band is paid, which at a hundred times is more than half of what a jump leaves short; at
eighteen times hundreds of times less. It saves coins only where one cover serves both sides of a position. A
user at a hundred times who must be paid in full is better served by a reserve as its counterparty; one who wants
the leverage takes the bound it is told before it enters."

## 6. Not known

- The jump law: no jump of the tables' sizes is in the log; L1 to L3 are guesses that differ by seven. Whether
  jumps cluster (a crash is many jumps) moves the premium of a cover spent at its first payment.
- That a loser holds, at a jump, between its stop and its margin uniformly (the first model's assumption); a
  crowd liquidated at once in a fast hour (15.23: ten call closes a second under a call) is not modelled.
- The wait's numbers rest on four moments of 51 hours, one of them most of it.
- A taking and an end as statements on a bilateral position do not exist (step 2); their sizes, and those of the
  reserve of covers and the cover, are not estimated; a layout with a cover's place is not drawn.
- Whether every end of a bilateral position can carry a cover beside it (the same-id rule of the book; a liquidation's
  outputs); without it a cover lapses with its position and the carry is a season's (3.1).
- The bucket's size for covers, which pay at once at a jump: 15.29's numbers make an honest winner wait a day.
- What sellers would ask for the load (watching, disputes, the law's uncertainty), and what users' capital is
  worth to them: the condition of 3.1 is in them and the model has neither.
- A silence or a lie of the committee (D8) is not answered here, for covers as for the rest.

## The review of this paper, and what it changes (2 December 2026; one reviewer, with the model run and changed; V1 to V11)

**Where this section and the sections above differ, this section holds.** The model (`research_cover2.rs`) is
not yet corrected to it: the numbers below marked "the reviewer's" are of the reviewer's own variants and
replays, kept in no file of the repository.

**The three conclusions.**
- *"Sound, but not worth building now"*: **the economic case against is not shown, and as measured it is the
  other way** (V1). The decision not to build it NOW may still hold, for the order of building and for two
  holes in the rule (V2, V6), which are the reasons to give.
- *"Pay the winner at the end"*: sounder stands; cheaper is not shown (V7).
- *The order of the six services*: defensible by what is ready to build; not argued by what supports pairs,
  and one service is missing (V11).

| | | What is wrong | Corrected |
|---|---|---|---|
| **V1** | high | The saving was said as "a twentieth of its premium", and 3.6 put the premium beside the stop's carry. A premium is a transfer that cancels at the mean (3.1 says so itself): the comparison is carry against carry | **At equal costs of capital one cover of the account halves the cost of the same protection by a shallower stop.** The reviewer's, shares of the worth a week, both sides at a hundred times, paid to a jump of 5 %, cap 4 %, no load: a shallower stop 0.0154 %, an account's cover 0.0077 % (half) where both pay 10 % a year for capital; 0.046 % against 0.0077 % (83 % saved, about 1 % of the worth a year a user: the whole of its margin) where users pay 30 % and the seller 10 %. What is not known is the seller's load and what it costs to build (section 6) |
| **V2** | high | "Nothing is paid before it is live" protects nothing: the payment counts the move from P0, the price of the taking's statement, which may be a lateness old. A holder of a cover not yet attached takes it after it sees a jump at the sources: the model's own test pays a move made before the cover is live. Over a season of thirty days a holder that attaches only at the largest jump takes 1.7 to 4.3 times what one that stays attached does (0.88 / 1.64 / 2.43 % of the worth against 0.51 / 0.88 / 0.57 % under the three laws; the reviewer's draws) | **The move is counted from a price stated AFTER the cover is live, with both sides at maintenance there** |
| V3 | medium | Two tolerances cut at P0 are not needed: P0 cancels in the bound. One tolerance at the stated end price never paid above the true shortfall in 87,545 ends tried at the tolerance's edge | The band is half of what 3.5 took: "a hundred percent costs twice the premium" and "the band is most of the loss" go |
| V4 | medium | The loser's holding was drawn uniformly between its stop and its margin. On the log the side a jump goes against holds 1.00 % at the mean and is above its margin half the time | Law 1, cap 4 %: 0.109 % a side a week, not 0.158; with V3's band about 0.163 %, and the cover then pays about 63 % of what a winner is short, not 44 % |
| V5 | medium | "No sum below the caps is safe" is true for certainty. The seasons the larger way failed were all of two opposite jumps over every market quoted in KAS within one cover's life, with no top-up between | Holding two thirds of the caps is a default that can be priced: about 0.1 % of what covers owed went unpaid (0.10 / 0.55 / 0.10 %). That is "one bond behind many accounts" to a degree that can be measured. Every cap held stays the form with no default |
| V6 | medium | A cover not carried at a hand-over stays attached to the old account and pays the leaver; a forged twin of an account (STEP1 section 10, S2) is paid the bound | An end or a hand-over that does not carry the cover frees it; **the registry of two (STEP2 section 1) comes before any cover** |
| V7 | medium | At equal protection of the winner the two forms differ by the fee alone (0.25 % of the worth); against it stand the winner's line ended and its re-entry, which after a jump costs more than the calm 25 basis points quoted | "Cheaper" is not shown either way |
| V8 | medium | The wait's table was not reproduced by its stated method: at 20 s steps short 0 to 0.04 % (not 0.77), at 70 s 1.25 to 1.62 % (not 2.5), at 140 s 3.4 to 5.2 % | The numbers rest on one fall (29 November, 13:22 UTC) and on readings ten seconds apart; the band takes nearly all of it either way |
| V9 | low | Five of the model's checks cannot fail (the committee's price at an end, a side's cover paid, the bound by construction, the walk's step size, two accounts that hold the same) | To be given cases that can fail, with the model's correction |
| V10 | low | "360 times" is of an account of an hour; the log's largest ten minutes is 2.00 % (29 November 23:03 UTC); the largest 70 s is 0.98 % | |
| **V11** | medium | A service is missing from "a shard on call": **a shard that watches and disputes for a pair**, posting a dispute's bond (a false statement nobody disputes takes the gain: `DESIGN-BILATERAL.md` 10.3; and a cover rests on its seller watching). The order was by what is ready to build: services 4 and 6 move users INTO covered accounts, 2, 3 and the watcher keep a pair's line going | By what supports pairs the order is: the watcher; the stepper and the taker of a side (2, 3); the cover; then 4 and 6 |

**What stands**: the rule's refusals of an account that is not the cover's (R1) and a cover paid once and of
one account (B12); the requirement's bookkeeping; the premium's formula (the reviewer derived it again); every
cap held for certainty; two accounts of the same two users one each way buy two options, each within its
bound; a covered account as the better answer for one user alone.

**So, for the founder's question**: a cover sold by a shard is worth having on its coins (it halves the cost
of protecting both sides of an account at a hundred times, more where a seller's capital is cheaper), in the
form of ONE cover of the account that pays whichever side wins, counted from a price stated after it is live.
It is not for now because it needs the registry of two and the statements of step 2 under it, and a seller
that watches. Not known: a seller's load, the law of jumps, what it costs to build.

