# A committee's deposit: a weight cap, allotments, restitution and the judge (on paper; a model; 3 December 2026)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: the founder's three proposals of the day, designed, tested in a model and said where they fail. Nothing of
scripts is built by it and nothing is run. Read by no reviewer. Its model is
`crates/kpf-protocol/tests/research_committee_stake.rs` (standard library alone; six tests, all pass:
`rustc --edition 2021 --test -O FILE -o OUT.exe`, then `OUT.exe --nocapture --test-threads 1`). Its base is
`DESIGN-WHOLE.md` 2.7 (c): forty users of 1,000 KAS, 28 long and 12 short, margins of 5.5 %, a reserve at its
requirement of 2,132 KAS under a gross of 40,000; the payout limit as decided ("Decided" 7: 5 % at once and 2 % an hour).
Numbers marked "assumed" are the model header's and were measured by nobody.

**The three proposals, in one line each.**
- (2) *No cap on the deposit, a cap on the weight*: **sound with a condition.** It stops one key holding the quorum
  with one member; it needs the cap rule chosen with care (a share of all stake and the median fail), members ranked by
  deposit, and a verdict that empties the member (a cap otherwise makes a partial slash remove no weight).
- (3) *A committee's deposit as the size of what it may decide*: **sound for reserves, with allotments; not for
  bilateral positions.** It was never a condition (no script sums what stands under a committee; 15.27); it can be one
  for what a reserve pays out, and only the tool can say it for bilateral positions.
- (1) *The judge's deposit as the committees' deposit*: **sound with a condition, not as double use.** The judge must
  bring about as much aged stake as the liars hold, so committees' coins are what can make it strong; but a bar on
  "its own committee" binds a stake's id and not its owner, and one coin cannot be both a member's and a judge's.

**What holds.** With all members at a cap C, a lie needs eleven members (ten are 66.7 %, under 67 %), so a quorum stakes
at least 11 C. Allotted to the quorum's weight and with a verdict that empties the member, a lying quorum takes from
reserves with honest owners less than it loses, and the reserves are repaid nine tenths of its slash, **if** the judge
brings, within the hour of each charge, honest aged stake of at least 86 % of the liars' (the model). **What does not
hold.** Bilateral positions are bounded by their pots alone; a custodian that owns the reserves and the members passes its
users' margins through; a judge whose majority is the liars' upholds the lie; a third that refuses can be made to gain
nothing, not to pay.

## 0. What this rests on

