# One reserve behind a user's bilateral positions (on paper, with a model; 2 December 2026)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status (section 8 was written again after the founder's word on capital held behind): a design on paper and a numerical model (`crates/kpf-protocol/tests/research_reserve_behind.rs`, seven
tests, standard library only). Nothing of scripts is built; read by no reviewer. A choice is marked **CHOSEN
HERE** with its reason. "Step 1" and "step 2" are `DESIGN-BILATERAL-STEP1.md` and `-STEP2.md`; where their later
sections differ from their earlier ones the later hold, and so here.

## 0. The wish, what stands, and what this paper is about

The founder's wish, in the day's words: "Being the counterparty in every market is hard in practice. I want a
pair with Alice in market A and a pair with Bob in market B, and ONE margin behind them." `GOAL.md` begins its
order of work with "one bond behind many accounts".

**What stands and is not reopened.** A gain Alice has not yet paid is not collateral toward Bob: counting it
passes Alice's default on to Bob, and the three carriers of that risk are a clearing party's capital (a
reserve), a fund shared by all (a not-goal) or the counterparties themselves (refused). `GOAL.md`'s amendment
says it: "a user's legs of different markets with different users are not counted together: for that it uses
a reserve."

**The other reading, which this paper examines.** A bilateral position holds of each side only what the OTHER
side was promised: decision 1 of `DESIGN-BILATERAL.md` 13 ("an order asks the maintenance of the other side
unless it says more. What a side brings above it is its own choice of leverage"). A withdrawal's floor reads the
counter margin (`KpfBiAnswerWithdraw` lines 233-254). What a side brings above its counter margin is promised to nobody. So a user
may keep in each position little more than the counter margin and ONE reserve of its own behind all of them: a losing
position is topped up from it, a winning position's gain is withdrawn into it. No counterparty is promised less
than it agreed to, and the user sees one margin. What it buys is not netting of risk: it is **liquidity
pooled**, and a credit risk nobody carries is replaced by a liquidity risk the user carries (section 5).

**What is assumed of the papers written beside this one.**
- `DESIGN-BILATERAL-REST.md` (not yet a file when this was written): several legs between the SAME two, a
  hand-over that additions do not hold off (T29-8), the book, a third party's liquidation, going out of the middle.
  Assumed: a leg added by both signatures (step 2, section 4, `KpfTLegAdd2`) writes the position again as the
  two sign it, with coins in or out; a **mark by both** (the entry struck again at a price both sign, an
  amount out) is that script with no leg. If REST does not carry it, it is one script here (section 10).
- `DESIGN-STATEMENT-HARDENING.md`: a least dispute period of 600 DAA is its choice for reserves. The model is
  run at 50 DAA (live run 34) and at 600.
- `DESIGN-SHARD-SERVICES.md`: its bilateral position with a cover is a fourth length, 216 bytes, whose last 33 bytes are the
  cover's. This paper asks no place of the layout (3.1), so the two do not meet; the watch it designs is who
  runs this paper's loop for a user that sleeps (3.2).
- `DESIGN-COMMITTEE-LIMITS.md`: nothing here bounds a quorum; 3.5 says what a lie reaches through a reserve.

## 1. What the built scripts give a user that holds little in each position

Terms: the testnet's are a maintenance of 5 %, a tolerance of 0.5 %, a fee of 0.5 %, a max delay of 100 DAA, a
dispute period of 50, a bond rate of 10 % (`LIVE-34.md`); "a hundred times" is 0.75 %, 0.25 %, 0.25 %
(`ARCHITECTURE-CLEARING.md` 15.23). A statement's life is the max delay and two dispute periods: 200 DAA.

| | As built | Where |
|---|---|---|
| a side is liquidated | where its due is below the maintenance less the tolerance of the worth (4.5 %; 0.5 %); by the other side's key alone; the position ends, the side has its due less the fee | `KpfBiAnswerClose` 277-280, 299-301; step 2, section 10 (U2) |
| the least a side holds after a withdrawal | the larger of the maintenance and the tolerance (5.5 %; 1.0 %) and the counter margin asked of it | `KpfBiAnswerWithdraw` 233-254, 263 |
| so a side at its withdrawal's floor is from its liquidation | two tolerances: 1.0 % of the worth; 0.5 % at a hundred times | |
| an addition | anyone's, to either side, 0.2 KAS at the least; refused under a statement; held to the position cooldown: two in a row, then one a half max delay | `KpfBiDeposit` 78, 82, 99-104 |
| a withdrawal | the side's own; 0.1 KAS at the least; the side then states nothing for two lives; a bond of twice the greater of the lesser margin and the lesser counter margin at the bond rate; applied a dispute period after it lands | `KpfBiState` 170-184, 215-228; `KpfStmtApply` 113-117 |
| no cure | nothing is added under a stated liquidation; no liquidation is stated over a statement | step 2, 2.3 and section 10 (U1) |
| both sign | the position ENDS; nothing is written under its id | `KpfBiCloseBoth` 84-86 |

## 2. Form 1: the reserve as a habit of the tool (nothing new on chain)

The user's coins are plain outputs of its wallet. One loop over all its bilateral positions, as `executor run` is
one pass over one position (step 2, 6.3):
- **an addition** (`position deposit`) to a position whose due is below a trigger, of what brings it to a target;
- **a withdrawal** (`position withdraw`) from a position whose due is a band above the target, where the side cooldown is free
  and the other side is not left to be liquidated (T29-7's rule of the tool);
- **a liquidation** (`position liquidate`) where the other side is below its own line, before any withdrawal there.

**2.1 What of the built scripts is in the way.**

| | What it does to the loop | Options | |
|---|---|---|---|
| a side cooldown: one statement in two lives | one withdrawal a position every 400 DAA (2,600 at a dispute period of 600); a side that withdrew cannot liquidate the other for as long | (a) leave it; (b) a withdrawal that writes one life | (a): it is U2's bound on holding a position under statements. A hundred times with a period of 600 DAA: the other side's 0.5 % against 95 basis points the log moved in 300 s at the 99th of a hundred: there the loop does not withdraw where the other side holds less than 2 % |
| an addition's floor of 0.2 KAS | nothing at a position of 30 KAS and more (0.7 % of the worth) | leave it | S5's reason stands |
| the position cooldown, and anyone adds | a counterparty's two additions of 0.2 KAS a max delay (to its OWN side: its coins stay its own, T29-2) take the slots the user's addition needs; each slot is a race of two transactions for one output | (a) the tool's additions are whole: one brings the position to its target; (b) a signed addition of the side's own on a clock of its own | (a). In the model an addition delayed by a coin's toss a half max delay changes no headline number (section 5). (b) is step 2's refused option: a side that respends its position at will races the other's statements |
| the withdrawal's bond | twice the user's margin at 10 %: 1.1 % of the worth at the testnet's terms, out of the auto top-up while the statement stands; an auto top-up that cannot post it withdraws no gain | the loop keeps one bond back while any position has a gain | built into the model |
| the dispute period | a gain is in the losing position 140 to 220 DAA after it was seen (690 to 770 at 600) | a mark by both (2.3) | the wait is the form's; the reserve is what bridges it |
| no cure | an addition that lands after the liquidation's statement is refused; the user is liquidated with coins in hand | form 2's cure (3.3) | form 1 holds a trigger far enough |

**2.2 The race, in DAA** (the test `the_race_in_daa`; a feed reading every 20 DAA, an acceptance 30 to 50:
`LIVE-34.md`, 3.3 to 5.2 s):

| | DAA after the price crossed, or the gain was seen | at a dispute period of 600 |
|---|---|---|
| a liquidation lands (nothing is added from then) | 30 to 70 | the same |
| an addition from the wallet lands | 30 to 70 | the same |
| a gain of another position is in the losing one (stated, stood, applied, added) | 140 to 220 | 690 to 770 |
| the next withdrawal of the same position | 400 after the first | 2,600 |

A gain not yet withdrawn never reaches a position before a liquidation lands on it: the reserve must hold what a loss
asks for the time a gain takes to arrive. What the price went in that time, on the log (56.9 hours): over 30 s,
23.6 basis points at the 99th of a hundred, 39.9 at the 999th of a thousand, 60.6 at the most; over 60 s 33.2,
55.6, 98.8; over 300 s 71.0, 123.1, 144.1. Against it: a side at its withdrawal's floor is 100 basis points from
its liquidation at the testnet's terms and 50 at a hundred times. **The DAA are the same at both terms; the distance
halves.** With the trigger at the counter margin (one tolerance from the liquidation) the price goes from the trigger to the
liquidation faster than an addition lands 1.4 to 2.4 times a week at a hundred times, whatever the reserve (section
5); two tolerances out, once in the 1,120 days of the model's eight books.

**2.3 What the counterparty's signature makes instant.** A close by both (`KpfBiCloseBoth`): the position ends in
one acceptance. A mark by both is NOT built: `KpfBiCloseBoth` writes nothing under the id. With it (section 0's
assumption) a gain is in the wallet in one acceptance and in the losing position in a second (60 to 100 DAA),
with no bond and no time written. The loser of that position has no reason of its own to sign: it signs for a
tip, or because it runs the same loop and asks the same of others.

**CHOSEN HERE: form 1 is a command, `two-keep`** (one pass or a loop: additions that restore the whole target;
withdrawals; a liquidation before a withdrawal; one bond kept back; the trigger one tolerance from the liquidation at terms of 5 % and
two at terms for a hundred times), **and no script changes for it**, because the model's saving is already
had by it (section 5), every rule it runs into is a reviewed bound of step 2, and the one script that would
speed it (a mark by both) belongs with the leg added by both.

## 3. Form 2: the reserve as an object

The goal's row: "a clearing party's bond that many accounts refer to, and touch only at its default". Here the
bond is a user's own, and "default" is a stated liquidation on one of its sides.

### 3.1 The object, and where a position names it

- **No place is free in the 183 bytes**: fifteen fields, the last the two side cooldowns (`docs/spec/forms.md`, "A
  bilateral position"). A reserve named in the position is a fourth length (or the 216 of the position with a cover read two
  ways) and a twin or a length list in every script that takes 183.
- **CHOSEN HERE: the position does not name the reserve; the reserve names a key, and serves any bilateral position
  whose side has that key**, because no layout changes; a side's key is there only by its owner's
  signature (an order's placement, or the newcomer's signature of a hand-over: `KpfBiHandOver` line 126; a withdrawal
  nobody disputed changes no key since T29-6); and a hand-over takes the side out of the leaver's reserve by
  itself. A user that wants a position outside its reserve gives it another key.
- **CHOSEN HERE: a reserve is an object under an id of its own**, opened through an anchor as a reserve is
  (`KpfResOpen`: "the shard's id is the hash of its opening"), not under the bilateral registry, because
  `KpfBiDeposit` (110-111), `KpfStmtApply` (127) and every twin ask that the position is the ONE input of its
  id; and nothing a statement writes under a registry is then a reserve.
- Its state: `blake2b(i9(tag) + push(owner) + push(delegate) + i9(top) + i9(most))`: the key it serves; a key
  that may top up for it (the owner's own where none); the target of a top-up and of a cure, in basis points
  of the worth; the most one cure takes, in basis points of the worth. A tag no state begins with (31 is free
  today; the file kinds 27, 29 and 30 of `bilateral.rs` are avoided, as step 2 avoided 27).

### 3.2 A top-up: who, and what the rule reads

No script reads a price. Three rules a top-up from a reserve could have:

| | The rule | What it costs |
|---|---|---|
| A | **anyone, unconditional, up to a cap** (the side's margin no more than `top` of the worth at its entry): coins only move from the user's reserve to the user's own margin | it harms by depletion, and the harm has a beneficiary: the counterparty of one position pulls the reserve into ITS position (it is then paid more at a jump), and every counterparty has that reason, so the reserve is shared out by a race up to the caps: separate margins again, with fees. An unrealised loss is not in the margin's number, so the cap cannot be "below a threshold" in any sense that follows the price |
| B | **a statement** of a price with a dispute period (a kind of its own) | a bond; a position under a statement takes no liquidation and no addition (U1), so a friend's top-up statements hold a liquidation off; a dispute period of waiting where a liquidation lands in 30 to 70 DAA |
| C | **the liquidation's own statement is the price** (3.3): nothing before a liquidation; at its application the reserve makes the side good | the liquidator's fee each time; nothing new to dispute |

**CHOSEN HERE: not A and not B. A top-up before a liquidation is signed: by the owner's key or by the reserve's
delegate** (`KpfTTop2`: from the reserve into a side of the owner's key, the margin no more than `top` of the
worth at the entry after it, held to the position cooldown as `KpfBiDeposit`), **and with the user asleep the rule is
C**, because A turns one reserve into margins shared out by whoever comes first, B makes every top-up a
statement, and a delegate is what U2 already asks of a user that sleeps ("leaves its key with one that does"),
now with a leash: the delegate moves coins from the reserve to the owner's own sides and nowhere else. A
delegate that fails or lies misplaces coins up to the caps; the owner takes them back above its floors.

### 3.3 The cure, which is also the stronger form

A liquidation of side X of key K is stated by the other side as built (`KpfBiState`, kind 3): it says a price, posts
a bond, stands its dispute period, and anyone disputes it. **Applied beside the reserve of K** (`KpfTCure2`,
by anyone, where `KpfStmtApply` would apply it and under the same conditions of time):

- from the statement's own last row (the worth and the gain at the price stated, as `KpfBiAnswerClose` reads them,
  202-258): `raw`, X's margin and gain there; `need = target - (raw - fee)`, the target `top` of the worth
  and no less than a withdrawal's floor;
- **where the reserve holds `need` and `need` is within `most`**: the position goes on as the statement bound
  it, X's margin `need - fee` more; the liquidator is paid the fee the liquidation stated and its bond; the reserve goes
  on with `need` less. X is at its target at the stated price. **Where X was past its margin (`raw` below
  nothing: the `owed` that "nobody pays", `KpfBiAnswerClose` 245-251), the reserve has paid it**: the other
  side's gain stands whole in the position, behind a margin it may take against;
- **where it does not**: the liquidation is applied as stated, and the reserve pays the other side what the pot did
  not, as far as it holds and within `most`.

First come, first served among the user's positions: a cure is one transaction of one position and the reserve.

**CHOSEN HERE: the cure at the application, not when the liquidation is stated and not before**, because a liquidation that
stood its dispute period has had every chance of a dispute (a cure that ended a statement at once would give
a false liquidator its bond back unjudged); the price is said by the party whose interest is against the user's;
and the arithmetic is one the end twin already has. **The liquidator's side cooldown stays written** (two lives, as a
withdrawal's): it has its fee, and faces a side made good to its target; freeing it would let two keys of one owner
keep a position under statements.

### 3.4 What a counterparty may rely on, and what the others lose: the argument, and against it

**The argument.** Bob was promised the counter margin he asked, in his position; every way of section 5 pays him his
gain as far as that counter margin (asserted in the model at every end: no margin's number is ever below the counter margin,
since a withdrawal leaves its floor, an addition adds, and a cure leaves the target). A reserve that pays Alice
first takes from Bob nothing he was promised. Alice's default is not passed to Bob: what is spent is the
user's own coins, never a gain somebody has yet to pay.

**Against it.**
1. *A user that drains its reserve before a loss.* It can, and will: past its margin a cure pays the other
   side more than the user's side is worth, a liquidation is applied 80 DAA and more after it lands, and a
   withdrawal lands in 30 to 50. In the model a user that does so pays its counterparties exactly what form 1 pays (the last column
   of 5.3). So the stronger form pays where the user sleeps or chooses to keep its position.
2. *A wait on withdrawals, so that it can be relied on.* Then it is a promise: a cover of every position of
   the key, with no count of what stands against it (`RESEARCH-UNIFIED-MARGIN.md` 8: "'touched only at its
   default' and 'bounded' do not both hold"), given for no premium, against decision 5 (no cover for now).
3. *A counterparty that asked less because it saw a reserve.* It cannot ask less than the maintenance
   (`KpfOrderMatch`, `max(ask, mmr)`: step 1, 3.2 row 11); what it can do is not ask more. That is a credit
   judgment on coins another may claim first. The tool shows a reserve as "not promised: may be gone".
4. *Two counterparties racing.* A liquidation is right only where the side is below its line, so a race makes no
   false liquidation right; it does make a winner prefer a liquidation (the fee, the reserve first) to a withdrawal (its side cooldown
   written, nothing from the reserve). The fee is the user's cost of holding a trigger too near.
5. *Positions of different committees and terms behind one reserve.* A lie of one market's quorum, or a false
   liquidation nobody disputes in one position, takes from the reserve coins the user kept for another: `most` each
   time, once a statement's life a position. Separate margins lose the position's pot and no more. **This
   widening is real**; `most` and separate reserves for separate committees (separate keys) are its bounds.

**CHOSEN HERE: a counterparty may rely on nothing beyond the position; the owner withdraws coins from its
reserve freely, by one signature, with no wait**, because a wait is a cover without a count (2 above), the
user's own use of the reserve (the cure of its own position) needs none, and whoever wants more than the
maintenance behind a gain asks a larger counter margin (an order's `ask`) or faces a reserve.

### 3.5 Who may deplete it

| Who | How | Bound |
|---|---|---|
| the owner | a signature | none: it is its own |
| the delegate | top-ups into the owner's sides | `top` a position; coins stay the owner's margin |
| a counterparty, by a right liquidation | a cure | `most` a cure; it receives the fee and no more than a right statement gives |
| a counterparty, by a FALSE liquidation nobody disputes | a cure moves `most` into the position; a false close nobody disputes then takes it | once a life a position. As built, an unwatched side loses its margin (step 2, T29-9); with a reserve it loses the reserve too, a cure at a time |
| a lying quorum | every false liquidation is answered "right" | `most` a cure a position, for as long as it lies |
| an attacker with no position of the key | nothing: a cure needs a stated liquidation on a side of the key | |

## 4. Gains flowing back

- **By a withdrawal, as built**: stated, stood, applied; the amount is an output of the stater's KEY
  (`KpfStmtApply` pays entries of flag 1 to a key, 141-143 and 166-167; a ledger note, flag 2, is refused on 183:
  `KpfBiState` 196-199). The loop adds it to the losing position in its next transaction.
- **Straight into the losing position in ONE transaction: not possible as built.** Two positions of one
  registry in one transaction are refused by both scripts (each asks to be the one input of its id); with two
  registries the withdrawal's amount is still an output and the addition's coins an input, so the one transaction
  moves nothing the two do not. It would take a twin of `KpfStmtApply` that writes the amount as an addition to a
  second position of the stater's key, held when stated as T29-6 holds a withdrawal's outputs.
  **CHOSEN HERE: not built**, because it saves one acceptance (30 to 50 DAA) of a wait whose length is the
  dispute period (50 to 600).
- **Where the other side signs** (a mark by both, 2.3): two acceptances, no bond, no time written.
- **Going out of the middle** (REST): a user long with Alice and short with Bob in the SAME market leaves
  both positions and has both margins back. For one market that is the better answer than any reserve (the
  earlier model: 11.0 % of the lines' worth in coins as entered, 4.0 % made few: `research_netting.rs`). A
  reserve is for different markets, which never net, and for one market until the two are made few.

## 5. What the user saves and what it risks: the model

`research_reserve_behind.rs`; compiled alone with `rustc --edition 2021 --test -O`, seven tests, all pass (36 s).
Its assumptions are its header's; the ones that decide the numbers:
- **Prices as the feed moved**: five-minute blocks draw their size from the log's 659 blocks (their
  autocorrelation 0.58 as measured), a move of 10 s from the log's moves so scaled; the model's moves over
  10, 60 and 300 s are within 8 % of the log's at the middle, the 99th and the 999th (asserted within 25 %);
  a day's move is 3.5 %. Markets are tied by a Gaussian copula: only one market was logged.
- A tick of 5 s; an acceptance of one tick, two one time in five; the counterparty's transaction first where
  both land together. A day at a time from fresh positions, 140 days a book; a liquidated position is not entered
  again that day. Nobody disputes; counterparties hold what the user gains and only liquidate.
- **(i) separate**: one margin a position, nothing added or taken. **(ii) the tool**: 5.5 % (1.5 % at a
  hundred times) in each position and a reserve, the loop of section 2 with its delays, the bond and the
  side cooldown. **(iii) the object**: (ii) and the cure of 3.3.
- The frequency: **liquidated once a week over all its positions**. The reserve is the least of a grid (0, 0.5,
  1, 1.5, 2, 3, 4, 5, 6, 8, 12 % of the worth) that reaches it: an upper bound by up to a grid's step.

### 5.1 The coins held in all, of the worth of the positions

| the user's book | the testnet's terms: (i) | (ii) | (iii) | a hundred times: (i) | (ii) | (iii) |
|---|---|---|---|---|---|---|
| two markets, long one and short the other, tied at 0.9 | 11.4 % | **8.5** (5.5 + 3) | 8.5 | 7.4 % | **3.5** (1.5 + 2) | 3.5 |
| two markets, long both, tied at 0 | 10.8 | 9.5 | 9.5 | 7.0 | 5.5 | 5.5 |
| the same, tied at 0.5 | 10.7 | 10.5 | 10.5 | 7.0 | 6.5 | 6.5 |
| the same, tied at 0.9 (one way) | 10.9 | 10.5 | 10.5 | 7.2 | 6.5 | 6.5 |
| four markets, two long and two short, tied at 0.9 | 12.3 | **7.0** (5.5 + 1.5) | 7.0 | 8.1 | **3.0** (1.5 + 1.5) | 3.0 |
| four markets, long all, tied at 0 | 12.1 | 8.5 | 8.5 | 8.4 | 5.5 | 5.5 |
| the same, tied at 0.5 | 11.8 | 10.5 | 10.5 | 8.1 | 7.5 | 7.5 |
| the same, tied at 0.9 (one way) | 12.4 | 11.5 | 11.5 | 8.7 | 9.5 (between 7.5 and 9.5: the grid) | 9.5 |

- **A hedged user holds a quarter to two fifths less at the testnet's terms and about half to three fifths
  less at a hundred times** (asserted for the hedged books). An unhedged user of markets that do not move
  together saves a tenth to a third; of markets that move together, nothing the grid can see.
- **(iii) holds what (ii) holds**: where the loop's trigger is far enough the cure is hardly used (0 to 0.01 a
  day). The cure is not a saving of coins.
- A dispute period of 600 DAA, and a counterparty that holds the user's additions off (two hedged markets):
  the same coins (8.5 %; 3.5 %); at a hundred times the tool is liquidated 0.09 a day at 600 DAA against 0.08.
- **The trigger at the counter margin, at a hundred times** (1.0 % in each position): the tool does not reach the
  frequency at ANY reserve (1.4 to 2.4 liquidations a week: the price outruns the addition); the object does at
  3.0 % in all, with 0.34 cures a day and fees of 0.05 % of the worth a day. Half a point of coins for
  eighteen percent of the worth a year: the trigger two tolerances out is the cheaper way.

### 5.2 How often it is liquidated in one position while its whole position is solvent

"Solvent": the reserve, what is on its way and every open position's margin and gain are together no less than
every open position's maintenance less the tolerance. **By that measure nearly every liquidation of every way is a
liquidation of a solvent user**: in (i) all of them in the hedged books (the other position holds the gain), in (ii)
nine in ten and more. That is the liquidity risk, and separate margins carry it at the highest price. Liquidations a
week over all positions, two hedged markets, by the reserve (of the worth):

| reserve | 0 | 0.5 % | 1 % | 1.5 % | 2 % | 3 % | 4 % and more |
|---|---|---|---|---|---|---|---|
| the testnet's terms, (ii) | 7.7 | 7.3 | 5.4 | 2.9 | 1.3 | 0.15 | 0.05 and none |
| a hundred times, (ii) | 10.6 | 8.2 | 4.0 | 1.6 | 0.6 | 0.05 | none |
| four hedged markets, the testnet's, (ii) | 10.4 | 7.5 | 3.1 | 1.0 | 0.2 | none | none |

A user that holds the counter margins and no reserve is liquidated once a day and more while solvent; the reserve is
what that costs to avoid, and it is small against separate margins (3 % against 5.9 % more in each position).

### 5.3 What its counterparties are paid at a jump

Two hedged markets; (i) 11.4 % and 7.4 %; (ii) and (iii) a reserve of 3 % and 2 % of the worth; a jump against
the user in one tick, after two hours of the day. Of what the counterparties are due, and (in brackets) what
they are short, of the worth of a position:

| a jump of | (i) | (ii) | (iii) | (iii), the user takes its reserve away |
|---|---|---|---|---|
| the testnet's terms: 2 % or 5 %, one market or both | all | all | all | all |
| 10 % in one market | 99.6 % (0.04) | 64.6 % (3.71) | all | 65.8 % (3.58) |
| 10 % in both | 99.5 % (0.05) | 60.3 % (4.14) | 84.6 % (1.60) | 60.7 % (4.10) |
| a hundred times: 2 % in one market | all | 79.2 % (0.45) | all | 79.6 % (0.43) |
| 5 % in one | 99.6 % | 41.7 % (3.06) | 98.8 % (0.06) | 41.8 % (3.02) |
| 5 % in both | 99.3 % | 39.7 % (3.24) | 71.2 % (1.55) | 39.6 % (3.18) |
| 10 % in one | 73.4 % (2.68) | 26.2 % (7.71) | 57.2 % (4.48) | 23.5 % (7.99) |

- **Nobody is paid less than promised in any way**: at every end of every run a counterparty has its gain as
  far as the counter margin it asked (asserted, 5.1's runs and these). Within the maintenance less the tolerance
  every way pays all.
- **The coins the user saves are coins its counterparties are not paid from at a jump.** Separate margins of
  11.4 % pay a jump of 10 %; a counter margin of 5.5 % does not. That is decision 1 at work ("what a side brings
  above it is its own choice"), now chosen by every user that runs the loop: a market of such users pays
  jumps as far as the maintenance and no further, and says so (`DESIGN-BILATERAL.md` 4b).
- The object pays where the reserve holds it and its owner leaves it; first come where both markets jump.

### 5.4 A one-way move in every market

Every market falls against the user for an hour (the test `a_one_way_move_in_every_market`), the same coins
in all in each way (8.5 %; 4.5 % at a hundred times):

| | (i) first liquidated after | (ii) | |
|---|---|---|---|
| all markets alike, two or four | 4.22 % (4.05 % at a hundred times) | 4.20 % (4.05; 4.03) | the reserve empties as the sum of the losses: nothing saved, nothing lost but the last addition |
| the first twice as fast, two markets | 4.22 % (4.05) | 5.28 % (5.08) | the reserve goes where the loss is |
| the first twice as fast, four markets | 4.22 % (4.05) | 6.25 % (6.00) | |

One reserve is never worse than separate margins of the same coins by more than the loop's last addition
(asserted), and is better by what the markets differ. Against a move every market makes together it buys
nothing: such a user needs the coins, in any way of holding them.

## 6. Is form 2 worth building beside form 1

| | Form 1 (the tool) | Form 2 adds |
|---|---|---|
| coins | the whole saving of 5.1 | nothing |
| a user awake, its loop running | not liquidated beyond the frequency | nothing |
| a user asleep | liquidated at the first crossing: the fee, and its position gone | a delegate on a leash tops it up; without one a liquidation is cured for the fee and the position stays |
| the counterparty at a jump | the pot | the reserve, where its owner leaves it |
| new on chain | nothing | three scripts (about 4.6 kB), an object, a tag; an unwatched false liquidation reaches the reserve `most` at a time |

**CHOSEN HERE: form 1 first, alone, because it already holds the capital behind** (3.0 of 8.5 points, where
separate margins hold 5.9 more in each position) **and asks nothing new; the object is designed once, as the
reserve of section 8's dial**, after REST's hand-over and several legs and the hardening paper's payout limit are
decided, because each of its scripts carries their patterns. By itself, for a user, the object buys sleep
(the delegate and the cure), not coins. The stronger form of this section is a payment by leave, no promise;
the promised kind is section 8's rows 3 and 4, where the reserve is named and counted.

## 7. Against a reserve

| A user | Better served by | Why |
|---|---|---|
| few markets, directional or two hedged positions, up to about twenty times | a reserve behind bilateral positions | no clearing party's capital to find, no fee on what it holds, and a false statement on ANOTHER user's position reaches nothing of its (a reserve-backed position's gain is a ledger note on the reserve's one pool of coins: `ARCHITECTURE-CLEARING.md`, "A statement nobody disputed reaches the shard", X13) |
| many legs that offset across markets | a reserve | one requirement on what the legs come to together, and a gain is margin for the other legs at once, with no dispute period between them. Two hedged positions ask there the entry's 5.5 % of each leg and the hedge's residue (not modelled here) against 8.5 % here and 11.4 % apart |
| a hundred times in several markets | a reserve | here 1.5 % a position and a loop that must win every race; a watcher gone for a minute is a liquidation |
| one that must be paid past the other side's margin | a reserve | its capital and its requirement; here the pot, and a reserve by leave |
| one that will not rest on a clearing party staying | bilateral positions | nothing in the middle |

What the two share: the committee and its limits; statements, bonds and somebody who disputes in time; the
price grid; the book; the tool's loop (`executor run` and `two-keep` are one habit).

## 8. A reserve as a user of this form: one dial, from the counter margin in the position to everything behind

The founder's questions: with a reserve as counterparty there is no small vault inside the position, only capital
at the back; will ONE position form hold both? And the founder's word on this paper: "separate boxes lower
capital efficiency, so the idea of holding the capital BEHIND is important to me; I would like it developed so
that both are had together." Today's reserve-backed position (171 bytes) holds the user's margin alone; the reserve's
second number is what the position owes it; a gain is paid by a ledger note from the reserve's one pool of coins. The user is paid as far as that reserve holds.

**Two things no form escapes, and they are two things.**
1. *A promise needs its coins unless it nets by contract.* A reserve that sets aside each position's part is
   capital exactly as margins are (`RESEARCH-UNIFIED-MARGIN.md` 8a). Capital falls only by a ledger that nets a
   party's two sides of ONE market (a reserve's requirement on net and gross: 17.8f). Where coins sit changes
   no sum.
2. *What leaves without a wait is what a lie nobody disputes takes* (`DESIGN-STATEMENT-HARDENING.md` 2.5: "no
   payout limit tells an honest payment from a false one"). Where coins sit decides this, and nothing else does.

So what a position holds of a party need not be "the margin". It need be no more than a **guard**: the most
that may leave in one dispute period. Everything else is behind, in one reserve the position names, and
reaches the position by a rule that is bounded (a guard a period a position; the reserve's payout limit in all),
or at once where the reserve's owner signs. A bilateral position as built and a reserve-backed position are two ends of one dial:

| The point | In each position | Behind | A user, two / four hedged markets (5.1) | A clearing party, 40 users of 1,000 KAS: balanced / 70 % one way | A lie nobody disputes takes at the most | An honest winner after a jump of 10 % | The counterparty was promised |
|---|---|---|---|---|---|---|---|
| 1. bilateral positions as built, separate | every coin | nothing | 11.4 / 12.3 % | 4,560 / 4,560 (11.4 % in each) | the pot | a dispute period (15 to 75 s) as far as the pot; past it nothing | the counter margin, in the position |
| 2. the guard is the counter margin; a reserve of the party's own, not named (sections 2 and 3) | 5.5 % | a buffer, promised to nobody | 8.5 / 7.0 %, of it 3.0 / 1.5 behind | 2,200 / 3,080, of it 0 / 880 behind | the pot; with the object, `most` a life more | as row 1; past the pot by the owner's leave | the counter margin, in the position |
| 3. a guard of two tolerances; a NAMED reserve that sets aside the rest of each counter margin (a count, no netting) | 1.0 % | the rest of every counter margin, counted, and the buffer | 8.5 / 7.0 %, of it 7.5 / 6.0 behind | 2,200 / 3,080, of it 1,800 / 2,680 behind | the other side's margin and a guard; then a guard a period a position, within the reserve's payout limit | the guard in a dispute period; the counter margin's rest at a guard a period (4.5 periods), or at once where the owner signs; past the counter margin nothing | the counter margin: a guard at once, the rest by count, at a pace |
| 4. the same guard; the named reserve held to a ledger (net and gross a market) | 1.0 % | a requirement, and the buffer | no less where the markets differ (a one-sided leg is asked 8.63 %); two sides of ONE market 6.26 % of one side | **1,252 to 1,652 / 2,132 to 2,532** (the guards counted toward the gross, or beside it: not established) | as row 3 | as row 3, and past the counter margin as far as the requirement holds: 1,600 KAS net out of 2,132 at 213 at once and 43 an hour is a day and a third, or at once where the owner signs | a guard, and a rule (the requirement, a call) |
| 5. the reserve-backed position with the hardening paper's payout limit (10 % at once, 2 % an hour) | nothing of the party's | everything | (a user is its customer) | 1,252 / 2,132 | the user's margin; of the reserve 12 / 26 / 58 % in 1 / 8 / 24 hours | on the feed's path 6 % of the epochs wait, 1.7 h at the longest, users long (61 %, 11 h, users short); after the jump as row 4 | a rule |
| 6. the reserve-backed position as built | nothing | everything, no payout limit | | 1,252 / 2,132 | the whole reserve, for a bond of the position's pot's rate (X13) | a dispute period, all of it | a rule |

- **(a) What a false statement takes** falls from the whole reserve (row 6) to the position's pot and a bounded
  pace (rows 3 and 4): the lie is in a position, where its two users watch, and one position withdraws no more than
  a guard a period however large the reserve's payout limit is. Row 5 bounds the reserve and not the position.
- **(b) The capital is the ledger's, not the place's.** Rows 2 and 3 ask a clearing party 1.76 and 1.44 times a
  reserve's requirement because each counter margin has its coins; row 4 asks what a reserve asks and at the most 400 KAS
  of guards more (the test `a_clearing_party_as_a_user_of_this_form`). For a user of DIFFERENT markets no
  ledger nets anything: its saving is section 5's (the buffer pooled), and rows 3 and 4 move 4.5 points of each
  position behind without changing the sum.
- **(c) What the user of a clearing party gives up** in rows 3 and 4 is speed past the guard, not the sum: a
  gain within the guard is its own withdrawal from the pot; beyond it, the reserve's pace, or at once where the
  party signs. The netting of its legs across markets inside one position stays (several legs between the
  same two: REST's part 1). What it gains is (a).
- **(d) Of the reserve's machinery**: no longer needed are a ledger note for every gain (within the guard a gain is a
  withdrawal from the pot; a ledger note is what the payout limit did not yet pay), the 171-byte form (one layout: the 183
  and the reserve's id, 216 bytes, which `DESIGN-SHARD-SERVICES.md` already asks for a cover: to be made one
  with it), and the owner's signature at an entry where the gate is a rule. Still needed: the ledger, the
  entry's gate and the call (they are what makes "behind" a promise), so one entry a max delay a reserve
  stays, and many reserves with it; the committee, statements, the watch; option and spot legs.
- **What the pace costs a user that loses**: nothing of its own. A side whose named reserve holds its line is
  not liquidated: the liquidation is applied beside the reserve (3.3's cure, with no fee owed where the coins were
  counted). The race of section 2 is then the reserve's, once, not each position's.

**CHOSEN HERE: for a clearing party, row 4; for a user, row 3 once the object exists and row 2 by the tool
until then** (it already holds 3.0 of 8.5 behind). **The reserve-backed form is not retired; it is moved along the
dial**: the hardening paper's payout limit first (row 5: the same bucket, in the same ledger), then the guard and
the one layout. Reasons: row 4 is the only point that has a reserve's capital AND a bound on a lie that is of
the position; a guard of two tolerances is what section 5 found a loop does not lose (a side two tolerances
from its line was outrun once in 1,120 days); and a user's row 3 is the same scripts with a count for a ledger.
**What it asks** (section 11): a position that names a reserve; the reserve as a reserve's object with the
payout limit's two numbers; a refill by anyone, a guard a period, held to a time written in the position (the
position cooldown's place); an end and a withdrawal applied beside the reserve, paying past the pot within the
payout limit and writing an IOU; a withdrawal by anyone where a party's gain goes to its named reserve
(8a, 3: "needs no signature"). **Not established**: the guard's size by a model of its own (the period, and
honest waits WITH a guard: the hardening paper's table is of no guard); whether guards count toward the
requirement on the gross; whether one 216 serves a cover's serial and a reserve's id; the call's replacement
(`KpfResCallClose` is the heaviest script and stays); what a clearing party's loop does at forty positions and more.

## 9. What the founder is told

1. "One margin" here means: you keep little more than the promised counter margin in each bilateral position, and ONE auto top-up of
   your own behind all of them; a program moves coins from the auto top-up to a losing position and gains back into it.
2. It does not mean your gain with Alice counts toward Bob. A gain is coins only after it is withdrawn (15 to
   75 seconds); until then the auto top-up bridges. Everything netted at once is a reserve.
3. It needs nothing new on chain. It is a command over what steps 1 and 2 built.
4. Hedged across two markets you hold 8.5 % of the worth where separate margins ask 11.4 % (the testnet's
   terms); at a hundred times 3.5 % against 7.4 %. Across four hedged markets 7.0 against 12.3, 3.0 against 8.1.
5. Unhedged in markets that move together you save nothing: the auto top-up empties as the sum of the losses.
6. Without the auto top-up, the counter margins alone are liquidated about once a day while your whole position is sound.
7. At a hundred times the program must add before the liquidation lands (3 to 7 seconds): it keeps 1.5 % in each
   position, not 1.0 %. Closer than that it loses the race once or twice a week whatever the auto top-up holds.
8. Your counterparties are paid what they were promised in every case. Past that they are paid less than by
   fat margins: a jump of 10 % pays them 65 % where separate margins of 11.4 % pay all.
9. An auto top-up as an object on chain saves a user no further coins: it is for sleeping (a keeper tops you up; a
   liquidation is cured for its fee). Its larger use is the next line.
10. Capital behind, for a clearing party too: one dial. In each position only a guard (1 %: the most a lie
    takes at once), the rest in one reserve held to a reserve's ledger: 1,252 to 1,652 KAS for 40 users where
    counter margins in every position ask 2,200, and a lie takes a guard a period, not the reserve.

## 10. Open for the reviewer

1. Is "found by the side's key" (3.1) enough, or must a position consent to a reserve reaching into it (a
   cure makes a position go on that its liquidator stated the end of)?
2. Does the cure at the application (3.3) leave any state in which the liquidator is worse off than its liquidation
   applied: its side cooldown written for two lives, facing a side at its target?
3. Should the cure strike the entry again at the stated price (the position then says the margin it has), at
   the cost of a second chain in a liquidation's rows, or leave the entry as here?
4. Is `most` a cure the right bound on what an unwatched false liquidation or a lying quorum takes (3.5), or should
   the reserve carry a payout limit a period, as 15.29's?
5. Is a delegate that may only move coins to the owner's sides (3.2) safe against a delegate that is the
   counterparty of one of those positions?
6. Is free withdrawal (3.4) right, or should a short wait (a statement's life) be had and called what it is?
7. The model's counterparties only liquidate. Does a counterparty that withdraws, disputes for a bond, or holds the
   position cooldown change 5.1 by more than the variant run says?
8. The model's one frequency (once a week, a day at a time from fresh positions) and one log of 57 hours with
   no day of news: which number of section 9 would a day of news move most?
9. Should `two-keep` refuse to run where the trigger is nearer the liquidation than the price went in an
   acceptance at the 999th of a thousand (26 basis points in 10 s on this log)?
10. Section 8: is a guard a period a position, inside the reserve's payout limit, a bound that holds (a refill
    by anyone, held to a time in the position), and is the guard part of the requirement on the gross or
    beside it? Is the counter margin "a guard at once and the rest by count, at a pace" still decision 1's promise?

## 11. What changes in which script

| | Script | What | Size (estimate, from the pattern it carries over) |
|---|---|---|---|
| existing, unchanged | `KpfBiDeposit`, `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerPrice`, `KpfBiHandOver`, `KpfBiCloseBoth`, `KpfOrderMatch`, `KpfStmtApply`, `KpfStmtDisputePoint`, `KpfStmtAnswerRow` | form 1 uses them as they are | 549; 1,952; 1,979; 2,412; 1,599; 678; 420 |
| changed | none | | |
| new, form 1 | none on chain. The tool: `two-keep` (the loop; `--trigger-bps`, `--target-bps`, `--purse`), in `bilateral_cmds.rs` | | |
| assumed of REST | a mark by both (`KpfTLegAdd2` with no leg, or `KpfTMark2`): both sign; the position again with its entry at the price signed and an amount out; same keys, terms and counter margins | 2.3 | about 1,100 (`KpfTLegAdd`, 1,059); its transaction about 1.8 kB |
| new, form 2 (not now) | `KpfTReserve2`: `open` through an anchor (the owner signs), `fill` (anyone, 0.2 KAS at the least), `out` (the owner signs; the reserve again or its end) | 3.1 | about 1,000 (`KpfResOpen` 789 and an addition); 6 to 9 arguments |
| | `KpfTTop2`: the owner or the delegate signs; the reserve and one bilateral position; the side's key the owner's; the margin after it within `top` of the worth at the entry; the position cooldown as `KpfBiDeposit` | 3.2 | about 1,100 (`KpfBiDeposit` 549, a second slot, a signature, the leg's worth); about 14 arguments; its transaction about 2.2 kB |
| | `KpfTCure2`: a stated liquidation (kind 3) applied beside the reserve of the liquidated side's key; the two outcomes of 3.3 | 3.3 | about 2,500 (`KpfStmtApply` 1,579 and the end's arithmetic of `KpfBiAnswerClose`); the reserve's four fields shown as one argument so that the entry stays near `KpfBiAnswerClose`'s 20 (118 of the stack's 244; `KpfOrderMatch` went past at 24); its transaction about 4.5 kB (a liquidation's end answered is 4,016) |
| asked by section 8's rows 3 and 4 (a direction; after the hardening paper's payout limit) | the position at 216 bytes, the 183 and `push(reserve id)`: the seven scripts that take 183, by a list of lengths or twins (as `DESIGN-SHARD-SERVICES.md` counts for its cover); the reserve: `KpfResOpen`'s object with the payout limit's two numbers in its ledger (the hardening paper: some 100 bytes more, 80 a payer); `KpfTRefill2` (anyone: the guard back to its level from the named reserve, once a period by the position cooldown, within the payout limit); `KpfTCure2` grown into the end and the withdrawal applied beside the named reserve (past the pot within the payout limit, an IOU); `KpfBiState`: a withdrawal by anyone where the amount goes to the side's named reserve; the ledger's gate where a party's order is matched (REST's step 3) | 8 | `KpfTRefill2` about 1,300; the end beside the reserve about 2,800; the rest as their papers say |
| not built, and why | a withdrawal paid into another position in one transaction (section 4); a top-up by anyone with no signature (3.2, A); a top-up as a statement (B); a wait on withdrawals (3.4) | | |

## The review of this paper, and what it changes (2 December 2026; one reviewer, with the model run and changed; P1 to P12)

**Where this section and the sections above differ, this section holds.** The reviewer reproduced every
number of the model; its own variants are kept in no file of the repository.

**Verdicts.**
- *The premise* ("what a side brings above its cushion is promised to nobody"): true to the letter of the
  scripts, and misleading as said. **The saving is jump risk moved onto the counterparties**: they agreed a
  least, not what they could see in the account (P1).
- *Form 1, the tool, first*: yes. The saving survived every change tried. It needs a farther trigger, a way
  for gains by a hand-over, and the jump risk said plainly. **Where one pot is to be had (one counterparty for
  both legs, or a shard), one pot beats it** (P5).
- *Form 2, the object*: not worth scripts as designed (P2).
- *The dial*: a sound way to say the trade; not yet one form (P4, P10).

| | | What is wrong | Corrected |
|---|---|---|---|
| **P1** | high | A winner is paid from the whole pot (`KpfTStepLiq2`), and the tool takes exactly that surplus out. "Never below the cushion" is an identity of the model, true of any behaviour. The share of a winner's due paid at a jump falls (the table below), and it falls the same way for the user's own winning legs once others run the tool. Live run 34's margins were 3.7 times the cushion | The saving is called a transfer of jump risk. The board shows an account's ASK, not today's margin. `ask` is the right lever, and it cancels the saving one for one wherever it is used |
| **P2** | high | The object's cure loses a race: `KpfTChangeSettle` (anyone) applies the same stated step, and an account that does not name the reserve cannot refuse it. Whoever lands first decides; the stepper prefers a plain end unless the user is past its margin. Where the cure lands only where the stepper gains, the object at a hundred times is reached at NO reserve (1.7 to 1.85 steps a week) where the paper had 3.0 %. Two cures on one reserve in a block conflict; anyone's fill of 0.2 KAS changes the reserve's outpoint; and the stepper stays two lives in a position it stated the end of | Only the branch that "pays what the pot did not" is kept. A cure that goes on asks consent at the order and a window at the settle: the account names the reserve |
| **P3** | high | The model's loop reacts every 5 s; a watch's round was measured at 17 to 35 s. With a round of 0 to 35 s: at the testnet's terms the tool's target is not reached, and a hundred times asks a reserve of 6 % | The trigger is set from the round and the acceptance (the log's 99.9th: 39 to 56 basis points over 30 to 60 s): two tolerances at the testnet's terms, four at a hundred times: 9.5 % against 13.7 apart, and 5.5 % against 9.6. Section 9's numbers said again |
| **P4** | high | Honest winners wait at the ALLOWANCE's pace, not the guard's (a lie and a payment move at one pace). Row 3 (a user with 150 KAS behind): the cushion's last 45 KAS take about ten hours. Row 4 (a clearing party, 70 % one way, a jump of 10 %): 26 to 54 hours. **"A guard at once and the rest at a pace" is not decision 1's promise: it is a new decision.** Guards sit beside the gross requirement: 1,652 and 2,532 KAS. Row 2 is understated: losers are topped up before gains arrive, about 2,800 to 3,000, not 2,200 | Said so; the founder decides whether a wait of hours to days after a jump is acceptable for what a lie can then take |
| **P5** | high | **One pot beats one reserve.** One account holding both legs asks 6.0 % at the testnet's terms and 1.9 % at a hundred times for the same weekly frequency, against 8.5 and 3.5 for the reserve and 11.4 and 7.4 apart; no loop, no race, and counterparties paid from a netted pot. It exists as the gather of `DESIGN-BILATERAL-REST` (one counterparty) or as a shard (a fee, a shard's risks) | The founder is told: one counterparty or a shard first; the reserve where Alice and Bob must stay apart |
| P6 | medium | A take disputed with no citation in time lapses (bonds back, the stater's time written); at a dispute period of 50 DAA a citation (about 40 s) never comes in time, so a counterparty blocks takes for fees. Every take disputed: 9.5 % and 5.5 %, and over several days the reserve must carry the losing leg's drift | The tool sells the winning side by a hand-over (no statement); accounts of several days modelled |
| P7, P8 | medium | Every jump against the user above 1 % steps the tool: with a jump day in fourteen, a floor of about 0.25 steps a week at any reserve. Stepped once a week, separate margins pay 13.5 % of worth a year in steps' fees and the tool 2.0 %: the reserve saves coins AND fees. The saving grows at lower frequencies | A monthly target: 13.7 to 8.5 and 9.6 to 4.5; a quarter: 15.7 to 9.5 and 11.3 to 4.5 |
| P9 | medium | The reserve's bounds are of one act, not of a rate; a delegate that is also a counterparty tops up its own account and never disputes its own false close | An allowance a period on the reserve |
| P10 | medium | "Moved along the dial" shares the account's layer alone (the 216-byte layout, the seven scripts that take 183 bytes); the reserves' kinds (a count against books, the gate, the call) and the notes are not shared, and no script converts a covered account: three forms during the move | Said |
| P11, P12 | low | Tag 31 is `DESIGN-BILATERAL-REST`'s offered side; the mark by both is its `KpfTAgree2`; its watch's loop and stepping delegate to be one with `two-keep` and this delegate. Four of the model's checks cannot fail | |

**The share of a winner's due that is paid at a jump against the user** (two hedged markets; separate margins /
the tool / the object / the object with the reserve withdrawn first):

| the jump | the testnet's terms | a hundred times |
|---|---|---|
| 2 % | all, each way | 100 / 79 / 100 / 80 |
| 5 %, one market | all, each way | 99.6 / 42 / 99 / 42 |
| 10 %, one market | 99.6 / 65 / 100 / 66 | 73 / 26 / 57 / 24 |
| 10 %, both markets | 99.5 / 60 / 85 / 61 | 74 / 22 / 38 / 22 |

**What the founder is told, corrected** (section 9's lines 4, 7, 8, 9, 10): "8.5 % against 11.4, and 3.5 %
against 7.4, if the program runs every few seconds; with a real loop 9.5 % and 5.5 % at a monthly target; **if
one counterparty or a shard holds both legs: 6.0 % and 1.9 %**." "Keep the trigger 1 % from the step at both
terms." "Counterparties get the promised least alone: a jump of 10 % pays them 65 %, and at a hundred times a
jump of 5 % pays 42 %. **The same is true of you when your counterparties do this.**" "A step is cured only
where the cure lands before the stepper applies the step itself." "The dial is a direction, not a design: after
a jump of 10 % users wait about one to two days for what is beyond the guard."

