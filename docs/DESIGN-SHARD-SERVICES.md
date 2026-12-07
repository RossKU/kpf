# A reserve on call, and a reserve that asks little of its owner (on paper; 2 December 2026)

> The 171-byte family this page describes as live (side A always in the position, side B always behind a reserve) moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; nothing of it is live (`docs/PRINCIPLES.md`).

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: design on paper, for matters E, F and G of `DESIGN-OPEN.md`. Nothing is built, and nothing of it is to
be built until the papers of that list have been read and decided ("Why paper first"). No reviewer has read it.
Where a review corrected a paper, its numbers are used: `RESEARCH-COVER.md` V1 to V11 and
`RESEARCH-PASSIVE-SHARD.md` W1 to W10; each review's last section holds over the paper above it. The two models,
`crates/kpf-protocol/tests/research_cover2.rs` and `research_passive_reserve.rs`, **are not yet corrected to their
reviews**. A number taken from a model says so, and the reviewer's numbers are marked "the reviewer's" (they are
kept in no file). Three papers are being written at the same time: `DESIGN-STATEMENT-HARDENING.md` (A),
`DESIGN-COMMITTEE-LIMITS.md` (C) and `DESIGN-BILATERAL-REST.md` (D). This paper did not read them. What it
assumes of each is listed at its end.

