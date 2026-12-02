# Research: oracles and token-vote courts that failed, and what they mean here (the web and the documents; 3 December 2026)

Status: research. Facts of the world are from public sources, every one listed at the end by section; facts of this
design are from `DESIGN-COMMITTEE.md` (5a, 7), `DESIGN-COMMITTEE-STAKE.md` and `DESIGN-COMMITTEE-LIMITS.md` (each
as its closing review corrects it), `ACCEPTANCE-BREAK-EVEN.md`, `DESIGN-WHOLE.md` (its last two sections) and
`THREAT_MODEL-WHOLE.md` 3.4. Nothing built, nothing run, read by no reviewer. "One secondary source" marks a claim
carried by a single press report or community page; where sources disagree, both numbers are given.

The founder's question: Polymarket misjudged something last year; can it be a reference? **Yes, as a warning about
the judge and about who sits in it; the closer reference for the committee itself is the price oracles of 1.10.**

**In one paragraph.** Polymarket's disputed markets are decided by a vote of staked UMA tokens. From 2024 to 2026 the
vote went against the plain reading of the question several times (a minerals deal not made, a suit by most press
accounts worn); one holder reportedly cast about a quarter of a vote through three accounts; in 2026 two newspapers
found that nine or ten wallets cast about half of the votes and that in about one dispute in five a voter held a
position in the market it decided. Nobody was repaid where nobody owned the outcome; the only refund came from
Polymarket's own discretion. What changed was who may PROPOSE (a whitelist, August and September 2025) and which
markets go to a vote at all (price markets moved to signed feeds, September 2025); nothing changed in who may VOTE,
in the vote's weight, or in voters holding positions. The price-oracle cases say the rest: wrong prices stood from two
minutes to (for LUNA) hours, and every loss was bounded by someone who could pause, delist or pay from a treasury. This design
has no such someone, so it must bound loss by scripts, and its judge has the same weaknesses as UMA's vote.

## 1. The cases

| Date | Venue | What was decided | Value decided / what decided it | How it failed | Paid back | Changed afterwards |
|---|---|---|---|---|---|---|
| Jun 2019 | Synthetix (sKRW) | the KRW rate for swaps | a bot's gain of over 37 M sETH (about $1 B reported) / two FX sources | two APIs failed at once; one gave KRW about 1,000 times off; the aggregation passed it | trades reversed by the bot's owner for a bug bounty | the feeds' error handling |
| 20 Sep 2021 | Pyth, BTC/USD | a price read by Solana programs | not reported / 2 of 10 publishers | near-zero quotes weighted by absolute confidence; $5,402 for 12:21 to 12:23 UTC; liquidations where confidence was ignored | none reported | weights by relative difference; publisher tests; integrators told to read the confidence |
| 12 May 2022 | Chainlink LUNA/USD, read by Venus and Blizz | collateral value | Venus about $11.2 M (13.5 M borrowed), Blizz about $8.3 M / a feed floor of $0.10 | the feed held its floor while LUNA traded near $0.01 | Venus from its risk fund; Blizz from LUNA it held | Chainlink lowered the floor |
| 11 Oct 2022 | Mango Markets | MNGO as collateral | $110 to 117 M borrowed / a pump of the thin spot market, about $0.038 to $0.91 | the oracle reported a real but manipulated price | about $67 M returned under a DAO-approved deal; the rest kept as a "bounty" | the venue later wound down |
| Jun 2024 | Polymarket / UMA | was Barron Trump involved in $DJT | over $1 M of bets / the UMA vote | the vote said No; Polymarket said "UMA got this resolution wrong" | Polymarket refunded the Yes side (sum not stated) | a "near-term solution", not specified |
| 25 Mar 2025 | Polymarket / UMA | Ukraine agrees a minerals deal before April | about $7 M of volume / about 5 M UMA, a quarter of the vote, one holder over three accounts (alleged) | resolved Yes with no deal made | nothing: "not a market failure" | monitoring promised; the proposer whitelist in August |
| 26 Mar 2025 | Hyperliquid, JELLY perpetual | the settlement price | the HLP vault's unrealized loss, $12 to 13.5 M / validators, most stake the Foundation's | validators delisted and settled at $0.0095, the attacker's entry, not the oracle | the Foundation paid users but flagged addresses | open-interest caps tied to market cap; delisting by on-chain vote (secondary) |
| 1 Jul 2025 | Polymarket / UMA | did Zelenskyy wear a suit | $79 M to over $237 M of volume (figures differ) / a concentrated UMA vote | proposed Yes, disputed twice, final No, against most press wording | nothing | none announced |
| 10 Oct 2025 | Binance | collateral value from its own book | $283 M paid / single-venue prints | USDe below $0.66 on Binance alone | $283 M to holders of USDe, BNSOL, WBETH collateral | its index to weigh redemption prices |
| 10 Dec 2025 | Polymarket / UMA | Trump declassifies UFO files in 2025 | about $16 M / two proposals, two disputes, a vote | Yes with no order found (one secondary source) | none reported | none |
| 10 Mar 2026 | Aave (CAPO) | the wstETH exchange rate | about $26 to 27 M liquidated, 34 accounts / an off-chain snapshot | the rate 2.85 % low by a desynchronised snapshot | 141.5 ETH recovered and up to 345 ETH of the DAO's | borrow caps cut for a time |
| 3 Jun 2026 | Polymarket / UMA | did Strategy sell bitcoin by 31 May | $14 to 85 M (figures differ) / 98.6 % of voting power | sold 26 to 31 May, disclosed 1 June: the rules' "time frame" read against Yes | nothing; one trader's legal notice | none |
| Jun 2026 | Polymarket / UMA | a "permanent" US-Iran peace deal | over $120 M (one contract; about $345 M on related ones) / over 99 % voting Yes | a 60-day memorandum ruled permanent; still pending when reported | none reported | none |
| May 2026 | (the system) | | | WSJ and Bloomberg: voters are bettors; a few wallets decide (1.5) | | the replacement work "on pause" |

