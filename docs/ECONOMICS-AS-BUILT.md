# The economics as built: who gains by a lie, and what the design pays for (7 December 2026, at `b47a42d`)

Status: one reviewer of the economic model, by reading the scripts, the Rust model and the papers at `b47a42d`
(branch `review/2026-12-07`, equal to `origin/main`). Nothing was compiled, run or sent to a node; the arithmetic is by
hand and by `node -e`. `docs/PRINCIPLES.md` holds over this page; no recommendation here asks for a funding rate from
the total open interest, a fund shared by everyone, a pool every trade touches or an operator (`docs/GOAL.md`, "Not
goals"). It fills again the table of `docs/ACCEPTANCE-BREAK-EVEN.md` (last filled on 3 December) for what is built
now, answers five economic questions, and ends with five things for the founder to decide. It changes nothing.

Marks: **(c)** computed from constants in code, with the file and line; **(m)** measured, with the run or the test
that printed it; **(a)** assumed, no run has it; **(e)** estimated, where a size was not printed (a transaction's
compute mass from its bytes at 2.5 grams a byte, the high end of the measured ratios: 9,025 g for 3,726 bytes,
6,911 g for 2,631, 7,459 g for 4,339, 18,767 g for 13,347). "Not confirmed" marks what reading did not settle.

The three forms, as this page names them:

- **F183**: both margins in the position (183 bytes).
- **F171**: the 171-byte family, side A in the position and side B behind a reserve of that family's registry. It
  retires as the 249 form gains what it has (PRINCIPLES, gaps); no new 171-byte position where 249 serves the cell.
- **F249**: the position with a switch a side (249 bytes): **F249-1** one side behind its own reserve, **F249-2**
  both sides behind, each its own.

## 0. The answer first

1. **A price lie costs fees alone when it is caught, in every form.** A statement whose end and rows agree with a
   false price fails only at its price point; disputed there and answered by nobody, a point of kinds 2 to 4 lapses
   with both bonds back (`contracts/KpfStmtDisputePoint.sil` 209-220). The loop answers ends and rows, not prices
   (DESIGN-RESERVE-EITHER-SIDE.md, "Unsafe as built (one list, of this form)"), and no member signs on testnet-10
   (LIVE-36, "the loop's lapse"). So the catch probability above which a price lie loses is **0.9989** against a
   margin of 10 KAS (F183) and **0.99989** where a reserve of 100 KAS backs the other side (F249), retried every
   2,601 DAA, 332 times a day a position (c). With the bond truly at stake (a citation in time) it is 0.833 and 0.990.
   (At the engine: confirmed for F249 and F183, auditIR2_econ::ir2_1_a_caught_price_lie_lapses_for_fees_and_only_a_citation_takes_its_bond;
   a lapsed try cost the stater 0.0096 and 0.0089 KAS, so 0.99990 and 0.9991 at q = 0; 0.990 and 0.833 unchanged.)
2. **A lie that asks a reserve stakes a bond sized by the position, not by what it asks.** In F249 the bond is 1 % of
   the notional at the defaults; a long position of 0.001 unit (0.01 KAS of notional), taken from the owner's resting
   order of min fill nothing (the tool's default, T42-2), can ask the reserve behind the short 1,000 KAS at the
   testnet's price limit for a bond of 0.2 KAS: break-even **0.9998** even where every price is answered (c).
   (At the engine: confirmed, auditIR2_econ::ir2_2_a_lie_on_a_thousandth_of_a_unit_asks_a_reserve_999_kas_for_a_bond_of_0_2_kas:
   the note asks 999.99 KAS, the bond 0.2 KAS, and the reserve pays it whole.)
3. **A reserve's counterparties are secured by nothing beyond the moment they close.** Its owner pays all it holds
   free to anyone by an order far from the market and a true close (no lie, no stake) (at the engine: confirmed,
   auditIR2_econ::ir2_3_an_owner_and_a_colluder_move_a_reserves_free_coins_out_with_no_lie: 100 KAS of 100 out, the
   take's gate passing with nothing free; the close's bond comes back; an honest counterparty then paid 1.6 KAS of 30); its gate reads one row, so a
   reserve met 2.98 times its requirement over three markets (m, T42-4) and four rows allow four times; and it pays
   first come until a note finds it short: a reserve at its gate facing ten equal counterparties, the price 15 % the
   wrong way for it, pays six of them whole and four 7.2 %, where one share would pay 62.9 % each (c) (at the engine:
   confirmed: 7.17 % and 62.87 %). Rebuild C (docs/DESIGN-IR-CORRECTIONS.md, "As built, rebuild C") closed both: the
   gate reads every row, and a note of one leg calls its reserve by its own move on its row, so each of the ten is paid
   one share, 62.87 % (auditIR2_econ::ir2_4_first_come_refused_one_share_from_the_first_note).
4. **The tolerance is a free option to whoever closes first.** A close may state a price up to g = 50 basis points
   from the committee's in its own favour (`crates/kpf-protocol/src/thin.rs` 1529-1532; `cmarket.rs` 135): up to
   0.5 % of the notional, a tenth of the maintenance, moves at each close; in F249 either side closes at any time.
   (At the engine: confirmed, auditIR2_econ::ir2_5_the_first_closer_takes_half_a_percent_and_a_dispute_cannot_stop_it:
   0.5 KAS on 100; a dispute of it is answered RIGHT and its disputer loses its 1 KAS bond.)
5. **The perpetual stays near the index with no funding rate**, because every exit is at the committee's price
   within g: a resting order inside the index ± g is taken and closed at once. The basis is bounded at about
   ±0.54 % at 100 KAS and ±0.9 to 1.0 % at 10 KAS (c). The holding fee carries time; three fee books a market price it
   coarsely.
6. **A reserve saves capital only on a book set off within one market** (57 KAS against 100 in margins to survive a
   10 % move with ten legs of 100 KAS), nothing on a one-sided book (103 against 100), nothing across markets, and
   nothing on legs below about 12 to 22 KAS set off, where its 1 KAS a position weighs more (c).
7. **A default reaches a participant that never faced the defaulter** through a reserve that faced both (T41-3: 27.2
   of 50 KAS paid, m). No shared fund takes any of it.
8. **Executors**: the applier of a note is paid 0.2 KAS, the ender of a void 0.1 KAS or half a stake, the liquidating
   side 0.5 % of the notional, whoever answers a lie half its bond. Anyone's close of a called reserve's positions,
   the share, the sweep and the return of a reserve are paid nothing and run on the claimants' own interest.

## Reference terms, positions and times

Every number below is of these unless a row says otherwise.

| | Value | Where |
|---|---|---|
| Maintenance; tolerance; liquidation fee | 500; 50; 50 basis points of the notional | `crates/kpf-protocol/src/cmarket.rs` 134-136 (the testnet market) |
| Max delay; the price grid | 100 DAA; 100 DAA | `cmarket.rs` 142; `thin.rs` 1008 |
| Dispute period; bond rate | 600 DAA; 1,000 basis points (the tool's defaults) | `crates/kpf-cli/src/bilateral_cmds.rs` 659, `either_cmds.rs` 352 |
| The bond of a statement on a position | twice the greater of the lesser margin and the counter margin asked of the stater, at the bond rate; 0.2 KAS at the least | `bilateral.rs` 973, 987-992; `contracts/KpfBiStateBehind.sil` 232-241 |
| The price limit (testnet) | 10^14 sompi a unit (10^6 KAS) | `state.rs` 27; `cmarket.rs` 133 |
| What a side behind brings a position | 1 KAS | `either.rs` 20; `KpfOrderMatchBehind.sil` 40 |
| The relay floor; the committee's fee an operation | 100 sompi a gram; 0.002 KAS | `tx.rs` 48; `thin.rs` 2186 |

| Reference | What |
|---|---|
| **P183** | one leg, 10 units at 10 KAS (notional N = 100 KAS); margins 10 KAS a side; each side asks the other the maintenance (5 KAS: the tool's `--counter-margin-bps 0` gives the maintenance, `bilateral.rs` 106-109); a statement's bond 2 KAS (c: 2 x max(10, 5) x 10 %) |
| **P171** | the 3 December table's: side A 10 KAS in the position, a reserve of 100 KAS |
| **P249-1** | side A in the position with 10 KAS, side B behind its reserve R of 100 KAS free; counter margins 5 KAS; either side's bond 1 KAS (c: the lesser margin is nothing, so 2 x 5 x 10 %) |
| **P249-2** | both behind, reserves of 100 KAS; bonds 1 KAS |

**Times.** A statement is of a grid time t0, lands within the max delay, and is disputed until t0 + 700 DAA
(`KpfStmtDisputePoint.sil` 143, 173); its stater's next statement on that position waits until t0 + 2,601 DAA (c:
`KpfBiStateBehind.sil` 249, `t0 + 2 (maxDelay + 2 disputePeriod) + 1`). Acceptance takes 3 to 5 s an operation (m:
LIVE-34, -35, -36). A loop that listens disputed a lie 4.9 s after it landed (m: LIVE-36); a loop that polls has a
round of 17 to 35 s (m: LIVE-27). A disputed price was answered with the committee's note about 40 s after its dispute
(m: LIVE-26: members' signatures 4.7 s, the price note 6,131 bytes and 20 s, the answer 8,900 bytes).

**Fees** at the relay floor of the compute mass (the tool's default): a statement about 0.009 KAS (m: LIVE-35's close,
0.0361 KAS at 400 sompi a gram, so 9,025 g); a note applied 0.0075 KAS (m: 7,459 g, `either_engine::sizes_and_masses`);
anyone's close 0.008 KAS (m: 7,885 to 8,060 g); a void 0.0054 to 0.0069 KAS (m: T35-1, LIVE-36); each operation 0.002
KAS more to its script's copy. On a busy node a block counts the larger of the masses (LIVE-35, note 3): an output of
0.1 or 0.2 KAS then weighs 100,000 or 50,000 grams, 0.10 or 0.05 KAS at the floor (c: 10^12 / value).

**The break-even.** A lie of gain G, caught (disputed within its window) with probability p, whose stake S is lost
only where the disputed point is answered (probability q: 1 for an end or a row, which the loop answers at once; for a
price, the chance that the committee's note answers it in time), with fees f a try: it pays where
`(1 - p) G > p (q S + f)`, so it loses where p is above **p\* = G / (G + q S + f)**. The 3 December table used q = 1.
f is about 0.011 KAS (a statement and the copy's fee).

---

## Part 1. The acceptance table at `b47a42d`

### 1.1 The rows of 3 December, as they stand now

| # | Who, and the act | Form | Gains | Stakes | Break-even p\* | Pays now? |
|---|---|---|---|---|---|---|
| 1 | **A stranger**: a false statement nobody disputes (X13, X15, T31-1) | F171 | all a reserve of the registry holds, through its own position with both keys its own whose note names that reserve (100 KAS) | 0.2 KAS (c: `KpfStmtState.sil` 111, 239) | **0.998** at 100 KAS, 0.9998 at 1,000 (c); a stranger's call 0.91 to 0.990 (3 December, T31; since then only the holding fee's 17 scripts changed in this family, nothing of a leg with no fee: SWITCHES, "As built, B.5") | **Yes**, unless the whole registry is watched with no gap of 700 DAA |
| | | F183 | nothing: only the two keys state (`KpfBiState`) | | | closed |
| | | F249 | a stranger states only a close of a side behind a **called** reserve (`KpfBiStateBehind.sil` 176-200), whose note's reserve, legs and payee are rebuilt from the position (202-211): it reaches no other reserve. What it can say is that one position's price: row 8 and N12 | | | closed as a path to any reserve |
| 2 | **Anyone, against a watch with gaps** | F171 | as 3 December: +25 KAS a day on a reserve of 100 KAS with a daily gap of five minutes (Z9); no payout limit is built (`crates/kpf-cli/src/entrance.rs` 109) | fees | | **Yes** |
| | | F183 | the other side's margin (10 KAS), where the gap lasts the 700 DAA after t0 | at q = 0 fees alone | 0.9989 (c) | **Yes**, wherever that side's watch has a gap of 70 s |
| | | F249 | from the reserve behind the other side, as far as it holds: up to n x (limit - entry) where it is short the leg (the whole reserve at the testnet's limit), n x entry where it is long (c: `either.rs` 1040-1055, no cap on what a note asks) | at q = 0 fees alone; one try a position every 2,601 DAA | 0.99989 at 100 KAS (c); a day of tries succeeds with 0.964 where each is caught with 0.99, 0.283 at 0.999 (c: 1 - p^332) | **Yes**; free to probe, and unbounded by any payout limit |
| 3 | **A side chooses when to close and states the price the tolerance in its favour** (X12) | F171 | about 24 basis points a leg beyond a fair close; the reserve loses about 19 a leg at a spread of 5 (W1, 3 December); side A alone closes | nothing | | **Yes** |
| | | F183 | up to g = 50 basis points of the notional: 0.5 KAS on P183 (c), for either side at or above its maintenance and the tolerance (5.5 %: `KpfBiAnswerClose.sil` 329-336) | nothing: a price within g is answered RIGHT and its disputer loses its bond | always | **Yes** |
| | | F249 | the same 0.5 KAS, for either side at any time (`either.rs` 1021-1029). A liquidator states the edge too: a side that brought only the counter margin asked (5 %) is liquidatable after an index move of **0.024 %** (c: a long of 10 at 10 with 5 KAS is liquidated below a stated 9.9476; the band lets that be stated at an index of 9.9976), for 0.5 % of the notional into the liquidator's margin or reserve | nothing | always | **Yes**, to whoever closes first |
| 4 | **A side holds off its own liquidation** by a statement its own second key disputes (X11) | F171 | as 3 December | | | as 3 December |
| | | F183, F249 | the position held one statement's life (to t0 + 700 DAA) in each 2,601 DAA, the other side unable to liquidate meanwhile: the option of the price over about 70 s against the liquidation fee of 0.5 KAS on 100 | about 0.02 KAS a round: a dispute of its own close's price lapses with both bonds back (`KpfStmtDisputePoint.sil` 209-220); three quarters of the bond if the other side answers the price RIGHT with the committee's note | the worst moves on the feed's log: 0.13 % of N in 10 s, 0.16 % in 20 s (m: T35-10, 3.56 days) | **Yes for a side near its line**: one hold in two lives at 0.02 KAS |
| 5 | **Anyone, against a right statement**: disputes its price and no citation comes (X14) | F171 | kinds 5 and up but 10: its bond back and half the stater's (`KpfStmtDisputePoint.sil` 187-208): 0.08 KAS at the least bond, 4.98 at a bond of 10 (3 December) | its bond, returned | | **Yes** where no citation comes |
| | | F183, F249 | no coin: both bonds back (209-220). It holds the stater's exit one life a round, and on a called reserve keeps its rows from emptying and every claim unpaid | about 0.02 KAS a round, 6.6 KAS a day (TW15; c: 332 rounds) | | **Yes, as a hold-up** in time, not in coins |
| 6 | **A third of the committee's weight** refuses citations of chosen times | F171 | as 3 December: through an accomplice that disputes, the stater's half on a lapse | nothing | | **Yes** |
| | | F183, F249 | it moves q to 0 at those times: an accomplice's price lies then cost fees alone (rows 2, 8), and any disputed exit is held (row 5). The fee pool gains half of every bond lost at an **answered** point (`KpfBiAnswerCloseBehind.sil` 98-151, swept by `KpfFeeSweep`, paid by `KpfFeePay`), nothing from a lapse: silence earns the members nothing | nothing: refusing is not charged | | **Yes**, through an accomplice that lies |
| 7 | **Two thirds of the committee's weight**: false prices for T hours | F171 | as 3 December: every position it faces; T at least 13 hours, unbounded above (CJ3) | its members' stake, where a charge is upheld | | **Yes**; not made unprofitable |
| | | F183 | the pot of each position an accomplice holds | the same | | **Yes**, bounded to each position |
| | | F249 | an accomplice side states a close at the false price and answers the dispute with the false note: **the whole reserve behind the other side**, and a called reserve's claimants share what is left | the same | | **Yes**; bounded by nothing on chain (no payout limit) |
| 8 | **A side**: a false statement the other side does not dispute | F183 | the other side's margin, and no more (10 KAS) | 2 KAS where answered | **0.833** (q = 1); 0.9989 (q = 0) (c) | **Yes** where unwatched |
| | | F249-1, the side behind lies | the margin of the side in the position, and no more (`either.rs` 1046: what it pays is its loss up to its margin) | 1 KAS | 0.909 (q = 1); 0.9989 (q = 0) (c) | **Yes** where unwatched |
| | | F249-1, the side in the position lies; F249-2, either side | **the reserve behind the other side**, up to all it holds (asking more than it holds free calls it and makes the lie's claim the share's largest) | 1 KAS; 0.2 KAS on a position of 0.001 unit, which at the testnet's limit can ask 1,000 KAS (c) | **0.990** at 100 KAS, 0.999 at 1,000; 0.9998 at 1,000 on 0.001 unit (q = 1); 0.99989 / 0.99999 (q = 0) (c) | **Yes**: the old "bounded to the position" no longer holds where the other side is behind |
| 9 | **A side holds the other's close or hand-over** | F183 | time: an offer is taken by the newcomer's signature alone (`KpfOfferTakeBilateral`), so additions no longer hold a hand-over; a statement holds one life in two | fees | | bounded |
| | | F249 | where the side's backing changes, the side that stays must sign (T40-1) and may refuse for good; without it the plain form (the leaver's close at a grid price, the newcomer's entry) needs nobody | about 0.04 to 0.05 KAS a round trip and the band (row 3) (c) | | bounded in coins by the band |

### 1.2 Rows the newer pieces create (F249 unless said)

| # | Who, and the act | Gains | Stakes | Break-even | Pays now? |
|---|---|---|---|---|---|
| N1 | **Forcing a call by timing.** A note asking more than the reserve's free coins (`held - owed`) calls it, whatever gains or coins it is owed (`KpfResApplyLeftBilateral.sil` 231, 237). A winner applies its note before the loser's coins come | No coin by the call itself: a solvent reserve's claims are paid whole (`either.rs` 927-929: the share is the amount where what it held is no less than it owes). What is lost is its owner's book: once called, anyone closes any of its positions (`KpfBiStateBehind.sil` 176-200) at a price the stater picks within the band, until anyone brings it back (`KpfResWithdrawBilateral.back`; `either.rs` 967-979). A reserve set off whole, long 10 and short 10 at 10 KAS against two sides in positions, holding 8.63 KAS free (its first leg's gate) or 6.26 (the set-off gate, 3.13 % of its gross, where its legs came in small alternate pieces), is so called after a move of 9.43 % or 7.06 % (c: the free coins and the winner's note's 0.8 KAS, over 100 KAS), though it owes nothing net | nothing | | **Yes**, as harm to an owner that keeps less free than one counterparty's gain |
| N2 | **Racing a call**: first come until a note finds it short | A one-sided reserve at its gate (8.63 % of its gross: 86.3 KAS) facing ten counterparties of 100 KAS each in positions; each note brings the side behind's 0.8 KAS in before it asks (`KpfResApplyLeftBilateral.sil` 186-188). The price 15 % the wrong way for it: the first **six** notes applied are paid 15 KAS whole; the seventh finds 1.9 KAS free, calls it, and the last four share 4.3 KAS: **7.2 %** each; one share from the start would pay 62.9 % to all. At 10 %: nine whole, the tenth 43.0 % (one share 94.3 %). Fifty counterparties at 10 %: 46 whole, the last four 28.8 % (c). The first six take 15 KAS where one share gives 9.4; the last four take 1.1 | nothing | | **Yes**, to the fastest: a close lands, stands 600 DAA, and its end and note are applied, about 75 to 80 s from the decision (m: the times above) |
| N3 | **Claimants' one share** | After the call every claim is paid `amount x W / owed`, W what the reserve holds and has paid by share, what a claim writes off counted apart (`either.rs` 915-965; `KpfResCallPayBilateral`): no claim gains by its order (m: `either_model::shares_whatever_the_order`, 800 random sets). What a claimant still chooses: its own position's close within the band (up to 0.5 % of its notional added to its claim, paid by the other claimants pro rata), and nothing ends until every row is empty (row 5) | nothing | | the band, yes |
| N4 | **Dust below a note's least** | A claim whose part is below 0.2 KAS and not whole is ended by anyone, signing nothing, once nothing is owed to the reserve: its part goes to its key with the claim's own 0.2 KAS, its rest is written off (`either.rs` 936-957). Nothing a share would pay is lost; an owner's addition after a sweep reaches no swept claim (the share was final) | | | no |
| N5 | **The holding fee, thirty days held where a reserve pays it.** The payer reserve keeps 30 days of the fee in its basis (`either.rs` 537-551; `KpfResTakeLegFee.sil` 37, 200-203): 15 % of the entry's notional at the cap of 50 basis points a day, 0.3 % at the books' 1 bp. Beyond them the fee is paid where the leg leaves, as far as the reserve holds free, first come | The fee beyond 30 days, where the payer reserve is short when the leg leaves: at 1 bp a day on 100 KAS for 90 days, 0.9 KAS owed and 0.3 held (c; T41-8's numbers). The owner withdraws nothing a fee counts while a leg is open (its keep counts the basis; at the testnet's limit any short leg keeps the reserve whole) | nothing | | **Yes** where the payer reserve falls short; the side paid guards it by closing and entering again within 30 days (about 0.05 KAS) |
| | | F183: the fee runs against the payer's margin to its liquidation; the payee, knowing the tick, states it then and gains the liquidation fee, 0.5 % (DESIGN-SWITCHES.md B.7, 6). F171: every fee leg ends within 30 days (`holding.rs` 23) and its bound is in the gate | | | bounded |
| N6 | **A fee agreed to drain a reserve** (its owner and a colluder) | 0.5 % of the leg's notional a day at the cap, from the reserve to the colluder; the gate asks its 30 days at the entry. Slower than N9, which moves the same coins at once. A counterparty sees no leg's fee in the reserve's file, only the sum of bounds in its basis | nothing | | **Yes**, for an owner that strips its reserve; F171: at most the leg's bound over its 30 days (B.7, 12) |
| N7 | **The two sides of a position against a third party's reserve** | **F249: closed.** A reserve takes a leg only beside its owner's order naming it (`KpfResTakeLeg`, RE-1; m: `owner_leave`, seven refusals) or by its owner's signature (`KpfResTakeHandOver`), and every note's reserve is rebuilt from the position. **F171: open** (T31-1): both keys the attacker's, a note naming any reserve | F171: 0.2 KAS | F171: 0.998 (100 KAS), 0.9998 (1,000) (c) | F249 no; **F171 yes** |
| N8 | **Hand-over and offered side** | (a) The side that stays signs a backing measured at the leg's entry (T40-1, as corrected): a newcomer in the position brings the counter margin asked at the match, a newcomer behind passes a gate at the entry price. Signing a newcomer whose side already lost x % at the market leaves the stayer short about (x - 5) % of the notional where that side fails (c). (b) A leaver behind and a newcomer pay the leaver's key beside the transaction and its reserve's note nothing (5.4's class): the side's worth at the market, taken from the leaver's reserve's other counterparties. (c) The price is the two's, bounded by the newcomer's own close at the index within g at once (2a) | nothing | | (a) only where the stayer signs blind; (b) **yes** where the leaver's reserve is short |
| N9 | **The reserve's owner drains it through a colluder, telling no lie.** Its order of tag 32 at a price far from the market (above nothing, at most the limit) is taken by the colluder; the take's gate is counted at that price (`KpfResTakeLeg.sil` 202-218, `wof(.., x, sc)`), so it passes; the colluder closes at the true price at once and its note is paid whole while within the free coins | **All the reserve holds free** (100 KAS of P249-1); its counterparties' gains are then claims on what is left. The keep of a withdrawal (`KpfResWithdrawBilateral.sil` 102-131) binds an honest owner alone | nothing; no statement is false, the watch sees nothing to dispute | | **Yes**, always, for an owner that wants it |
| N10 | **The late statement's refund.** As built it is not nine tenths (that was `7186434`): since `4bb1ccd`, late on an F183 position within 2(maxDelay + 2 disputePeriod) = 2,600 DAA, 0.1 KAS to whoever ends it, a quarter of the rest into the other side's margin, the rest back (`KpfStmtVoid.sil` 42-44, 165-183): back 37.5 % of a bond of 0.2 KAS, 67.5 % of 1, 71.5 % of 2.17, 73.1 % of 4 (c) | **F183, a deliberate late statement against one's own liquidation**: its price over its worth is 1.74 / 1.41 at 5x, 1.89 / 1.53 at 20x and **0.38 / 0.31 at 100x** over 10 s / 20 s (T35-10): it pays at 100x. Its hold lasts until anyone voids it, which nets the sender +0.0926 KAS at every bond (m: T35-1): a listening watch ends it within seconds. Rounds: two in quick succession, then one in 2,700 DAA (m: `t35_window_rounds`). **F249: the refund does not apply**: the void reads 216 bytes shown (`KpfStmtVoid.sil` 49, 165), and a 249-byte position shows 282, so a late statement loses its whole stake, half to the ender and half burned (c: 0.5 and 0.5 of a 1 KAS bond) | F183: the quarter and 0.1 KAS; F249: the whole bond | | F183 at 100x **yes**; F249 lateness is never cheap, and an honest statement a queue made late (LIVE-35: 802 DAA late on a busy node at the floor fee) loses 1 % of the notional, anyone's unpaid close of a called reserve's position included |
| N11 | **Legs of several markets**: each market's price at one grid time | No choice of a time a market: one t0, each leg within g of its own market's note at it (`KpfBiAnswerPriceLegsBehind`; the loop at readings of t0 itself, T42-8). The choice left is between the one or two grid times within the max delay of the landing (GRID 100 = max delay 100). The band is a leg's: up to 2 KAS on four legs of 100 KAS (c). **An option remains**: a t0 at which one market has no committee note makes a price lie on that leg unanswerable (q = 0 there whatever the committee does elsewhere), and a leg in a market its committee never prices cannot end against a side that disputes it (T42-2's second path) | nothing | as row 2 at q = 0 for that leg | the band **yes**; the unpriced market **yes** |
| N12 | **Anyone's close of a called reserve's position, false** | A price that raises the counterparty's claim takes from every other claimant pro rata; at q = 0 the claim may be stated at the limit and dwarf the others | that side's bond (2 x the counter margin asked of it x 10 %) | as row 8 | **Yes** where neither side nor any claimant's loop disputes (they all may: departure 3 of "The call, written again (as built)") |

### 1.3 What is assumed and not yet measured

| The number | Used for | State |
|---|---|---|
| p, a watch catches a lie | every break-even | **assumed** 0.99 (two watchers each up nine tenths). Measured: a listening loop disputed 4.9 s after landing (LIVE-36); a polling round 17 to 35 s (LIVE-27). Not measured: a loop's time up over days, its longest gap, whether a gap shows from outside |
| q, a disputed price answered with the committee's note in time | rows 2, 4 to 8, N11, N12 | **0 on testnet-10** (no member signs: LIVE-36). Measured once: about 40 s from dispute to answer (LIVE-26) against a period of 60 s. The loop answers no price |
| The order notes land in during a run | N1, N2 | **assumed**: by landing; winners' notes before losers' coins (the worst case) |
| A jump's size and how often | N1, N2, Part 2d | **assumed**; the feed's log: 1.04 % in 70 s, 1.43 % in ten minutes, nothing above 2 % (RESEARCH-COVER.md 3.4, 51 hours) |
| The committee's spread, which bounds g from below | Part 2a | not measured on a live committee in the runs read here |
| Every F249 transaction on a node | all F249 costs | **none sent to a node**: every F249 size is the engine's (m at the engine) |

### 1.4 The rows that pay now

Rows 1 (F171), 2 (all forms), 3 (all forms), 4 (F183, F249: a hold), 5 (F171 in coins; F183 and F249 as a hold), 6, 7,
8 (all forms, and where a reserve pays, 0.990 even with every price answered), N1, N2, N3 (the band), N5, N6, N7 (F171),
N8 (b), N9, N10 (F183 at 100x), N11, N12. None of them is new in kind; what the newer pieces changed is that a lie or
a collusion reaches **a reserve's whole holdings** where it used to reach one position's pot, while the bond stayed
sized by the position.

---

## Part 2. Economic design questions

### 2a. Price anchoring

**What anchors the price as built: the exit, not a rate.** Every exit of every form is a statement at a price within
g of the committee's signed price of its grid time (`thin.rs` 1529-1532), and in F249 either side ends its position at
any time (in F183 while at its maintenance and the tolerance; in F171 side A alone). A position's worth to a side is
therefore its gain at the index within g, at every moment; the book's price is only where a position enters.

| Path | As built | The band it bounds |
|---|---|---|
| **Enter and close at once** | take a resting order at P, close at the next grid time (at most 10 s on) at the index I within g in one's own favour | a resting ask below `I (1 + g) - c / n` (n units, c the round trip) is taken for a riskless gain, and a resting bid above `I (1 - g) + c / n`: the basis is bounded at **±(g + c / N)**: ±0.54 % at N = 100 KAS, ±0.90 % (F183) to ±1.04 % (F249) at 10 KAS, ±0.50 % at 1,000 (c: c = 0.040 KAS in F183 and 0.054 in F249, e from the measured sizes: an order 2,150 bytes, a match 4,530 (F183) or 9,131 (F249, one side behind), a statement, its application, the note, each operation's 0.002). The risk of the 10 s to the grid: at most 0.13 % (m: T35-10) |
| **Hand-over, offered side** | the newcomer pays the leaver for the side (F183: by the newcomer's signature; F249: and the stayer's where the backing changes) | the same: the newcomer can close at once at I within g, so it pays at most the side's worth there |
| **Close at a stated price** | the exit itself | the closer takes up to g (row 3) |
| **The holding fee** | one signed number a unit a day, agreed once at the entry, three books a market (no fee, +k, -k; k = 1 bp unless the market file says: `bilateral_cmds.rs` 302-310), at most 50 bp a day (`bilateral.rs` 2333) | an open fee off the going rate is repriced by its payer's exit: a close, which pays it the band, and an entry in the book it wants, about 0.05 KAS (c) |

**What it costs.** The band is the main trading cost: a resting order inside I ± g is taken and closed at once, so the
book's quoted spread is about 2g, **1 %**, and every close moves up to 0.5 % of the notional to whoever states it.
A participant that does not close (its watch passive, a reserve's owner that never closes) pays it at each end.

**What is missing.**
1. **Carry discovery is three levels a market.** A carry between two levels can only be paid as an entry premium,
   which is not a rate: a side that leaves early has paid it whole. More levels split the books thinner; one book with
   the fee in each order is SWITCHES B.2's named alternative (c), not built.
2. **The band is wide.** g is held at four times the committee's spread at least (`cmarket.rs` 29, 120-122); the
   spread is not measured here. Nothing pays an arbitrage inside the band, so the perpetual is anchored at ±0.5 %, not
   tighter.
3. **No anchor against a disputing counterparty under silence**: an exit disputed at its price lapses (row 5).
4. **No band on entries** (N9): an order's price is the two owners' alone.

**Recommendation.** Keep the exit at the committee's price as the anchor: it needs no funding rate and no pool, and it
fits every principle. Decide g with numbers: at g = 20 basis points the band and the first closer's take fall by 60 %
(0.2 KAS on 100 KAS where it is 0.5), at the cost of more honest statements disputed where the stater's feed is off the
committee's by more than g; it needs a committee spread of 5 bp at most. Or check a close's price on one side: the
stater may err within g only to its own cost (the 3 December step 4; honest closers then pay, by that table's numbers,
7 to 15.5 basis points a losing close). Name more fee books only where the three prove too coarse.

### 2b. Capital

What a participant locks, in KAS, to face N counterparties, each leg w of notional, at the testnet market (c). A side
behind brings 1 KAS a position (`either.rs` 20), of which 0.8 KAS comes into its reserve when that position's note is
applied and 0.2 goes to whoever applies it (`KpfResApplyLeftBilateral.sil` 186-188); a reserve holds 1 KAS more
(`reserve.rs` 92). Two measures: **(A)** the least each form lets it enter with; **(B)** what pays every counterparty
after the price moves 10 % the wrong way for it.

| w | N | (A) margins in positions at the least asked (5 %) | (A) behind, one-sided: the gate (8.63 % of the gross) | (A) behind, set off within one market: the gate (3.13 % of the gross) | (B) margins in positions (10 %) | (B) behind, one-sided | (B) behind, set off (winners' notes before losers' coins) |
|---|---|---|---|---|---|---|---|
| 10 | 2 | 1.0 | 4.7 | 3.6 | 2.0 | 4.7 | 4.2 |
| 10 | 10 | 5.0 | 19.6 | 14.1 | 10.0 | 19.6 | 14.7 |
| 10 | 50 | 25.0 | 94.2 | 66.7 | 50.0 | 94.2 | 67.2 |
| 100 | 2 | 10.0 | 20.3 | 9.3 | 20.0 | 21.4 | 14.8 |
| 100 | 10 | 50.0 | 97.3 | 42.3 | 100.0 | 103.0 | 57.0 |
| 100 | 50 | 250.0 | 482.5 | 207.5 | 500.0 | 511.0 | 281.0 |
| 1,000 | 2 | 100.0 | 175.6 | 65.6 | 200.0 | 201.4 | 120.6 |
| 1,000 | 10 | 500.0 | 874.0 | 324.0 | 1,000.0 | 1,003.0 | 507.0 |
| 1,000 | 50 | 2,500.0 | 4,366.0 | 1,616.0 | 5,000.0 | 5,011.0 | 2,531.0 |

(B) behind is the larger of the gate and what the notes ask less the 0.8 KAS each brings, with the 1 KAS a position and
the reserve's own 1 KAS; set off, the gate on the way counts one leg one-sided (5.5 % of w) above 3.13 % of the gross.

**Where a reserve saves nothing, plainly.**
- **A one-sided book**: 10 % of the gross either way, and the reserve adds 0.2 KAS a position and its own 1 KAS (103
  against 100 at w = 100, N = 10); at the least it lets one enter with, 8.63 % against 5 %.
- **Legs in several markets**: a reserve's requirement sums its rows (DESIGN-RESERVE-EITHER-SIDE.md, "Legs of several
  markets"): a long in one market and a short in another are two one-sided books. Its gate reads one row, so it can
  enter four times what its rows ask together (c: 4 / 8.63 % = 46 KAS of notional a KAS held, 2.16 %), all of it in
  markets quoted in KAS that a jump moves together (ARCHITECTURE.md 15.23).
- **Small legs**: set off, the 1 KAS a position outweighs the saving below w = 22 KAS (N = 2), 14 (N = 10) and 12.4
  (N = 50) by measure (B) (c: `0.6 N + 1 < 0.05 N w`), and below 53.5 KAS by measure (A) (c: 1 / (0.05 - 0.0313)).
- **Coins out while legs are open**: the owner keeps the basis and every short unit at its market's limit
  (`KpfResWithdrawBilateral.sil` 102-131): at the testnet's limit any short leg keeps the whole reserve; a long-only
  book keeps its whole entry notional. No gain of the reserve is counted. So what it holds is locked until its legs
  close. F249's side in the position withdraws nothing either (not built); F183 withdraws above its floor by a statement.

**Where it saves**: a book set off within one market: 3.13 % of the gross at the gate against 5 % a position, and
about half the margins' capital to survive a move (57 against 100 at w = 100, N = 10; 507 against 1,000 at
w = 1,000); more where losers' coins come before winners' notes, which the order of arrival decides (N1).

**What the counterparties give for it**: a margin in a position backs that position alone; a reserve's coins back
every position first come (N2), its owner can pay them out (N9), and its gate may be four times overcommitted.

**Recommendation.** Say these lines to every participant before it chooses its switch (principle 8 makes it the
side's choice; the choice needs the numbers). Build the gate over every row (the paper's own next step for T42-4: each
row keeps what its legs were entered at, six scripts and a loop of four rows in each take); it costs nothing a
set-off book in one market saves, and closes the fourfold overcommitment.

### 2c. Executors

Costs at the relay floor of the compute mass; on a busy node, priced on the block's mass, each output of 0.1 to 0.2 KAS
adds 0.05 to 0.10 KAS.

| Executor | Form | Who pays it, how much | Its cost | Break-even | Where nobody pays: what keeps it running |
|---|---|---|---|---|---|
| **The watch** (disputes a lie) | all | the liar: half its bond to whoever **answers** (a race: TW17), half to the committee's pool (`KpfBiAnswerCloseBehind.sil` 98, 127-151); a price lie pays the watch nothing unless it also fronts the price | a dispute (3,659 to 4,515 bytes, LIVE-34, LIVE-26) and an answer (3,583 bytes, LIVE-34): about 0.024 KAS (e); its bond, equal to the stater's, locked up to 60 s; a loop (LIVE-36: one connection, 124 requests in 21 minutes) | an end or a row lie: B / 2 against 0.024 KAS, so every bond of 0.2 KAS or more pays (+0.08 KAS at 0.2, +0.48 at 1). A price lie at q = 0: -0.02 KAS (a dispute and a lapse) | In ordinary times nobody lies and the watch is paid nothing. It runs because the side it watches for has its margin or its reserve in the position. A delegate for a sleeping participant is paid nothing on chain. A reserve's owner must watch **every** position it faces within 700 DAA; after a call its claimants do |
| **The liquidator** | F183; F249 (a side in the position) | the liquidation fee, 0.5 % of the larger notional, at most what the side has (`cmarket.rs` 136; `either.rs` 1013), into the liquidator's margin (F183) or reserve (F249) | a statement (0.011 KAS), its application (about 0.009, e), in F249 the note (whose 0.2 KAS the applier keeps); its bond back | 0.005 N against about 0.02 KAS: N of 4 KAS or more (c) | It is the other side's own key alone: no third party liquidates. In F249 the reserve bears what the side's margin cannot pay, so the owner's loop liquidates (built: job `liquidate`). A side behind is never liquidated: nobody's job |
| **The closer of a called reserve's positions** (anyone's close) | F249 | nobody (principle 5 as written) | a statement of 4,115 to 4,290 bytes (m, 0.010 KAS with the copy's fee), its application, its note (a claim: the applier's 0.2 KAS goes into the claim), about 0.03 KAS a position; its bond, 1 % of the leg's notional, locked 70 s and **lost whole if it lands late** (N10) | none | the claimants, whose share waits on every row (the loops of the owner, the counterparties and the claimants close: as built) |
| **The claim payer and the sweeper** | F249 | nobody; the part, and when it ends the claim's own 0.2 KAS, go to its key (`either.rs` 915-965) | one transaction (the script 1,843 bytes; the transaction not printed: about 0.01 KAS, e) | none | the claimant, for its own share; a claim whose owner is gone is swept by anyone for about 0.01 KAS, unpaid |
| **The note's applier** | F249 | the note's own coins: 0.2 KAS (`KpfResApplyLeftBilateral.sil` 186), less 0.2 where it writes a claim (279). The 0.2 KAS comes from the side behind's 1 KAS a position | 4,339 bytes, 7,459 g (m): 0.0095 KAS with the copy's fee | **+0.19 KAS** a note that pays; -0.0095 a note that writes a claim (c) | paid at every size |
| **The void's ender** | all | F183 late: 0.1 KAS (`KpfStmtVoid.sil` 42), **+0.0926 KAS** net at the floor (m: T35-1); ahead, beyond the window, F171, F249: half the stake (0.5 KAS of a 1 KAS bond) | 1,953 to 2,631 bytes (m) | always | paid |
| **The price fronter** (brings the committee's note to answer a disputed price) | all | half the stater's bond where the price is wrong (0.5 KAS of 1; 0.1 of 0.2); a quarter of the disputer's where right, only where that bond is 0.4 KAS or more (`KpfBiAnswerPriceBehind.sil` 82, 102) | the members' signatures (4.7 s), the note written (6,131 bytes, 20 s), the answer with its citation (8,900 bytes): about 0.04 KAS (e) and the note's coins, taken back | B / 2 above 0.04 KAS: every wrong price; a right one at a bond below 0.4 KAS pays its defender nothing | by hand alone (`statement answer --point N --price-note`); no loop does it. The fronter of a claim (DESIGN-BOND-BEHIND.md 3: buying a claim for coins now) is not built: a claim of F249 is to a key and has no transfer |
| **The matcher** | all | the orders' tips: none by default (`either_cmds.rs` 386) | a match (4,470 to 4,590 bytes F183; 9,131 to 13,347 F249) | | a `buy` or `sell` matches its own order |
| **The keeper** | F171 | 0.1 KAS a call to its caller, from the called reserve (`KpfResAnswerCall.sil` 254-258), and 0.1 KAS a call close to its sender (`KpfResCallClose.sil` header) | a call close of 9,521 bytes (m: SWITCHES, "As built, B.5") | | paid |
| **The committee's members** | all | 0.002 KAS an operation, and half of every bond lost at an answered point | signing every grid time (not measured here) | not measured | |
| **The library's copies** | all | | 12 KAS a copy, 126 outputs: about 1,512 KAS locked by whoever makes the library (m: genesis storage mass 419,961 of 500,000, `auditT39_either::library_genesis_masses`) | | one library serves every participant |

**Recommendation.** Give the loop the price writer the paper already names (DESIGN-RESERVE-EITHER-SIDE.md, "Next, and
how", after "The call, written again"): it answers every price point it disputed, and its own, with the committee's
note. The watch's pay for a price lie then becomes half the liar's bond, as for an end or a row, and q becomes the
committee's own availability. Leave the closer, the share and the sweep unpaid: the claimants are paid by being paid
their share, and a fee for them would come out of the claimants' coins.

### 2d. Default

**Who bears a loss when a reserve cannot pay** (F249):

1. Its owner: all it holds.
2. Until a note finds it short: nobody else. Every note is paid whole, first come.
3. The note that finds it short, and every later one: one share of all it held for its claims (`either.rs` 915-965),
   what a claim writes off counted apart so that no share depends on the order.
4. Participants that faced only **another** reserve that this one owed: that reserve's gain on this one is a claim
   counted as nothing, so the next counterparty's note finds it short and calls it (T41-3, measured at the engine
   before the call was written again and counted the same since: Z, who faced only a set-off reserve, was paid 27.2 KAS
   of 50; its owner lost all 15).

A side in the position facing a reserve risks its gain, never its margin: its losses are paid from its margin into
the reserve, its margin is its own. In F183 the gap past the loser's margin (`owed`) falls on the winner, bounded by the
position (`KpfBiAnswerClose.sil` 262-267). No shared fund, no pool and no committee coin takes any part of a default.

**Does the call make a run, and how large?** Yes: the share begins at the first note that finds the reserve short, and
until then every note is paid whole (N2). Its size is everything the reserve holds free at the first sign of trouble:
in the gate example at 15 %, six of ten counterparties paid 100 % and four 7.2 % where one share pays 62.9 %; at
10 %, nine whole and one at 43.0 % (one share 94.3 %); of fifty at 10 %, four at 28.8 % (c). The race is by landing:
a close stands 600 DAA after it lands, so the fastest participants are those whose loops close first, and there is no
early warning: the gate is the only check, of one row, at entry prices (as built, "No early warning"). A set-off
reserve is also called by timing after a move of 7 to 9.4 % (N1), its positions then ended by anyone.

**Does a loss reach a participant that never faced that reserve?** Yes, through a reserve that faced both (point 4).
Not otherwise.

**Recommendation** (each a script change, none a pool):
- **Call at the requirement, not at nothing free.** Once each row keeps what its legs were entered at (the gate over
  every row of 2b), the payer can read the reserve's requirement at entries: a note that would leave `held - owed`
  below it pays nothing and calls the reserve. In the gate example at 15 % the first note then calls it, and every
  counterparty is paid 62.9 % in place of 100 or 7.2.
- **Count a claim owed to a reserve at its share once that share is known**, and do not call a reserve whose count of
  what it is owed (84..93) is not nothing while the reserve that owes it has rows (T41-3's own fix): the second call
  waits for the first's share.
- **Say first come** to every side that faces a reserve, with the reserve's free coins against what its positions owe
  at the market, before it signs (the tool reads both).

### 2e. Parameters

| Constant | Value | Where | Unit | A measurement behind it? |
|---|---|---|---|---|
| Maintenance (mmr) | 500 | `cmarket.rs` 134; at most 5,000 (`state.rs` 29) | basis points of the notional | no; the founder said "18 % of the margin lost" is too strict (DESIGN-OPEN.md, H) |
| Tolerance (g) | 50 | `cmarket.rs` 135; `thin.rs` 1529-1532; at least 4 x the committee's spread (`cmarket.rs` 29, 120-122) | basis points of the committee's price | no; it is the largest trading cost (2a) |
| Liquidation fee | 50 | `cmarket.rs` 136; `either.rs` 1013; `KpfBiAnswerClose.sil` 320-322 | basis points of the larger notional | no (RESEARCH-COVER.md 3.4 measured liquidations short at 20 and 70 s) |
| A keeper's least fee | 0.1 | `cmarket.rs` 137; F171 calls only | KAS | no |
| Max delay | 100 | `cmarket.rs` 142; at most 864,000 (`cmarket.rs` 30) | DAA | **against it**: a statement landed 802 DAA late at the floor fee on a busy node, 45 DAA at 400 sompi a gram (LIVE-35) |
| The price grid | 100 | `thin.rs` 1008; `KpfBiStateBehind.sil` 51 | DAA | yes: the feed reads every 10 s (LIVE-35, -36) |
| Dispute period | 600 (default and least) | `bilateral_cmds.rs` 659; `bilateral.rs` 43; `KpfOrderMatchBehind.sil` 53; `KpfStmtState.sil` 121; at most 864,000 (`thin.rs` 25) | DAA | yes: a polling round 17 to 35 s, 51 s with acceptance (LIVE-27); a listening loop 4.9 s (LIVE-36); a citation about 40 s after its dispute (LIVE-26): 20 s to spare |
| Bond rate | 1,000 (default); 1 to 10,000 | `bilateral_cmds.rs` 659; `bilateral.rs` 191 | basis points of twice the margin or counter margin | no; Part 1 shows it does not deter a lie that asks a reserve |
| The least bond | 0.2 | `bilateral.rs` 973; `KpfBiStateBehind.sil` 48, 241 | KAS | the mass of an output (50,000 g) |
| A statement's bond, its base | twice max(lesser margin, counter margin asked of the stater) | `bilateral.rs` 987-992; `KpfBiStateBehind.sil` 232-241 | KAS | no; it does not grow with what a note asks (row 8) |
| A side's time after its statement | t0 + 2,601 (2 (maxDelay + 2 x 600) + 1) | `KpfBiStateBehind.sil` 249 | DAA | computed |
| An answered point's bonds | wrong: half the stater's to the answerer, half to the pool; right: the disputer's, a quarter each to the stater and the answerer (where a quarter is 0.1 KAS or more), half to the pool | `KpfBiAnswerCloseBehind.sil` 98-151 | of the bond | the mass of an output of 0.1 KAS |
| An unanswered point | kinds below 5, and 10: both bonds back; 5 and up but 10: the disputer has its bond and half the stater's, half burned | `KpfStmtDisputePoint.sil` 187-220 | | design (two parties' trade) |
| A late dispute dismissed | the disputer's bond: a quarter to the stater, a quarter to who dismisses, half burned | `KpfStmtDisputePoint.sil` 224-283 | | |
| The late refund | 0.1 KAS to the ender; a quarter of the rest to the other side's margin; the rest back; within 2,600 DAA; F183 only (216 bytes shown) | `KpfStmtVoid.sil` 42, 44, 49, 165-183; `thin.rs` 1056, 1060 | KAS; share | yes: the void nets +0.0926 KAS (T35-1); the quarter computed against 10 and 20 s of delay (T35-10) |
| What a side behind brings | 1 | `either.rs` 20; `KpfOrderMatchBehind.sil` 40 | KAS a side a position | yes: at 0.2 KAS a match of two sides behind was no block's (RE-8); at 1 KAS, storage 71,070 g |
| A note's least (the applier's share; a claim's coins; the sweep's line) | 0.2 | `reserve.rs` 89; `KpfResApplyLeftBilateral.sil` 39, 186, 279 | KAS | the mass of an output |
| A payment's least | 0.1 | `bilateral.rs` 34; `KpfBiStateBehind.sil` 46 | KAS | the mass of an output (100,000 g) |
| The gate | 550 on the row's net, 313 on its gross, at the leg's price, one row | `KpfResTakeLeg.sil` 202-218; `reserve.rs` 1346-1364; `either.rs` 529-533 | basis points | computed (ARCHITECTURE.md 17.8f); **against it**: 2.98 times the requirement over three markets (T42-4) |
| The owner's keep | the basis and every short unit at its market's limit | `KpfResWithdrawBilateral.sil` 102-131; `either.rs` 626-646 | KAS | computed (T39) |
| The call | a note asking more than `held - owed`; mark 1 | `KpfResApplyLeftBilateral.sil` 231, 237; `either.rs` 46 | | design |
| The share | `amount x W / owed`, rounded down; write-offs apart | `either.rs` 915-965 | | yes: the model over 800 random sets |
| The holding fee's most | 5,000 (50 basis points a day) | `bilateral.rs` 2333; `KpfOrderMatchBehindFee.sil` 64; `holding.rs` 25; the tool `entrance.rs` 32 | hundredths of a basis point of the entry a day | no |
| Fee books | none, +1 bp, -1 bp unless the market file says | `bilateral_cmds.rs` 302-310 (the tool) | basis points a day | no |
| A fee's tick; the most ticks counted | 864; 1,000,000 | `bilateral.rs` 2337, 2339; `holding.rs` 19, 21 | DAA; ticks | computed (a thousandth of a day) |
| Days of a fee held where a reserve pays it | 30 | `either.rs` 537; `KpfResTakeLegFee.sil` 37; `KpfResTakeHandOver.sil` 41; F171's term `holding.rs` 23 | days | no (chosen as F171's term) |
| A fee order's age at its match; its expiry | a day; a day | `either_cmds.rs` 435, 396-397 | DAA | the tool's alone (T41-8) |
| The committee's fee an operation | 0.002 | `thin.rs` 2186; each script's `ORACLE_FEE` | KAS | no |
| A sweep of a copy into the pool | at least 0.2 KAS; a twentieth to its sender | `thin.rs` 2188-2190 | | |
| A library copy | 12 KAS a copy (126 outputs, about 1,512 KAS) | `bilateral_build.rs` 86-92 | KAS | yes: genesis storage 419,961 of 500,000 (m) |
| The relay floor | 100 | `tx.rs` 48 | sompi a gram | yes: the node's estimate (LIVE-36); 115 to 700 on a busy node (LIVE-35) |
| A reserve's own coins beyond what it holds | 1 | `reserve.rs` 92 | KAS | |
| An order refunded by anyone after idling | 77,760,000 (90 days) | `KpfOrderCancelBehind.sil` 43 | DAA | |
| An offer's expiry | 36,000 (default) | `bilateral.rs` 2063 | DAA | |
| The price limit (testnet) | 10^14 | `state.rs` 27; `cmarket.rs` 133 | sompi a unit | no; it makes the keep of a short leg the whole reserve and lets a leg of 0.001 unit ask 1,000 KAS (row 8) |
| Legs a position; rows a reserve | 6; 4 | `either.rs` 43; `reserve.rs` 21 | | |
| F171 bonds | a call 0.2 KAS at the least and a hundredth of what the reserve holds; a withdrawal 1 KAS; a note of legs 5 KAS more | `KpfStmtState.sil` 111-118, 213-254 | KAS | |
| **Payout limit** | **not built** | `entrance.rs` 109 ("Nothing of worth in a reserve before the payout limit") | | decided on paper (5 % at once and 2 % an hour, DESIGN-BOND-BEHIND.md) |

---

## Part 3. The five things to decide or change, ranked

1. **Make a caught price lie cost its bond**: the loop answers every price point it disputes with the committee's
   note (and members sign on the testnet); until then a price lie loses only where it is caught more than 0.9989
   (F183) to 0.99989 (F249, a reserve of 100 KAS) of the time, retried 332 times a day a position (at the engine:
   confirmed, auditIR2_econ::ir2_1_a_caught_price_lie_lapses_for_fees_and_only_a_citation_takes_its_bond; 0.9991 and
   0.99990 at the measured fees).
2. **Size the bond of an F249 statement by what its note asks of a reserve** (for example a fifth of `asked`, which
   `KpfBiStateBehind` already reads): today 1 KAS, or 0.2 KAS on a leg of 0.001 unit, stakes a whole reserve
   (break-even 0.990 at 100 KAS, 0.9998 at 1,000) (at the engine: confirmed,
   auditIR2_econ::ir2_2_a_lie_on_a_thousandth_of_a_unit_asks_a_reserve_999_kas_for_a_bond_of_0_2_kas); at a fifth it is 0.833 whatever the reserve. Its cost: a disputer
   posts as much, so a watch holds a fifth of the largest gain it disputes for up to 60 s.
3. **Decide what a reserve promises its counterparties**: its owner pays all it holds free to a colluder by an
   off-market entry and a true close, with no lie and no stake (N9: 100 KAS of 100) (at the engine: confirmed,
   auditIR2_econ::ir2_3_an_owner_and_a_colluder_move_a_reserves_free_coins_out_with_no_lie); either a band on a reserve's
   entries (a committee price cited beside each match that a reserve takes: a transaction carrying a citation was
   8,900 bytes, LIVE-26; a band of the maintenance still lets each such leg move 5 % of its notional) or the plain
   line, said before every signature, that a gain on a reserve is as safe as its owner and the order of arrival.
4. **Call at the requirement over every row, not at nothing free**: the gate reads one row (2.98 times the
   requirement measured over three markets, four times possible) and notes are first come until one finds the reserve
   short (after a 15 % move, 6 of 10 counterparties paid whole and 4 at 7.2 %, where one share pays 62.9 %) (at the
   engine: confirmed; built in rebuild C as the gate over every row and the call by the note's own move,
   auditIR2_econ::ir2_4_first_come_refused_one_share_from_the_first_note).
5. **Decide the tolerance**: g = 50 basis points moves up to 0.5 % of the notional to whoever closes first at every
   close (at the engine: confirmed, auditIR2_econ::ir2_5_the_first_closer_takes_half_a_percent_and_a_dispute_cannot_stop_it), sets the book's spread at about 1 %, and lets a side at the counter margin asked be liquidated after a
   0.024 % move; 20 basis points would cut each by 60 %, if the committee's spread is 5 bp or less.