**The founder's direction (2 December 2026).** The main path is a bilateral position of two users who each post margin.
A reserve (a clearing party's capital with a ledger: `ARCHITECTURE.md` 12 to 14) supports bilateral positions, and serves
whoever wants everything it holds netted. "Users are active, a shard is passive." No fund is shared by everyone
(`GOAL.md`, not goals). Two more words: "paying a shard a premium against a winner left unpaid" was liked, and
"could a pair call a shard for many cases?" was asked. Added while this was written: "Anyone can be a shard, but
in reality they will be very few people, and those few cover many: the picture is ONE covering several tens of
users."

**In short.**
- A bilateral position can call a reserve for five things, in this order: the watch; taking a side, or liquidating and taking one;
  a cover of the position; an order nobody matched; and everything netted. Only the cover needs new scripts of its
  own. The watch needs nothing of a reserve: anyone with coins does it.
- The cover is sound and worth having in one form: one cover of the position, counted from the price of a grid time
  that nobody chooses, a grid time that comes after the cover is live. It needs a fourth length of position (216
  bytes), a note written at the position's end, and a reserve of covers that holds every cap in coins.
- "Everything netted" can be called at any time. The user's sides of its bilateral positions are handed to the reserve's holder,
  and the user takes the same legs in one reserve-backed position (the user is paid as far as that reserve holds). The counterparties see only a new key.
- A reserve whose owner signs nothing is not yet a form (W1 to W3). With what A gives for X12 and three rules of
  its own (requests filled at the next grid time, quiet dispute periods, a lean that a close pays too), it can be one. Even
  then, "passive" means that the owner decides nothing after the opening. It does not mean that nobody acts, and
  it does not mean the owner's capital is safe (W7).
- One reserve covering 30 to 50 users fits what is built, at the runs' terms. At a hundred times its requirement
  holds no jump. Withdrawals are the first thing to break as the reserve grows.

## 0. What this rests on

| | As built or decided | Where |
|---|---|---|
| A bilateral position | 183 bytes, one futures leg, two margins, two counter margins, two prices promised, a cooldown for each side; no free place | `DESIGN-BILATERAL-STEP1.md` 1.1 |
| Its ten scripts | `KpfOrderPlace`, `KpfOrderMatch`, `KpfOrderCancel`, `KpfBiDeposit`, `KpfBiCloseBoth`, `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerPrice`, `KpfBiHandOver`; the generic `KpfStmtDisputePoint`, `KpfStmtAnswerRow`, `KpfStmtApply`, `KpfStmtVoid`, `KpfPriceCite` serve them | `-STEP2.md` 0, 11 |
| Who states | a withdrawal or a close alone: the side's key. A liquidation (kind 3): **the other side's key alone**; no stranger liquidates | `-STEP2.md` 10 (U2 iii) |
| Who disputes | **anyone**, posting the stater's bond | `KpfStmtDisputePoint.sil` header (`dispute`) |
| The bond | twice the greater of the lesser margin and the lesser counter margin, at the template's bond rate; 0.2 KAS at the least | `-STEP2.md` 13 (T29-1), 14 (T29-7) |
| What a dispute pays | a statement answered wrong: half the stater's bond to whoever answered, and the disputer's bond back. At the least bond this nets 0.081 KAS (fees 0.015, copies 0.004) | `-STEP2.md` 2.5, 14 |
| A side that does not watch | loses all its margin to a false statement that nobody disputes | `-STEP2.md` 14 (T29-9) |
| A hand-over | only the key changes; the leaver and the newcomer sign, the side that stays does not; it waits for the side cooldown; 1,921 bytes. Additions against it are still open (T29-8) | `KpfBiHandOver.sil`; `-STEP2.md` 3, 13, 14 |
| An addition | anyone adds to either margin | `KpfBiDeposit.sil` header |
| Decided | no cover for now (5); a reserve's side goes to a user where both sign (6); a liquidation that ends the line stays beside one that hands the side on (3) | `DESIGN-BILATERAL.md` 13 |
| A reserve-backed position and a reserve | the user's margin and up to six legs; the reserve's ledger, with four futures rows written whole; the gate; the call; an entry the owner signs first and the user lands | `ARCHITECTURE.md` 13, 14.2, 14.3, 14.6, 17.8e |
| One entry a max delay | each entry writes the reserve's time; a withdrawal waits for it | 15.10; F103; W3 |
| Open of the reserve-backed form | X11 (a user holds off its own liquidation), X12 (a user chooses when a leg closes and at what price), X13 (a statement nobody disputes is paid by the reserve) | open rows, after 17.10 |

# Part 1. What a pair can call a reserve for

**CHOSEN HERE: the order of V11, by what keeps a bilateral position's line going**: the watch (1.1); the liquidator and the taker
of a side (1.2); a cover of the position (1.3); an order nobody matched (1.4); everything netted (1.5). The reason:
services 1.1 to 1.3 keep a bilateral position alive and whole, while 1.4 and 1.5 move users into reserve-backed positions.
The paper's own order (`RESEARCH-COVER.md` 4) followed what was ready to build, and V11 found it not argued.

### 1.1 The watch

| | |
|---|---|
| What the bilateral position calls, and when | Nothing needs calling. Positions are published in their transactions' payloads (15.16, `posobj::publish`), so a watcher finds every bilateral position on the chain. A side that sleeps may tell a watcher which position is its own |
| What is done on chain | The watcher reads each statement's price at the statement's own grid time (T29-10, to be corrected in `executor run`). Beyond the tolerance and a safety (two readers of one grid time: 7.27 bp at the 99th of a hundred, 15.54 at the most: 15.23) it disputes (`KpfStmtDisputePoint`, 3,658 bytes) and answers its own point (`KpfBiAnswerWithdraw` 3,582, `KpfBiAnswerClose` 4,016, `KpfBiAnswerPrice` with `KpfPriceCite` 7,989) |
| Who signs | the watcher alone. No key of the bilateral position is needed to dispute |
| Paid, and by whom | half the liar's bond: 0.081 KAS net at the least bond. At the tests' bond rate (4 KAS on 20 KAS a side: `-STEP2.md` 13) it is about 1.98 KAS. A watcher is paid nothing while nobody lies |
| What it holds | the stater's bond for each dispute it has open, for a statement's life (the max delay and two dispute periods) |
| False call, collusion | A bilateral position of one owner can bait a watcher with right statements at the edge of the tolerance, so that a careless dispute loses its bond (a quarter to the stater, a quarter to whoever answers). This is refused by the safety and by judging at the statement's own grid time. A side that asks a reserve to dispute a right statement is refused by the same rule: the watcher disputes on its own reading only |
| Scripts | existing, none changed, none new |
| Open | A watcher cannot liquidate: only the other side liquidates (U2 iii). For a side that sleeps, liquidating its counterparty is service 1.2 (D's liquidation by a third party). The least dispute period is A's (a watch's round on a node took 17 to 35 s, so 20 s does not hold: `DESIGN-OPEN.md`) |

**Does a watcher need anything of a reserve? No.** It is anyone with coins for a bond, a feed and a process. A reserve
brings a loop it already runs (`executor run`), free coins, and a reason of its own wherever it has a stake in
the position: a cover it sold (1.3: its seller watches the position's ends), or a side it holds (1.2).

| A standing reward for watching | Costs | Gains |
|---|---|---|
| (a) none in scripts. A lie pays half its bond; a side that sleeps watches through its own tool, or pays a watcher off chain | no script. Nobody is paid for being present | nothing to build |
| (b) a watch fee to a key named in the template, paid at every statement | no free place (the 201-byte template, `-STEP1.md` 1.4); a new layout, and every end script | a reward for each statement checked |
| (c) a higher bond rate, chosen by the two sides at the template | an honest stater posts more, and has it back | a larger reward for the rare dispute, and a dearer lie. Nothing new |
| (d) bundled: the reserve that sold a cover of the position or holds a side in it watches anyway | only where such a service exists | the watch is paid by that service's price |

**CHOSEN HERE: (a), with (c) and (d) as the ways to pay for it, and no standing reward in scripts.** The reason:
disputes are already anyone's, and the bond rate already sets their reward. A fee for being present pays for
nothing a script can check, since no script can tell that somebody watched. A's part 4 states the watch in general;
this row only says what a reserve adds to it.

### 1.2 The liquidator, and the taker of a side

Two acts. (i) **The taker**: a side wants out and nobody is on the book, so the reserve's holder is the newcomer of a
hand-over (`KpfBiHandOver`; D's hand-over in two steps for T29-8, and D's side offered on the book). (ii) **The
liquidator**: a side is below its maintenance and its counterparty sleeps, so the owner liquidates it and takes the
loser's side with D's liquidation that hands the side on, which D also opens to a third party.

| | |
|---|---|
| What the bilateral position calls, and when | (i) The leaver, at any time out of a statement, by offering its side: D's offer, or a partly signed `position hand-over --partial`. (ii) Nobody calls: the liquidator acts on any bilateral position whose side stands below its maintenance at the grid time |
| What is done on chain | (i) a hand-over; the owner pays the leaver the price the two agree, in plain coins in the same transaction. (ii) D's liquidation: the loser's side passes to the liquidator's key at the price stated, the loser is paid its due less the fee, and the liquidator brings the side up to its maintenance |
| Who signs | (i) the leaver and the owner's key (`KpfBiHandOver`: the side's key and the newcomer); the side that stays does not. (ii) the liquidator alone, as D gives it |
| Paid, and by whom | (i) the price agreed, of which the spread is the owner's. (ii) the liquidation fee (0.25 % of the worth at a hundred times: 15.23) and the band of the stated price, paid by the loser (`DESIGN-BILATERAL.md` 11.2; D6) |
| What it holds | (i) the price paid, about the side's due. (ii) the rate of the worth, free at the moment of the jump, when liquidators are shortest of it; then the side for its dispute period. A liquidation that hands on waits a max delay and a dispute period, and at 70 s 1.25 to 1.62 % of liquidations leave the winner short (V8, the reviewer's) |
| False call, collusion | (i) A bilateral position of one owner sells the owner a side and then states a false withdrawal against it. The owner watches what it holds (1.1), and a hand-over is refused under a statement (`-STEP2.md` 3). The owner's tool reads the pot, the counter margins, the times and the price before it signs (as 15.1 asks of a taker, N2). (ii) A false price of the liquidation is disputable. Past nothing, nobody takes the side, so a bust loser sold to the reserve is refused by the liquidator's own reading |
| Scripts | (i) existing: `KpfBiHandOver` and D's hand-over. (ii) D's liquidation. Nothing more for the form chosen below |
| Open | T29-8 (D); whether D's third-party liquidation is held to the liquidated side's cooldown; capital in a jump |

**What the owner then holds.**

| | Form | Requirement | Costs |
|---|---|---|---|
| (a) | **outside its ledger**: the side is held by the owner's key, as any user's, with its own coins | none of the reserve's: the reserve does not know of it | the owner's capital is split between the reserve and each side. Nothing nets them |
| (b) | inside its ledger: a new script makes the position reserve-backed. The owner's margin goes into the reserve's coins, the leg into its rows, and the other user's side becomes a reserve-backed position (171) | the reserve's requirement on its net and gross, netted with the rest | the other user must sign, since its terms change (the band, 14.9; a holding fee, 15.19; a call, 14.6). A transaction of two ids (`-STEP2.md` 1.4). A twin of `KpfBackedOpenLeg`, whose stack has no place to spare (17.8e) |
| (c) | the reserve reads the owner's sides in bilateral positions as a hedge | | refused: no script reads an output without spending it (15.22) |

**CHOSEN HERE: (a), with no conversion script for now.** The reasons. No script is needed. The reserve's users bear
nothing of the side. And B4 does not arise: a reserve's side handed to a user is "a draw by another name"
(`DESIGN-BILATERAL.md` 11.3), but here the side is the owner's own and never was the reserve's, so the owner hands
it on to whoever comes (`KpfBiHandOver`), or goes out of the middle where it holds two sides of one market (D,
step 4). This is how a reserve stays "one part in ten": it holds a side until somebody comes (`DESIGN-BILATERAL.md`
3). (b) is kept on paper, for the user of a bilateral position who asks to be moved into the ledger, with that user's signature.

### 1.3 A cover of the position

**The rule** (`RESEARCH-COVER.md` 3.2, R1 to R5, as V1 to V6 correct it). The worth is units times price. The
loser and the winner are the position's sides at its end.

- **R1, the names.** The seller writes in each cover: its committee and market; the least maintenance rate, and
  the most tolerance, max delay and dispute period of the positions it may be taken onto. The least dispute period
  is no less than A's. It also writes the most units, a cap in KAS, a deductible `d`, its season's end, and its
  seller's key. **Only one kind exists: a cover of the position, paying whichever side wins** (V1: this is the one
  saving, counted once: `b12_once_and_one_position`).
- **R2, taken.** A key of either side attaches a free cover it holds to a bilateral position of the bilateral registry
  (V6: the registry comes first; it is built, `-STEP2.md` 1). The position must be at will and under no
  statement, as for an addition. The take writes the position at 216 bytes (below) with 0.2 KAS more than its pot
  (the note's least, for R3). The cover is written attached, saying which side attached it, the time `L` at which
  the take landed, and both margins at `L`. **The move is counted from `P0`, the committee's price of the first
  grid time at or after `L` and a max delay (`T0`)**, which nobody chooses: when the take is sent, `T0` is still in the
  future (V2). Where either side stands below its maintenance at `P0`, the cover pays nothing and is freed at
  the end.
- **R3, paid.** An end (a liquidation, a close alone, or D's liquidation that ends the line) of a 216-byte position, at a price
  `P` of a time between `T0` and the season's end, **writes the cover's note**: its first entry, under the
  bilateral registry, holding the serial, the winner's key, `P` and `P0`. Both prices are price points of the end's
  statement, each answered by `KpfBiAnswerPrice` with `KpfPriceCite` at its time. The cover pays, out of the reserve of
  covers, to the winner's key:
  `min(cap, what the winner is short - tol x worth(P) - d, n x |P - P0| its way - what the loser held at P0)`,
  where the loser's holding at `P0` is its margin written at `L` with its gain or loss from its entry to `P0`,
  and nothing below zero. **One tolerance, at the end price** (V3: no case of 87,545 tried paid above the true
  shortfall). The end's bond is no less than a share of what its note can ask, that is the cap (A's answer to
  X13, assumed).
- **R4, liquidations.** As built, the other side liquidates a loser below its maintenance; with D, a third party may liquidate it
  and take the side. **The seller's key may also state a liquidation, of a side that is below nothing at the price
  stated** (a change to `KpfBiState`, for 216 bytes alone). A seller that liquidates nobody pays for the walk: left
  alone, 9.3 KAS on a path of 1,000 KAS of worth, on 179 paths of 300 (`b2_...`, the model).
- **R5, carried and freed.** Every hand-over carries the cover: the 216-byte tail is copied as the key changes,
  and the cover pays whoever then wins. An end where nobody is short, an end before `T0`, and a close by both
  free it to the current key of the side that attached it. It can then be attached again within its season,
  and otherwise it lapses at the season's end (V6).

**Where the position carries it.** The 183-byte layout has no free place (`-STEP1.md` 1.1).

| | Form | Costs | Gains |
|---|---|---|---|
| (a) | **a fourth length, 216 bytes**: the 183 and `push(serial)`, written only by a take | seven scripts take 216 beside 183 (`KpfBiDeposit`, `KpfBiCloseBoth`, `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerPrice`, `KpfBiHandOver`), by a list of lengths or by twins; 33 bytes more in every transaction of a covered bilateral position; a new library | the position knows its cover. Every end writes the note and every hand-over carries the tail, by construction (V6). The form is told apart by its length alone (`-STEP1.md` 1.2) |
| (b) | the serial inside the fixed part | every script that computes `fixed` changes; a take re-strikes the root, so the fixed part moves | none over (a) |
| (c) | the cover beside the position, naming its keys | no script of the bilateral form changes | a hand-over by one side strips the side that stays of its protection, without that side signing. An end applied without the cover leaves it unpaid unless a past transaction is cited (5 kB: 15.22) |

**CHOSEN HERE: (a), the 216-byte length, with the cover's note at the end.** It is the only form in which an
end or a hand-over cannot leave the cover behind, and V6 asks exactly that. The serial is the hash of the
writing's input outpoint and its place (`RESEARCH-COVER.md` 3.3; `KpfBackedDepositToken` line 159), so one free cover is
spent into one position, and no two positions carry one serial (B12). An undisputed false withdrawal writes "this
position and nothing else" (`-STEP2.md` 13, T29-6), so it cannot copy a serial into another position.

**The objects and their transactions.** *The reserve of covers* is an object of its own, under a registry of its
own anchor tag, as the bilateral registry has tag 28 (`-STEP2.md` 1.1). No statement on any position spends it,
so a false statement forges nothing there (S2, S3). It holds the owner's key, the sums of the caps alive (this
season and the next), what it owes by claims, a bucket (15.29), and a time written at each of the owner's acts
(14.5). It has no rows and no legs, so it never reads a price. *A cover* is an output under its id.

| Transaction | Inputs | Outputs | Signs |
|---|---|---|---|
| **written** | the reserve of covers | the reserve with the season's sum raised by the caps; the covers, free, held by the owner | the owner |
| sold | a free cover | the cover with the buyer as holder; the premium to the owner's key | the buyer (an offer, in `KpfOfferPlace`'s pattern) |
| **taken** (R2) | the position (183, at will, under no statement); the free cover | the position at 216 with 0.2 KAS over its pot; the cover attached (side, `L`, both margins) | the holder, a side's key; nobody else, since a cover of the position only adds to what the other side is paid |
| **paid** (R3) | the cover's note (written by the end); the attached cover; the reserve of covers | the payment to the winner's key, as far as the bucket lets it out (the rest becomes a claim); the reserve with the sum less the cap and the claims; or the cover freed to the attaching side's current key | nobody |
| written back; season | a free cover the owner holds, or the reserve after the season's end, a statement's life and a claim period | the reserve with the sum less the cap, or with the season's sum dropped | the owner; anyone |

