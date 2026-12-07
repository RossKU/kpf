# Research: how others keep one pool of collateral safe for many counterparties (7 December 2026)

Status: research from public sources, each linked where it is used. Nothing built, nothing run, read by no reviewer.
`docs/PRINCIPLES.md` holds over this page; nothing here asks for an operator, a fund shared by everyone, a pool every
trade touches or a funding rate from open interest (`docs/GOAL.md`, "Not goals"). Words such as "account", "prime
broker" or "clearing house" appear only as other venues' names for their own things; for this design the principles'
words hold. A number marked **(c)** is computed here from the repository's own figures; every other number is its
source's. "One source" marks a fact carried by a single secondary report.

The problem, as `docs/ECONOMICS-AS-BUILT.md` and `docs/DESIGN-IR-CORRECTIONS.md` (E3, E4, section 6) state it:
(1) a reserve's owner and a colluder drain it with no lie: an order far from the market, then a true close (100 of
100 KAS; an honest counterparty paid 1.6 of 30, at the engine); (2) a reserve that cannot pay gives every claim one
share; (3) a reserve saves capital only on a book set off within one market, and "one bond behind many positions" is
deferred because a reserve's capital is either reachable by a lie or paid out at a slow pace; (4) prices are checked
only where a statement is disputed, and a silent committee makes a price lie cheap.

## 0. The answer first

1. **Every venue where one account faces many has the same hole, and none closes it at the trade.** Two accounts of
   one owner can trade at any price. Self-trade prevention works by address, so a second key passes it. What protects
   third parties is that the venue **values both accounts at one mark price at the fill**: the off-market part shows
   at once as the giver's loss, and the giver's margin check after the fill must pass at that price. The giver can
   then give away only what it could have withdrawn. Our reserve lacks exactly this: its gate counts a leg at the
   leg's own price (E3).
2. **A band at the trade is not enough, here or elsewhere.** The venues add limits on what can leave: Hyperliquid's
   transfer margin, Drift's profit-and-loss pool, Mango's slow "stable price". Here a band of 12 to 50 basis points
   still lets a colluder take 1.4 to 5.8 % of a reserve's free coins a round where the gate binds: half of 100 KAS in
   50 to 12 rounds, for 2.8 to 0.7 KAS of fees **(c)**. Counting the off-market part as already paid, at the
   committee's price, when the reserve takes the leg bounds the whole drain to what the reserve holds above its
   requirement at that price.
3. **Bilateral markets protect a counterparty with margin the poster cannot move.** Initial margin is posted by both
   sides without netting, held apart (an unaffiliated custodian, no reuse), and released to the secured side on a
   notice of default. The UTXO form is an **earmark**: an output that only that position's notes can spend. A reserve
   is what an ISDA credit support annex calls the **threshold**: exposure a side agrees to leave unsecured. Across
   counterparties, only a clearing house or a prime broker nets, and both stand in the middle by role.
4. **Bitcoin's peer-to-peer designs share no collateral across counterparties without an operator or every party's
   signature.** A Discreet Log Contract locks collateral per contract, in one output of the two parties; channel
   factories need all n signatures; Ark has an operator; DLC Markets matches peers through a coordinator.
5. **Optimistic systems bound "lies nobody disputes" by making the answer certain and the bond large.** UMA's vote
   always resolves a dispute; a rollup's game always ends; Arbitrum's assertion bond is 3,600 ETH. A dispute that can
   lapse unanswered with both bonds back, as ours can at q = 0, has no counterpart. **Entries** are checked after the
   fact in two places found: Across repays a filler only after a 2-hour challenge window, and CME price-adjusts a
   trade outside its non-reviewable range to fair value plus the range.
6. **Time-ordered seniority stops only a colluder who comes later.** A colluder who comes first becomes senior.
   Law's own tool against "the debtor paid an insider for nothing" is the lookback: a transfer for less than
   reasonably equivalent value is undone (two years in US bankruptcy law). Its UTXO form is a payout that matures.
7. **First candidate** (the ranked list ends this page): the margin check at the committee's price when a reserve
   takes a leg. It closes problem (1) down to the spread and costs no capital; it needs the committee's price note at
   each match, about +4,400 bytes and 0.005 KAS a market **(c)**.

---

## 1. Venues where one account trades against many

### 1.1 The cases

