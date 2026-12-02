# Research: a reserve that asks nothing of its owner

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Notes of a research asked by the founder after the amendment of `GOAL.md` of 2 December 2026: "users are active,
a shard is passive". Nothing here is built. A reserve that takes entries by rule is the clearing party's way of running a reserve (`NAMING-AUDIT.md` section 9, 2). The numbers are of a replay of the feed's log (a Python script in the
session's scratch folder, not kept) and of a model, `crates/kpf-protocol/tests/research_passive_reserve.rs` (five
tests; standard library only; run alone with `rustc --test -O`). Every number says what it is of; every claim
about the repository says where.

## 1. The question

The original first row of the goal (one position, one risk number) holds only in a reserve since the amendment:
"a user that wants all it holds counted together uses a shard" (`GOAL.md`, amendment; `DESIGN-BILATERAL.md` 13,
decision 2). Anyone gets everything netted only where there are many reserves, and there are many only where
keeping one is cheap. What would a reserve be that asks nothing of its owner once it is opened: no signature at an
entry, no hedge, no watching?

Excluded from the start, as `GOAL.md` lists them under "Not goals": a funding rate computed from the total open
interest; an insurance fund shared by everyone; one pool that every trade touches; an operator, an admin key, or
a party that must be trusted to stay.

## 2. What a reserve's holder does today

| Act | Where |
|---|---|
| Signs every entry first; the user signs last and lands it (`KpfBackedOpenLeg`, kind 10) | ARCHITECTURE-CLEARING 14.3 |
| Signs only prices well within the tolerance on either side, and spends an output of its own where the entry has not landed (else its signature is a leg the user may book at any time within the max delay) | 14.3, 14.7 |
| Says each leg's holding fee a day, agreed by both signatures; "no rate of a shard, no rate of a market" | 15.19 |
| Carries its net or hedges it at a venue, paying the venue's funding | 15.19 ("Why") |
| Keeps stock on the book (positions of round sizes offered both ways) and bids for what users hand back | 15.16 |
| Takes offered positions within a spread (`--spread-bps`, 100 by default) and a cap (`--take-max`, required) by its loop, `executor run --jobs take` | `crates/kpf-cli/src/reserve_cmds.rs`, `exec_offers_cmd` |
| Withdraws above the upper level; adds coins to a reserve that is called | 13 ("The form"), 14.5, 14.6 |
| Asks the committee for a bucket each season and pays its rent (on paper) | 15.29, the fourth part |