**The requirement.** The reserve holds coins of at least every cap of a cover written and not yet paid, written
back or lapsed, together with its claims, and this is checked at every write and every withdrawal
(`the_requirement_holds_whatever_the_owner_does`: 200 reserves, 400 random acts each, the model). Selling,
taking, carrying and freeing change nothing of it. A payment lowers both sides of it. A lapse drops the
season's sum. **CHOSEN HERE: every cap held**, the form with no default. Two thirds of the caps is a default that
can be priced, about 0.1 % of what covers owed going unpaid (0.10 / 0.55 / 0.10 % under L1 / L2 / L3: V5, the
reviewer's). A seller may write that later as a term, shown to buyers; it is not the first form.

**The premium.** Jumps of `j0` and more come `lambda` a day in a market, half each way, with
`P(J > x) = (j0/x)^alpha`. For one way of a cover:

`premium a week = 7 (lambda/2) E_h[ integral from k to k + c of min(1, (j0/x)^alpha) dx ]`, with `k = h + b + d`,

where `h` is what the losing side holds at the jump, `b` is **one** tolerance (V3), `d` the deductible and `c`
the cap, all as shares of the worth. A cover of the position costs twice this, plus the seller's carry
`r c / 52` and its load. **`h` is drawn as the log has it, not uniformly**: the side a jump goes against holds
1.00 % of the worth at the mean and is above its margin half the time (V4). The reviewer's numbers at a hundred
times, L1, cap 4 %: **0.163 % of the worth a side a week** (0.109 % with V4 alone; the uncorrected model says
0.158 %), so **about 0.33 % a week for the position**. The cover then pays about 63 % of what a winner is short
(V4). The carry is 0.0077 % a week. A shallower stop that gives the same protection costs 0.0154 % in carry
where everyone pays 10 % a year for capital, and 0.046 % where users pay 30 % and the seller 10 % (V1). L2 and
L3 are about 2 and 7 times L1 (3.5's table: the model's ratios, not corrected).

**What a user sees** (a position of 1,000 KAS of worth at a hundred times, margins of 10 KAS a side, cap 40 KAS):

> Cover of this position, sold by reserve S: the side that wins is paid what the loser's margin does not cover, up
> to 40 KAS, less 2.5 KAS (one tolerance of the worth at the end). From the first grid time after a max delay from now.
> 3.3 KAS a week for the position (0.33 %), which the two sides share as they agree. S holds the 40 KAS in coins.
> The price is S's guess at how often prices jump (one jump of 1 % or more a week, rarer as the cube of its
> size). The feed's log has no jump of this size, and at one such jump a day the fair price is about seven
> times this. Under S's guess you are paid back about what you pay, on average: what you lose is S's carry,
> 0.08 KAS a week, and S's margin. Not paid: anything beyond the cap; a committee that lies beyond S's payout limit;
> a payment that waits while the committee is silent, or while S's bucket refills after a jump.