| Fact | Where |
|---|---|
| Fifteen members of (key, weight); the weight is the stake; a price needs 6,700 bps of the total weight within the spread | `KpfCommittee.sil` 7-10, 211-213; `KpfEpochTable.sil` 89-106 |
| A full committee's member changes hands only to a bid of the lightest member's stake and a twentieth; `topUp` is anyone's, any amount | `KpfCommittee.sil` 367-375, 382-395 |
| Testnet: a member at least 10 KAS, a total of 30, epochs of 3,000 DAA, an unbonding of 72,000 (2 h); a charge's bond 10 KAS, contested within 36,000 DAA (1 h) | `committee.rs` 229-231, 428-429 |
| The judge: lead at 1.25 times the leader, rounds of 12 h from each change of lead, stake aged 7 days before the charge, a tenth of the losers burned, 100 KAS the least stake | `judge.rs` 122-126, 132-135 |
| A refuted charge slashes min(stake, the NO total); a tenth of min(atStake, NO) and the bond to `payKey`; **the rest burned** | `KpfCommittee.sil` 300-343, 470-491 |
| The verdict lives in the charge (`decide` writes its status and NO), and the charge ends with the slash (`settle`: no output of its id) | `KpfCharge.sil` 208-263; `judge.rs` 579-601; `DESIGN-BOND-BEHIND.md` B2 |
| A judge stake that wins comes back a new free stake: its age starts again, so it serves once in seven days | `judge.rs` 632-638; `DESIGN-COMMITTEE.md` 5a (403-405) |
| A contest nobody answers is a verdict; whoever contests first sets what it takes; eight later ids in a stake's holds | `DESIGN-COMMITTEE.md` 5a (381-386, 399-433); C5-F1, C6-F3 |
| The fee pool is paid by weight, every member or none; a member is paid for its weight, not for signing | `KpfFeePay.sil` 150-167; `DESIGN-COMMITTEE.md` 1209-1210 |
| No script sums what stands under a committee; the tool shows it (`market risk`, `--max-exposure`) | `ARCHITECTURE-CLEARING.md` 15.27 (3675-3687); `DESIGN-COMMITTEE.md` 1266-1273 |
| A lie lasts 13 h at the least and has no upper bound | `DESIGN-COMMITTEE-LIMITS.md` 2.3; 15.29's correction (3822-3834) |
| A liquidation and a sale on a reserve-backed position are the user's or the owner's alone (built); a lapsed price point of kinds 5 and up but 10: half the stater's bond to the disputer, half burned | `DESIGN-STEP1-HARDENING.md` A.2, B; `DESIGN-WHOLE.md` "Decided" 5 |
| Statements on a grid of 100 DAA, a constant of the scripts; members sign every grid time | `DESIGN-STEP1-HARDENING.md` 152-157 |
| The end state: prices carried in blocks by miners (the founder's word; `GOAL.md` has no "miner") | `DESIGN-COMMITTEE.md` 1027-1065; `DESIGN-BOND-BEHIND.md` 274-276 |

## 1. Weight capped, deposit not (proposal 2)

### 1.1 The rule, and what each form does as members come and go

A member keeps its stake (what it deposited, what a slash takes, what ranks it against a bidder); its **weight** in the
quorum is min(stake, cap). The committee's table keeps stakes; `roll` writes the capped weights and their total into
the epoch tables, which `attest` and `KpfFeePay` already read as weights. Against fourteen honest members of 2,000
(`a_cap_and_who_holds_the_quorum`):

| The cap | One key's single member holds the quorum | A key with eight members | One member of 10 KAS joins an empty place | Verdict |
|---|---|---|---|---|
| none (as built) | from 56,849 KAS | from 3,554 a member | the quorum's weight 18,760 | one member decides |
| a number C the committee names | never | never (eleven members needed) | 18,767: unmoved | **holds** |
| C, raised by anyone to the least member when all fifteen hold more, never lowered | never | never | unmoved | **holds, and grows** |
| the least member's stake | never | never | **101**: every weight falls to 10 | one joiner collapses it |
| twice the least member | never | from 3,554 a member (as none) | 195 | collapses; no help against eight |
| the median member | never | from 3,554 (it sets the median) | 18,767 | no help against eight |
| a tenth of all stake | **from 540,490**: its own deposit raises the cap | from 3,554 | | fails |

### 1.2 What a cap does that fifteen members alone do not

Fifteen members alone do not stop one member from holding 67 % of the weight: `topUp` takes any amount. A cap does, and
nothing else: with every member at or above it a quorum is eleven members (asserted). It cuts both ways (the model's
`cheapest_quorum`): with one honest member of 30,000 and fourteen of 2,000 the least stake of any quorum is 40,000 with
no cap and 22,000 under a cap of 2,000. **A cap protects against a large member that lies and gives up what a large
honest member added.**

### 1.3 Sybil: a member's price

Keys are cheap, so one owner holds several members. Under a cap, more weight is had only by more members: **weight is by
members, and the cap is a statement of that**. A member is had by outbidding the lightest by a twentieth; ranked by
deposit, its price is set by the deposits and not by the cap (ranked by capped weight, a member of 10 C would be taken
for 1.05 C). An outsider that wants a quorum of a full honest committee (`what_an_outsider_pays_for_a_quorum`):

| The honest members | No cap | A cap of 2,000 |
|---|---|---|
| fifteen of 2,000 | 21,000 in ten members | **23,100** in eleven (asserted) |
| fourteen of 2,000 and one of 30,000 | 60,914 | 23,100: the large deposit does not count (asserted) |
| eleven of 3,000 and four of 2,000 | | 34,050 |
| drawn unevenly, one of 30,000 and one of 10,000 | 81,405 | 56,542 |

So **what raises a lie's price under a cap is the eleven LIGHTEST deposits**; the four heaviest raise nothing, since
an outsider never outbids them and an insider never needs them.

### 1.4 Income: by stake or by weight

The founder's form pays the fee pool by stake, so that a deposit above the cap is paid. In the model
(`income_by_deposit`; thirteen members of 2,000, one of 10,000, one of 30,000; assumed: capital at 10 % a year, a member's
running 1 KAS a day, 2,000 operations a day):

| | Each KAS above the cap | The rent on allotments that pays every member its capital and running | Of a reserve's reserve |
|---|---|---|---|
| by weight (as built, `KpfFeePay` 159-163) | earns nothing: 30,000 earns 1.9 % a year, 2,000 earns 28.2 % | 35.6 % a year of what is allotted | 10.0 % a year |
| by stake | earns as any: 18.3 % each | 53.5 % | 15.0 % |

By stake the users pay rent on coins that secure nothing (1.3, 1.5): **rent for idle coins**. By weight every member
is pushed to deposit exactly the cap, which is where a KAS secures most. What a deposit above the cap does buy: a member
that is not the lightest, the next raise of the cap (1.1, the ratchet: when all fifteen are above it, the committee
grows), and later judge stake for other committees (part 4).

### 1.5 What a lying quorum then has at stake

The founder's sentence "a liar deposits no more than the cap a seat, so the cost of a lie is two thirds of 15 caps"
is right for an insider, and a member short: **eleven caps** (22,000 at a cap of 2,000; the quorum's weight is 20,100),
and an outsider pays the eleven lightest deposits and a twentieth (1.3). Against a lie of thirteen hours on the base
(`a_lie_against_what_the_quorum_stakes`): a reserve's own coins lose 26.6 % of its reserve, **568 KAS, 1.42 % of its
gross**, under an honest owner; **2,768 KAS, 6.92 %**, where the owner is the accomplice and liquidates its forty users
(their 2,200 KAS of margins pass through as coins received). So with nothing more, 22,000 is out-taken above **1.55
million KAS of gross** under honest owners, **318,000** under owners that are accomplices, 649,000 if the lie lasts 48
hours, and on bilateral positions wherever the accomplice is a side, at any size.

**A cap makes a partial slash remove nothing.** A member of 3 C slashed by C keeps a weight of C. A liar that opens
every contest against itself with 100 KAS caps each verdict at that (C6-F3): nine charges in flight a member (eight
later ids in its holds), 900 KAS a member a round of 13 h, 9,900 for eleven members against the 22,000 they hold. Hence
3.3: **a refuted charge empties the member.**

**CHOSEN HERE: a cap named by the committee at its genesis, raised by anyone to the least member's stake when all
fifteen members hold more and never lowered; members ranked by stake as built; the fee pool by weight as built** because
it is the only rule of the six for which one member never holds a quorum, eight members are no help, and one small joiner
moves nothing; the ratchet lets a committee grow without a vote; and by weight the pool pays what secures, where by
stake it raises the rent by half for coins that secure nothing.

- *Scripts*: `KpfCommittee` (the cap, 8 bytes of state; `roll` writes the capped table and its total into the epoch
  tables, a loop of fifteen as `sumOf`; a new entry `raise`): 17,417 bytes to about 18,100. `KpfEpochTable`,
  `KpfFeePay`, `KpfPriceWrite`, `KpfPriceWriteExpiry`: unchanged (they read weights; the weights are now capped). A new committee, by a
  genesis: the present one stays as it is.
- *An honest member*: deposits the cap and is paid as now; what it puts above earns nothing until the next raise.
  *A user*: nothing. *A reserve's holder*: nothing.
- *What remains*: eleven members held by one party (part 5); a cap too low for what stands under it (part 2).

## 2. A committee's deposit as the size of what it may decide (proposal 3)

"Claims no greater than the committee's deposit" was never a condition: no script sums what stands under a
committee, and the tool shows it and lets an executor refuse (`market risk`; `legacy exec-run --max-exposure`; 15.27). A sum
that every position writes to is the object `GOAL.md` puts out of reach ("Not goals": one pool that every trade
touches). What can be summed is what a party asks **once**, as 15.29's cap object did.

| | The form | For it | Against it |
|---|---|---|---|
| (a) | **Allotments**: a reserve's holder asks the committee for an allotment of a season (its own transaction, once); the allotments of a season sum to no more than the quorum's weight; the reserve's payout limit counts its reserve up to the reserve the allotment covers | the only form a script holds; no user's transaction touches the sum | a reserve's holder pays a rent; an allotment cannot expire by itself (a script proves only that the present is past a time) |
| (b) | **Shown**: for a bilateral position the tool prints, before the user signs, the committee's quorum weight, its members and their stakes, its cap, its measured answer time, the judge's aged stake, and the user's own margins under that committee | no script; the user's choice | it binds nobody; a lie takes the pot whatever is shown |
| (c) | **Per citation**: a citation carries the committee's deposit and a payer refuses a claim above a share of it | one comparison | it bounds each claim, not their sum: a lie makes many claims |

**The allotment, designed.** `KpfAllot`, one object under the committee's id (written once by a new committee entry):
the season's start and end, its capacity and the sum allotted. `measure`: anyone, with an epoch table of the season's
first epoch spent by its `attest` (read as `KpfFeePay` reads one), sets the capacity to that table's quorum weight and
the sum to nothing. `allot`: the reserve's holder signs; amount within what is left; writes a `KpfAllotTicket` under the
committee's id (the reserve it is for, the amount, the season's end). The library's `KpfTShardAllot` spends the ticket
(which goes on, for part 3's pots) and the reserve, and writes the reserve it covers (amount over the 14-hour share,
28.1 %) and the season's end into the reserve's ledger; the thirteen payers of the payout limit count min(what the reserve
holds, that reserve). After the season's end anyone writes a reserve's covered reserve to nothing (no payout then: fail
closed, the IOUs wait). **The allotment bounds a reserve's own coins, not coins received**: capping those
too would stop the honest pass-through that pays winners from losers (15.29: up to 15.7 % of a reserve's gross in
thirteen hours), so an owner that liquidates its users at a false price passes their margins through.

**What a large trader sees and does.** A party behind of gross G at its requirement (5.33 % one way) asks an allotment
of 28.1 % of its reserve: 1.5 % of G. It goes to a committee whose quorum weight is at least that: a cap of 1,500 KAS
for a million, 15,000 for ten million. The rent, by weight (assumed costs), is 97.7 % a year of what is allotted at a
cap of 500, 35.6 % at 2,000, 17.0 % at 20,000, 15.1 % at 200,000: the cost of capital over 0.67 and the members'
running spread. **So committees do compete by deposit, as the founder expected: a larger committee is the only one a
large lot can use and is cheaper by the unit**; a market then gathers on few large committees, which is part 5's case.

**CHOSEN HERE: (a) for reserves, built with the payout limit (step 5); (b) for bilateral positions, in the tool now; (c) not**
because only (a) is a sum a script holds with no user's transaction in it, its arithmetic rides on the payers the
payout limit already changes, and on a bilateral position the loss is the pot whatever a committee holds.

- *Scripts*: new `KpfAllot` (about 1,600 bytes: an epoch table read as `KpfFeePay` reads one, 2,075), `KpfAllotTicket`
  (about 600), `KpfTShardAllot` in the library (about 900, as `KpfResOpen`'s 801); the thirteen payers a min and
  two fields (16 bytes of ledger beside step 5's 45; about 30 bytes a payer); `KpfCommittee` one entry that writes the
  allotment object (about 300). The library: 80 with step 5's.
- *An honest member*: nothing; the committee's loop runs `measure` each season. *A user*: on a reserve, a rent through
  its owner (on the base, 10 % a year of a reserve of 2,132 at a cap of 2,000: 213 KAS a year, 0.015 KAS a user a
  day). *A reserve's holder*: one transaction a season; payouts stop when its allotment lapses unrenewed.
- *What remains*: a lie longer than 14 hours takes the refill beyond the allotment (3.3 bounds it); an owner that is
  an accomplice; bilateral positions.

## 3. Restitution: the deposit reaching whoever was robbed

### 3.1 What a decided charge leaves today

Nothing a script can read. A refuted charge is a `KpfCharge` of status 4 holding the NO total; `slash` spends it, the
member loses min(stake, NO), a tenth and the bond go to `payKey`, and **the rest is burned** at the input's mirror index
(`KpfCommittee.sil` 481-490); the charge's id ends with it. The committee family's own note put restitution under
"Later" (`DESIGN-COMMITTEE.md` 8, line 490), and 15.29's third part, which priced a past time back, cannot be had: no
quorum ever attested the true price of a lie's time (the quorum is the liar), and an epoch table attests nothing two
epochs after its dispute period (`KpfEpochTable.sil` 73-74, 112-120; B: "15.29's restitution cannot be had").

### 3.2 The pot, and to whom

`slash` (and `KpfExit.slash`) writes, where it burns today, a **`KpfRestPot`** under the committee's id: the false
signed price (market, t0, price, the key), the amount, the season of t0 and that season's capacity, a number. It pays
any `KpfAllotTicket` of that season (the reserves that held this committee's allotment when the false price was signed)
**its amount times the pot over the capacity**, into the reserve the ticket names, through the library's
`KpfTShardRestore` (the reserve and the pot spent together, what the reserve holds raised); the ticket records the pot's
number so that it is paid once. Since the season's allotments sum to no more than the capacity, the pot never pays
more than it holds. What nobody claims in seven days is burned. Nothing is priced: who is repaid is read from objects
of the committee's own id.

### 3.3 A quorum's lie over hours

A charge is of one member's one signed price, and one is enough a member: the same signed price serves every charge.
Eleven liars are eleven charges (110 KAS of bonds, back on a refutation), eleven contests within the hour, each with
NO stake aged seven days. One dispute of an attestation's eleven signers would save ten bonds and ten disputes, not
the NO stake; it needs `KpfCharge` to outlive eleven slashes, and is left for later. **CHOSEN HERE (with part 1): a
refuted charge empties the member; what the verdict does not take leaves as a `KpfExit` with the member's holds**, as
`leave` writes one, chargeable again for the same signed price until released; and **the unbonding time at least a day**
(72,000 DAA as built: a second verdict needs 13 h). Then a lie lasts the contest's hour, a round and the epoch the
emptied member still signs in, about 13 h 5 min, wherever the honest side opens with at least 0.8 times what the liars
can bring (no change of lead: part 4). What it costs: a false charge nobody answers in a round now costs an honest
member its member, not only the NO total; the member answers as 5a already asks (`legacy c-watch --me`, `charge answer`).

### 3.4 Within the payout limit's clock, or after

After. The verdict comes 13 hours after the lie at the earliest, the reserves have paid out meanwhile, and the pot
repays them later. With allotments sized for 14 hours (33 reserves of the base under 15 members of 2,000) the model:

| The honest NO brought, of the liars' 22,000 | Slashed | The liars' net (they took 18,831) | A reserve lost 571; repaid |
|---|---|---|---|
| 100 % | 22,000 | **-3,169** | 590 |
| 50 % | 11,000 | +7,831 | 295 |
| 25 % | 5,500 | +13,331 | 148 |
| 10 % | 2,200 | +16,631 | 59 |

And if the lie outlasts the allotment's hours (no verdict that empties the member; allotments of 13 h, 35 reserves): 13 h
-2,118; 24 h +8,699; 48 h +25,454; 96 h +42,226. **A lie stops paying only where its time is bounded and the judge
brings at least 86 % of the liars' stake.** Who is not repaid: users of bilateral positions; a user liquidated at a false
price, whose loss went into its reserve and is repaid to the reserve, not to it.

**CHOSEN HERE: the pot, paid by allotment of the season of the false price; a verdict that empties the member; an unbonding
time of a day** because it is the only reading of a verdict that needs no price of the past, the repayment never
exceeds the pot, and without the emptying a lie is not bounded in time under a cap.

- *Scripts*: `KpfCommittee.slash` (empty always, an unbonding-stake output, the pot in place of the burn: about 400 bytes more),
  `KpfExit.slash` (the pot: about 150), new `KpfRestPot` (about 1,300), the library's `KpfTShardRestore` (about 800).
  `KpfCharge` unchanged.
- *An honest member*: answers charges within a round or loses its member; its unbonding waits a day, not two hours. *A user*:
  nothing. *A reserve's holder*: claims from a pot within seven days.
- *What remains*: the judge's size (part 4); a custodian repaid its own slash (part 5).

## 4. The judge fed by committees' deposits (proposal 1)

### 4.1 Why the founder is right that the judge is weak

To slash eleven liars whole the judge must bring NO of their whole stake (a verdict takes no more than NO), within
the hour of each charge, of stake aged seven days, which then serves once a week (0). Undefended, a NO stake wins
nothing: it comes back whole (C5-F1). So the judge asks idle, aged coins as large as a committee's quorum and pays
them only when liars defend. Nobody holds that today; committees' members are the parties with coins at stake.

### 4.2 What "its own" can mean, and what a false verdict costs

A stake can carry a home committee's id and be refused on that committee's charges. Its owner cannot: keys are cheap,
and the party that sits on committee A judges A through its members on B. The judge's arithmetic
(`the_judge_fed_by_committees`): the honest side, opening with all it has, wins from **44.45 % of the stake brought**
(8,001 against 10,000; asserted 4/9); opened with 100 KAS and answered at the least by both, 10,000 is reached after
20 changes of lead, **21 rounds, 253 hours** (asserted, as `DESIGN-COMMITTEE-LIMITS.md` 2.3). With committees'
pledges as the judge and a custodian holding the share phi of every committee's pledge and lying on one:

| Committees | Verdicts turn false from phi | With 5,000 KAS of the judge's own honest stakers | The honest NO with no custodian, against the liars' 22,000 |
|---|---|---|---|
| 2 | 0.56 | 0.84 | 10,000: below |
| 4 | 0.56 | 0.65 | 30,000 |
| 8 | 0.56 | 0.60 | 70,000 |
| 4, its own pledge not barred | **0.49** | 0.57 | |

The bar matters (0.49 against 0.56), and the number of committees does not: a custodian with five ninths of the
pledges upholds its lie wherever it sits.

### 4.3 The double use of one deposit

A covenant output carries an id only if an input carries it or it is a genesis, which makes a new id (`judge.rs`
410-417): a pledge that leaves its committee's id to become a receipt under a charge's id comes back a plain stake,
unless every settlement spends a committee object to take it home. And at the moment both claims fall due (a custodian
lying on one committee while judging others) one coin answers once. If built: a pledge with a hold is never committed
(its own member's slash first); a committed coin never counts in the weight (min(stake less committed, cap)); a receipt
goes home or is not paid.

### 4.4 What judging earns, and charging honest members as a business

A cartel with five ninths of the stake brought charges an honest member of 2,000 defended by 2,000 of YES, wins 1,800 of
the defender's stake and the author's tenth of the slash, 2,000 in all, and with a verdict that empties the member it
can take the member. That is the judge's limit as built ("whoever holds most of a judge block's aged stake wins every
dispute": 5a); with committees as the judge, rivals in rent are the cartel. Paying the NO side from the slash would
make it worse; it is not proposed. C6 and C7 found the rest: who settles first is paid, and whoever contests first
sets what a verdict takes.

### 4.5 With one committee

The testnet has one; nothing is judged by another. The judge is its own stakers under the block `kpf committee judge
1` (`committee.rs` 231), as built.

**CHOSEN HERE: no double use; members stake their coins above the cap in the shared judge block as plain judge stake,
now, with no script; a judge stake that names a home committee and is refused on that committee's charges, on both
sides, when there are three committees or more; the tool shows the judge block's aged stake against each committee's
quorum weight** because the judge needs coins as large as a quorum and members are who has them, but a coin under two
claims answers one, the bar binds an id and not an owner, and with one committee there is nothing to judge.

- *Scripts, later*: `KpfStakeH` (a variant of `KpfStake`, 9,665 bytes, with the home id and the dispute's committee id
  in its state: about 10,200), `KpfCharge` reading it (about 200 more), `judge.rs` with it.
- *An honest member*: capital twice (a member and a judge stake) if it judges. *A user*: reads the judge's stake.
- *What remains*: the custodian (part 5); who pays the judge's idle stake (decision 8).

## 5. The custodian case

The same few parties hold members of every committee, stand behind most positions and front.

| Bound | Against one custodian (ten members or fewer) | Against three that agree (eleven or more) | Worse with this paper |
|---|---|---|---|
| the cap (1) | **holds**: a party of ten members signs nothing alone, whatever it deposits | nothing | no |
| a member's price (1.3) | holds against an outsider | nothing: they are seated | no |
| allotments (2) | a reserve's own coins at most its allotment while a lie lasts 14 h | holds as a pace; an owner that liquidates its users passes their margins through: 2,768 KAS a reserve, not 568 | no |
| the verdict that empties the member (3.3) | a lie of about 13 h | only if the judge is not theirs | no |
| restitution (3) | the robbed reserves repaid | **the pot repays the custodian's own reserves**: a custodian holding the share s of allotments keeps s x 0.9 of its slash | **yes** |
| the pledged judge (4) | the bar holds against its own committee | **judges and judged are one**: verdicts false from 5/9 of the stake brought, 0.49 without the bar | **yes**, if pledges are built |
| a bilateral position | the pot | the pot | no |

**Shown to a user** before it signs (`market risk`, the tool's alone): each member's key, stake and capped weight; the
least stake of a quorum; the judge block's aged stake against it; the keys that are both members and the reserve's holder,
or the user's counterparty; and the sentence "keys are cheap: nothing shows that two members, or a member and the party
behind you, are not one party". **The end state**: a price carried in blocks by miners (`DESIGN-COMMITTEE.md`
1027-1065) is attested by work that a custodian cannot hold as cheaply as keys; until it is established, every bound
of this paper against three custodians that agree is a limit and not a cover.

## 6. The two rows of the break-even after this paper

### 6.1 A third of the weight: refusing citations

**Is non-publication provable on chain?** Only by an ask answered there. An epoch table attested at every grid time
would cost 8,640 attestations a day a market at about 0.016 KAS, 138 KAS a day, and still prove nothing: whoever
builds an attestation chooses whose signatures go in. **The smallest forfeit**: each member keeps a grid bond under the
committee's id; anyone asks a member for its signed price of a grid time t (once a member an epoch, the bond's rate
limit), and the member shows a signature for t on chain by t + 300 DAA (in time for a citation of a statement disputed
at once) or forfeits f, burned. An honest member is fined only where it was down at t and still down at the deadline
(`a_missed_grid_ask`; outages of ten minutes on the mean, assumed; a member at the cap earns 1.55 KAS a day):

| Uptime | Fined at a refused time | An asker every epoch: fined a day at f = 1 KAS | at f = 20 KAS |
|---|---|---|---|
| 99 % | 0.96 % | 4.01 KAS (2.6 times what the member earns) | 80.1 |
| 99.9 % | 0.093 % | 0.39 | 7.8 |

Five refusing members forfeit 5 KAS a refused time at f = 1, which answers the least bond's channel (0.08 KAS) and a
bond of 10 (4.98), not a right call's 100 KAS on a reserve of 20,000 (T31-2); f = 20 answers the call and costs a
member at 99 % fifty times its member's income under a hostile asker. In ordinary times nobody asks: five of fifteen
honest members are down at once at 2.8e-7 of grid times at 99 %.

**CHOSEN HERE: no forfeit; instead a lapse pays nobody**: where a price point lapses on kinds 5, 9, 11 and 15 (the
kinds whose stater pays, `DESIGN-WHOLE.md` 2.2), the disputer has its own bond back and the stater's whole bond is
burned (`KpfStmtDisputePoint.lapse`, the half that goes to the disputer today moved to the burn output: about nothing), because
it takes the profit out of a refusal at no cost to an honest member, where a forfeit large enough to matter costs an
honest member more than its member earns. What remains: a refusal still hurts (a right stater's bond burned, its act
held) and still pays a party that wants an act held (the owner against a call, the loser against a liquidation), and K6.

### 6.2 Two thirds of the weight: false prices for T hours

What the model gives, on the base, fifteen members of 2,000:

| | Before (as built) | After this paper (every CHOSEN built) |
|---|---|---|
| What the liars stake | whatever their members hold, but no more than the NO the judge brings; burned | at least 11 caps (22,000); to the robbed reserves, nine tenths |
| How long | 13 h at the least, no upper bound (lead changes; partial slashes) | about 13 h 5 min where the honest side opens with at least 0.8 times the liars' YES |
| A reserve's own coins | 26.6 % in 13 h, 63.6 % in 48 h, without end | the allotment's 14 h: 571 KAS of 2,132, repaid 590 |
| Against the stake | out-taken above 1.55 M of gross (honest owners), 318,000 (owners accomplices) | **the liars net -3,169 on 33 allotted reserves (1.32 M of gross)**, if the judge brings 86 % of their stake within the hour; +7,831 at half |
| Users of a reserve whose owner is the accomplice | their margins | their margins (2,200 a reserve): **not moved** |
| Bilateral positions | every pot it faces | every pot it faces: **not moved**; the tool shows the committee |

**The row moves for reserves with honest owners, from "not made unprofitable" to "loses", on two conditions a script
cannot hold: the judge is honest and as large as the quorum.** It does not move for bilateral positions or for a
custodian.

## 7. The order

| When | What | Whose |
|---|---|---|
| **now** | `market risk` and the order commands show, before a user signs: members, stakes and capped weights under the cap rule, the least stake of a quorum (the 2^15 search is cheap off chain), the judge block's aged stake against it, the committee's measured answer time, shared keys; for a bilateral position, the user's margins under that committee against its quorum weight (2b) | the tool |
| **step 4** (the twin, decided) | a lapse pays nobody on kinds 5, 9, 11, 15 (6.1), in `KpfStmtDisputePoint.lapse`, which step 4 changes anyway (b4, K3) | the library |
| **beside steps 2 and 3** | a new committee: the cap and its ratchet, a verdict that empties the member, an unbonding time of a day, the slash to a pot (`KpfCommittee`, `KpfExit`, `KpfRestPot`) | the committee family |
| **step 5** (the payout limit, decided) | allotments: `KpfAllot`, `KpfAllotTicket`, `KpfTShardAllot`, the payers' min; `KpfTShardRestore`. "Nothing of worth in a shard before the allowance" reads "before the allowance and its allotment" | both families |
| **three committees or more** | `KpfStakeH` and the bar; the split pool if the founder wants the judge paid | the judge |

None of it is needed before step 1 (built); none of it changes the order of steps 2 to 5.

## 8. What the founder decides

| | The question | Options, each with its cost | Recommended |
|---|---|---|---|
| 1 | How is a member's weight capped? | none (one member decides) / a number with a ratchet (a committee states its size) / the least member (one joiner collapses it) / the median (no help against eight members) / a share of all stake (a whale raises its own cap) | **a number, raised to the least member when all fifteen hold more** |
| 2 | Is the fee pool paid by stake or by weight? | by stake (rent up by half, for coins that secure nothing) / by weight (a KAS above the cap earns nothing) | **by weight** |
| 3 | Does a refuted charge empty the member? | yes (an honest member that fails to answer a round loses its member) / as built (a lie unbounded in time under a cap) | **yes** |
| 4 | How long does an unbonding stake stay chargeable? | 2 h as built / a day (a member's coins wait a day) | **a day** |
| 5 | Is what a reserve pays out bounded by an allotment of its committee? | on chain with step 5 (a rent, a transaction a season) / shown only / not | **on chain, with step 5** |
| 6 | For how many hours is an allotment sized? | 13 (the slashed members' last epoch uncovered) / 14 (33 base reserves to 15 members of 2,000) / 48 (2.3 times fewer) | **14** |
| 7 | Where does a slashed stake go? | burned as built / a pot paid by allotment (a custodian is repaid its own) | **a pot** |
| 8 | Who pays the judge's idle stake? | nobody, as built / a share of the fee pool to home-barred judge stakes (needs committees) / the slash (makes false charges pay) | **nobody now; the pool's share at three committees** |
| 9 | Does a lapsed price point pay its disputer? | half the stater's bond, as built / nobody (refusals stop paying) | **nobody, on kinds 5, 9, 11, 15** |
| 10 | Is a missed grid time forfeited? | no / 1 KAS an ask (a member at 99 % pays 2.6 times its income to a hostile asker) / 20 KAS | **no** |
| 11 | Is a committee's stake used twice, as member and judge? | no / yes, with a home anchor every settlement spends | **no** |

## Open for the reviewer

1. Is any of the six cap rules missing that holds against a whale, against eight members and against one small joiner,
   and does the ratchet open a way to raise the cap that a member can use against the others?
2. Does `roll` writing capped weights into the epoch tables change anything a reader of the epoch table (`KpfFeePay`,
   `KpfPriceWrite`, `KpfPriceWriteExpiry`, the proofs of the legacy families) takes for a stake?
3. "A refuted charge empties the seat": is it a cheaper silence than d2 (`DESIGN-COMMITTEE-LIMITS.md` 3d, K5) where
   the judge's majority is hostile?
4. Can an allotment that lapses unrenewed be ended by anyone without the reserve's holder, and does a reserve whose
   allotment is ended mid-season leave honest ledger notes waiting longer than step 5's payout limit already does?
5. Is pot over capacity, paid by allotment and not by loss, fair enough, and is seven days the right claim dispute period?
6. Does a lapse that pays nobody on kinds 5, 9, 11 and 15 leave a watcher that disputes a false call under a silence
   with too little reason to dispute?
7. The 86 % of NO: is the model's "the honest side opens with all it has" the judge's real game, given C6-F3 (whoever
   contests first sets what a verdict takes)?
8. Is the restitution to a custodian's own reserves (part 5) to be refused, and can it be by anything but keys?
9. The rent's numbers rest on three assumed costs; which would change the recommendation of a by-weight pool?
10. Is a home-id bar on a judge stake worth `KpfStake`'s layout change if keys are cheap?

## What changes in which script

| Script | Change | Size (estimates; nothing compiled) | When |
|---|---|---|---|
| `KpfCommittee` | the cap and `raise`; `roll` writes capped weights; `slash` empties the member, writes an unbonding stake and a pot; an entry that writes `KpfAllot` | 17,417 to about 19,100 | a new committee |
| `KpfExit` | `slash` writes a pot in place of the burn | 4,639 to about 4,800 | a new committee |
| `KpfEpochTable`, `KpfCharge`, `KpfFeePay`, `KpfPriceWrite`, `KpfPriceWriteExpiry`, `KpfPriceCite` | none | | |
| `KpfRestPot` (new, committee family) | the slash's nine tenths, paid by allotment ticket of its season, the rest burned after seven days | about 1,300 | a new committee |
| `KpfAllot`, `KpfAllotTicket` (new, committee family) | a season's capacity from an epoch table; allotments to reserves | about 1,600; 600 | step 5 |
| `KpfTShardAllot`, `KpfTShardRestore` (new, library) | a reserve's covered reserve from a ticket; a pot's payment into a reserve | about 900; 800 | step 5 |
| the thirteen payers of the payout limit | min(held, covered reserve); two fields in the ledger | about 30 bytes each; ledger 45 to 61 | step 5 |
| `KpfStmtDisputePoint` | a lapse on kinds 5, 9, 11, 15: the stater's whole bond to the burn output | 2,763, about nothing | step 4 |
| `KpfStakeH` (new), `KpfCharge` | a judge stake with a home committee, refused on its charges | about 10,200; 200 more | three committees |
| the tool | `market risk` and the order commands (part 7); the committee's loop runs `measure` and claims pots | | now |

## Not established

The members' and the judge's behaviour (the model's judge opens with all it has); the three assumed costs and the
uptime of a member; whether a market of few large committees is what users will choose; the size of every script
above; how an allotment's season and the unbonding time of a day fit the members' cash needs; the miners' price.

## The review of this paper, and what it changes (3 December 2026; one reviewer, with the model run and changed; S1 to S11)

**Where this section and the sections above differ, this section holds.** Every number of the model was
reproduced. What the founder should hear of its three proposals:

- **(2) A seat's weight capped, its deposit not: adopt.** It is the one rule under which no single key decides,
  and a lie then needs eleven seats. It holds only while all fifteen seats stand at the cap (S3).
- **(1) The judge fed by committees' deposits: adopt in this form**: members hold judge stakes of their own
  beside their seats. Committing one coin twice adds nothing, and a ban on judging one's own committee does
  not stop a custodian that sits on every committee. The true limit is honest stake standing idle that nobody
  pays for (S2, S9).
- **(3) A committee's deposit as the size of what it decides: not yet.** As written it lets anyone stop every
  payout, and its safety rests on one lie a week against a judge nobody pays (S1, S2). An account of two can
  only be SHOWN its committee, not bound by it.

| | | What is wrong | Corrected |
|---|---|---|---|
| **S1** | critical | An allotment has no price and does not ask that the shard exists: anyone takes all the capacity and every other shard pays nothing for the season. Only the owner renews, so an owner stops paying winners by not renewing. The measure asks a quorum's attestation in the first epoch: a third silent for five minutes blocks the whole season. This reverses what was decided ("no season, no renewal by anyone: an owner that walks away does not stop payouts") | Allotments priced; each no more than the shard's reserve, written beside the shard; renewed by anyone; with none, the allowance and not nothing. The founder told that it reverses a decision |
| **S2** | high | The liars charge THEMSELVES and take the author's tenth: the honest stake against them must be 95.1 % of theirs, not 86, and at all of it the liars net -969, not -3,169. A winning judge stake comes back with its age begun again: it serves once a week. A second lie in the week runs unopposed for up to seven days (+68,037); two lies against a pool sized for one net +64,868 | The row holds where an honest pool of 0.95 of the stake of EVERY lie the liars can fund in a week stands ready: said so |
| **S3** | high | "Eleven seats" asks all fifteen at the cap: with one seat empty or at 10 KAS, ten seats and 20,000 do. "A refuted charge empties the seat" lets an unanswered contest of 100 KAS remove an honest seat; under a judge that is bought a cartel of ten needs one honest seat emptied to hold the quorum, of nine two, of eight four | The tool shows the fewest seats that make a quorum; the cost of losing a seat put to the founder |
| **S4** | high | The rent is assumed and never designed (no price, no path to members). Dues alone pay a seat 0.24 KAS a day (4.4 % a year on 2,000; below the running cost assumed); "1.55 KAS a day" assumes the rent. Capacity counts capped weight alone, so coins above the cap buy neither pay nor capacity: **the founder's reason to deposit above the cap is not yet given by anything here** | The rent designed, or the income's claims dropped |
| S5 | medium to high | "A lapsed price point pays nobody" also stops paying the watch on kinds 5, 9 and 15, the kinds an owner uses against its users; step 1's grid already lets a careful stater answer from published signatures, so the accomplice's way this closes is mostly closed | A trade-off for the founder; one option: burned on kind 11 alone |
| S6 | medium | The custodian's rows in numbers (the judge honest, the slash whole): owning 8 of 33 shards the liars net **+16,787**; half **+36,762**; all **+72,273**; with a judge of their own +31,866 to +72,600. "-3,169" holds only where the custodian owns no shard | Printed in the break-even page |
| S7 | medium | The pot pays by allotment, not by loss: shards that were not robbed and the liars' own are paid alike; "590 of 571" asks a whole slash, every shard robbed at the most, and 98 % of capacity allotted; the slash's script cannot read a season's capacity | The capacity carried in the ticket; pots numbered |
| S8 | medium | New objects under the committee's id widen the settle's check by length and tag, which takes every object of the id for the committee's or a table | Every reader of the id checked before anything is built |
| S9 | medium | "One coin cannot be both" is a choice of layout (the fifteen seats share one output): the founder's form (coins above the cap, committed with the seat's own charges first, out of its weight) gives the same safety as a stake apart. With custodians on every roster the honest stake needed is the greater of 0.95 of eleven caps a lie and 0.8 of the custodian's aged judge stake | The reason said again |
| S10, S11 | low | Three of the model's checks cannot fail. A shard at twice its requirement allotted for its requirement waits up to 19.6 h, 84 % of epochs waiting | Allotments sized to what a shard holds |

**What stands**: the quorum's arithmetic (ten of fifteen equal seats are 66.7 %: eleven are needed); the fee
pool pays by weight; a slash burns the rest and a verdict ends in its own settlement (so no script reads it
today, and a pot would make it readable); the fine for a missed grid time rightly dismissed (4.01 KAS a day
against 0.24 of dues: absence is provable only by an ask); no double use of one coin.

**The questions for the founder, as the reviewer puts them** (these replace part 8):
1. Cap each seat's weight at a number the committee names? *Costs*: a large honest deposit adds nothing, and
   the cap holds only while all fifteen seats sit at it. *Buys*: no single key decides; a lie needs eleven seats.
2. Keep paying the fee pool by weight? *Costs*: coins above the cap earn nothing, so the reason to deposit
   more goes. *Buys*: users do not pay for idle coins.
3. Should a proven lie remove the whole seat? *Costs*: a member that is offline, or faces a bought judge,
   loses its seat. *Buys*: a lie ends in about thirteen hours.
4. Allotments: not as designed (anyone could freeze every shard; it reverses "no season"). To be designed
   again with a price and a fall back to the allowance, if 5 is answered yes.
5. Who stands ready as judge? Week-old stake of about 95 % of the liars' seats for every lie they can fund in
   a week: about 21,000 KAS a lie, about 2,000 a year of idle capital. Nobody pays for it today.
6. A slashed stake: burned, or paid to the season's shards? *Costs*: paid by allotment and not by loss, so a
   custodian gets its own share back. *Buys*: robbed shards are mostly repaid.
7. Should a price point nobody answers still pay its disputer half? Yes keeps the watch paid; no removes an
   accomplice's profit that the grid has mostly removed already.

## Decided (3 December 2026; by the author, under the founder's standing word "the recommendations, for now"; none is built against, each may be said again)

| | The question | Decided |
|---|---|---|
| 1 | A member's weight capped at a number the committee names | **Yes**, when the committee's scripts are next opened; until then the tool shows the fewest members that make a quorum |
| 2 | The fee pool paid by weight | **As it is** (by weight). The founder's reason to deposit above the cap waits for a rent of allotments, which is not designed |
| 3 | A proven lie removes the whole member | **No**: the forfeit as built (a bought judge would remove honest members) |
| 4 | Allotments (a committee's deposit as the size of what it decides) | **Not now.** To be designed again with a price and a fall back to the payout limit, after question 5 has an answer and after step 5 (the payout limit) is built |
| 5 | Who pays the judge's standing stake | **Nobody yet; left open on purpose** until there are several committees. Until then the tool shows, before a user signs, what the committee and its judge have at stake against what stands under that committee (`RESEARCH-ORACLE-FAILURES.md`, its first measure) |
| 6 | A slashed stake | **Burned, as built** (paid by allotment it returns to a custodian's own reserves) |
| 7 | A price point nobody answers pays its disputer half | **Yes, as built**: the watch stays paid; with the grid in the scripts a citation exists for every time a statement can be of |
| | A price kept on chain before a reserve pays (`DESIGN-BOND-BEHIND.md`, its review B6) | **No**: the goal's third row stays (the committee signs where a statement is disputed). The grid gives most of it: each member signs every grid time and keeps it by itself (`member run`), to be brought where a statement is disputed; nothing is published |

Nothing here waits on the founder. What it changes in the order of building: nothing; the tool's two showings
(the fewest members of a quorum; stake against what stands under a committee) go with step 3's tool work.

**The number of members (the founder, 3 December 2026: "fifteen may be too many; five to nine seems right; it is
a variable, later is fine").** Noted for the committee's next opening, with the weight's cap. With the quorum at
67 % of equal weights: 5 members need 4 (one may be away; four must lie); 7 need 5 (two away; five lie); 9 need
7 (two away; seven lie); 10 need 7 (three away); 15 need 11 (four away). Seven is the author's choice to
begin from: it stands two members away as nine does, a lie still needs five, and a citation carries five
signatures where it carries eleven today (a price answered is about 8 kB now, most of it signatures). Fewer
members are fewer parties to agree on a lie; with custodians expected on the members the count that matters is of
owners, which no number of members gives. Not built: the committee's scripts hold fifteen.