What it does not do, and anyone does for a fee: apply statements and ledger notes, liquidate positions, state a call, close the
positions of a called reserve at the call's prices (14.7; the loop's other acts, `reserve_cmds.rs` `exec_keep`). Under the amendment a reserve is
also "where nobody is on the other side" (`DESIGN-BILATERAL.md` 13: the third step is "a reserve's holder taking an
order nobody matched").

## 3. What was measured, and the model

**The replay** (`run/feedlog/oracle.jsonl`): 17,817 readings of XAG/KAS, a reading every 10.24 s at the middle
(one gap of 22 s), 29 November 09:10 to 1 December 11:58 UTC, 50.8 hours, a range of 8.2 %. Over 10 s the
middle move is 1.9 bp and the most 51.7; over 300 s, 11.5 and 143. The variance over 300 s is 1.02 times thirty
of 10 s: steps of 10 s drawn apart make days that move as the log's did (3.6 % a day). No day of news is in it.

**The model**: one market; a reserve of 100,000 KAS that never adds, withdraws or hedges; the ledger, the gate (17.8c)
and the call (14.6) as the paper has them; the rates of 17.8f. A step is 10 s, drawn from the log's moves at 25
points (`MOVED_10S`; centred: the log fell 3.2 %, and a drift is not what is asked). A grid time is a step and a
max delay one grid time (15.23 has grid times of 2 s in a max delay of 10 s: five grid times, not two). Users: ordinary ones (one
in about eight steps, 100 to 500 KAS, held 24 hours on average, entering where the cost is below what each would
pay, drawn evenly from 0 to 40 bp; posting twice what an entry asks); arbitrageurs, who take the side that lessens
the reserve's net where the entry pays them 15 bp; and **choosers**, who look at every grid time, state the grid time before
having seen the price now, and enter at the entry cap, up to a hundred times a grid time (one a block: an entry spends
the reserve, 17.8e), while it pays them. Users state prices in their own favour within the tolerance less a safety
of 16 bp (two readers of one grid time were 15.5 bp apart at the most: 15.23), where the check is two-sided. 64 paths
of five days each (320 path-days), the second of each pair with the first's moves the other way. Results are
given **by the rule** (what the spread, the lean, the band and users' choices move; the price on the ledger is
nothing on average and is set aside) and **with the price** (the days' spread, the worst day). Every assumption
is in the file's head.

## 4. Entry by rule, not by signature

**What the rule reads.** No script reads a price: a statement says one, and it is right where it is within the
tolerance of the committee's, **on either side** (`price_right_at`, `crates/kpf-protocol/src/thin.rs`). A rule
entry is therefore "the leg's entry is the price the statement says, plus a spread and a lean", held in the
entry's script, with the said price open to dispute. The grid time (15.23) gives the price a time that two honest
readers agree on within 7 bp at the 99th of a hundred.

**What a user can choose.** (a) The grid time: "a statement's prices are of a time up to the max delay before it
landed, which whoever states picks" (14.7); 15.23 leaves "a price as old as a tick and a max delay, which a stater
chooses to use or not". (b) The price within the tolerance, where the check is two-sided: the tolerance less the
readers' disagreement, 34 bp at the runs' terms (0.5 %) and 9 bp at a hundred times (0.25 %). (c) In a silence,
to end its own entry for nothing where it went against it (14.3: "a price nobody answers ends the entry at
nobody's cost"). (d) When to send.

**The stale-price option on the log** (every reading a start, 17,813 starts; an entrant that sees the price L
seconds after the grid time it states, and enters, long or short, where the move is more than the spread; L of 2 and
5 s are the 10 s moves scaled by the square root of time, the log having nothing finer, and 15.23's one measure
of 2 s says that is some 15 to 20 % low). Loss of the reserve a look, in bp of the leg's worth; the share of looks
that enter in brackets:

| spread | L = 2 s | 5 s | 10 s | 20 s |
|---|---|---|---|---|
| 0 | 1.20 (97 %) | 1.90 | 2.69 | 3.99 |
| 2 | 0.24 (18 %) | 0.67 (34 %) | 1.27 (47 %) | 2.39 (62 %) |
| 5 | 0.032 (1.8 %) | 0.16 (6.9 %) | 0.44 (15 %) | 1.10 (28 %) |
| 10 | 0.003 (0.12 %) | 0.024 (0.8 %) | 0.096 (2.5 %) | 0.33 (7.3 %) |
| 25 | none | 0.0007 | 0.0034 (0.07 %) | 0.023 (0.3 %) |
| loss a leg that enters, at 5 / at 10 | 1.75 / 2.16 | 2.29 / 3.06 | 2.94 / 3.81 | 3.91 / 4.50 |
| a spread no look in the log passes | 23 | 37 | 52 | 54 |
| a spread one look in 1,000 passes | 10.5 | 16.6 | 23.5 | 33.4 |

**The spread that makes it nothing** depends on how many looks a chooser has for each ordinary entry that pays
the spread whole (the spread at which what ordinary entries pay equals what choosers take, in bp):

| looks of a chooser for an ordinary entry of the same size | L = 2 s | 5 s | 10 s | 20 s |
|---|---|---|---|---|
| 1 | 0.7 | 1.1 | 1.5 | 2.2 |
| 10 | 2.1 | 3.4 | 4.8 | 6.9 |
| 100 | 4.4 | 7.0 | 9.9 | 14.1 |
| 1,000 | 7.7 | 12.1 | 17.1 | 24.5 |

A passive reserve cannot bound that ratio: a chooser looks at every grid time and enters as often as a block lets it.
Two more measures: with several grid times in a max delay the best of them is worth more than the one L back (spread
5: 1.20 against 1.10 over 20 s, 2.03 against 1.72 over 30 s, on the 10 s grid); and every user, chooser or not,
takes the better of the grid times it may state at entry and at close, worth 1.35 bp each over 10 s (2.0 over 20 s).

**What the band does to a chooser** (the replay; a chooser that enters on a 10 s stale move above the spread,
its entry checked on the reserve's side, and closes as built: the better of two grid times, a price in its favour by the
tolerance less 15 bp, the band of twice the tolerance on a gain; 17,000 to 450 round trips a cell). Its mean
result a round trip is between +0.06 and -4.2 bp where it closes within ten minutes, and -4.3 to -14.5 bp where it
holds one to six hours, at every spread from 0 to 10 and at tolerances of 50, 25 and 10 bp. **The band of 14.9 is
what deters a chooser today**, for a price: every winner gives up to twice the tolerance of its worth.

**The model, users of both ways alike** (what the rule takes a day, of the reserve's capital; 320 path-days a cell;
no jump):

| form | spread 2 bp | 5 | 10 | 25 | 50 |
|---|---|---|---|---|---|
| stale grid time, two-sided, the band | -6.06 % | -3.60 % | -2.01 % | -0.21 % | +0.47 % |
| stale grid time, one-sided, no band | -16.8 % | -16.0 % | -6.8 % | -0.43 % | 0.00 % |
| next grid time, one-sided, no band | +0.03 % | +0.11 % | +0.21 % | +0.28 % | 0.00 % (no user pays it) |
| next grid time, one-sided entry, close as built | +0.39 % | +0.43 % | +0.47 % | +0.39 % | 0.00 % |

- **Two-sided**: a spread below the tolerance less the safety pays whoever enters. Arbitrageurs entered 422 times
  a day at 5 bp with no lean to pay them; users' choice at entry cost the reserve 54 bp of the worth entered, the
  band gave back 60 and the close's bias took 32. At a hundred times the same form loses 1.45 % a day at 5 bp,
  0.58 % at 10, and gains 0.28 % at 25.
- **Stale and one-sided, no band**: choosers entered 56,752 times a day at 5 bp (288 times the capital a day,
  +5.7 bp each) and the reserve lost a sixth of its capital a day. A cap of 5 % of the holding a grid time leaves a loss
  of 2.2 % a day; a lean of 20 bp with it, 2.1 %. With no choosers the same rule earns +0.07 % a day: the loss is
  theirs alone.
- **Next grid time**: the user's request is priced at the first grid time after it lands, which it has not seen. No chooser
  has anything to see; what is left of users' choosing is the close's grid time (1.0 bp of the worth entered).

## 5. A rate that leans against the book's skew

**Two places to lean.** The entry's price: `e = p (1 + d s + k n)`, `n` the users' net worth after the leg over
what the reserve holds, so that a long pays more and a short less while users are long, and the side that lessens
the net may enter better than the price at the grid time. Or the holding fee: `fee + max(0, d k' n)` a day, fixed at the entry,
never below nothing ("never paid to a user", 15.19, held 1): it charges the side that adds and pays nobody.

**Why a reserve's own net is not the not-goal.** The not-goal is a rate from the **total** open interest: a sum
over every user of a market, which is an object every trade would touch. A reserve's net is a sum over the legs
whose other side is that one reserve's coins; it sits in the reserve's own rows (13, "The form": four rows of net and
gross units), which every entry already spends (13, N1; 17.8e: "an entry and the applying of a note spend the
reserve, one output"); no other reserve and no bilateral position reads it; a user that dislikes it goes to another reserve
or to a bilateral position. It is a quote on one party's stock, as a market maker skews its own, and it is fixed at
the entry rather than paid between all longs and all shorts. It does reverse 15.19's choice of "no rate of a
reserve", as a term the reserve says when opened. It would become the not-goal in effect if one reserve held every leg
of a market (section 6).

**The model** (next grid time, one-sided at entry and close, no band, spread 5 bp; a lean of `k` bp for a net equal
to what the reserve holds; a day, of the capital; the requirement is the upper level of 17.8f, `gross_rate_up`,
over what the reserve holds; 320 path-days a row):

| users long | lean | by the rule | a day in twenty below | worst day | net, mean / most | requirement, mean / most |
|---|---|---|---|---|---|---|
| 50 % | none | +0.108 % | -1.93 % | -7.13 % | 0.18 / 1.12 | 7.1 % / 11.9 % |
| 50 % | price, 25 bp | +0.100 % | -1.04 % | -4.08 % | 0.10 / 0.86 | 6.6 % / 10.0 % |
| 65 % | none | +0.108 % | -5.08 % | -12.41 % | 0.63 / 1.72 | 9.7 % / 16.9 % |
| 65 % | price, 10 bp | +0.122 % | -3.01 % | -7.95 % | 0.42 / 1.33 | 8.2 % / 12.8 % |
| 65 % | price, 25 bp | +0.114 % | -1.85 % | -5.34 % | 0.28 / 1.01 | 7.2 % / 11.0 % |
| 65 % | fee, 10 bp a day | +0.138 % | -3.26 % | -8.43 % | 0.47 / 1.34 | 8.2 % / 12.7 % |
| 80 % | none | +0.107 % | -9.56 % | -15.66 % | 1.22 / 2.09 | 12.9 % / 21.3 % |
| 80 % | price, 25 bp | +0.154 % | -3.20 % | -6.07 % | 0.49 / 0.98 | 7.7 % / 10.8 % |

- A crowd of one way does not change what the rule earns (+0.11 % a day at 2.7 times the capital entered a day):
  it changes the risk. The lean of the price at 25 bp halves the net, and the day in twenty and the worst day
  with it. The lean of the fee does less: it can only charge the side that adds.
- What the capital is asked by the requirement is small beside what the net risks: a one-sided book is asked
  8.63 % of its worth at the runs' terms (17.8f) and 1.25 % at a hundred times, while a day's move is 3.6 %. A
  passive reserve's real bound is the rule's net cap, not the gate.
- The lean worked through ordinary users' choice here; arbitrageurs came 0 to 17 times a day (they ask 15 bp).
  How many hedgers a lean brings is not known (section 11).

**Jumps** (users long 65 %; a jump once a day, either way; a day by the rule; the worst day; calls in 320
path-days; paths of 64 with a user unpaid):

| form | 5 % | 10 % | 20 % |
|---|---|---|---|
| stale, two-sided, the band | -6.7 %; -23.7 %; 0 calls | -8.0 %; -35.0 %; 1 call | -18.6 %; -80 %; 59 calls; 18 paths unpaid |
| stale, one-sided, no band | -16.6 %; -45.9 %; 6 calls | -16.0 %; -65 %; 138 calls | -19.3 %; -100 %; 84 calls; 62 paths unpaid |
| the same, 5 % of the holding a grid time | -2.4 %; -20.6 % | -2.9 %; -27.6 % | -13.7 %; -44.8 %; 3 paths unpaid |
| next grid time | +0.11 %; -22.7 % | -0.20 %; -31.3 % | -6.2 %; -51.2 %; 5 calls; 1 path unpaid |
| next grid time, a lean of 25 bp | +0.10 %; -9.1 % | -0.24 %; -13.9 % | -6.2 %; -27.1 %; no call, none unpaid |

At a stale grid time a jump is a chooser's: it states the grid time before the jump, up to the caps. At the next grid time what
a jump costs by the rule is what users lose past their own coins (users here post 11 % of their worth; a jump of
20 % leaves them 9 % short, which the reserve carries), and with the price, what the net loses; the lean halves the
second.
At a hundred times (next grid time, 5 bp, longs 65 %) the requirement is 0.6 % of the holding on average, and a jump
of 5 % a day costs 0.64 % a day by the rule, 10 % costs 2.4 %, most of it users past their coins; no call, none
unpaid, in 320 path-days each.

## 6. Several funders behind one reserve

**Forms.** (a) Many reserves of one funder each, alike in rule: nothing new; a user's netting is within one reserve,
so liquidity is split. (b) One owner key held by several (a script or a multisignature): a trust among funders,
and a withdrawal is still one key's act. (c) **Shares as objects**: a deposit writes a share of the reserve under the
registry's id; a withdrawal by a share's key takes its part of the equity.

**What (c) asks.** A deposit and a withdrawal are priced, so each is a statement with prices for every row, disputed as
a withdrawal's are (14.5, 14.6). A funder chooses its grid time and its price within the tolerance as a user does: what a
redeemer takes from the others is up to the tolerance of the net's worth over the equity (0.5 % of its share at
the runs' terms with a net equal to the equity). So a share is counted at prices moved the tolerance against the
funder, as a call's are moved in the reserve's favour (14.6). What a funder may withdraw: no more than leaves the
equity at the upper level, of coins (13, the table of a reserve's statements; 12, H4); nothing while the reserve is
called or while an entry is pending (14.6, 14.4); one withdrawal at a time, a withdrawal writing a time before which no
other is stated (14.5): so redemptions queue, a statement's life each. What leaves is within the reserve's bucket
(15.29). Fees (the spread, the holding fee, the band) stay in the reserve's coins and are every share's by its
part: no payment is needed.

**One pool that every trade touches?** Not by the form: a reserve is touched by the trades into it alone; bilateral positions
touch no reserve (`DESIGN-BILATERAL.md` 13); anyone opens another reserve with its own rule. Two things keep a
large reserve from becoming the pool in effect, and both are limits rather than guarantees: entries to one reserve go
one a block (17.8e: "the users of a shard act one after another"), and its net cap. A form that made one reserve
the only place a market's users can net would be the not-goal, and is excluded.

## 7. What stays active whatever is done

| Act | If the owner does nothing, who | Paid |
|---|---|---|
| A wrong price at a rule entry disputed | anyone who watches; with no owner's signature this dispute is the reserve's only defence | half the bond lost (14.1, 2; 14.7) |
| A request filled at its grid time (next-grid-time form) | anyone (15.22 (c): the carrier) | a carrier's fee said in the request |
| Statements applied, ledger notes applied, entries undone | anyone (`executor run --jobs void,apply,lapse,notes`) | a keeper's fee; the ledger note's carrier (14.7) |
| Users' liquidations | anyone (kind 3; `--jobs liquidate`) | the liquidation fee |
| A call when due; the call closes of a called reserve | anyone; one call close a block, ten positions a second (15.23) | the bond back and a keeper's fee each (14.6) |
| Hedging | nobody: the reserve carries its net; the lean pays the side that lessens it | the lean |
| Quotes going stale | nothing rests at a fixed price in a rule reserve (no offers, no bids of 15.13, 15.14); the stale grid time is section 4 | |
| The bucket a season (15.29) | nobody today: a reserve with no bucket "lets nothing out: safe, and stopped". Renewed by anyone from the reserve's coins by its rule: a script (section 8) | a keeper's fee |
| A lying committee | the bucket bounds what leaves (15.29); `DESIGN-BILATERAL.md` 11.3: no answer on paper beyond it | |
| A silent committee | nobody: a user ends its own entry for nothing where it lost (worth, on the log, 1.35 bp an entry for a dispute period of 10 s, 3.6 for 60 s, 8.1 for 300 s); a loser that states again for nothing is never liquidated (11.3, D10) | |

## 8. What would change in scripts

- **`KpfBackedOpenLeg`** stays the entry both sign. It has no place of its stack to spare (17.8e, the last table; 15.29),
  so a rule entry is **a twin**, as a called reserve's scripts are twins (17.8e, 2): `KpfTEnterR`, the same checks
  without the owner's signature, holding the leg's entry to the said price, the spread and the lean (the lean reads
  the row's net, which the row's gate already reads: 17.8c), the entry cap and the net cap of what the reserve holds.
  Whether it fits in the places a second signature frees is to be read at the engine.
- **The next grid time**: a request object that holds the user's coins and its limit (a script of its own), and a fill
  by anyone that spends it with the reserve, stating the first grid time at or after the request landed (a script reads
  the DAA score of an output it spends: 14.6, F90). A market's definition is still to say its price grid (15.23).
- **One-sided**: the dispute of a rule entry's price (`KpfStmtAnswerPrice`, `KpfBackedAnswerRow`, `KpfBackedAnswerOpenLeg`: 14.3) holds it on
  the reserve's side of the committee's, beside `price_right_at`. Every script that judges a price of such a
  position is to be listed before this meaning is added. Closes may stay as built (two-sided, the band) at first.
- **`KpfResOpen`**: the rule's numbers in the opening, which the reserve's id hashes (14.3, F80).
- **The withdrawal** (`KpfResAnswerWithdraw`): unchanged for one funder; for shares, a deposit and a withdrawal by a share at the
  prices moved against the funder (new scripts).
- **The bucket** (15.29, not built): renewed by anyone, its rent from the reserve's coins.

In the tool alone, with no script changed: the owner's loop signs entries by the rule (the said price at its last
feed reading, the spread, the lean from the reserve's file, the caps) and spends the output it signed with where the entry
has not landed within two seconds (14.7), which bounds the stale option to about L = 2 s (0.032 bp a look at
5 bp); the price is the owner's, so the tolerance is not the user's to place; it leans the holding fee through
`leg open --fee-bps` (15.19: agreed by both signatures). The owner then decides nothing, but its machine and a
hot key stay up.

## 9. Comparison (from my own knowledge, not checked against sources)

| Venue | Who supplies passive liquidity | Protections | An equivalent here |
|---|---|---|---|
| Hyperliquid, HLP | a vault of deposits that quotes on the book and takes liquidations; its strategy is run by the venue's team | oracle by validators every few seconds; a lock of about four days on withdrawals; open-interest caps per market; in March 2025 (JELLY) validators closed a market at a price they chose | the lock: a withdrawal's statement and the reserve's time (14.5); caps: the net cap and the gate; an operator's strategy and a settlement by vote: excluded (an operator, an admin key) |
| GMX v1, GLP | one pool, counterparty to every trade, at the oracle's price with no impact | a spread between two prices; profits below a threshold within a minimum time withheld (against stale prices); dynamic mint and burn fees by the pool's weights; caps on the global short; a cooldown of about fifteen minutes after minting; borrow fees by use. A manipulated thin market (AVAX, September 2022) took from it | the pool: excluded (one pool that every trade touches); the withheld small profit: the band (14.9) is its nearest; the cooldown: a withdrawal's delay |
| GMX v2, GM pools | a pool a market | an order is a request a keeper fills at an oracle price of after the request; a price-impact fee by how a trade moves the long and short imbalance, with a rebate to the side that lessens it; funding by imbalance and borrowing by use; caps on open interest; deleveraging past a ratio | the request: the next grid time (section 4); the price impact: the lean of the entry's price (section 5); funding by imbalance: the not-goal where it reads the total, a reserve's own lean where it reads its own; deleveraging: not here (15.23) |
| dYdX v4 | market makers on an order book; later a vault of deposits that market-makes through sub-vaults run by an operator | oracle by validators every block; an insurance fund a market; deleveraging; withdrawals from the vault at a cost by its positions (details not certain) | the book: 15.13 to 15.16; an insurance fund shared: excluded; an operator: excluded |

What none of them faces and a passive reserve here does: no script reads a price, so a price said within the
tolerance is the user's to place. The venues push their oracle's price into every transaction; here it is
answered only where somebody disputes, which is why the check of a rule entry is one-sided.

## 10. A first form

**A rule reserve.** Opened with its rule, fixed for its life and hashed into its id: a spread `s`, a lean `k` of
the entry's price for a net equal to what it holds, an entry cap (1 % of what it holds), a net cap (twice it at
the runs' terms; smaller at a hundred times, where the requirement asks almost nothing), and its holding fee. An
entry is a user's request, priced by anyone at the first grid time after the request landed, at `p (1 + d s + k n)`,
with the said price checked on the reserve's side only. Closes as built. The gate and the call as built. The
owner opens it and may withdraw; it signs nothing else.

| | In numbers (the model; next grid time, one-sided entry) |
|---|---|
| a spread of 5 bp, no lean, close as built | +0.43 % a day by the rule (the band 37 bp of the worth entered, the close's bias -26) |
| a spread of 5 bp, one-sided close, no band | +0.11 % a day; the close's grid time costs 1.0 bp |
| a lean of 25 bp, users long 65 % (close one-sided) | the net halved (0.63 to 0.28 of the holding); the worst day of 320 from -12.4 % to -5.3 % |
| a jump of 10 % a day, the lean (close one-sided) | -0.24 % a day by the rule (users past their coins); worst day -13.9 %; no call |
| choosers | none: nothing to see |

**Built in the tool alone, first**: the owner's loop signs by that rule and spends what it signed where an entry
has not landed within two seconds; it leans the fee by `--fee-bps`; it keeps the reserve's housekeeping (`--jobs
void,apply,lapse,notes,liquidate`). This is passive in what the owner decides, not in its presence.
**Then in scripts**: the request and its fill at the next grid time; `KpfTEnterR`, a twin of `KpfBackedOpenLeg` without the
owner's signature; the rule in `KpfResOpen`; the one-sided check of a rule entry's price; the bucket renewed by
anyone. **Later**: closes one-sided without the band (cheaper for users); shares for several funders.
**Not to be done**: a rule that reads the total open interest of a market; a pool that every trade of a market
must use; anyone's hand that can change a reserve's rule after its opening.

## 11. Not known

- **The demand.** The model's users (a reserve of 0 to 40 bp, 24-hour holds, 2.7 times the capital entered a day)
  are a choice; what a reserve earns a day scales with them, and the best spread for income too. That the next grid time
  is above nothing at every spread, and a stale grid time with choosers below it under 50 bp, does not depend on them.
- **Five grid times in a max delay.** The model has two; the log has no reading finer than 10 s. The replay's best of
  several readings says a stale grid time is worth more than the tables of a single grid time show.
- **What a lean brings.** Hedgers who take a lean's side and hedge at a venue are a guess (15 bp); the lean here
  worked through ordinary users alone.
- **A day of news**, and jumps that come several in an hour: the log has neither.
- **The tolerance's bias where users' tools take it.** Every user in the model took the tolerance less 16 bp in
  its favour where the check is two-sided. If few do, the two-sided form loses less than shown.
- **Scripts**: whether `KpfTEnterR` fits its stack; the request's script and the fill's size; how a reserve-backed
  position knows its reserve is a rule reserve, for a one-sided close; the bucket's renewal; shares.
- **A silent committee** leaves a passive reserve with entries that end for nothing and losers never liquidated
  (`DESIGN-BILATERAL.md` 11.3). Nothing here answers it.
- **The comparison** is from memory and is to be checked against the venues' own documents before it is relied
  on.

## The review of this paper, and what it changes (2 December 2026; one reviewer, with the model run and changed; W1 to W10)

**Where this section and the sections above differ, this section holds.** The reviewer reproduced the paper's
numbers; the model's rates are `reserve.rs`'s. The model is not yet corrected to the findings: the numbers
marked "the reviewer's" are of its own variants and replays, kept in no file of the repository.

**Verdict: not yet as written.** A first step in the tool alone can be built with W1, W5 and W6 answered. The
first form earned from the band, and a user that chooses when it leaves does not pay the band: **that is true
of the shards built today** (W1; `ARCHITECTURE-CLEARING.md`'s open row X12). The form by scripts leaves two
more open: choosers come back by filling their own requests (W2), and steady entries lock every draw out (W3).

| | | What is wrong | Corrected, or to be answered |
|---|---|---|---|
| **W1** | high; **of what is built** | "The band deters a chooser" is wrong. A leaving (kind 8) is stated by the user alone, at any price within the tolerance of any tick within the lateness; a gain is paid less twice the tolerance, **a loss is paid whole at the price stated** (`covered.rs`, `crow.rs`). A user that leaves a leg only once it stands a little below its entry pays no band and states its loss the tolerance less the safety in its own favour: 34 basis points at the runs' terms, 9 at a hundred times. The reviewer's replay of the log (both ways, 24 hours, a look every five minutes): **+23.8 basis points a leg beyond a fair leaving at the runs' terms with a spread of 5, so the shard loses about 19 a leg**; +8.0 at a hundred times. In the model the first form goes from +0.51 to -0.03 % a day by the rule | One of: a leaving checked on one side (a loser's price counted the tolerance against it); a holding fee that pays for it; a spread at entry above it. The note of review T2 ("the leaving's edge, the tolerance once, which the band of the one that gained pays for") holds only where users do not choose when each leg leaves |
| **W2** | high | "The next tick removes choosers" holds only where every request is filled. The fill is anyone's, lands up to a lateness after its tick, and the requester sets the carrier's fee: a chooser sets it to nothing and fills its own request only when the move beats the spread (0.436 basis points a look at a spread of 5; 14.9 % of looks enter). A check on the shard's side only lets a hostile filler state any price up to the user's limit | A request not taken back before a deadline; a deadline for the fill; a least fee for the carrier in the rule; the price said bounded on both sides; somebody paid to fill requests that go against their makers |
| **W3** | high | **A shard takes one entry a lateness, not one a block** (`reserve.rs`; 15.10, F103): each entry moves the shard's time, and a draw asks a time at or after it. Entries closer than a lateness and two dispute periods lock out every draw (the owner's and every share's), and one key at the least size takes every slot. With one entry a step the stale tick's sign changes too: it loses below about 10 basis points, not 50 | A term of the rule the owner signs once to close entries; a least leg. One entry a lateness is itself the bound on how much of a market one shard takes: many shards, not one large |
| W4 | medium | The lean is paid at entry and a leaving pays none: a key that takes the side that lessens the net whenever the lean pays two basis points above the spread, and leaves five minutes later, turns +0.108 into -0.927 % a day | The lean charged on a leaving that raises the net |
| W5 | medium | "The tool alone first" asks more than was said: entries partly signed, an output of the owner's spent again within two seconds (not built), a channel for quotes; spread and lean lie inside a price checked on both sides, so together no more than the tolerance less the safety (9 basis points at a hundred times); every quote that does not land costs the owner a transaction | |
| W6 | medium | A check on one side costs an honest user the safety at each check: 7 basis points (the 99th of a hundred) to 15.5, above a spread of 5. The model had it at nothing | |
| W7 | medium | "-0.24 % a day at a jump of 10 %" is by the rule alone. With the price: -0.34 % a day, worst day -13.9 %. **A crowd 80 % one way and a jump of 10 % a day: with no lean -0.59 % a day, one day in twenty -23.4 %, the worst -37.5 %, the shard at 41.6 % of its capital within five days; with a lean of 25, -0.19 / -9.6 / -15.2 %.** Jumps of 20 %: about -5.9 % a day, the worst -50 %, nine calls, users unpaid on two paths | An owner that does nothing loses its capital to a one-way crowd and jumps; the lean bounds it and does not remove it |
| W8 to W10 | low | dYdX's fund is shared across its cross-margined markets; three of the model's checks cannot fail, and its called shard keeps taking entries where 14.6 takes none; "at or after landing" is "after" | |

**What stands**: the tolerance matters more than the stale tick; a lean halves the skew, in sign under every
assumption the reviewer changed (what users would pay 0 to 10 or 0 to 200 basis points, holdings of 72 hours,
three times the users, hedgers at 5): the net falls from 0.36-1.54 to 0.07-0.46 of what the shard holds; the
next tick's income by the rule stays above nothing in each (+0.06 to +0.30 % a day), where requests are filled.
By its structure a lean on a shard's own net is not the goal's not-goal; once shards are many and users take
the cheapest, the leans even out and the price follows the skew of the market.

**So, for the founder's question** ("users active, a shard passive"): a shard whose owner signs nothing is not
yet a form. What must be answered first is of the shard as it is built (W1: a leaving's price), then who fills
requests and who closes entries (W2, W3). A lean against the shard's own net is worth having in any form.

## A quoting bot's cost on the log (3 December 2026; the founder's question; `tools/feed/mmcost.py`; read by no reviewer)

The founder: "a clearing party that takes entries at a price of its own, signed: it would be like KOB's
mm-bot; estimate what it costs to run from the chart you have." KOB's bot (`vendor/kob/tools/mm-bot`): a quote
half a spread each side of a fair price; quoted again only where the fair price moved more than a threshold
since it was quoted, never on a timer; idle on a jump; a cap on a day's fees. Here a quote is a signed entry
that stands until the coin it is signed over is spent: taking it back is one small transaction (0.00204 KAS: a
coin sent to oneself, 318 bytes).

The log: XAG/KAS, 25,212 readings ten seconds apart (2.92 days, 30 November to 3 December). A ten-second move:
1.9 basis points at the middle, 6.0 at the 90th of a hundred, 13.2 at the 99th, 23.7 at the 99.9th, 59.4 at the
most. The bot is taken to see a move one reading late (ten seconds: its cycle and an acceptance).

| half a spread | quoted again where moved | requotes a day | their fees, KAS a day | readings with the quote behind the price | the most a quote of 1,000 KAS loses a day (taken whole each such reading) | 1,000 KAS of honest flow earns |
|---|---|---|---|---|---|---|
| 5 bp | 5 bp | 1,876 | 3.83 | 21.7 % | 533 KAS | 0.50 KAS |
| 10 bp | 5 bp | 1,876 | 3.83 | 3.5 % | 102 | 1.00 |
| 10 bp | 10 bp | 734 | 1.50 | 8.5 % | 228 | 1.00 |
| 25 bp | 10 bp | 734 | 1.50 | 0.13 % | 8.0 | 2.50 |
| 25 bp | 25 bp | 159 | 0.32 | 1.8 % | 60 | 2.50 |
| 50 bp | 25 bp (KOB's own setting) | 159 | 0.32 | 0.02 % | 0.84 | 5.00 |
| 50 bp | 50 bp | 43 | 0.09 | 0.5 % | 15 | 5.00 |

Read so:
- **The fees are small** (0.1 to 4 KAS a day). What decides is how late the bot is against how wide it
  quotes: at a reaction of ten seconds, half a spread of 25 basis points with a requote at 10 leaves the quote
  behind the price 0.13 % of the time; at 10 basis points, 3.5 to 8.5 %.
- KOB's own setting (a spread of 1 %, a requote at 0.25 %) is in the safe corner here too.
- **The terms bound the spread**: a quote must lie within the tolerance of the committee's price less the
  safety (about 34 basis points at the runs' terms, 9 at terms for a hundred times: the review's W5). So at the
  runs' terms a bot ten seconds late can quote safely (25 bp); **at a hundred times it cannot**, unless it
  reacts in about two seconds (the feed read every 20 DAA, and a cancel that lands at once), which this log,
  of ten seconds, cannot show.
- The loss column is the worst of each reading, not a forecast: it takes the whole quote taken at every
  reading it was behind. The flow that pays for it is the founder's unknown: at 25 and 10, about 3,800 KAS of
  honest flow a day pays the worst case and the fees of a quote of 1,000 KAS.
- Not counted: the reserve's capital and its requirement; a hedge on a venue; a jump (the log has none above
  0.6 % in ten seconds); the close's price, which a quote does not hold (X12).