| Case | What was done | Who paid | What changed after |
|---|---|---|---|
| Mango Markets, 11 Oct 2022 ([The Block](https://www.theblock.co/post/176445/hacker-steals-over-100-million-from-mango-markets); [CertiK](https://www.certik.com/blog/mango-market)) | Two accounts of one actor took a large MNGO perpetual position against each other, pushed the thin spot price up, and one account borrowed about $116 M against its unrealized profit | the shared lending pool | Mango v4 values assets at the lower of the oracle and a slow "stable price" and liabilities at the higher, so a jump raises nobody's borrowing power at once ([Mango, stable price](https://blockworksfoundation.gitbook.io/mango-markets/stable-price)) |
| Hyperliquid, 12 Mar 2025 ([The Block](https://www.theblock.co/news/markets/2025-03-12-hype-drop-hlp-vault-loss-hyperliquid-whale-liquidation-345866)) | A 50x ETH long; the owner withdrew margin until the position was liquidated into the platform's vault; owner +$1.8 M | the vault (HLP), about $4 M | Max leverage cut to 40x (BTC) and 25x (ETH); a margin floor on transfers, announced as 20 % ([Cointelegraph](https://cointelegraph.com/news/hyperliquid-ups-margin-rules-4m-liquidation-loss)); the docs now give 10 % (1.2) |
| Hyperliquid JELLY, 26 Mar 2025 ([The Block](https://www.theblock.co/news/defi/2025-03-26-hyperliquid-delists-jellyjelly-memecoin-amid-whale-manipulation-fiasco-348314)) | A large short, then the spot price pushed up so that the short was liquidated into the vault | the vault, then the foundation | Validators voted to delist and settled every position at $0.0095; the liquidator vault capped; open-interest caps scaled to market value; auto-deleveraging on liquidator losses ([community docs](https://hyperliquid-co.gitbook.io/community-docs/introduction/roadmap/2025-26-03_incident)) |
| dYdX v3, YFI, Nov 2023 ([The Block](https://www.theblock.co/post/263632/dydxs-insurance-fund-lost-9-million-as-a-result-of-targeted-attack)) | Spot YFI pumped about 215 %, then fell; the attacker's perpetual positions were not closed | the insurance fund, $9 M (about 40 %) | Margin raised on thin markets ([Cointelegraph](https://cointelegraph.com/news/dydx-raises-margin-requirements-attack)) |

Mango is our problem (1) with a pool in place of a reserve: two keys of one owner, a gain made by trading with
oneself, then taken out. No venue stopped the trade. They limited what the gain could buy or withdraw, at a price
they set.

### 1.2 The mechanisms

| Mechanism | Where, with numbers | What it stops | Operator or rule |
|---|---|---|---|
| Self-trade prevention | Hyperliquid: an order meeting a resting order of the same address cancels the resting one, no fill, no fee ([docs](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/self-trade-prevention)). CME offers self-match prevention; Rule 534 bars wash trades between accounts of common beneficial ownership ([CME advisory](https://www.cmegroup.com/tools-information/lookups/advisories/market-regulation/CMEGroup_RA1308-5.html)) | one key trading with itself | By key: a rule, and a second key passes it. By owner: an operator (market regulation, fines) |
| Price band at order or fill | Binance: a limit order expires where its price is beyond a cap/floor ratio from the mark; market orders likewise ([Binance FAQ](https://www.binance.com/en/support/faq/2b9dc811ce7340469357867122b975dc); [trading rules](https://www.binance.com/en/futures/trading-rules/)). Hyperliquid rejects orders "out of band" from the oracle (one source; about 5 % in its example, [OnFinality](https://onfinality.io/en/learn/hyperliquid-api-error-handling-order-rejections)). Drift: keepers cancel a maker order whose limit crosses the oracle by more than the initial margin ratio, for $0.01; fills stop where the oracle is 50 % off its 5-minute average ([guard rails](https://docs.velocity.exchange/risk-and-safety/protocol-guard-rails)) | a fill far from the index | Rule, given a price feed |
| Margin check at the mark, at the fill | Hyperliquid checks margin at placement and again at the match ([community docs](https://hyperliquid-co.gitbook.io/wiki/architecture/hypercore/dex/order-book)); its initial margin is size x mark / leverage ([margining](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/margining)). Drift blocks a fill that leaves either side below its requirement ([guard rails](https://docs.velocity.exchange/risk-and-safety/protocol-guard-rails)) | the giver giving more than its own equity | Rule, given a price |
| Limits on taking unrealized gains out | Hyperliquid: `transfer_margin_required = max(initial_margin_required, 0.1 * total_position_value)`; a cross position's initial margin cannot be withdrawn ([margining](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/margining)). Drift: settled profit is withdrawn only from the market's profit-and-loss pool, which only losers' settled losses fill; a winner may wait ([Drift P&L](https://docs.drift.trade/profit-loss/profit-loss-pool)); positive unrealized gains count at a weight (80 % in an example) and less once the market's net unrealized gain passes a cap ([drift-rs reference](https://www.mintlify.com/drift-labs/drift-rs/api/markets/perp-market)) | the receiver leaving with the gift before the giver has paid it | Rule |
| Price adjusted or trade cancelled after the fact | CME Rule 588: a trade outside the non-reviewable range may be adjusted to fair value plus or minus the range, or cancelled; the party whose order caused it may owe its counterparties' realized losses ([SER-5512](https://www.cmegroup.com/tools-information/lookups/advisories/market-regulation/SER-5512.html)); a review is asked within minutes (15 to 30 by one source, [crosstrade](https://crosstrade.io/blog/cme-rule-588)). A privately agreed block trade must be at a "fair and reasonable" price given its size and related markets ([Rule 526](https://www.cmegroup.com/rulebook/files/cme-group-Rule-526.pdf)) | off-market trades that passed the band | Operator (the exchange's command center decides). The rule itself (adjust to a fair value plus a range) is script-shaped where the fair value is a signed price |
| Fills at the oracle price | GMX v2: keepers execute each order with signed oracle prices, against a pool, no order book ([GMX repository](https://www.github.com/gmx-io/gmx-synthetics)). Synthetix perps v3: a trader commits; a keeper settles at the price at the commit time, and cancels where it is worse than the trader's acceptable price ([SIP-337](https://sips.synthetix.io/sips/sip-337)) | any price chosen by a trader | Rule plus a keeper (anyone) |
| Liquidation near the oracle | dYdX v4: a protocol order at a "fillable price" whose spread from the oracle grows toward bankruptcy; the insurance fund pays up to a maximum spread (7.5 % in its example) ([dYdX help](https://help.dydx.trade/en/articles/166991-liquidations-on-dydx-chain)) | a liquidation sold far below the index | Rule plus a shared fund |
| Insurance fund, backstop vault | dYdX's fund; Hyperliquid's HLP (the cases above) | losses past a liquidated account | A fund shared by all: out of bounds |
| Auto-deleveraging | Hyperliquid: when an account's value is negative, opposite positions are ranked by `(mark/entry) * (notional/account value)` and closed at the previous mark ([docs](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/auto-deleveraging)). On 10 Oct 2025 it closed $2.1 B in 12 minutes and took $45 to 52 M more of winners' profit than the shortfall needed ([Chitra, arXiv 2512.01112](https://arxiv.org/abs/2512.01112)) | bad debt | Rule; the loss falls on winners (our one share is the same family) |
| Delisting and forced settlement | Hyperliquid JELLY (above) | a manipulated market | Operator (a validator vote): out of bounds |
| Size caps | Hyperliquid: open-interest caps scaled to market value; order size caps by leverage tier, $15 M a market order at 25x and above, ten times that for a limit order ([community docs](https://hyperliquid-co.gitbook.io/wiki/architecture/hypercore/dex/order-book)) | the size of one manipulation | A parameter (a market file could hold one) |

Aevo, Vertex and Perennial were looked for and not checked: no public rule of theirs beyond those above was found
(Aevo runs an order book on its own rollup, [one source](https://rakkiotoko.substack.com/p/aevopedia-chapter-i)).

### 1.3 What transfers

- The venues never decide whether two keys are one owner; only regulated exchanges do, by an operator. A rule that
  anyone checks can only ask that **value move at a common price**: at the fill (band, or fill at the oracle), at the
  margin check (the mark), and at the exit (transfer margin, a pool that only losers fill).
- The decisive check is the margin check at the mark after the fill. With it, an off-market fill is a transfer of
  the giver's excess equity, no worse than a withdrawal. Our take has a margin check (the gate) but counts the leg at
  the order's own price (`KpfResTakeLeg.sil` 202-218, and it passes any leg that lowers its row's requirement, 238),
  so a gift of any size passes.
- A rule here needs the committee's price at the match. E3 (a) priced a citation at about +250 bytes a take and
  +4,400 a match (e), that is about 0.005 KAS at the relay floor (**c**: 4,400 x 1.105 g a byte x 100 sompi a gram).
  E3 dropped the band because rounds repeat: at a band of the maintenance, 57.9 % of the free coins a round. At a band
  of the spread (12 bp) or of g (50 bp) the leak is 1.4 % or 5.8 % a round where the one-sided gate (8.63 %) binds
  (**c**: 0.0012 / 0.0863 and 0.005 / 0.0863), so half of 100 KAS in about 50 or 12 rounds, each a round trip of
  about 0.0555 KAS and one dispute period. What ends the rounds is the venue's rule: count the off-market part as
  already paid when the leg is taken, and the take passes only while the rest covers the requirement. The drain is
  then at most what the reserve holds above its requirement at the committee's price.
- To protect a counterparty's gain already made, not only its requirement, every row must be counted at its own
  market's price at the take (losses counted, gains not, as T39 keeps): a citation for each market with rows, up to
  four.

## 2. Bilateral and over-the-counter markets

| Tool | How it works | Source |
|---|---|---|
| Initial margin, two-way and not netted | Each side posts initial margin to the other, "without netting of the amounts collected by each party". It must be protected for the poster too, for example at a third-party custodian. It need not be exchanged below EUR 50 M a consolidated group | [BIS summary](https://www.bis.org/fsi/fsisummaries/margin_reqs.htm) |
| Held apart, no reuse | In the US, initial margin posted or collected by a swap entity is held by a custodian that is neither party nor an affiliate; the custodial agreement bars the custodian from reusing or lending it | [17 CFR 23.157](https://www.law.cornell.edu/cfr/text/17/23.157) |
| Minimum transfer | No margin moves until initial and variation margin together pass $500,000 | [CFTC rule, 2021](https://www.federalregister.gov/documents/2021/01/25/2020-27508/margin-requirements-for-uncleared-swaps-for-swap-dealers-and-major-swap-participants) |
| Variation margin | One-way: the side that lost pays the side that gained, so a gain does not pile up unsecured | [BIS summary](https://www.bis.org/fsi/fsisummaries/margin_reqs.htm) |
| Account control agreement | The poster, the secured side and the custodian sign. On default the secured side sends a **notice of exclusive control**; the custodian then transfers the required amount to it and keeps the rest. The poster's **access notice** gets the margin back at the end. The annex may fix a notice period before exclusive control | [ISDA sample provisions](https://www.isda.org/a/IriDE/isda-sample-notice-of-exclusive-control-provisions.pdf); [ISDA 2013 ACA](https://isda.org/book/2013-account-control-agreement) |
| Close-out netting | On default: early termination, a value for each trade, one net amount. An insolvency officer could otherwise pick the profitable trades ("cherry-picking"); 37 countries had netting statutes making close-out netting enforceable by early 2010 | [ISDA research note](https://www.isda.org/a/USiDE/netting-isdaresearchnotes-1-2010.pdf) |
| Prime brokerage and give-up | The prime broker becomes the counterparty of each executing bank, within limits; limits are on net exposure and a trade past one is refused. In futures a give-up screening agreement sets the limits | [NY Fed](https://www.newyorkfed.org/medialibrary/microsites/fxc/files/2009/fx_prime_brokerage.pdf); [GFMA](https://www.gfma.org/wp-content/uploads/2022/02/gfxd-fxpb-encouraged-practices-final-220216.pdf); [FIA](https://www.fia.org/sites/default/files/2019-05/Agreement-for-Executing-Broker-to-Screen-for-Clearing-Broker-Limits.pdf) |

**How a counterparty is protected from the other side moving assets away.** Three ways, all at once: the initial
margin is out of the poster's control (a custodian bound by a control agreement); gains do not pile up (variation
margin, daily or more often); and netting stops at one counterparty (a netting set is one master agreement). Netting
across counterparties exists only through a party in the middle (a clearing house or a prime broker), which holds
capital and sets limits. The principles exclude that party.

**The analogue on a UTXO chain.**
- Segregated initial margin is an output whose script pays the secured side on a shown default and the poster at
  the close. A position with both margins in it (F183) is already this, with the script as custodian.
- The notice of exclusive control is a note that calls a reserve; the access notice is the close.
- The threshold is the part of a side's exposure left to the reserve's pool. A side facing a reserve today accepts a
  threshold of everything except the 1 KAS a position brings.
- "Gross, not netted" is the capital cost: an earmark backs one position and is not set off.
- Variation margin is a mark: the reserve's loss on a position moves into that position's earmark at a signed price.
  On the 249 form no mark is built (PRINCIPLES, gaps).

## 3. Peer-to-peer Bitcoin and other UTXO designs

| Design | One participant, many counterparties | Source |
|---|---|---|
| Discreet Log Contracts | Two parties fund one output; an oracle's signed outcome unlocks one of the pre-signed execution transactions. Collateral is per contract | [Bitcoin Optech](https://bitcoinops.org/en/topics/discreet-log-contracts/) |
| DLC channels and factories | A channel reuses collateral between the same two parties. A factory shares one UTXO among many, but every allocation needs all n signatures | [LN-DLC note](https://hackmd.io/@lpQxZaCeTG6OJZI3awxQPQ/LN-DLC); [Optech, factories](https://bitcoinops.org/en/topics/channel-factories/) |
| 10101 (perpetuals on DLC channels) | The user's margin and its counterparty's sat in one multisig output of a channel, each position its own; the posts read do not say who the counterparty was; the product shut in November 2024 (one source) | [10101](https://10101.substack.com/p/noncustodial-trading-with-10101); [Spark comparison](https://www.spark.money/tools/bitcoin-dlc-platform-comparison) |
| DLC Markets | Over-the-counter DLCs; collateral exchanged between peers, which its makers compare to an ISDA/CSA; a coordinator matches peers | [Bitcoin Magazine](https://bitcoinmagazine.com/technical/ln-markets-upgrades-bitcoin-trading-with-dlcs); [No BS Bitcoin](https://www.nobsbitcoin.com/lnmarkets-dlc-markets/) |
| Ark | Many users share one on-chain output through a tree of pre-signed transactions made by an operator. Each user can exit alone, in O(log n) transactions; outputs expire, so users must refresh; Bark's exit delay is about 2,016 blocks | [Optech, Ark](https://bitcoinops.org/en/topics/ark/); [arXiv 2605.20952](https://arxiv.org/abs/2605.20952); [Bark exits](https://www.mintlify.com/ark-bitcoin/bark/concepts/exits) |
| CoinPool and `OP_TAPLEAFUPDATEVERIFY` | One output shared by many, each member a leaf that can leave and leave the pool behind. Whether a member can leave alone without evicting is disputed; not deployable on Bitcoin today | [Optech, joinpools](https://bitcoinops.org/en/topics/joinpools/); [Spark](https://www.spark.money/research/bitcoin-coinpool-shared-utxo-ownership-scaling) |
| `OP_VAULT` (BIP 345) | A withdrawal is announced and waits a delay; within it a recovery path takes the coins back. Closed, never activated | [BIP 345](https://www.github.com/bitcoin/bips/blob/master/bip-0345.mediawiki) |
| BitVM2 | A claim is posted with a deposit; anyone may challenge and disprove it in three transactions; operators are a fixed set; one honest operator needed | [Woll et al., USENIX Security 2026](https://www.usenix.org/conference/usenixsecurity26/presentation/woll) |
| AgeUSD (Ergo) | The reserve's own coins (SigRSV) cannot be redeemed below a 400 % reserve ratio at the oracle price, nor minted above 800 %. One large holder held the ratio at its floor (the "Bearwhale") | [Ergo blog](https://ergoplatform.org/blog/2021-07-30-ergos-ageusd-protocol-sigrsv-and-sigusd/); [Bearwhale](https://ergoplatform.org/tr/blog/2021-05-13-bearwhale-saga/) |
| Cardano (eUTXO) | Builders are told to avoid one shared state for contention; the perpetuals found settle at an oracle price against a pool (secondary sources) | [IOG](https://www.iog.io/news/architecting-dapps-on-the-eutxo-ledger); [Cardano.org, Strike](https://cardano.org/apps/strike-finance/) |

**What transfers.** No design found lets one participant back many counterparties from one pool without either an
operator (Ark) or every party's signature (factories); the DLC products keep one output a contract. Two rules carry over. First, a pool's
owner may take out only above a ratio at an oracle price (AgeUSD); our withdrawal already keeps more than that (each
unit at its market's limit), but the colluder's path bypasses it. Second, money that leaves waits a delay during
which it can be stopped (`OP_VAULT`), which here is a payout that matures (section 5, and candidate 8).

## 4. Optimistic systems with bonds

| System | Bond and window | Who answers a dispute | Watchers |
|---|---|---|---|
| UMA optimistic oracle ([bonds](https://docs.uma.xyz/developers/setting-custom-bond-and-liveness-parameters); [FAQ](https://docs.uma.xyz/faqs)) | The bond should exceed the final fee; a disputer wins half the proposer's bond (v3); windows of 2 hours to 2 days; final fees about $250 in 2022, with a proposal to double them ([UMIP-188](https://discourse.uma.xyz/t/umip-188-increase-final-fee/2194)) | A token vote, always, within 2 to 4 days | Anyone; paid from the liar's bond |
| Arbitrum BoLD ([economics](https://docs.arbitrum.io/how-arbitrum-works/bold/bold-economics-of-disputes); [FAQ](https://docs.arbitrum.io/how-arbitrum-works/bold/bold-faq)) | 3,600 ETH to post assertions (pools of 3,600, 555 or 79 ETH by level); sized so that an attacker must spend far more than defenders, and so that a week's delay costs the bond; more than $3.7 M recommended | A proof on chain, always | One honest party suffices |
| OP Stack fault proofs ([configurability](https://specs.optimism.io/protocol/configurability.html); [bonds](https://specs.optimism.io/fault-proof/stage-one/bond-incentives.html)) | A bond that grows with depth (the gas part 400,000 x 1.09493^N); a clock of 3.5 days a side | A step proven on chain, always | Anyone |
| Kleros ([appeals](https://blog.kleros.io/kleros-decentralized-token-listing-appeal-fees); [paper](https://kleros.io/whitepaper_long_en.pdf)) | Appeal fees crowdfunded by anyone; where only one side pays, it wins; each appeal doubles the panel plus one | Staked jurors drawn at random | Funders of the winning side earn a share |
| Truebit ([paper](https://people.cs.uchicago.edu/teutsch/papers/truebit.pdf); [arXiv 1806.11476](https://arxiv.org/pdf/1806.11476)) | Forced errors with jackpots, about one task in a thousand, so that checking pays even when nobody cheats; attacks on the jackpot are known | A verification game | The "verifier's dilemma": with no errors, nobody is paid to check |

**How they bound "lies nobody disputes".** Three ways together. (a) The answer is certain: a disputed claim always
ends in a decision (a vote, a proof). A dispute that lapses with both bonds back when nobody answers, as ours does at
q = 0 (`KpfStmtDisputePoint.sil` 209-220), is found nowhere. (b) The bond is sized by what the lie gains or delays,
not by the size of the object (BoLD; our E2 moved toward this). (c) Watchers are paid also when nobody lies (Truebit's
forced errors) or one honest watcher suffices because the answer is certain.

**Entries checked after the fact.** Four were found.
- **Across** ([docs](https://docs.across.to/concepts/intent-lifecycle-in-across); [Paradigm](https://www.paradigm.xyz/2025/05/across-prime)):
  a relayer fills a user's order with its own coins first; it is repaid only from a bundle that a bonded proposer
  posts and that passes a 2-hour challenge window, which anyone may dispute with a bond of their own; each fill is
  matched to its deposit. The check of the fill comes after the fill and before the repayment, and the filler bears
  the wait, as a short-term lender.
- **CME Rule 588** (1.2): the trade stands, its price is moved to fair value plus the range.
- **Synthetix perps v3** (1.2): the entry's price is the oracle's at the commit time, set after the fact by a keeper.
- **UMA oSnap** ([docs](https://docs.uma.xyz/developers/osnap/osnap-proposal-verification)): a transaction runs only
  after its window passes undisputed; a disputed one does not run.

For us: the entry of a leg a reserve backs can be stated with the committee's price and disputed in the window a
close already has; a disputed entry is **re-priced** (CME) rather than voided, so an honest entry slightly off loses
little. The committee's price of a time can be cited for about twelve hours only (`DESIGN-BOND-BEHIND.md`, answer
first), so the check must fall within that time or the price must be written into the position.

**On problem (4).** What transfers is (a): a dispute that nobody answers should end in something other than both
bonds back, for example the position held at the last price that stood until members sign, or a charge on members'
stake for a grid time with no quorum. Neither was studied further here.

## 5. Seniority and tranching

| Rule | How it works | Source |
|---|---|---|
| Secured before unsecured | Debt secured by collateral is paid first in default, even ahead of unsecured debt that holds a negative pledge | [Bond covenants and creditor protection](https://typeset.io/pdf/bond-covenants-and-creditor-protection-economics-and-law-5fxpo0mkdf.pdf) |
| Negative pledge; incurrence test | A borrower promises not to grant new liens (so no later creditor is senior), and may take new debt only if it passes a test **pro forma** for that debt | [same](https://typeset.io/pdf/bond-covenants-and-creditor-protection-economics-and-law-5fxpo0mkdf.pdf); [Milbank](https://www.milbank.com/a/web/17909/HYB-Milbank-digi.pdf) |
| Preference | A payment to a creditor for an old debt while insolvent, within 90 days (a year for insiders), is undone | [11 U.S.C. 547](https://www.law.cornell.edu/uscode/text/11/547) |
| Fraudulent transfer | A transfer for less than reasonably equivalent value while insolvent, within two years, is undone | [11 U.S.C. 548](https://www.law.cornell.edu/uscode/text/11/548) |
| Senior and junior tranches | Centrifuge: the junior token takes losses first and each pool keeps a minimum junior ratio. Goldfinch: backers give first-loss capital to a borrower pool, the senior pool comes after | [Centrifuge](https://docs.centrifuge.io/learn/multi-tranche-system); [DefiLlama](https://defillama.com/research/spotlight/tranching-in-defi-can-the-junior-buffer-actually-survive-an-exploit) |
| Gains haircut at a clearing house | At the end of the waterfall, unpaid gains of winners are cut pro rata; criticized as hitting winners and hedged firms | [ISDA](https://isda.org/a/jTDDE/ccp-loss-allocation-waterfall-0807.pdf); [IMF WP/18/228](https://www.imf.org/-/media/files/publications/wp/2018/wp18228.pdf.md) |

**Does time-ordered seniority stop a later colluding entry from diluting earlier counterparties?** In part:
- Seniority acts at a default. The drain happens while the reserve is solvent: the colluder's note is paid in full
  before any call. Seniority helps only if it also binds payouts while solvent: "a note is paid only above the
  requirement of every position entered before it". That is an incurrence test ordered by time.
- It protects earlier counterparties against a later colluder. A colluder who enters first becomes senior to every
  honest side that comes after.
- It makes every later honest side junior, so a reserve grows harder. And it replaces one share, which the founder
  chose (decision 5).
- The legal tools aim at the act itself: a transfer for less than reasonably equivalent value is undone. That test is
  a price check after the fact. In law the lookback is two years because the evidence lasts; here the committee's
  price lasts about twelve hours unless kept, so a lookback must be short or the entry's price written down at entry.

The gains haircut is our one share in another form. ISDA preferred a pro-rata cut of unpaid obligations
([ISDA letter, 2015](https://www.isda.org/a/6TiDE/im-haircutting-letter-april-17-2015.pdf)), which is what one share
does.

## 6. Other tools for a pool many counterparties trust

| Tool | How it works | What it would give here | Source |
|---|---|---|---|
| Withdrawal delay by health | gTrade's vault: a withdrawal waits 1 epoch above 120 % collateralization, 2 above 110 %, 3 otherwise; the epochs exist so that stakers cannot leave just before a large closure | Payouts from a reserve wait longer as it nears its requirement, so counterparties can close first | [gTrade staker FAQ](https://docs.gains.trade/liquidity-farming-pools/gtoken-vaults/staker-faq) |
| Withdrawal with notice and recovery | `OP_VAULT` (section 3) | Large payouts announced; counterparties close or claim during the notice | [BIP 345](https://www.github.com/bitcoin/bips/blob/master/bip-0345.mediawiki) |
| Earmarks inside one pool | CoinPool leaves; Lightning factories (section 3); segregated initial margin (section 2) | A part of the reserve only one position's notes reach | as above |
| Limits chosen by the creditor | XRP Ledger trust lines: each holder sets how much of an issuer's IOU it will hold; payments cannot push a balance past the holder's limit. Prime brokers set limits on net exposure a counterparty | The side facing a reserve names the limits it accepts; the reserve's take must respect every open one | [XRPL RippleState](https://xrpl.org/docs/references/protocol/ledger-data/ledger-entry-types/ripplestate); [GFMA](https://www.gfma.org/wp-content/uploads/2022/02/gfxd-fxpb-encouraged-practices-final-220216.pdf) |
| Proofs of solvency | A Merkle sum tree of balances, with range proofs (DAPOL+); known limits: a custodian can leave liabilities out, the proof is a snapshot, and proof of reserves does not show the assets are not used twice | Nothing new: our reserves are on chain and readable. Its third limit is our problem (1): coins counted for many positions paid to one | [Chainlink overview](https://chain.link/blog/proof-of-solvency); [ePrint 2024/2001](https://eprint.iacr.org/2024/2001.pdf) |
| A zero-knowledge proof of a portfolio's margin | Not found in production for a margin requirement; the proofs found cover liability sums | At most fewer bytes for a gate over many rows; it closes nothing by itself | as above |

---

## Candidates for KPF

Ranked by how well each fixes problem (1) and helps problem (3) within the principles. Each: what it is; what it
needs; its main cost. Byte and fee figures are E3 (a)'s estimates and **(c)** above.

1. **Margin check at the committee's price at the take** (every venue's margin check at the mark after a fill): the take counts the new leg, its off-market part as already paid, and every row at its market's cited price (losses counted, gains not), and passes only where the free coins cover the requirement so counted. Needs a script rule in the three takes and the committee's price note at the match, one citation a market touched. Main cost: about +4,400 bytes and 0.005 KAS a match a market, and no take behind a reserve where members did not sign (q = 0 today); no capital, and it closes (1) to what the owner could withdraw at that price.
2. **Oracle-priced entries for legs a reserve backs** (GMX, Synthetix): an order names a premium in basis points, capped by the market file, not a price; the match writes the entry as the cited price plus the premium. Needs the same citation and a script rule. Main cost: as 1; alone it still leaks the cap a round (1.4 to 5.8 % of free coins where the gate binds), so it is the simple form of 1, not a substitute.
3. **Entry stated and checked after the fact** (Across, CME Rule 588): the match states the committee's price of its grid time; anyone disputes it in the close's window with the committee's note; a disputed entry is re-priced to that price plus the spread, and the stater's bond pays the disputer. Needs a script rule, the watch and the committee answering (q). Main cost: a loop that reads every take of every reserve one faces, a bond at each match, and nothing at q = 0; it loses where p is above E2's break-even (0.833 at 1,000 bp).
4. **An earmark chosen by the side facing the reserve** (segregated initial margin; the annex's threshold): at the take the reserve moves e KAS into the position, reachable only by that position's notes. Needs a script rule only; works at q = 0. Main cost: capital, since earmarks are gross: at the maintenance, at least 50 KAS for ten legs of 100 KAS against 42.3 at the set-off gate (2b (A)); it is the side's dial (principle 8).
5. **Variation margin out of the reserve** (clearing-house settlement, the annex's variation margin): the side facing a reserve marks its position at the committee's price, and the reserve's loss moves into that position's earmark. Needs a mark of the 249 form (built on the 171 family only), a statement and the committee. Main cost: about 0.02 KAS a mark (a statement and a note, **c**) and coins split out of the pool; a counterparty's unsecured part becomes the move since its last mark.
6. **Covenants named by the counterparty** (prime brokers' limits, trust-line limits, incurrence tests): a side's order names what the reserve must keep while its position is open (only cited takes; X KAS free above the requirement; at most Y of gross a KAS free), and the take checks the tightest open covenant, kept in the rows. Needs a script rule, and the committee only for "cited takes". Main cost: bytes in rows and takes; a reserve's growth held to its strictest counterparty. It helps (3) by letting each reserve choose how much protection it offers and be read for it.
7. **A note paid only above the other rows' requirement at the committee's price** (Hyperliquid's transfer margin; E4 (ii) at the mark): bounds what any close can take to the excess. Needs a script rule and a price a market with rows. Main cost: a set-off book is called when its winner closes first (E4's reason to reject (ii)), unless 5 runs; with 1 it adds little against the drain.
8. **A payout that matures, with a lookback** (preference and fraudulent-transfer avoidance; `OP_VAULT`; `DESIGN-BOND-BEHIND.md`'s claim): a reserve's note pays into a claim free after D; within D an entry shown off the committee's price cuts the claim, and a call pulls claims paid within D into the share. Needs a script rule, the entry's price kept on chain (a citation lasts about twelve hours), and a fronter for a winner who wants coins now. Main cost: winners wait D or pay a fronter 0.05 to 0.1 %; the founder's objection to a slow pace applies in part.
9. **Time-ordered seniority** (first in time; senior and junior tranches): a note is paid only above the requirement of the positions entered before it, and at a call earlier claims come first. Needs a script rule. Main cost: it stops only a colluder who enters after the honest side, makes every later honest side junior, and replaces one share (decision 5).
10. **Out of bounds**: an insurance fund or a backstop vault (dYdX, Hyperliquid's HLP: a fund shared by all); delisting and forced settlement by validators (Hyperliquid JELLY: an operator); an exchange's trade bust or price adjustment by its staff (CME's command center: an operator); a cap on what a reserve pays a period (Mango- and Drift-style pace: the founder's "paid out at a slow pace").
