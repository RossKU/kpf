# Review IR2: the economics as built, at the engine

Scope. The main claims of `docs/ECONOMICS-AS-BUILT.md` (its section "0. The answer first", items 1 to 4, and Part 3,
items 1 to 5), written by reading and arithmetic alone, run here as real transactions through the rusty-kaspa engine
(`kpf_protocol::verify`) by the builders of `either_build`, `bilateral_build` and `thin_build`, at `4fe0e56`
(`b47a42d` and three review commits that change no script and no code). One new test file,
`crates/kpf-protocol/tests/auditIR2_econ.rs` (five tests), and its `[[test]]` entry at the end of
`crates/kpf-protocol/Cargo.toml`; no script, model, builder, tool or existing test changed; no node, testnet or
mainnet; nothing committed. The harness is `auditT42_either.rs`'s (the committee's signed price written as a note and
cited) with the steps of `auditIR1_call.rs`. Words as `docs/PRINCIPLES.md` asks: side A and side B, a side in the
position, a side behind a reserve, the reserve's owner, a participant.

Run: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test
auditIR2_econ -- --nocapture` (5 passed, 0 failed; the numbers below are what the tests print).

The positions are the economics page's references. **P249-1**: A long 10 units at 10 KAS in the position with 10 KAS;
B short behind its reserve R of 100 KAS; each side asks the other the maintenance (5 KAS); either side's bond 1 KAS.
**P183**: both sides in the position with 10 KAS each; bond 2 KAS. The committee's price at the grid time 6,500 is
10 KAS a unit in every test.

## Summary

| # | Claim (economics page) | Result | Measured at the engine | Test |
|---|---|---|---|---|
| 1 | A price lie of kinds 2 to 4, disputed at its price and answered by nobody, lapses with both bonds back: a caught lie costs fees alone; a citation in time takes the bond (0.1, Part 3.1) | **confirmed** (F249 and F183 run; F171 not run, same branch of the script) | F249: A put in 1.009616 KAS (bond 1, copy 0.002, network 0.007616); lapse: 1 KAS back, net **0.0096 KAS**; cited: nothing back, net **1.0096 KAS**. F183: put in 2.008884; lapse net **0.0089**; cited net **2.0089**. The disputer's net at a lapse 0.0095. Break-even at the measured f: F183 0.99911 (q = 0), 0.833 (q = 1); F249 with G = 100 KAS 0.99990 and 0.990 | `ir2_1_a_caught_price_lie_lapses_for_fees_and_only_a_citation_takes_its_bond` |
| 2 | In F249 a lie that asks a reserve stakes a bond sized by the position: 0.001 unit asks about 1,000 KAS for 0.2 KAS (0.2, Part 3.2) | **confirmed** | 0.001 unit taken from the owner's resting order (min fill nothing): the close at the price limit asks **999.99 KAS**, bond **0.2 KAS** (4,999 to 1); undisputed, R pays it whole (R 1,200 to 200.81 KAS); answered in time, A loses 0.2 KAS. One whole unit: bond still 0.2 KAS, ask 999,990 KAS. No check bounds the ask but the price | `ir2_2_a_lie_on_a_thousandth_of_a_unit_asks_a_reserve_999_kas_for_a_bond_of_0_2_kas` |
| 3 | The reserve's owner, with a colluder, moves all the reserve's free coins out with no lie and no stake (0.3, N9, Part 3.3) | **confirmed** | R 100 KAS free; the owner withdraws not 1 KAS (the keep); its order behind R long 10 at 20 (market 10) is taken by C; C's true close at 10 takes **100 KAS**; R is left 0.8 KAS. A (honest) then closes at 13: asks 30 KAS, R is called, A is paid **1.6 KAS** (30 KAS without the colluder). C's bond (2 KAS) comes back; a dispute of C's price is answered RIGHT | `ir2_3_an_owner_and_a_colluder_move_a_reserves_free_coins_out_with_no_lie` |
| 4 | First come until a note finds the reserve short: ten counterparties, 15 % move, six whole and four 7.2 %, where one share pays 62.9 % (0.3, N2, Part 3.4) | **confirmed**, the page's own example | R at its gate (86.3 KAS) facing ten participants of 100 KAS each; at 11.5 the first six notes are paid **15 KAS** each (90 KAS), the seventh finds 1.9 KAS free and calls R, the last four are paid **1.075 KAS** each (**7.17 %**, 4.3 KAS in all); one share of the 94.3 KAS would pay **9.43 KAS** each (**62.87 %**) | `ir2_4_first_come_pays_six_of_ten_whole_and_four_7_percent` |
| 5 | g = 50 bp lets whoever closes first state a price up to 0.5 % of the notional in its own favour (0.4, Part 3.5) | **confirmed**; a dispute cannot stop it | A closes first at 10.05: R pays **0.5 KAS** (nothing at 10); R's owner's dispute is answered RIGHT: its **1 KAS** bond lost (0.25 to A, 0.25 to the answerer, 0.5 to the pool); 10.05000001 is answered WRONG. B closing first at 9.95 takes 0.5 KAS of A's margin into R | `ir2_5_the_first_closer_takes_half_a_percent_and_a_dispute_cannot_stop_it` |

Every claim holds at the engine. Two refinements of the page: the cost of a lapsed try is 0.0089 to 0.0096 KAS
measured (the page estimates f at 0.011 KAS), so its break-evens at q = 0 are a little higher (0.99911 and 0.99990 in
place of 0.9989 and 0.99989); and in claim 3 the take's gate passes with **nothing** free where the off-market leg sets
off a row the reserve already holds (below), so not even the gate bounds the drain.

---

## Claim 1: a caught price lie costs fees alone; only a citation takes the bond

**Transactions (F249, P249-1).** `KpfResOpenBilateral` (R, 100 KAS), two `KpfOrderPlaceBehind`, `KpfOrderMatchBehind`
(A long 10 at 10 in the position with 10 KAS, B short behind R). A states a close at 13 at the grid time 6,500
(`KpfBiStateBehind`): its end and its row agree with 13 (`end_right` true), and at the committee's 10 its first wrong
point is the price, point 2 (`wrong_point` = 2). Its note asks R 30 KAS; its bond is 1 KAS. Three histories from that
one statement:

1. Nobody disputes: `KpfStmtApply`, then `KpfResApplyLeftBilateral`: R pays A 30 KAS (the lie's gain).
2. R's owner B disputes the price (`KpfStmtDisputePoint.dispute`, point 2); nobody answers; after the dispute period
   `KpfStmtDisputePoint.lapse`: A is paid 1 KAS, B 1 KAS, the position is written again with A's time at 9,101 (t0 +
   2,601 DAA: one try a position every 2,601 DAA).
3. B disputes; F writes the committee's price of 10 as a note (`KpfPriceWrite`) and answers with its citation in time
   (`KpfBiAnswerPriceBehind` with `KpfPriceCite`): WRONG. A is paid nothing; B its bond; F half of A's bond (0.5 KAS);
   the copy keeps the other half. The opposite verdict, forced, is refused by the script.

**F183 (P183).** The same lie by `KpfBiState` (A's close at 13; B's whole margin, 10 KAS, is its gain over the true
close); B disputes the price; the lapse gives both 2 KAS bonds back; `KpfBiAnswerPrice` with the citation answers
WRONG and A's 2 KAS is lost.

**The stater's coins.**

| | A puts in at the statement | A is paid back | A's net | The disputer's net |
|---|---|---|---|---|
| F249, lapse | 1.009616 KAS (bond 1, copy 0.002, network 0.007616) | 1 KAS | **0.009616 KAS** | 0.009508 KAS |
| F249, cited in time | 1.009616 KAS | nothing | **1.009616 KAS** | its fees |
| F183, lapse | 2.008884 KAS (bond 2, copy 0.002, network 0.006884) | 2 KAS | **0.008884 KAS** | |
| F183, cited in time | 2.008884 KAS | nothing | **2.008884 KAS** | |

**Script lines.** `contracts/KpfStmtDisputePoint.sil` 167 (the lapse after a dispute period), 187 (`kind >= 5 && kind
!= 10`: the stater's cost) and 209-220 (otherwise: the disputer's bond at the last output, the stater's at the one
before); kinds 3 and 4 (F249) and 2 to 4 (F183) take the second branch. `contracts/KpfBiAnswerPriceBehind.sil` 91-120
(verdict 0: the position again, the disputer's bond back, half of the stater's to the answerer).

**The break-even at the measured fees** (`p* = G / (G + q S + f)`, f the stater's net of a lapsed try): F183, G = 10
KAS: 0.99911 at q = 0, 0.8327 at q = 1. F249, G = 30 KAS (this lie): 0.99968 and 0.9674; G = 100 KAS (the whole of R):
0.999904 and 0.9900. The page's 0.833 and 0.990 hold; its 0.9989 and 0.99989 are 0.9991 and 0.99990 at the measured
fees. F171 was not run: its close is kind 4 too, the same branch of the same script.

## Claim 2: the bond is the position's, not what the note asks

**Transactions.** R (B's reserve) opened with 1,200 KAS; B rests an order short 10 at 10 behind R, min fill nothing
(the tool's default); A places a long of 0.001 unit in the position with 0.2 KAS; the match fills 0.001 unit of B's
order (the counter margin asked of A: 0.0005 KAS). A states a close at the testnet's price limit, 10^14 sompi a unit
(1,000,000 KAS): the note asks R **99,999,000,000 sompi (999.99 KAS)**; the bond is **0.2 KAS**, the least. At 10 the
same position's close asks nothing for the same bond. Undisputed, it is applied and R pays A 999.99 KAS whole (R is
left 200.81 KAS; with less free R would be called and this claim would take nearly all of R's share). Disputed at its
price and answered in time with the committee's 10, A loses 0.2 KAS (0.1 to the answerer, 0.1 to the pool) and B has
its bond back.

**What bounds the ask.** `contracts/KpfBiStateBehind.sil` 209 holds what the note asks to `asked >= 0` and nothing
more; the bond is 237-241: twice the greater of the lesser margin (nothing, as B is behind) and the counter margin asked
of the stater, at the bond rate, at least 0.2 KAS. The end's answer (`KpfBiAnswerCloseBehind`) rebuilds the note from
the trace at the stated price, so the ask is exactly n x (price - entry); a row's price is held to the market's limit
(`contracts/KpfStmtAnswerRow.sil` 240-245; `thin::row_judged_in`); and the price itself is answered only with the
committee's note (`thin::price_right_at`, 1529-1532). So the ask is bounded by n x (limit - entry) alone, and the bond
by the entry's notional: 1 % of it, 0.2 KAS for every leg below 20 KAS of notional. One whole unit at 10 (model, the
same rule): bond 0.2 KAS, ask 999,990 KAS at the limit. The stake to reach a reserve of R KAS at the testnet's limit is
the least bond on a leg of R / 1,000,000 units. The claim holds; no check bounds it.

## Claim 3: the owner and a colluder move the free coins out, with no lie

**Transactions.** P249-1. B's withdrawal of 1 KAS from R is refused by `KpfResWithdrawBilateral` (the keep counts each
short unit at the market's limit: 108-131; `either::kept`, `withdrawn` 656); the control, the same withdrawal from a
reserve of B's that backs no leg, is taken. B places an order behind R, long 10 at **20** (the market at 10); C, the
colluder, places a short of 10 at 20 in the position with 10 KAS (the counter margin asked of it); the match is taken.
The take's gate (`contracts/KpfResTakeLeg.sil` 216-218) counts R's row at the leg's price, 20: with the leg the row is
0 net and 20 gross (12.52 KAS asked), without it 10 net and 10 gross (17.26 KAS), so `gneed <= gneed0` lets it pass
**with nothing free** (the model's `take` of R holding nothing: taken). C closes at once at 10, the committee's price
(`KpfBiStateBehind`, its own side, bond 2 KAS): its note asks R 100 KAS. A dispute of its price (by A) is answered RIGHT
with the committee's note: the disputer loses its 2 KAS. Applied, R pays C 100 KAS whole and is left 0.8 KAS (what
C's position's side behind brought). The market then at 13 (grid time 7,000): A closes; its note asks 30 KAS of R's
1.6 KAS free and calls R (`KpfResApplyLeftBilateral.sil` 231, 237); R's rows are empty, and A's claim is paid its share,
**1.6 KAS** (`KpfResCallPayBilateral`). The same note on R without the colluder is paid **30 KAS**.

**Numbers.** R's free coins before: 100 KAS. Moved to C: 100 KAS (C's own 10 KAS margin comes back as its due, its
2 KAS bond at the application). A, the honest counterparty: 1.6 KAS of a 30 KAS gain. B and C together are out only the
1 KAS that B's side behind brought to C's position (0.8 KAS of it went into R, and from R to A's share; 0.2 KAS to the
note's applier), and fees. No statement is false; nothing staked is at risk;
the watch sees nothing it can win a dispute on. The keep binds the owner only where it withdraws in its own name.

## Claim 4: first come until a note finds the reserve short

**Transactions.** R (B's reserve) opened with **86.3 KAS**, the gate of ten legs of 100 KAS one-sided (5.5 % of the
net and 3.13 % of the gross, `either::need_up`, `KpfResTakeLeg.sil` 216-218); ten participants each place a long of 10
at 10 in the position with 10 KAS; B places ten shorts behind R; ten matches. An eleventh leg is refused by the gate
(model). At 11.5 (15 % the wrong way for R) all ten close (`KpfBiStateBehind`, `KpfStmtApply`); their notes are applied
in the order they land (`KpfResApplyLeftBilateral`); then the four claims are paid their share
(`KpfResCallPayBilateral`).

| Note | Comes in | R holds free before paying | Paid at once | Then |
|---|---|---|---|---|
| 1 to 6 | 0.8 KAS each | 87.1, 72.9, 58.7, 44.5, 30.3, 16.1 | **15 KAS** each | R holds 1.1 KAS |
| 7 | 0.8 | 1.9 | nothing: R called (asks more than it holds free, `KpfResApplyLeftBilateral.sil` 231, 237) | claim 15 KAS |
| 8 to 10 | 0.8 each | called | nothing | claims; R holds 4.3 KAS, owes 60 |
| shares of 7 to 10 | | | **1.075 KAS** each (7.17 %) | `KpfResCallPayBilateral.sil` 143-152 |

One share from the start (the share's own rule over all R held for these ten, 86.3 + 10 x 0.8 = 94.3 KAS, and all they
ask, 150 KAS; the model's arithmetic, as no such path is built): **9.43 KAS each (62.87 %)**. The first six take 90 KAS
where one share gives them 56.6; the last four take 4.3 where one share gives them 37.7. The page's numbers (six whole,
four at 7.2 %, one share 62.9 %) are the engine's.

**As corrected (7 December 2026, rebuild C).** The test is turned: `ir2_4_first_come_refused_one_share_from_the_first_note`
(the first note's own move calls R; each of the ten is paid one share, 9.43 KAS).

## Claim 5: the tolerance goes to whoever closes first

**Transactions.** P249-1. The band at the committee's 10 is 9.95 to 10.05 (`thin::price_right_at`, `thin.rs`
1529-1532: down to `p (1 - g)`, up to `p (1 + g)` rounded up; g = 50 bp, `cmarket.rs` 135). A closes first at 10.05:
its note asks R **0.5 KAS** (at 10 it asks nothing). R's owner disputes the price; F answers with the committee's note of
10: **RIGHT** (the WRONG verdict, forced, is refused by `KpfBiAnswerPriceBehind`). The disputer's 1 KAS bond is lost:
0.25 KAS to A, 0.25 KAS to the answerer, 0.5 KAS to the pool (`KpfBiAnswerPriceBehind.sil` 91-108). The close stands
again, is applied, and R pays A 0.5 KAS. A close at 10.05000001 is answered WRONG (and RIGHT forced is refused): the edge
is exactly g. In the other history B, behind R, closes first at 9.95: A's due is 9.5 KAS, the note holds 1.5 KAS,
and 1.3 KAS comes into R (its 0.8 KAS and A's 0.5 KAS).

**Can a dispute stop it?** No. Answered, a price within g is RIGHT and the disputer pays 1 KAS (0.5 KAS of it to the
closer and its answerer). Unanswered, it lapses with both bonds back (claim 1) and holds the close one statement's life;
the closer states again at t0 + 2,601 DAA, at the band's edge of that time. Only a smaller g or a one-sided check of a
close's price (not built) changes it. On 100 KAS of notional the band moves 0.5 KAS a close, a tenth of the
maintenance.

---

## What the tests do not cover

- F171 was not run (claim 1 holds there by the same branch of `KpfStmtDisputePoint`, its close being kind 4).
- The "one share from the start" of claim 4 is the share's arithmetic on the whole, not a built path.
- Fees are at the relay floor (`MIN_FEE_RATE`), at the engine's masses; a busy node prices the larger mass (the page,
  "Fees").
- The page's other claims (the gate over one row across markets, capital, the Executors' pay, the parameters) were not
  run here.