So "for 100 %" means 100 % of the shortfall up to the cap and beyond one tolerance. On the log's holdings that
was about 63 % of what winners were short at this cap (V4), and the user is told that number.

| Scripts | Exist | Change | New |
|---|---|---|---|
| the cover | `KpfBiHandOver` (carries the tail), `KpfStmtDisputePoint`, `KpfPriceCite`, `KpfStmtApply` (applies the end, the note first) | the seven of form (a); `KpfBiState` also for R4 and for the note of kinds 3 and 4 on 216 bytes | the reserve of covers (open, write, write back, season), the sale, the take, the pay (and the freeing) |

**Open.** Its sizes are not estimated. A pay spends a note under the bilateral registry and a cover under the
covers' registry: a transaction of two ids, which D is to establish. The length of the claim period at the
season's end is not set. The bucket: covers of one way pay at once at a jump, and 15.29's numbers make the last
winner wait about a day (3.3). The jump law, and the seller's load, are not known. A silent committee holds the
payment (D8; C).

### 1.4 An order nobody met

D gives the book over both forms, and a script that fills a bilateral order into a reserve-backed position under a
reserve (step 3; two ids in one transaction: `-STEP2.md` 1.4). This section says only the price, and who decides.

| | |
|---|---|
| What the bilateral position calls, and when | A user's bilateral order (`KpfOrderPlace`) that says it accepts a reserve's fill (D), with the most holding fee it accepts a day (15.19, at most 50 bp a day), rests unmatched |
| What is done on chain | the order is filled into a reserve-backed position: the leg at **the order's own limit**, its margin from the order's coins, and the leg into the reserve's ledger, as an entry (14.3) |
| Who signs | below |
| Paid, and by whom | the spread (the distance from the limit to the feed reading), the holding fee a day, and the band on a gain (14.9), all paid by the user. Before X12 is answered, the band is no income (W1) |
| What it holds | the reserve's requirement on its net and gross with the leg (17.8f), and its gate (17.8c) |
| False call, collusion | A maker that places an order to be filled at a stale price and closes in time: by signature, the owner fills only beyond its spread from its own feed reading; by rule, Part 2's conditions refuse it. A user that chooses its close's price and moment is X12, priced below |
| Scripts | D's fill (new); `KpfBackedOpenLeg` as it is for a signed fill; a twin `KpfTEnterR` (Part 2) for a fill by rule |

**At what spread.** On the calm log, whoever quotes within 10 to 20 s of the price holds 5 to 10 bp for a
fraction of a basis point a quote (15.23, "What an order that rests costs"). Before X12 is answered, a user that
closes only once a leg stands a little below its entry gains about 24 bp a leg at the runs' terms and 8 bp at a
hundred times (W1, the reviewer's). So, **until A answers X12, a reserve fills at no less than about 25 bp at the
runs' terms and 10 bp at a hundred times, or charges a holding fee that pays for it**; once closes are checked
on one side, 5 to 10 bp.

**CHOSEN HERE: filled by the owner's signature first** (its loop: `executor run --jobs take`, `--spread-bps`,
`--take-max`), at the order's limit, where the limit is at least the spread beyond the last feed reading on the reserve's
side. **By rule only once Part 2's conditions hold.** A resting order is a request that anyone may fill at any
moment, so a fill by rule is W2's chooser all over again unless the fill's grid time is fixed.

### 1.5 Everything netted, across counterparties