### 1.1 How a disputed Polymarket market is decided (as documented)

1. A proposer posts an answer and a bond, about $750 (USDC.e). Anyone may dispute within **two hours** with an equal
   bond; undisputed, the answer is final and the proposer has its bond and a reward.
2. Disputed: 24 to 48 hours of discussion, then a vote of staked UMA. The winner of proposer and disputer has its
   bond back and half the loser's (Polymarket's help page).
3. The vote (UMA's DVM): secret **commit for 24 h, reveal for 24 h**; it resolves when at least 5 M UMA vote (GAT)
   and **65 % of staked UMA** agree (SPAT); otherwise it rolls to the next round, at most four times.
4. A staker that misses a vote or votes with the losing side loses **0.1 % of its stake a vote**, paid to the
   majority; stakers are paid emissions pro rata; unstaking takes a week.
5. Nothing bars a voter from holding a position in the market it decides, and voters are pseudonymous.
6. Polymarket's help page says it "cannot alter or reverse market resolutions". It cannot change the chain's
   answer, but it paid the Barron refund from its own choice, and Bloomberg reports it can override, rarely.

### 1.2 The minerals deal (March 2025)

"Ukraine agrees to Trump mineral deal before April?", about $7 M traded; Yes went from 9 % to 100 % between 24 and 25
March and the market resolved Yes on 25 March with no deal made. A researcher reported that one holder voted about
5 M UMA from three accounts, about 25 % of the vote (Cointelegraph, CoinMarketCap; no primary trace found); a trader
argued instead that the deciders were UMA holders who "do not trade on Polymarket" and that it was negligence.
Polymarket on Discord: "an unprecedented situation", the market "resolved against the expectations of our users and
our clarification", but "wasn't a market failure": no refunds. UMA made no statement in any report found. The dollar
value of the 5 M UMA was not reported by any source read.

### 1.3 The suit (June to July 2025)

The window ran 22 May to 30 June; Zelenskyy wore a black military-style jacket at the NATO summit on 24 June, which
several outlets (and Polymarket's own news account) called a suit. A similar May market had resolved "not a suit".
The June market was first proposed Yes, disputed twice, and finalised **No** on 1 July: "a consensus of credible
reporting has not confirmed that Zelenskyy has worn a suit". Volume is reported as $79 M (that market), $160 M and
over $237 M. One community page says a holder controls three wallets of about 2 M UMA each and revealed one vote of
three (one secondary source). Proposals to reassess were rejected the same day; nobody was repaid.

### 1.4 Barron Trump and $DJT (June 2024)

Over $1 M; UMA voted No; Polymarket posted "We firmly believe that UMA got this resolution wrong", then "it is
conclusive that he was, in fact, involved in some way", and refunded the Yes side. Critics noted it gave no evidence.
It is the one case found where a wrong vote was paid for, and it was paid by the venue, off the oracle.

### 1.5 2026: more disputes, the same voters

The WSJ (17 to 18 May 2026, read through two secondary reports): at least **60 %** of active UMA voters linked to
Polymarket accounts; about **300 disputes, one in five**, with at least one voter holding a position in the market;
in most disputes over half the votes from the **ten largest wallets**; over 1,150 disputed markets in January to May
2026, more than all 2025. A pooling service fired a member who admitted voting on disputes while betting on them.
Risk Labs: "We have never seen any credible evidence of UMA market manipulation." Polymarket: 0.2 % of contracts
reach a vote, and its terms assume "no responsibility for any dispute". Bloomberg (late May 2026): **nine wallets**
cast about half the UMA voted over three years, out of 6,400 accounts, "always voted together and for the winning
side"; about 2,000 contracts disputed in a year; 230 contracts of over $1 B volume resolved by vote in April 2026;
Discord talk "focuses on guessing which side the largest holders will back". The research with Eigen Labs announced
in 2025 to improve or replace the vote is "on pause". An Oxford Business Law Blog post (19 November 2026) calls the
vote a beauty contest: voters "anticipate the majority rather than assess the facts", and give no reasons.

### 1.6 JELLY on Hyperliquid (26 March 2025)

An account opened a large JELLY short and let it be liquidated into the protocol's HLP vault while the token was
pumped elsewhere; HLP's unrealized loss reached about $12 M (The Block) or $13.5 M (CoinDesk). Validators voted to
delist the perpetual and settled it at **$0.0095, the attacker's entry, not the oracle's price**; HLP ended the day
about $700,000 up; the Hyper Foundation paid users but flagged addresses. Blockworks: more than half the stake sits
with five Foundation validators (one secondary source puts it at 78 %). Its oracle is a validator-published weighted
median of exchange prices every three seconds. **The lesson for a committee: the validators were the party that
lost, and they changed the price.** Two weeks earlier a $306 M ETH long had been, in its own words, more than its engine could accommodate.

### 1.7 The price floor (LUNA, May 2022) and the bad publishers (Pyth, September 2021)

Chainlink's LUNA/USD feed reached its hard-coded minimum and stopped at about $0.10 while LUNA traded near $0.01;
borrowers deposited LUNA at ten times its worth; Venus lost about $11.2 M (its risk fund paid), Blizz about $8.3 M
(its timelock stopped it pausing in time). **A circuit breaker that freezes a price is a stale price, and a stale
price is an exploit.** At Pyth two of ten publishers sent near-zero BTC prices through software bugs; the weighted
median gave them high weight; BTC read $5,402 for two minutes and programs that ignored the confidence liquidated.

### 1.8 Three more

**Mango (October 2022)**: the oracle was right about a market that had been pumped; "neither oracle providers have any
fault" (Mango); about $67 M came back by a deal the DAO voted, the rest kept. **Binance (October 2025)**: collateral
valued from its own book while USDe printed below $0.66 there alone; $283 M paid. **Aave (March 2026)**: a cap on how
fast a rate may rise, set off chain, held wstETH 2.85 % low; $26 to 27 M liquidated; the DAO pays.

### 1.9 What UMA and Polymarket changed afterwards

| Date | Who | Change |
|---|---|---|
| Jun 2024 | Polymarket | refund of the Barron Yes side; promised improvements, not specified |
| 19 Feb 2025 | UMA, Polymarket, Eigen Labs | research on a next oracle: "P+ε style attacks can limit [the DVM's] economic security"; to treat bribery as "intersubjective". Reported "on pause" in May 2026 |
| 26 Mar 2025 | Polymarket | no refunds; "new monitoring systems"; clearer rules |
| 29 Jul / 6 Aug 2025 | UMA (UMIP-189) | a Polymarket-managed oracle (MOOV2): an owner sets the proposer and requester whitelists, the least liveness and the largest bond; upgradable by a 2-of-2 multisig of Polymarket and Risk Labs |
| 12 Aug 2025 | UMA, Polymarket | proposals from whitelisted addresses only: 37 at first (20+ proposals in 3 months above 95 % right); whitelisted proposers had made 96 % of proposals at 99.7 % right, others 85.8 %. **Anyone may still dispute; the vote is unchanged** |
| 5 Sep to Nov 2025 | UMA | a whitelist per market; criteria 5+ proposals at 95 % over 6 months; 37, then 156, then 177 addresses; wrong proposals down 59 %, disputes down 68 % (first month) |
| 12 Sep 2025 | Polymarket | price markets (crypto pairs) settled by Chainlink Data Streams and Automation, not by proposal and vote |
| 2026 | Polymarket | considering a token of its own to take resolution in (one secondary source); nothing launched |

Not found: any change to the bond's size for ordinary markets, to the vote's 65 %, 5 M or 0.1 %, to voters holding
positions, or to any one voter's weight. One report says MOOV2 restricted VOTING to 37 addresses: UMA's own posts say
it restricted PROPOSING.

### 1.10 The cases closest to this design: a signed price that was wrong

| Case | Who signed or accepted it | How long it stood | What bounded the loss | Who paid |
|---|---|---|---|---|
| Pyth BTC | 2 publishers of 10, through aggregation | 2 minutes | readers that checked the confidence interval | nobody reported |
| LUNA floor | Chainlink's feed, by its own minimum | hours (span not confirmed) | Venus paused the market; Blizz could not (timelock) | Venus's risk fund |
| sKRW | Synthetix's oracle | not confirmed | the team paused and negotiated | the bot's owner gave it back |
| JELLY | validators, against the oracle, for their vault | the market was delisted the same day | a validator vote; then open-interest caps | the Foundation |
| CAPO | an off-chain risk process | "temporary" | borrow caps cut by hand | the DAO |

In every row a person or a foundation could stop the market within minutes to hours. **Here no one can, by design**,
and a lie lasts thirteen hours at the least.

## 2. How each mechanism is meant to hold, and where it broke

| Mechanism | Its security condition, in a sentence | The attack or failure that worked | The remedy tried |
|---|---|---|---|
| UMA's proposal and challenge | a wrong answer is disputed for profit within two hours | bonds of about $750 under markets of millions; careless or early proposals (85.8 % right off the whitelist) | the proposer whitelist |
| UMA's vote (DVM) | buying 51 % of the tokens costs more than corruption pays: "the total market cap of the participating UMA voting tokens needs to be >200% the system-wide PfC" (older docs), held by fees and buy-and-burn; today's docs say only that an attack would depreciate UMA | a quarter of a vote from one holder (alleged); nine wallets half; voters with positions; the docs admit enforcement is manual ("tokenholders must manually observe the PfC and CoC") and that unregistered users make the true PfC higher ("parasitic usage") | none to the vote; price markets taken out of it |
| Schelling voting (UMA, Kleros) | each voter expects the others to vote the truth, the focal point | a voter is paid for the majority, not the truth, so it votes the expected majority: the whales' | none |
| Against P+ε | a bribe must exceed the honest reward | Buterin (2015, crediting Andrew Miller): a bribe promised only if the attack fails costs nothing when it works; UMA's known issues: twice the reward suffices | UMA: raise the reward; the Eigen research, paused |
| Augur's fork | a dispute bond of 2.5 % of REP forks the chain of markets; REP in a false fork is worthless; integrity while REP's market cap is 3 times open interest (fees aim at 5) | not the fork: cheap invalid markets in 2019 (about 10 % invalid against a validity bond of 1 %) | v2 made "Invalid" tradeable |
| Kleros | jurors take the stake of the incoherent; appeals add jurors up to the General Court; a fork that removes an attacker's tokens is the last resort | the "50 ETH Doge" case: the operator was the party, its token-holding jurors ruled for it | none reported |
| Reality.eth | each answer at least doubles the last bond; the last right answerer takes the bonds; an arbitrator the asker chose is final | no incident confirmed; by its own words it "passes the problem on to an arbitrator" | |
| Signed feeds (Pyth, Chainlink, validators) | many signers, robust aggregation, readers that check | bad publishers over-weighted; a floor held; a thin market pumped; validators overriding for their own vault | aggregation fixed; floors lowered; caps; treasuries paid |

## 3. What is the same here and what differs

The committee is this design's DVM: what 67 % of fifteen members sign is the price, with no appeal. The judge is a
second line that decides afterwards what a lie costs (`DESIGN-COMMITTEE.md` 0, 5a). So UMA's lessons about a vote
apply first to the members and then to the judge.

| | The lesson | Here | State |
|---|---|---|---|
| 1 | The cost to corrupt must exceed what it decides, and be enforced | no script sums the gross under a committee; the tool shows it (`market risk`, 15.27); allotments rejected as written (STAKE S1). A bilateral position names any committee unregistered: UMA's "parasitic usage" by construction | **open: CJ16, X-5, S1**; lack on chain |
| 2 | A question of meaning invites the vote's own reading | a number at a DAA score against a tolerance `g` of at least four spreads, by a hashed feed definition; "a closed session has no true price" | **have, better**; open D11 (a lie within the tolerance is never charged, CJ2) |
| 3 | Prices by signatures, the vote only for faults (Polymarket, September 2025) | the committee signs; the judge only slashes | **have, better** |
| 4 | Aggregation that a few bad signers cannot move (Pyth) | 67 % of weight within 10 bp, or nothing; the weighted median dropped after C1-F1 | **have, better** |
| 5 | Equivocation proven without a vote | `member forfeit`: two prices for one grid time, nine tenths burned (CJ7) | **have**; no case had it |
| 6 | Who may propose (MOOV2) | step 1: withdraws by the owner, the user's kinds by the user, liquidations and sales by the user or the owner (decided 5) | **have, built**; the same cost: Executors no longer compete for reserve-backed liquidations |
| 7 | The proposer's bond against what it moves | 10 % of a margin, 0.2 KAS at the least; a call a hundredth of the reserve (step 1); a fifth (step 4) | **open: X13, step 4** |
| 8 | Voters who are parties (WSJ; Kleros' Doge; JELLY) | judge stakers may be members, reserve holders or counterparties; a bar binds an id, not an owner; custodians net +16,787 to +72,273 | **open: S6, S9, CJ10**: the same; worse if members are made the judge |
| 9 | Concentration, one owner in many positions | a weight cap stops one member, not one owner; eleven members only while all fifteen sit at the cap | **open: S3**; on paper |
| 10 | Voters follow the expected winner | open totals, losers' stake to the winners, "whoever holds most of a judge block's aged stake wins every dispute" (5a) | **open: CJ10**: the same |
| 11 | P+ε and bribes | nothing; an undefended NO wins nothing (C5-F1), so honest stake is cheap to outbid | **lack** |
| 12 | Standing honest stake must be paid | UMA pays emissions and fines absence; here nobody pays: 0.95 of every lie in a week, about 21,000 KAS a lie, once a week | **open: S2**; decision 8 "nobody now" |
| 13 | A deterrent in the voting token's value | UMA, Augur, Kleros: a false vote devalues the voter's own token. Here stake is KAS, which a false verdict does not devalue | **lack, by design** (no token; also no thin token to pump, as Mango's) |
| 14 | A line above the vote (fork, General Court, arbitrator, the venue's override) | none: the judge's majority is final; the miners' price is not established | **lack**, said (COMM 7) |
| 15 | Victims repaid | a slash is burned; no script reads a verdict (STAKE 3.1); the pot designed, paid by allotment not loss (S7) | **lack; open S7** |
| 16 | How long a wrong price stands | 13 h at the least, no upper bound (CJ3, D8); about 13 h if a refuted charge empties the member (STAKE 3.3) | **open: CJ3** |
| 17 | Loss bounded per period (open-interest and borrow caps) | the payout limit, 5 % at once and 2 % an hour (decided 7); a bilateral position by its pot | **decided, not built (step 5)** |
| 18 | A frozen price is an exploit (LUNA) | fail closed: no price, nothing happens; but "no price since S" pays the last strike after a day | **open: K6** |
| 19 | Silence aimed at chosen times | UMA rolls a vote without quorum; no aimed refusal found in any case. Here a third refuses chosen times, uncharged | **open: K2, CJ5**; a limit |

**Where this design is better.** It rules on a number against a tolerance, not on what "suit", "permanent" or
"within the time frame" mean, which is what three of Polymarket's five disputes of 2025 and 2026 turned on. A corrupt judge
cannot make a false price; it can only spare liars or slash an honest member (STAKE 4.4). Two prices for one grid time are
slashed with no vote. The spread rule fails closed where Pyth's median failed open. Judge stake must be aged seven
days before the charge, so it cannot be bought after the lie.

**Where it is the same or worse.** The committee and the judge are drawn from the same few parties that stand
behind reserves and positions (STAKE 5), as UMA's voters are Polymarket's bettors. The honest side of the judge is
idle, unpaid and usable once a week (S2), where UMA pays its voters. A verdict reaches nobody (STAKE 3.1), as the
minerals vote reached nobody. A lie lasts hours where pausable venues cut theirs in minutes. Nothing stands above
the judge. And the scale is smaller: Polymarket's vote draws on 6,400 accounts and still nine decide; on the testnet
the judge is the one committee's own stakers (STAKE 4.5).

## 4. What to take

| | Measure | Whose | Cost | Moves |
|---|---|---|---|---|
| M1 | Before a user signs, print **what stands against what is at stake**: the least stake of a quorum under the cap rule; the judge block's aged stake held by keys that are not this committee's members; the gross the tool can see under the committee; the gross above which a lie of 13 h pays (the stake over 1.42 % under honest owners, over 6.92 % under accomplices: STAKE 1.5); "on an account of two a lie takes the pot at any size". **Refuse by default** where the visible gross exceeds half that line (UMA's 200 %), unless forced | the tool alone | no script; blind to bilateral positions outside the registry, as UMA is to "parasitic usage" (said in the print) | CJ16 and 15.27 from shown to refused by default; the two-thirds row said in numbers |
| M2 | **A refuted charge empties the member; an unbonding time of a day** (STAKE 3.3) | scripts (a new committee); the founder's question 3 | an honest member that misses a round loses its member (S3) | CJ3, D8: a lie of about 13 h where the honest side opens with 0.8 of the liars' stake |
| M3 | **The payout limit before anything of worth**, and "no price since S" paid through it: on a reserve-backed position a2's closing notes count against the payout limit; on a bilateral position its pot | scripts (step 5, decided) | waits of hours on honest payouts (decided 7) | the two-thirds row (bounded); K6 bounded as LUNA's floor was not |
| M4 | **A slashed stake that a script can read**: the pot, paid by loss where it can be and by allotment otherwise (STAKE 3.2 with S7) | scripts; the founder's question 6 | about 2,650 bytes of scripts (STAKE 3.4); a custodian repaid its own share (S6) | STAKE 3.1 "nothing a script can read"; the only repayment open to a design with no treasury |
| M5 | **Pay the judge's standing stake**: a share of the fee pool to aged judge stake that names a home committee, from three committees; until then, say that its strength is unpaid | the founder (decision 8); scripts later (`KpfStakeH`) | a rent on users; paid stake draws the parties (the WSJ's 60 %) | S2 from a hope to a priced condition |
| M6 | **A conflict register**: for each charge, the tool lists judge stakes whose keys, or coins within a few hops, trace to a member, a reserve's holder, the charged key or the user's counterparty, and the share of the lead they make | the tool alone | catches the careless, not the careful (keys are cheap); the WSJ found its 60 % by such tracing | S6, CJ10: shown, not held |
| M7 | **Keep the judge's question replayable**: the feed definition names at least three venues, a median and an outlier rule; members publish their per-venue readings with each grid signature; `charge` and `charge answer` print the replay | the founder (definitions; market ids change); the tool | market ids rehashed; storage off chain; venue licences (`ARCHITECTURE-CLEARING.md` 2459: open before mainnet) | D11 narrowed in practice; a false majority (CJ10) must contradict a public file |
| M8 | **The weight cap per member** (STAKE 1), with the tool printing the fewest members that make a quorum and "nothing shows that two seats are not one party" | scripts (a new committee); the founder's question 1 | a large honest deposit adds nothing | one key never decides; S3 shown |

**One principle above the eight.** Polymarket's users lost where the vote was the only line. Here the judge must stay
the second line: no exit's safety should rest on a verdict, and the payout limit (M3) and the pot of a bilateral position
should bound the loss before any verdict comes. Where that holds, a bought judge costs a lie's price, not users'
coins; where it does not (bilateral positions whose liar is a side; a custodian's own reserves) it is a limit to say.

**The founder's three proposals of today, against the cases.**
- *A member's weight capped, its deposit not*: **supported.** Every vote case turned on concentration (a quarter of a
  vote; nine wallets; a Foundation's majority). **Warned**: the minerals vote came through three accounts of one
  holder, so a cap per member bounds keys, not owners (S3).
- *A committee decides nothing larger than its deposit*: **supported in principle**: it is UMA's and Augur's own
  condition. **Warned**: neither enforced it automatically (UMA's docs: manual; unregistered users raise the true
  value), and as designed here it lets anyone freeze payouts (S1). Take it now as M1, on chain for reserves only after
  S1.
- *The judge fed by other committees' members*: **warned against as the main source.** The WSJ's bettors-as-voters,
  Kleros' court ruling for its operator and Hyperliquid's validators settling for their vault are the same shape: a
  judge drawn from the parties decides for the parties. **Supported only** in that the stake must come from
  somewhere and members have it (S2), with the home bar, M5's pay and M6's register; never as the only judge. (The
  review adopted it as members' own judge stakes beside their members; the cases add that it must not be all of it.)

## 5. Not confirmed

- The holder behind about 5 M UMA in three accounts (March 2025): researchers' claims relayed by the press; no
  primary on-chain record found; the dollar value of those tokens was not reported.
- Whether the deciding voters in the minerals and suit markets held positions in them: claimed both ways.
- "Fewer than ten holders supplied nearly all of about 18 M UMA in the suit vote, three over 70 %": seen in a search
  summary without a pinned source; another source gives ten wallets over 60 %, the top three 27.5 %.
- A suit-market holder revealing one vote of three: one community page.
- The suit market's volume ($79 M, $160 M, over $237 M), its window's start (22 May; one report says 22 March) and
  its first proposal's date; the Strategy market's ($14 to
  15 M against $85 M); the Iran markets' ($120 M one contract; $345 M or $354 M in total in one source).
- Whether a first dispute resets the proposal and only a second goes to a vote: secondary explainers say so;
  Polymarket's help page describes one dispute going to a vote.
- The WSJ and Bloomberg articles themselves (paywalled): read through Gate, CryptoBriefing and Bloomberg Línea.
- Gas rebates ended for pooled delegates from 15 June 2026: one aggregator.
- Hyperliquid's dynamic open-interest caps and on-chain delisting votes: secondary reports of its statement; whether
  live today not checked. The Foundation's 78 % of stake: one secondary source.
- How long the LUNA floor, the sKRW rate and the CAPO rate stood.
- That the Mango attacker voted his own tokens for his deal; the sum he kept ($40 to $47 M reported).
- Any Reality.eth question decided wrongly by its arbitrator; any Augur fork in practice.
- Binance's index as the root cause of its October 2025 losses (Binance blamed the crash and stale orders).

## Sources

**Part 1: Polymarket and UMA**
- [Polymarket help: how markets are disputed](https://help.polymarket.com/en/articles/13364551-how-are-markets-disputed)
- [UMA docs: how UMA's oracle works](https://docs.uma.xyz/protocol-overview/how-does-umas-oracle-work)
- [UMA docs: DVM 2.0](https://docs.uma.xyz/protocol-overview/dvm-2.0)
- [The Block: Polymarket contradicts UMA on Barron Trump (27 Jun 2024)](https://www.theblock.co/news/markets/2024-06-27-polymarket-contradicts-umas-resolution-on-barron-trumps-involvement-with-djt-token-302171)
- [crypto.news: Polymarket reverses the oracle's decision, refunds](https://crypto.news/polymarket-reverses-oracle-decision-on-barron-trumps-involvement-in-djt-meme-coin/)
- [The Block: "unprecedented" (26 Mar 2025)](https://www.theblock.co/post/348171/polymarket-says-governance-attack-by-uma-whale-to-hijack-a-bets-resolution-is-unprecedented)
- [Cointelegraph: whale, 5 M UMA, three accounts](https://cointelegraph.com/news/polymarket-trump-ukraine-bet-whale-governance-attack)
- [Decrypt: Polymarket breaks silence](https://decrypt.co/311634/polymarket-allegations-oracle-manipulation)
- [CoinMarketCap Academy: the $7 M market](https://coinmarketcap.com/academy/article/polymarket-faces-backlash-as-dollar7m-ukraine-mineral-deal-bet-resolves-incorrectly-raising-manipulation-concerns)
- [CoinDesk: the $750 bond](https://www.coindesk.com/markets/2025/03/27/polymarket-uma-communities-lock-horns-after-usd7m-ukraine-bet-resolves)
- [Decrypt: "No" on the suit](https://decrypt.co/329210/polymarket-rules-no-237m-controversial-bet-over-zelenskyys-suit)
- [Cointelegraph: the suit dispute again](https://cointelegraph.com/news/zelensky-suit-polymarket-dispute-ignites-again)
- [crypto.news: whale votes and the suit](https://crypto.news/polymarket-under-fire-as-whale-votes-distort-zelenskyy-suit-outcome-whats-going-on/)
- [Polymarket Guide (community): reaction to the suit](https://polymarketguide.gitbook.io/polymarketguide/case-studies/the-suitgate-saga/community-reaction)
- [CryptoSlate: the UFO files market](https://cryptoslate.com/polymarket-faces-major-credibility-crisis-after-whales-forced-a-yes-ufo-vote-without-evidence/)
- [The Block: Strategy sale upheld "No" (4 Jun 2026)](https://www.theblock.co/news/ecosystems/2026-06-04-polymarket-upholds-no-outcome-strategy-bitcoin-sale-market-403600)
- [KuCoin flash: $85 M Strategy dispute](https://www.kucoin.com/news/flash/85m-polymarket-dispute-over-microstrategy-s-bitcoin-sale-tests-uma-s-oracle)
- [CryptoBriefing: judges betting on their own cases](https://cryptobriefing.com/polymarket-dispute-resolution-scrutiny/)
- [The Block: the "permanent" Iran peace market (17 Jun 2026)](https://www.theblock.co/news/markets/2026-06-17-trump-comments-fuel-dispute-over-polymarkets-120-million-permanent-iran-peace-deal-market-405117)
- [Finance Magnates: the Iran dispute](https://financemagnates.com/fintech/polymarkets-354m-iran-dispute-exposes-prediction-markets-settlement-problem)
- [TheNextWeb: $345 M Iran peace bet](https://thenextweb.com/news/polymarket-345-million-iran-peace-deal-dispute-uma-whale-voting)
- [Gate News: the WSJ investigation](https://www.gate.com/news/detail/the-wall-street-journal-investigates-polymarket-arbitration-system-21183884)
- [CryptoBriefing: voting revamp delayed](https://cryptobriefing.com/polymarket-whale-voting-dispute-delays/)
- [Bloomberg Línea: nine wallets (29 May 2026)](https://www.bloomberglinea.com/cripto/las-disputas-en-polymarket-exponen-el-lado-oscuro-de-los-mercados-de-prediccion/)
- [Oxford Business Law Blog: The Illusion of Justice (19 Nov 2026)](https://blogs.law.ox.ac.uk/oblb/blog-post/2026/11/illusion-justice-dispute-resolution-polymarket)

**Part 1: price oracles and venues**
- [Synthetix: response to the oracle incident](https://blog.synthetix.io/response-to-oracle-incident/)
- [Cointelegraph: Synthetix reverses for a bounty](https://cointelegraph.com/news/synthetix-reverses-oracle-error-caused-misplaced-seth-in-exchange-for-a-bug-bounty)
- [The Block: Synthetix, 37 M sETH](https://www.theblock.co/news/defi/2019-06-24-synthetix-suffers-oracle-attack-potentially-looting-37-million-synthetic-ether-28748)
- [Pyth: root cause analysis](https://pyth.network/blog/pyth-root-cause-analysis)
- [Forklog: Pyth's 90 % BTC plunge](https://forklog.com/en/on-chain-oracle-pyth-on-solana-records-90-bitcoin-price-plunge/)
- [Blizz Finance post-mortem](https://medium.com/@blizzfinance/blizz-finance-post-mortem-2425a33fe28b)
- [Halborn: the LUNA price dip exploits](https://halborn.com/explained-the-luna-price-dip-exploits-may-2022/)
- [rekt: Venus and Blizz](https://rekt.news/venus-blizz-rekt)
- [CertiK: Mango incident analysis](https://www.certik.com/blog/mango-market)
- [Cointelegraph: how low liquidity cost Mango](https://cointelegraph.com/news/how-low-liquidity-led-to-mango-markets-losing-over-116-million)
- [Blockworks: Mango wants Eisenberg to pay](https://blockworks.co/news/mango-markets-wants-eisenberg-to-pay)
- [Cointelegraph: Mango shuts down](https://cointelegraph.com/news/mango-markets-shuts-down-following-sec-settlement)
- [The Block: Hyperliquid delists JELLY](https://www.theblock.co/news/defi/2025-03-26-hyperliquid-delists-jellyjelly-memecoin-amid-whale-manipulation-fiasco-348314)
- [Decrypt: JELLY settled at $0.0095](https://decrypt.co/311713)
- [Blockworks: Hyperliquid's "validator put"](https://blockworks.co/news/hyperliquid-decentralization-validator-put)
- [CoinDesk: $13.5 M squeeze](https://hotfix.coindesk.com/markets/2025/03/26/hyperliquid-delists-jellyjelly-after-vault-squeezed-in-usd13m-tussle)
- [AMBCrypto: Hyperliquid responds](https://ambcrypto.com/hyperliquid-responds-to-jelly-delisting-and-criticism-what-will-happen-next)
- [Hyperliquid docs: robust price indices](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/robust-price-indices)
- [The Block: Binance pays $283 M](https://www.theblock.co/news/markets/2025-10-12-binance-pays-283-million-in-compensation-following-fridays-depegs-covering-user-losses-374295)
- [The Block: Aave's CAPO glitch](https://www.theblock.co/news/ecosystems/2026-03-10-aave-oracle-glitch-wsteth-393121)

**Part 1.9: what changed**
- [UMA blog: managed proposers (12 Aug 2025)](https://blog.uma.xyz/articles/managed-proposers)
- [UMA blog: managed proposers update (8 Nov 2025)](https://blog.uma.xyz/articles/managed-proposers-update)
- [UMA forum: UMIP-189](https://discourse.uma.xyz/t/umip-189-approve-new-managedoptimisticoraclev2-deployment/2229)
- [UMA blog: UMA, Polymarket and EigenLayer research (19 Feb 2025)](https://blog.uma.xyz/articles/uma-polymarket-and-eigenlayer-research-a-next-gen-prediction-market-oracle)
- [The Block: Polymarket turns to Chainlink (12 Sep 2025)](https://www.theblock.co/news/ecosystems/2025-09-12-polymarket-turns-to-chainlink-oracles-for-resolution-of-price-focused-bets-370444)
- [Polymarket Guide (community): securing the oracle](https://polymarketguide.gitbook.io/polymarketguide/case-studies/securing-the-oracle)

**Part 2: mechanisms**
- [UMA (older docs): economic architecture](https://contracts.docs.umaproject.org/oracle/econ-architecture)
- [UMA (older docs): known issues](https://contracts.docs.umaproject.org/oracle/known-issues)
- [Ethereum blog: the P + epsilon attack (28 Jan 2015)](https://blog.ethereum.org/2015/01/28/p-epsilon-attack)
- [Augur white paper v2.0](https://ar5iv.labs.arxiv.org/html/1501.01042)
- [Decrypt: is Augur being gamed](https://decrypt.co/6010/is-augur-being-gamed)
- [Cointelegraph: Augur scam on Reddit](https://cointelegraph.com/news/redditors-call-out-reported-scam-on-blockchain-based-prediction-platform-augur)
- [Wikipedia: Augur (software)](https://en.wikipedia.org/wiki/Augur_(software))
- [Kleros FAQ](https://docs.kleros.io/kleros-faq)
- [Decrypt: the case of the 50 ETH Doge](https://decrypt.co/90559/blockchain-courts-and-case-of-50-eth-doge-how-daos-wrestle-with-law)
- [Oxford Business Law Blog: guessing, really, not judging (Sep 2026)](https://blogs.law.ox.ac.uk/oblb/blog-post/2026/09/guessing-really-not-judging-reply-eidenmuller-and-hochgurtel)
- [Reality.eth white paper](https://realityeth.github.io/docs/html/whitepaper.html)
- [Kleros forum: the Kleros-Realitio oracle explainer](https://forum.kleros.io/t/the-kleros-realitio-oracle-explainer/226)