A user U holds sides in bilateral positions with C1, C2 and so on, in up to four futures markets (a reserve's rows: 17.8e, 1),
and at any time wants them counted together: one margin, asked on the net (17.4).

| | Step | Script | Signs |
|---|---|---|---|
| 1 | U offers each side (D's intent, or a partly signed hand-over) | `KpfBiHandOver` / D | U |
| 2 | The reserve's holder O takes each side, paying U the agreed price (about U's due at the grid time, less O's spread) | `KpfBiHandOver` | U and O's key |
| 3 | In the same transaction, where D lets two ids be one: U takes from O's stock a reserve-backed position of the same leg (15: "in, with nobody leaving"), paying its price | `KpfOfferTake.take` (or `KpfBackedHandOver`) | U |
| 3' | Otherwise: before step 2, U states an entry with O's reserve for the same leg, and hands its side over once the entry is applied | `KpfBackedOpenLeg` (5,599 bytes: 17.8e) | O first, then U |
| 4 | U merges its reserve-backed positions into one (six legs at the most), and nets legs of one market | `KpfBackedMerge`, `KpfBackedNet` | U |

- **What the counterparties see**: a new key on the other side. Their pot, entry, counter margins, prices promised and
  times are as they were, and they are asked nothing (`-STEP2.md` 3: "the one that stays is no worse at any
  price"). Their new counterparty is a professional who will hand the side on, or go out of the middle (D, 4).
- **What it costs U**: O's spread twice a leg; the fees of a hand-over (about 1.9 to 2.3 kB), a taking and a
  merge; then the holding fee a day, the band on a gain, and a call's risk (14.6), which a bilateral position never had.
  Against this it posts one margin on the net in place of a margin in each bilateral position.
- **What it costs O**: the margins of the sides it holds in bilateral positions, held outside its ledger (1.2 (a)), and the reserve's requirement on
  U's legs, until O hands the sides on or goes out of the middle. With stock (step 3), the stock is entered ahead
  and kept idle: 15.5 % of a stock of S each way at the runs' terms (15.3; review 55's number, under the old
  rates).
- **What it waits for**: step 3 waits nothing. Step 3' waits an entry's statement (a max delay and a dispute
  period, 45 to 90 s: 14.9), and for that time U holds both legs. A merge waits for a max delay in which nothing
  spends the reserve (F103, left).

**CHOSEN HERE: stock and hand-over in one transaction where D allows two ids; otherwise the entry first and the
hand-over after it is applied.** The reason: U is never without its leg. In the order "hand over, then enter"
it would be flat for a minute and enter again at another price. The service can be called at any time, because
a hand-over is at will. The other way back, from reserve-backed to bilateral positions, is the same steps reversed: an offered
reserve-backed position, then D's side offered on the book.

### 1.6 Anything else, each in five lines

- **Margin lent under a floor (a lien).** Anyone may already give margin to a side (`KpfBiDeposit`, 0.2 KAS at the
  least). A loan senior to the side would need a place in the position (there is none) and a repayment that every
  end reads. A loan to a side that is near its liquidation is a bet on its recovery, which a shallower stop already
  sells without a lender. Its pay would have to be a fee off chain or a lien no script holds. **Not to be done.**
- **A bond lent for a statement or a dispute.** Since T29-1 and T29-7, nobody is priced out of its own
  disputes: the bond is a rate of the lesser margin or counter margin, whatever the other side adds. A reserve that lends
  a dispute's bond is in fact the watcher (1.1), and lending a stater its bond finances a statement the reserve
  cannot judge. **Not a service of its own.**
- **The middle of two bilateral positions.** O, holding a long against C and a short against D in one market (from 1.2 or
  1.5), goes out of the middle by D's step 4, so that C faces D and O's coins are freed. This is how 1.2 and 1.5
  give capital back. It is D's script; here it is the use. **Yes, as part of 1.2 and 1.5.**
- **A cover that pays the liquidator** (the winner's line goes on). Against paying the winner at the end, the two
  differ only by the fee (V7: "cheaper" is not shown either way), and it asks for a liquidator's capital in a jump
  and a cover written again at each liquidation. **Not now** (`RESEARCH-COVER.md` 3.4 stands as sounder).

# Part 2. A reserve that asks little of its owner

W1 to W10 hold. The lean against the reserve's own net stands and is not the not-goal: a sum over one party's own
rows, which no other reserve and no bilateral position reads (`RESEARCH-PASSIVE-SHARD.md` 5). It would become the
not-goal if one reserve held a whole market (2.5).

### 2.1 What can be built, and what cannot

| | Built in the tool alone (no script) | Needs scripts | Cannot be had |
|---|---|---|---|
| Entry | the owner's loop signs by a rule; W5 asks for entries partly signed, an output of the owner's spent again within two seconds (not built), and a channel for quotes. A spread and a lean inside a price checked on both sides add up to no more than the tolerance less the safety (9 bp at a hundred times) | a request object and its fill at the next grid time; `KpfTEnterR`, a twin of `KpfBackedOpenLeg` without the owner's signature (whether it fits in 244 places is to be read at the engine); the rule in `KpfResOpen` | an entry with no grid time that anyone may choose, short of the next grid time |
| Close | `--fee-bps` (15.19) priced against X12 | X12's answer (A); the lean charged on a close that raises the net (W4) | |
| Withdrawals and shares | one funder withdrawing as built | quiet dispute periods (2.3); shares (2.5) | a withdrawal while entries come closer than a max delay and two dispute periods (W3) |
| Housekeeping | `executor run --jobs void,apply,lapse,notes,liquidate` | the bucket renewed by anyone (15.29, not built) | |
| Hedging | | | a hedge by nobody: the lean bounds the net and does not remove it (W7) |

### 2.2 The lean, at entry and at leaving

An entry is priced at `e = p (1 + d s + k n)`: `d` is +1 for a long and -1 for a short, `s` the spread, and `n`
the users' net worth after the leg, over what the reserve holds. **CHOSEN HERE (W4): a close that raises the net
pays the lean too**, at `p (1 - d k max(0, |n after| - |n before|))`. Without it, a key that takes the side that
lessens the net whenever the lean pays two basis points over the spread, and closes five minutes later, turns
+0.108 into -0.927 % a day (W4, the reviewer's). The close's `n` is counted when its ledger note is applied (`KpfResApplyLeft`
reads the row), so the closing side can choose that moment within the ledger note's life. The owner's loop applies ledger notes as
they come (`--jobs notes`), which bounds that choice; a reviewer is to say whether that is enough (question 6). The
lean in the price halves the net under every assumption the reviewer changed, from 0.36-1.54 down to 0.07-0.46 of
what the reserve holds. A lean in the fee does less: it can only charge the side that adds.

### 2.3 Entry by rule: the conditions of W2 and W3

| Condition | As a rule the scripts hold |
|---|---|
| a request not taken back before a deadline (W2) | a request is an object holding the user's coins and its limit. It is taken back only with an input that landed at or after its deadline (15.10's way of holding "not before") |
| a deadline for the fill (W2) | the fill states **the first grid time after the request landed** (a script reads the DAA score of an output it spends: 14.6, F90). It lands within its max delay of that grid time or it is late; after that, anyone gives the request back |
| a least fee for the carrier (W2) | in the rule, so a request with less is refused at placing; a chooser cannot set the fee to nothing |
| the price said, bounded on both sides (W2) | the fill's price is disputable either way, so a hostile filler cannot state any price up to the user's limit. What is left is the tolerance less the safety, which the spread must exceed (9 bp at a hundred times; 34 at the runs' terms) |
| somebody paid to fill requests that go against their makers (W2) | the carrier's least fee, and the owner's loop as the filler of last resort, since such fills are the reserve's gain |
| one entry a max delay (W3) | as built (15.10). **CHOSEN HERE: quiet dispute periods in the rule**: no entry whose grid time falls in the first `Q` of every period `P`, with `Q` at least two statements' lives. For example, a max delay of 10 s and a dispute period of 60 s make `Q` about 5 minutes; every 6 hours that refuses 1.4 % of the slots. Withdrawals and shares' redemptions are stated in the dispute periods. The owner's one signed close of entries (W3's term) stays beside it, to end a reserve |
| a least leg (W3) | in the rule, so that one key cannot take every slot cheaply: at 100 KAS of worth and 5 bp, a day of every slot costs 8,640 x 0.05 = 432 KAS in spreads alone |

The reason for dispute periods over the owner's close: a close is an act asked of the owner, and shares (2.5) would have
to wait on it. A dispute period asks nothing of anyone.

### 2.4 W1 is X12: what this needs of A

A rule reserve needs **a close of its reserve-backed positions checked on one side**: a loser's price counted the
tolerance against it, with the gain paid less the band as built. That removes the user's choice, where a fee or a
spread only prices it. If A chooses a holding fee or a spread instead, a rule reserve's spread at entry is at least
the close's edge: about 25 bp at the runs' terms and 10 at a hundred times (W1), against 5 bp otherwise. The
cost either way: a one-sided check costs an honest user the safety each time it is checked, 7 bp (the 99th of a
hundred) to 15.5 bp (W6). One-sided at entry and at close is therefore 14 to 31 bp a round trip, and a user
reads it before it enters.

### 2.5 Several funders, as shares of one reserve

- **A share** is an output under the reserve's registry: a funder's key and a number of units. The reserve holds the
  sum of the units. A deposit adds coins and units at the equity a unit, counted at prices moved the tolerance
  against the funder. A redemption takes the units' part of the equity, counted the same way
  (`RESEARCH-PASSIVE-SHARD.md` 6).
- **What a share may withdraw, and when**: no more than leaves the equity at its upper level, in coins (12, H4);
  nothing while the reserve is called or an entry is pending (14.4, 14.6); one withdrawal at a time, each writing the
  reserve's time (14.5), so redemptions queue, a statement's life each, in the quiet dispute periods; within the bucket
  (15.29).
- **Why it is not a pool that every trade touches**: a reserve is touched only by trades into it. Bilateral positions
  touch no reserve. Anyone opens another reserve. One entry a max delay and the net cap bound one reserve's part of a
  market. A form that made one reserve the only place where a market's users can net is the not-goal, and is
  refused.
- **CHOSEN HERE: shares only behind a rule reserve, and later** (W's "later"). The reason: behind an owner that
  signs entries, its own positions against its own reserve take the funders' capital. Section 12's owner took 37 to
  369 KAS of 500 a path with a ledger, gate and call in place; "that is its own capital", but with shares it is no
  longer only its own. A share behind a signing owner is a trust in that owner.

### 2.6 What "passive" can honestly mean

| Act still asked | Who | Paid |
|---|---|---|
| open the reserve, choose its rule and terms, fund it | the owner, once | what the reserve earns (Part 3) |
| fill requests at the next grid time | anyone; the owner's loop last | the carrier's least fee |
| dispute a wrong price at a fill, a close, a statement on a reserve-backed position | anyone who watches; the owner most of all (X13) | half the bond lost (14.7) |
| apply statements and ledger notes; undo ended entries | anyone | a keeper's fee; the note's carrier |
| liquidate a user's reserve-backed position below its maintenance | anyone (kind 9; `--jobs liquidate`) | the liquidation fee |
| state a call when due; close a called reserve's positions at the call's prices | anyone, one call close a block | the bond back and a keeper's fee each (14.6) |
| renew the bucket each season | today the owner; by rule, anyone (not built) | a keeper's fee from the reserve |
| withdraw, redeem | the owner and the funders | their own coins |
| hedge | nobody | the lean lessens the need |
| answer a committee that lies or is silent | nobody can (C) | |

**"Passive" means that the owner decides nothing after the opening.** It does not mean that nobody is present:
somebody fills, disputes, applies and liquidates, each paid by a fee. And it does not mean the capital is safe. W7, the
reviewer's: a crowd 80 % one way with a jump of 10 % a day gives, with no lean, -0.59 % a day, one day in twenty
at -23.4 %, the worst at -37.5 %, and the reserve at 41.6 % of its capital within five days. With a lean of 25 bp it
gives -0.19 / -9.6 / -15.2 %. Jumps of 20 % give about -5.9 % a day, the worst -50 %, nine calls, and users unpaid
on two paths. **This table is the plain risk statement an owner reads before funding.**

# Part 3. How many reserves, and how a user finds one

### 3.1 The founder's picture: one reserve covering several tens of users

**(a) Within what is built?** Yes, for 30 to 50 reserve-backed positions at the runs' terms:

| Limit | At 40 users | Where |
|---|---|---|
| entries | one a max delay: about 8,640 a day at a max delay of 100 DAA (10 s). 40 users entering ten times a day use 5 % of the slots | 15.10; W3 |
| ledger notes applied | one a block a reserve (10 a second) | 15.23; 17.8e |
| liquidations, not called | about 300 a second by the blocks' room, ten for each copy of the script | 15.23 |
| a call | one call close a block: 40 positions in 4 s, 50 in 5 s | 15.23 |
| the owner's watch | each statement on its positions judged at its own grid time within the dispute period, with A's bonds and payout limit assumed. A loop's round of 17 to 35 s fits a period of 60 s | live run 27 (`DESIGN-OPEN.md`) |
| rows | **four futures markets written whole**; dated rows go in a tree (options, later). No limit on positions was found, beyond a row's sums held within 64 bits (S5) and six legs a position (14.2) | 17.8e, 1; 13 (S5) |

**The requirement, worked.** 40 users of 1,000 KAS of worth each, 40,000 KAS gross, in one market. The upper
level is the net's worth times the maintenance plus the tolerance, plus the gross's worth times the upper rate
on the gross. The lower level, where a call is due, is the net times the maintenance less the tolerance, plus
the gross times the rate on the gross (`reserve.rs` `need_of`, `gross_rate`, `gross_rate_up`; 17.8f). At the runs'
terms (5 %, 0.5 %) the rates are 5.5 % and 3.13 % up, 4.5 % and 1.75 % down. At terms for a hundred times
(0.75 %, 0.25 %) they are 1.0 % and 0.25 % up, 0.5 % and 0 down. A jump of 10 % the bad way, with every user
having posted exactly what an entry asks (5.5 % or 1 % of its worth), nobody liquidated before the jump, and
before the band:

| Book | Upper, runs' / 100x | Lower (call), runs' / 100x | The jump: the reserve pays beyond what losers bring, runs' / 100x |
|---|---|---|---|
| balanced (20 long, 20 short; net 0) | 1,252 / 100 KAS | 700 / 0 | 900 / 1,800 |
| 70 % one way (28 / 12; net 16,000) | 2,132 / 260 | 1,420 / 80 | 2,140 / 2,680 |

So at the runs' terms the upper level holds a 10 % jump on a balanced book, and is about at the edge on a book
70 % one way (15.23 found 2 paths of 1,000 unpaid at 10 %). **At a hundred times the requirement holds no
jump**: a 10 % jump takes 10 to 18 times it. An owner of a high-leverage reserve holds far above its requirement, or
its users are paid at a share (15.23: "a market of a high leverage is a shard whose owner chose it"). W7 already
said that a passive reserve's real bound is its net cap, not its gate.

**(b) What breaks first as it grows to hundreds.** Assume ten operations a user a day that spend the reserve
(entries and ledger notes), coming at random:
1. **Withdrawals** (W3): a withdrawal needs a max delay and two dispute periods (130 s) with no entry. At 40 users that is
   about one gap in two; at 400 users, about one in four hundred. Quiet dispute periods (2.3) are the answer.
2. **Merges**: a merge needs a max delay in which nothing spends the reserve (F103, left). At 400 users this holds in
   about two max delays of three, and merges are what 1.5 rests on.
3. **The entry queue**: 400 users entering twenty times a day ask 93 % of the slots.
4. **A call**: one call close a block. 500 positions take 50 s, and at a hundred times the price moves more than 0.5 %
   after the first few hundred positions (15.23).
5. **The owner's watch and its bonds**: under A's bonds, a dispute of a close that asks much needs a large
   bond, and the owner's free coins bound how many it can hold open at once.
6. **The committee's cap**: a reserve's bucket comes out of a quorum's stake of about a fifth of the gross for one
   judge's round (15.29), so a large reserve asks a committee to stake more.
7. **The not-goal in effect**: a reserve that holds most of a market is one pool in practice (2.5).

**(c) When that one owner fails, is called or walks away.** Few reserves means each one matters.

| Event | What happens | What the users lose |
|---|---|---|
| it walks away | there are no new entries in a signed reserve (a rule reserve goes on). Closes, ledger notes, liquidations and calls go on by anyone (14.7). Its coins stay, since no withdrawal is made. A bucket (15.29) that nobody renews lets nothing out after its season | the owner's watch, so each user disputes for itself (X13); payouts after a season, unless the bucket is renewed by rule |
| it is called | nothing enters and nothing is withdrawn. Every position is liquidated by anyone at the call's price, with no band, one a block. Gains are paid at one share once the rows are empty (14.6) | the legs closed at the call's price; the fee and a ledger note's least (0.3 KAS a user); gains at a share where the reserve is short |
| it fails at a gap | the owner's capital goes first, and gains become claims paid at one share | what the reserve does not hold |
| a user moves to another reserve | **no script moves a reserve-backed position or a leg between reserves** (13: "no leg moved between accounts"; a merge refuses another reserve's position, 15.6). The user closes (a statement: a max delay and a dispute period, the band on a gain, its ledger note paid by this reserve as far as it holds) and enters elsewhere (an entry, or the other reserve's stock). Handing the position to another key leaves it under the same reserve | the band, two spreads and a minute, and the exposure in that minute |

**(d) "A few professional owners with tools, and passive funders behind them as shares."** This is the honest
reading of "users are active, a shard is passive": what is passive is the capital, not the running of it. The
owner chooses the rule, the spread, the fee and the lean, watches, and closes or ends the reserve; the funders do
nothing. W7 is the funders' risk. **A funder must be told**: W7's table (2.6); that the requirement protects users
and not funders; that an owner that signs entries may trade against its own reserve (2.5), which is why shares come
behind a rule reserve only; how redemptions go (one at a time, a statement's life each, in the dispute periods, not while
called or while an entry is pending, at prices moved the tolerance against it, within the bucket); X13 until A
is built; that a committee's lie is bounded only by the bucket, and a silence by nothing (C); and that a call
closes every position at once.

**(e) What a few reserves are for, with bilateral positions at nine parts in ten.** Users in bilateral positions are each other's counterparties. A reserve
is where nobody is there yet: it takes the order nobody matched (1.4) and the side nobody took (1.2), and holds it
"until somebody comes" (`DESIGN-BILATERAL.md` 3, the one part in ten). It liquidates and takes a loser's side when the
counterparty sleeps. It sells the one protection a bilateral position cannot give itself, a cover of the position (1.3). And it
is the desk for the few users who want everything netted (1.5). Its ledger is the tenth part; its owner's trade
is to hand sides back to bilateral positions, and to go out of the middle. A few owners, each covering tens of users, is what
that trade asks for. A reserve is the backstop of bilateral positions and their netting desk, not their counterparty of first
resort.

### 3.2 What the book shows of a reserve, and how a user's tool picks

| Shown | Why |
|---|---|
| the committee; the terms (maintenance, tolerance: the leverage, 15.23); the max delay and the dispute period | the user's own limits; a dispute period no shorter than A's least |
| signed or by rule; its spread; its lean `k`, and the net now | the price of an entry at the user's size |
| the holding fee a day (15.19) | the price of a hold |
| what it holds over its upper level, and **what it is good for**: what it would pay if every position left now, with everything pending (15.1, N2) | the risk of a call |
| its bucket (15.29), and whether it is called | how fast a gain is paid |
| the next free entry slot, and the slots used in a day | how long an entry waits |
| its services: covers (cap, season, price a week), takes, netting | 1.2 to 1.5 |

The tool keeps only the reserves the user accepts (committee, terms, a dispute period at least A's least, not
called, good for more than its upper level by a margin the user sets). It then counts the all-in cost for the
user's size and hold: the spread, plus the lean at its size, plus the fee times the days, plus the band expected
on a gain. It takes the cheapest. For 1.5 it needs a reserve that has the user's markets among its four rows.

### 3.3 What makes opening one worth it

| Income | Number, and source |
|---|---|
| the spread at the next grid time | +0.06 to +0.30 % a day of the capital by the rule, where requests are filled (W, "what stands"); 5 to 10 bp a fill on a calm book (15.23) |
| the band | none until X12: the first form went from +0.51 to -0.03 % a day (W1) |
| the holding fee | at most 50 bp a day of the leg (15.19); a fee lean of 10 bp gave +0.138 % a day (the model) |
| covers | the carry charged on the caps (about 10 % a year) and the load. The premium's fair part pays claims and is no income (V1) |
| takes and liquidations (1.2) | the liquidation fee (0.25 % of the worth at a hundred times) and the band of the stated price (D6) |
| netting (1.5) | two spreads a leg, the fee, and stock turned over |
| disputes | half the liar's bond, rarely |

The risks are W7 (2.6), jumps (15.23's tables; 3.1 above), X13 until A is built, a lying quorum (a fifth of the
gross for one round: 15.29, corrected), a silence (C), X12, and the stale grid time before the next-grid-time form. An owner
opens a reserve where the spread and the fee pay for W7 at the lean it chooses. The model's demand (2.7 times the
capital entered a day) is a guess (`RESEARCH-PASSIVE-SHARD.md` 11).

# Part 4. The goal said again (G)

With Parts 1 and 2, and D (several legs between the same two, 2b; going out of the middle a market at a time,
step 4), this is what a user of bilateral positions gets of each row of `GOAL.md`'s "What a user should get":

| Row | As the row says | Within a position | By calling a reserve (1.5) | Not at all |
|---|---|---|---|---|
| 1. One position, one risk number | | the legs it has with one counterparty (D, 2b); a market at a time across its positions, by going out of the middle (D, 4) | legs of several markets and counterparties, in one reserve-backed position (up to four markets, six legs) | across counterparties and markets with no reserve |
| 2. Any counterparty | **yes**: in by any match (`KpfOrderMatch`) or a reserve's fill (1.4); out by a hand-over without the side that stays (`KpfBiHandOver`, D), a close alone, or a reserve as the taker (1.2) | | | |
| 3. One price | as amended (each statement says its own price within the tolerance, and the committee signs where it is disputed), in both forms | | | as first written ("every application reads the same signed price"), **in either form**: a reserve's statements are said prices too (`price_right_at`; 14.3). The amendment's "what a shard gives" does not hold for this row |
| 4. Gains are usable | | by a withdrawal, which the other side does not sign, after a statement's life (`-STEP2.md` 2.1) | a gain of one leg is margin for another (13: standing is of the net) | a gain in one bilateral position as margin in another |
| 5. Default in steps | | a liquidation takes a side: the line ends, or the side is handed on (D, 5). With several legs, a leg at a time (`-STEP2.md` 4; D, 2b) | as built (14.2, 14.6) | across positions: each position is liquidated alone |

**Why the first row cannot hold across counterparties with no clearing party and no shared fund.** A gain in a
bilateral position is not coins. It is a claim on the other side's margin inside one pot, and it is worth no more
than that margin (`due = clamp(margin + gain, 0, pot)`, `DESIGN-BILATERAL.md` 4). To net a gain against C with a
loss against D, D must take a claim on C's pot as its margin. At a jump past C's margin the claim is short (4(a):
at a hundred times every jump over 1 % leaves a winner short), so D would carry C's default. Somebody must stand
between the two and carry that risk with capital: a clearing party (a reserve, held to its requirement, 12) or a
fund shared by all (a not-goal). Going out of the middle nets without either, but only where the two legs are of
one market and cancel unit for unit, so that what leaves is no risk. Legs of different markets do not cancel, and
no change of counterparty removes their risk. So bilateral positions net within a position and a market at a time, and
"everything netted" is a reserve's, offered to the user of a bilateral position as a service it may call at any time.

## Open for the reviewer

1. The cover's place: is a 216-byte length (seven scripts by lists of lengths or twins) better than the cover
   beside the position? Can an end of a 216-byte position write the cover's note within `KpfBiAnswerClose`'s places?
2. Is `P0`, at the first grid time at or after a take's landing and a max delay, free of any choice by the holder? The
   holder still chooses when to send, and the tolerance at `P0`.
3. The season's end: how long is the claim period for the notes of ends stated within a season, and what is a
   note applied after the season's sum was dropped?
4. R4: is a liquidation by the seller's key of a side below nothing safe under U1 and U2 (a stranger's liquidation ending a
   right statement)?
5. Services 1.2 and 1.5 keep the sides of bilateral positions outside the ledger. Does an owner then holding sides of both forms
   create a game between its own sides in bilateral positions and its reserve that neither the requirement nor B4 sees?
6. W4's lean on a close, counted when the ledger note is applied: does the closing side's choice of that moment undo it?
7. Quiet dispute periods: does a chooser gain by timing its requests around a dispute period?
8. Shares at prices moved the tolerance against the funder: is that enough against a redeemer that chooses its
   grid time within the max delay?
9. 3.1's worked jump assumes users post exactly what an entry asks: what do the models' users (twice it) give,
   and should a high-leverage reserve's terms ask more of its users?
10. Row 3: should `GOAL.md`'s amendment say that the row as first written is given by neither form?

## Assumed of the other papers

**Of `DESIGN-STATEMENT-HARDENING.md` (A):**
- a least dispute period that the scripts hold a reserve and a template to, of 60 s or more (the watch's round:
  17 to 35 s);
- a statement's bond no less than a share of what its ledger notes ask of a reserve (X13), applied to the cover's note
  (R3: of the cap) as to a reserve-backed position's close;
- closes and marks stated by the position's user alone (X13);
- a payout limit a period (15.29's bucket) for what a reserve pays ledger notes, which also bounds what covers pay;
- **X12 answered by a close checked on one side** (2.4). If A chooses a fee or a spread instead, 1.4 and 2.4
  keep the higher spreads they give;
- X11 answered by the position cooldown written when a statement is made;
- its part 4 (the watch): disputes stay anyone's, and no standing reward is put in scripts. If it puts one in,
  1.1's reserve is one of the paid watchers.

**Of `DESIGN-COMMITTEE-LIMITS.md` (C):** a lie is bounded for reserves by the bucket and for bilateral positions not at
all (decision 4); a silence holds every exit that asks a price, a cover's payment among them (D8). Nothing here
answers either.

**Of `DESIGN-BILATERAL-REST.md` (D):**
- a hand-over in two steps for T29-8 (the leaver's intent by one signature; the newcomer's completion or a lapse
  alone spends it);
- a side offered on the book, and the book over both forms;
- a bilateral order that may say it accepts a reserve's fill, with the most holding fee it accepts, and a script
  that fills it into a reserve-backed position;
- **a transaction of two ids** (the bilateral registry and a reserve-backed or covers' registry) where each script counts
  its own id's inputs and outputs: services 1.3 (the pay), 1.4 and 1.5 (step 3) rest on it;
- a liquidation that hands the loser's side on, stated by a key that is neither side, which brings the side to its
  maintenance, pays the loser its due less the fee and is held to the liquidated side's cooldown; past nothing, no
  such liquidation;
- going out of the middle for one leg (11.1's rule with its conditions);
- several legs between the same two by both signatures (2b);
- the watch at the statement's own grid time (T29-10).

## The review of this paper, and what it changes (2 December 2026; one reviewer, on paper; N1 to N10)

**Where this section and the sections above differ, this section holds.** Verdict: not yet as written; into
the whole design once N1, N2 and N5 are changed and the rest corrected. The shape of Parts 1 to 4 stands, and
so does the worked example of 3.1, recomputed from `reserve.rs`: 1,252 and 2,132 KAS at the runs' terms, 100
and 260 at terms for a hundred times, a jump of 10 % asking 1,800 to 2,680 beyond what losers bring there (a
shard at exactly its upper level, users at exactly the entry's ask, one market, a jump at once, no step, no
band; with users at twice the ask: nothing and 1,600 at the runs' terms, 1,600 and 2,560 at a hundred times).

| | | What is wrong | Corrected |
|---|---|---|---|
| **N1** | high | The cover's seller may step only a loser below nothing: a pair of one owner, or two that agree, leave their loser unstepped between the maintenance and nothing, and with a cover an honest winner has less reason to step. The fair premium is then 0.611 % a side a week where the loser holds nothing and 0.240 % at the maintenance (law 1, cap 4 %, a hundred times, one tolerance), against the paper's 0.163 %; a pair with two accounts one each way collects on both | The seller steps at the ordinary threshold, held to a time of its own; the cover is priced at its bound, not at what the log's losers held |
| **N2** | high | "Nobody else signs the take" is wrong: an end's bond of a share of the cap (cap 40 against margins of 10: 4 KAS for every close alone, step or dispute of either side) lets one side's act price the other out of its exits (T29-1 again), and the take adds a seller's step and 33 bytes to every later transaction | Both sides sign the take, or the one that attaches puts the extra bond in the account |
| N3 | medium | The cover records the margins at the taking and not the entry (a take after it moves the entry: "the loser's holding at P0" is then undefined); answering P0 asks a citation at a time `KpfTStepPrice2` does not take (the statement's own alone); a cover's note is to be checked when stated against the account's own serial and a side's key; the take is a transaction of two ids | The entry recorded; a citation at a named time; the note held when stated; the take listed under D |
| N4 | medium | Half of a liar's bond goes to whoever ANSWERS, any key (`KpfTStepEnd2` 107, 126); the disputer has its own bond back: the 0.081 KAS is a race's prize. A bounty in escrow is farmed (the counterparty lies, disputes and answers with another key). No bond makes watching a business: a watcher earns only while lies happen | That half to the disputer, or the race said; a pair pays its watch off chain or in a service that bundles it |
| **N5** | medium to high | A fill "bounded on both sides" built as a check on both sides lets whoever fills take the tolerance less the safety, a requester that carries its own request among them: the spread must then exceed 34 basis points (the runs' terms) or 9 (a hundred times), not 5 | The price checked on one side against the user, within the tolerance on the user's side; honest users pay the safety (W6) |
| N6 | medium | At a hundred times a signed fill's spread lies inside a price checked on both sides: 9 basis points at the most, so 10 cannot be charged | There, X12 is paid by the holding fee; who is the claimer of a fill the user did not sign is to be said |
| N7 | medium | Netting as a service: entering first holds the leg twice for 45 to 90 s (twice the margin, twice the move), then a hand-over's wait of up to 260 s and holds by the counterparties (T29-8); the account's time bars a second entry for 260 s, so two legs are two accounts and a join (`KpfTOpenC` is missing from the table); and the requirement adds up across markets (17.4): for legs of different markets the service saves by one pot alone | The hand-over's price fixed at the entry's; what the service saves said as it is |
| N8 | medium | A side held outside the books makes the shard do nothing in that service (its owner is a rich user). Inside, a side that sets off the shard's net would save 78.7 KAS a 1,000 of worth at the runs' terms (17.5 at a hundred times), one that adds costs 31.3 (2.5) more; an owner hedges outside and leaves the shortfall inside | Said in 3.1 and 3.2; no script to convert (the side that stays would have to sign) |
| N9, N10 | low | "Draws break first" is of rule shards alone (only entries write a shard's time; a signed owner pauses). The goal's row 2 for pairs waits D's hand-over, and row 5 an account of one leg is stepped whole | Both rows "after D" |

**What stands besides**: the 216-byte form is the least that answers V6 (an account of two has no lasting
name); every cap held in coins; quiet windows answer W3's locked draws (260 s or more, 1.4 % of the slots); no
script moves a covered account between shards (a join asks the same shard; a hand-over changes the key alone).
**The goal's third row** as first written is given by neither form: `GOAL.md`'s amendment is corrected to say
so. **A shard whose owner walks away**: each user sells its account on the board (it stays under that shard),
or leaves (a statement's life, 70 to 130 s, then the note; under the hardening paper's allowance, gains of
half of what the shard holds wait about twenty hours), watches its own account (X13), or calls the shard.

**Conflicts with the other papers** (for the one model and the last reading): nobody yet owns the least
dispute period of a TEMPLATE of two (the hardening paper sets it for shards; `DESIGN-BILATERAL-REST` proposes
two constants) nor a bond scaled to a cover's cap; the allowance refills with time in the hardening paper and
by season in 2.6 here, and its size differs between that paper and the committee's (K4); the answer's pay is
"anyone, a race" there and the disputer's here; a citation only at a statement's own time (K2) blocks
answering P0; "no price since S" says nothing of a cover; under K1 an owner's loop must ANSWER disputes, which
2.6 leaves out; T29-12 is missing from the bond's row.

