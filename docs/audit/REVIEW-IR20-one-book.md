# Review IR20: one book a market, as built (8 December 2026)

**Scope.** Branch `par/onebook` (`c965403`, `6f54f00`, `939520f`, the merges `752afb8` and `2a6deab`, and `78318ad`),
merged at `f09c0d6`: the five order scripts (`KpfOrderPlace`, `KpfOrderCancel`, `KpfOrderMatch`, `KpfOrderMatchBehind`
with its firm end, `KpfResTakeLeg`), their artifacts and pins; the model (`bilateral.rs`: `fee_written`, `long_rests`,
`unit_fee`, `unit_fee_held`, `max_fee_at`, `fee_k_of`, `FEE_K_MAX`, `FEE_PM`, `fee_leg_ok`; `either.rs`: the order of ten
numbers, `either_match_at`, `bound_of`, `take_fee`); the builders; the tool (`order place`, `order match`, `buy`, `sell`,
`book --fee-bps`, the one book's sentences, the year told); the loop's take job (`bwatch_either.rs`: `takes`,
`off_market`, `plan_at`); the Indexer (`bsync.rs`); the tests `auditOB_one_book.rs` and `one_book_cli.rs` and the tests
turned; and `docs/DESIGN-ONE-BOOK.md` with its "As built" and its decisions for the founder. Also read: the position
scripts that read a fee leg (`KpfBiAnswerRowHoldingFee`, `KpfBiNetHoldingFee`), `KpfResWithdrawBilateral`'s keep,
`KpfLibCopy`, `docs/RESEARCH-RESERVE-EXPOSURE.md` (8.1 and the corrections of reviews IR9 and IR10) and SW-4 of
`docs/DESIGN-SWITCHES.md`. Nothing sent to a node. No script, model, builder, tool code or existing test changed.
`docs/PRINCIPLES.md` holds over this page.

Marks: **(m)** measured by the test named; **(c)** computed here with `node`; **(e)** estimated. Fees are in hundredths
of a basis point (an order's number, as the scripts hold it) or in basis points (bp) a day; a number above zero is what
its side pays. The reference market's limit is `PRICE_CAP`, 10^14 sompi (a million KAS a unit), its scale 10^8.

**What holds.** The fee rule is what the page says, in both matches and in the model: the order whose output landed
first rests, the long at one DAA score, its number is the leg's fee, and the two numbers must sum to nothing or more,
so that **neither side ever pays more than its own number**, whichever order rests. A fee of nothing writes the leg of
111 bytes and no flag; any other, the leg of 129 bytes and the flag; a fee that rounds to no sompi is refused; the take
is held to the same position output, so it cannot show a fee the match did not write. The sign is the same everywhere
(the matches, the take's thirty days, the fee row's answer, the tool's `taker_pays`). At the extremes the tool can reach
(500 bp a day at a tenth of `PRICE_CAP`, the largest leg a fee allows) both matches and the take run and every sum stays
within 64 bits (Checked 4). The book's filter, `buy`'s and `sell`'s crossing orders at the level's price and fee, the
firm end with a fee, libraries and orders written before and market files naming fee books are as the page says.

The findings are about who gets the band between two numbers, and about what nobody takes: a match in parts hands the
band to the long, and to whoever refreshes a resting order (the design's own decision 1, but wider and cheaper than the
page says, and done by the tool's own `order match`); and the exposure rule's taker judges a reserve's order by its price
alone, so a reserve's order that pays a fee at the market's price is a gift no loop takes and no `buy` reaches.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR20-1 | medium | engine, tool | Every match that leaves a part of both orders writes both rests in one transaction: they land at one DAA score and the long rests. A match split in two (one unit, then the rest) writes the crossing long's number on all but the first unit, and the tool's own `order match` takes the long's limit there; a resting long's owner who fills a unit of it from a key of its own makes the crossing short rest, its number written. Nobody needs anything beyond a match or two: "nobody picks the fee" (0.2, 11.1) and the tool's "CROSSING an older order, you pay its number" do not hold for any order with a part left. Ten units, a short resting at 10 asking 1 bp, a long crossing at 10.10 paying at most 3: split, the long pays 0.9 KAS more at entry and 0.018 KAS a day more (3 bp, not 1); a resting 0 against a crossing bound of 500 bp, 4.5 KAS a day on 91 KAS |
| IR20-2 | medium | command line | The exposure rule's taker (job take) judges a reserve's order by its price alone (`off_market`). An order behind a reserve at the market's price that pays 500 bp a day is neither taken nor said by the loop of a side facing that reserve, where the same order 10 % off the price is taken; `buy` and `sell` take no reserve's order (IR20-6). So the owner's friend takes it after its 600 DAA, and the reserve pays it 5 % of the leg's notional a day out of coins its owner could not withdraw (the keep), which back the other counterparties' gains beyond their floors. The page's "a reserve cannot be drained through a fee any more than through a price" (11.5) holds on chain, not in the tool |
| IR20-3 | low | engine | SW-4, wider: the sender still picks the price within both limits, and the unit's fee is of that price, so at 500 bp a day the fee's part of what the sender moves equals the price's part after 20 days (ten units, limits 10 and 10.10: 1 KAS at entry and 0.05 KAS a day, ten times the 0.005 at 50 bp). With IR20-1 the sender picks the number too |
| IR20-4 | low | engine | A resting order that pays a hundredth of a basis point a day (0.0001 KAS a day on ten units at 10) makes every default `buy` or `sell` that takes it a fee position for good: on the 183 form no part (`cut_refusal`) and no merge but by both keys (`merge_refusal`), so its owner, the other key, holds a veto over the taker's merges |
| IR20-5 | low | model, engine | Section 14's proof ("a leg's fee a day `MARGIN_MAX / 1,600` at the most") ignores that a leg may be a scale less one above the size bound: at a price limit of `MARGIN_MAX` the bound is 0 and a leg of `scale - 1` units pays `MARGIN_MAX / 200` a day, eight times the proof's (1.78 times at a ninth). `KpfOrderMatch` writes it, at 50 bp a day as at 500 (pre-existing); two such legs' fees pass `i64::MAX` after 800 days unpaid. Only terms the tool refuses (a limit above `PRICE_CAP`) reach it; within `PRICE_CAP` the excess is 0.06 % |
| IR20-6 | low | command line | `book` ranks a reserve's order on the one book (the best ask here, 9.25); `buy --price 11` passes it over without a word and buys the next line at 10. The page (section 8, and its As built: "rank every crossing order of the market") says `buy` and `sell` take every crossing line |
| IR20-7 | low | reading | The tests: the tie is set by hand, never made by a match; no split, no refresh, no fee order judged by the take job, no reserve's order before `buy`; the take's stack pin (166) is of the paths run, a take reading three other rows asks 169; ob_9 asserts the 150 % and nothing of its consequence. This review adds them |

---

## IR20-1 (medium): a match in parts hands the band to the long, or to whoever refreshes the resting order

**Path.**

1. **Which order rests.** `KpfOrderMatch` takes the long's number unless the short's input landed strictly earlier
   (`KpfOrderMatch.sil` 224-229: `if (OpTxInputDaaScore(j2) < OpTxInputDaaScore(j1)) { k = 0 - fs; }`);
   `KpfOrderMatchBehind` the same (386-391); the model `fee_written` and `long_rests` (`bilateral.rs` 719-729).
2. **What rests.** A match writes what is left of each order as a new output of the same transaction
   (`KpfOrderMatch.sil` 361-365 and 380-384; `KpfOrderMatchBehind.sil` 550-555 and 571-576). Where both orders keep a part,
   both rests land at the match's DAA score: a tie, and the long rests from then on, whichever order rested before.
3. **The split.** The sender chooses `n` (any amount from each order's least fill; `order place`'s default least fill is
   the units whose share of the margin is 5 KAS, `bilateral_cmds.rs` 1048). Matching one unit first and the rest after
   writes the resting order's number on the unit and the long's on the rest. Anyone may send both matches: no signature.
4. **The refresh.** Where the long rests, its owner fills a unit of it from a key of its own (`lk != sk` is the only
   check, `KpfOrderMatch.sil` 178): what rests of the long lands after the crossing short, which then rests, its own
   number written. A third party may do the same with any order that crosses the long.
5. **The tool.** `order match` takes the resting order's limit as the price and, at one DAA score, the long's
   (`bilateral_cmds.rs` 1193, `fee_said` 1249-1256): the second match of a split, sent by the tool with no `--price`,
   writes the long's limit and the long's number by default. What `order place` says to every order,
   "CROSSING an older order, you pay its number, never more than yours" (`entrance.rs` 24-28), is not so once a part is
   left.

**Numbers** (m, `auditIR20_one_book.rs`, `ir20_1_a_split_match_writes_the_crossing_longs_number_and_limit` and
`ir20_1b_the_resting_longs_owner_refreshes_it_and_the_crossing_shorts_number_is_written`). Ten units each, no least
fill:

| Book | One match | Split, or refreshed | What moves to the resting side's owner |
|---|---|---|---|
| short rests at 10 asking 1 bp (-100); long crosses at 10.10 paying at most 3 (300) | 10 KAS a unit, 1 bp: 0.009 KAS a day on nine units | one unit at 10 and 1 bp; nine at 10.10 and 3 bp (the tie): 0.02727 KAS a day; the short's 1 bp on the nine refused | 0.9 KAS at entry, 0.01827 KAS a day (0.548 over thirty days) |
| long rests at 10 asking to be paid 1 bp (-100); short crosses paying at most 3 (300) | the short pays 1 bp | the long's owner fills one unit from its other key (a short of one unit, 1 bp); on the nine the short rests and pays its 3 bp; the long's 1 bp refused | 0.018 KAS a day, for one match and a position of one unit between its own two keys |
| a short asking 0, a long crossing with a bound of 500 bp (c) | no fee | 500 bp on the rest | 4.545 KAS a day on 90.9 KAS of notional, 136 KAS over thirty days |

No side pays more than its own number, so the loss is bounded by what the crossing order signed; but the page and the
tool tell it that a crossing order pays the resting order's number and limit, and at 500 bp the band between them is
up to 5 % of the notional a day.

**Not reached.** `buy` and `sell` place each crossing order at the level's price and exactly its number turned, its
least fill all of it (`bilateral_cmds.rs` 1527-1531), and the loop's take job its number turned: whichever rests, the
same number and price are written. Two orders placed by hand that cross, a participant's standing quotes, and `order match` of
two orders that both rested a part are reached.

**Proposed correction.** On chain, decision 1 (carry the first landing in the order's state; a match writes it into each
rest): it closes the split and the refresh together, since each rest keeps its own first landing and no tie is made by
a match. Until then, at the tool: `order match` refuses, unless `--force`, two orders that landed at one DAA score
where their numbers or limits differ (saying that the tie gives the long's), and, where the sender is neither side,
says the band; `order place` warns where the order crosses one on the folder's book in price and fee (REST 3.4 (ii)'s
`--marketable`), pointing to `buy` and `sell`; the one book's sentence says: "after a match of a part, both rests land
at one DAA score and the long rests: a long's number and limit may then be written; a resting order's owner may refresh
it".

## IR20-2 (medium): the exposure rule's taker does not judge a fee

**Path.**

1. **The rule on chain.** `KpfResTakeLeg` asks of a reserve's order that it stood 600 DAA, asks the other side the
   maintenance, and that the reserve's output and the copies stood quiet (`KpfResTakeLeg.sil` 199-209); it asks nothing
   of the order's fee number, which may be 50,000 (500 bp a day) paid by the reserve's side. The page relies on anyone
   taking it first (11.5; `docs/RESEARCH-RESERVE-EXPOSURE.md` 8.1: "a fee order rests too: open to anyone who can
   hedge").
2. **The taker.** The loop of a side facing a reserve takes that reserve's order where it is off the market: `off_market`
   compares the order's price with the feed's and nothing else (`bwatch_either.rs` 1673-1677, called at 1946). An order
   at the market's price is passed over before anything is said (the `None` arm). `plan_at` counts a day of a fee the
   taker pays as a cost (1709-1711) and never a fee it is paid as a gain; the job closes what it took at the next time of
   the grid, so it could not collect a fee anyway.
3. **The others.** `buy` and `sell` take no reserve's order (IR20-6). Only `order match` by hand reaches it.
4. **What the reserve pays.** The friend that takes the order marks the fee, and the reserve pays it from what it holds
   beyond its floors. Its owner's withdrawal keeps every unit at the market's limit (`KpfResWithdrawBilateral.sil`
   106-133); a fee paid by marks is held to the floors and the paying reserve's test, not to that keep.

**Numbers** (m, `auditIR20_cli.rs`, `ir20_2_the_take_job_leaves_a_fee_gift_at_the_markets_price`). A faces B's reserve R
(300 KAS; A long 10 at 10, R's side short), the market at 10, A's loop with its defaults:

| B's order behind R | A's loop |
|---|---|
| long 10 at 10, paying 500 bp a day | nothing: no crossing order, no word |
| long 10 at 11, paying 500 bp a day (10 % off) | "10.0 % off the market's 10 KAS": its crossing order short 10 at 11 placed |

Whoever takes the first is paid 5 KAS a day by R; A, long 10 at 10 already, would hold it with no price at risk. (c, e):
R's owner withdraws nothing (its keep is R's short at the market's limit: 10 million KAS at the default limit of a
million KAS a unit; 1,000 KAS at ten times an index of 10). After its friend takes the order R's floors are 160 KAS (A's
5, the new leg's 5 and its thirty days, 150), and the about 140 KAS above them go to the friend at 5 KAS a day, about 28
days, less where the paying reserve's test holds some back. A's gain beyond its 5 KAS floor is then paid only as a share
once R is called. In general (c), a reserve whose free coins are F can pay a friend half of them through a fee of 500 bp
in about 31 days with thirty days held, and in about 4 days with three (decision 5).

**Before one book.** The take job judged by price alone before too, but an order's fee was a book's `k` (the market
file's, 1 bp) and at most 50 bp on chain; now any order says up to 500 bp and every number stands on the one book.

**Proposed correction.** At the tool, now: the take job judges a reserve's order whose side pays a fee by the fee as well
as the price (the fee over the days the reserve holds, at the market's price, against the same band), and says, every
round, each order behind a reserve it faces that pays its taker more than `--margin-bps` a day, with `order match` to
take it; `buy` and `sell` list such an order (IR20-6). For the founder to weigh: (a) the take job takes such an order and
holds the position (its own leg is the hedge where the directions oppose), settling the fee as the settle job does; or
(b) on chain, the take holds a reserve's own order's fee to what the reserve then holds free over thirty days (it is
already: the gate asks the thirty days beyond the floors), and keep thirty days held (decision 5), which bounds the rate
at about a thirtieth of the free coins a day.

## IR20-3 (low): SW-4 widened by the fee

`KpfOrderMatch` and `KpfOrderMatchBehind` take any price within both limits (`KpfOrderMatch.sil` 231-236,
`KpfOrderMatchBehind.sil` 401-407), and the unit's fee is the price times the number (339-341, 526-528).

**Numbers** (m, `ir20_3_the_sender_picks_the_price_and_the_fee_follows_it`): a short resting at 10 asking 500 bp a day,
a long crossing at 10.10 paying at most 500, ten units. Both prices are taken: the unit's fee 0.5 and 0.505 KAS a day.
The short's owner sending at 10.10 moves 1 KAS at entry and 0.05 KAS a day of fee (1.5 KAS over thirty days); at 50 bp
the fee's part was 0.005 KAS a day. Where the long pays (`k` above zero) the price and the fee move together for the
sender; where the short pays they move apart. With IR20-1, the sender also picks which number is written.

**What the one book changes.** More pairs cross (every number on one book, every order facing either side by default,
prices inverted between fee levels accepted), and the fee scales the price's band by the days the position stands: at
500 bp the fee's band equals the price's after 20 days (c). `buy` and `sell` are not reached (a band of nothing).

**Proposed correction.** Decision 2, with decision 1 (below).

## IR20-4 (low): a default taker made a fee position for a hundredth of a basis point

A default `buy` or `sell` takes "the lines of no fee and the lines that pay the user" (section 7; `bilateral_cmds.rs`
`takes`, `mine <= bound` with the bound 0). A line that pays any number above nothing makes the position a fee position:
the leg of 129 bytes and the flag for good.

**Numbers** (m, `ir20_4_a_default_order_made_a_fee_position_for_a_hundredth_of_a_basis_point`): a short resting at 10
with the number 1 (it pays 0.01 bp), a default long crossing: the leg's fee -1,000 sompi a unit a day, 0.0001 KAS a day
on ten units. On the 183 form the position has no part (`cut_refusal`: "a part cuts the one leg of a position of one
leg with no holding fee") and `KpfBiMerge` refuses it ("a position under the count's flag of a holding fee is not
merged by KpfBiMerge"): its merges ask both keys, so the resting side, the other key, holds a veto over the taker's
merges, for a hundredth of a basis point.

**Proposed correction.** At the tool: `buy` and `sell` with no `--fee-bps` take only lines of no fee and say the lines
that pay with the flag that takes them (`--fee-bps 0` takes them too, as now). The chain is unchanged: a default order
placed by hand still may be crossed into one (section 7's one number).

## IR20-5 (low): section 14's proof is short at limits above a ninth of `MARGIN_MAX`

Section 14 bounds a leg's fee a day by `MARGIN_MAX / 1,600` from the size bound `n / scale <= (MARGIN_MAX / limit -
1) / 8` and the unit's fee `<= limit / 200`; the model says the same (`bilateral.rs`, `FEE_PM`'s comment). But `n /
scale <= B` lets `n` reach `(B + 1) scale - 1`, so the fee a day reaches `(B + 1) limit / 200`. At a limit of
`MARGIN_MAX`, `B` is 0.

**Numbers** (m, `ir20_5_the_fee_proof_is_short_at_limits_above_a_ninth_of_margin_max`; c):

| Limit | Size bound B | Fee a day of the largest leg, in `MARGIN_MAX / 1,600` |
|---|---|---|
| `MARGIN_MAX` | 0 | 8.000 |
| `MARGIN_MAX / 2` | 0 | 4.000 |
| `MARGIN_MAX / 4` | 0 | 2.000 |
| `MARGIN_MAX / 9` | 1 | 1.778 |
| `MARGIN_MAX / 100` | 12 | 1.040 |
| `PRICE_CAP` (`MARGIN_MAX / 11,529`) | 1,441 | 1.001 |

`fee_leg_ok` takes such a leg, and `KpfOrderMatch` writes it at a limit of `MARGIN_MAX` at 50 bp a day (so before the
raise too). One leg's thousand days are 5 `MARGIN_MAX` (5.76 x 10^18), within `i64::MAX`; two such legs, which a marked
position of two such markets may hold, pass `i64::MAX` after 800 days unpaid (600 with the notional beside them), the
fee row's sum (`KpfBiAnswerRowHoldingFee.sil` 271-274) failing there. The tool refuses such terms (`cross.rs` 85: a
limit above `PRICE_CAP` is out of range), where the excess is at most 0.06 %; the scripts take any limit to
`MARGIN_MAX`.

**Proposed correction.** Correct the proof's line: "`(B + 1) limit / 200`, which is `MARGIN_MAX / 1,600` within 0.06 %
at limits up to `PRICE_CAP`, the most the tool writes; above a ninth of `MARGIN_MAX` up to eight times that, and the
1,000 days of two legs overflow". At the next rebuild of the matches, hold `n / scale < B` (or the limit to
`PRICE_CAP`) where `k` is not 0, one `require` each.

## IR20-6 (low): `buy` and `sell` pass over a reserve's order without a word

`trade_cmd` reads each order through `side_order` (`bilateral_cmds.rs` 1381), which returns an order of tag 32 only where
it names no reserve (588-594): a reserve's order is neither taken nor said as passed over. `book` lists it
(`either_cmds.rs` 1668-1695).

**Numbers** (m, `auditIR20_cli.rs`, `ir20_6_buy_passes_over_a_reserves_order_unsaid`): B's reserve rests a short 4 at
9.25, C's short in the position 4 at 10. `book`'s best ask is the reserve's at 9.25; `buy --units 4 --price 11` buys C's
4 at 10, and nothing it says names 9.25.

**Proposed correction.** Say it: each reserve's order that crosses, "passed over: an order behind a reserve, taken from
DAA X (its rest) by `order match` with its reserve's take", in `buy`'s lines and in section 8 of the page. Taking it
(an order placed now and matched at the rest's end, as the loop does) is a later step.

## IR20-7 (low): what the tests do not show

- `ob_4` sets the two landings by hand; no test makes the tie by a match, splits a match, or refreshes a resting order
  (IR20-1).
- No test of the take job with an order that pays a fee at the market's price (IR20-2), or of `buy` with a reserve's
  order on the book (IR20-6).
- `ob_8`'s stack pins are of the paths it ran: a take into a reserve with three other rows, a fee it pays, asks 169
  where the pin is 166 (m, `ir20_checked_stacks_on_deeper_paths`); "the take 174 to 166" is 174 to 169 at the least.
- `ob_9` asserts the 150 % of the notional held and nothing of what it does to a reserve's capacity or to a drain
  (IR20-2, decision 5).
- Section 14's overflow claim is computed, not run at its extremes; run here (Checked 4, IR20-5).

**Proposed correction.** Keep this review's tests beside the page's.

---

## Checked, no finding

1. **No side pays beyond its number.** Both matches require `fee_long + fee_short >= 0` before choosing who rests
   (`KpfOrderMatch.sil` 227, `KpfOrderMatchBehind.sil` 389): where the long rests the short pays `fee_long <= -fee_short`
   of it; the other way the same. Landings move only the band between the two numbers (IR20-1). The sender cannot write
   any other number (`ob_3`) nor move a landing: both are the inputs' `OpTxInputDaaScore`.
2. **A zero fee writes a position of no fee, and only it.** The flag and the 129-byte leg are both under `k != 0`
   (`KpfOrderMatch.sil` 331-345, `KpfOrderMatchBehind.sil` 518-532); a fee that rounds to no sompi is refused (`fee > 0`),
   never written as no fee (`ob_6`); the take builds its leg from the same `fee` and `from` and is held to the same
   position output (`KpfResTakeLeg.sil` 219-224), so a fee position cannot be shown as fee-free to the take nor the
   reverse (`ob_7`).
3. **Sign.** The long pays where the leg's fee is above zero in the matches (`k` the long's number or the short's
   turned), the take's thirty days where `(s == 1) == (fee > 0)` (`KpfResTakeLeg.sil` 260), the fee row's answer (A pays
   where it is long and the fee above zero, `KpfBiAnswerRowHoldingFee.sil` 272), and the tool (`taker_pays` the number
   turned, `fee_k_of`, `fee_words`). The book's filter and `buy`'s crossing number use the same turn.
4. **Overflow at 50,000.** The split product at `x = MARGIN_MAX` is `MARGIN_MAX / 20` (5.76 x 10^16) and its second part
   4.2 x 10^10 before the division, below 2^36 (c): the page's numbers hold. Each match holds the unit's fee to the limit
   over 200 (`KpfOrderMatch.sil` 341, `KpfOrderMatchBehind.sil` 528). At the tool's extremes (m,
   `ir20_checked_the_fee_at_its_extremes_through_both_matches_and_the_take`): the reference market's limit, a scale of
   10^6 so that an order's 2 x 10^9 units reach the size bound (1,441), 500 bp at a tenth of the limit (the unit's fee
   the limit over 200), a notional of 144,199,999.9 KAS: both matches and the take run; thirty days held 216,299,999.85
   KAS (0.0188 `MARGIN_MAX`, 150 % of the notional), the basis and the floors as the model's. Within `PRICE_CAP` every
   later sum is what it was at 50 bp (IR20-5 is only beyond it).
5. **The thirty days at 500 bp.** The take adds `wof(n, |fee|, scale) x 30` to the basis and the floor where the side it
   backs pays (`KpfResTakeLeg.sil` 259-265, 325), and the gate asks it beside the rows (315): 150 % of the notional at
   500 bp, 15 % at 50 (`ob_9`, Checked 4). A reserve with free coins F backs a side paying 500 bp on at most about
   0.63 F of notional (the gate's 8.6 % and the 150 %), against about 4.2 F with three days (c). The fee row's answer
   counts the same days the same way (`day x ticks / 1,000` rounded up; thirty days are `30 day` exactly).
6. **The exposure rule with a fee.** The firm end opens the order with its ten numbers (`f` of 90 bytes,
   `KpfOrderMatchBehind.sil` 219-226, 268-308) and `ob_8` runs it with a fee; `KpfOrderCancel.cancel` refuses an order
   that names a reserve (125); its `refund` takes one only after ninety idle days (151-158), as before. A reserve's order
   that crosses an older order pays that order's number, within its own, at a price within its limit (`KpfResTakeLeg.sil`
   184-189); a side in the position facing a side behind must face either (`KpfOrderMatchBehind.sil` 367-368).
7. **The race copies (decision 3).** Both matches and the take ask their copies stood 20 DAA (`KpfOrderMatchBehind.sil`
   191, 586). A match of two sides behind takes two different copies of the take (489): with the genesis's two, it holds
   every match behind of every market of the library for 20 DAA. `KpfLibCopy` cannot reset a copy for a jam: it writes at
   least one more copy, holding as much as the one copied (`KpfLibCopy.sil` 54, 86-88), so a jam is by real matches and
   is undone by `library copy`. One book halves what such a jam spends against two books apart (four copies to spend
   where there were eight).
8. **Libraries, orders and market files written before.** A library of other bytes is refused by
   `bilateral_lib_check` and operated by the tool of its bytes (IR17-2's rule); the pins of "the list written before"
   are today's bytes under its names (as IR19 Checked 11). Orders of nine numbers or tag 26: their files refused with a
   sentence, cancelled with the tool of their build. `fee_book_bps` is read no more and said (`fee_books_note`); a
   market's id never hashed it.
9. **The book's filter.** `taker_fee` is the order's number turned, of an offered side the fee of its entry; at the
   default 0 a line that pays its taker shows, below zero only the lines that pay at least that much; `CROSSED, FEES
   APART` is said whatever the filter (`entrance.rs` 236-245, 275; `one_book_cli`).
10. **`buy` and `sell` at a level.** The crossing order's number is the level's turned and its limit the level's price,
    its least fill all of it (`bilateral_cmds.rs` 1527-1531): whichever order rests, the same number and price are
    written. A crossing order with a fee number gets the crossing order's expiry, not the day's.
11. **The Indexer.** A match is rebuilt by matching its outputs at the two landings read or searched; a wrong guess
    rebuilds nothing. The trade line's `fee` is the unit's fee written.
12. **Stacks and bytes.** The five scripts' sizes are the pins (`ob_8`). The deepest stacks over the paths run here
    (m): `KpfResTakeLeg` 169 (three other rows read, a fee the reserve pays, both orders resting a part),
    `KpfOrderMatchBehind` 115 (both behind, both resting a part, the short's reserve paying), `KpfOrderPlace` 74; 61 left
    of the budget of 230 at the deepest.
13. **Principles.** One form of order in every cell, one signed number on it, one rule for who pays; nobody is paid for
    a role.

## The founder's decisions (As built, "For the founder", and section 13)

1. **Carry the first landing in what rests of an order.** Agree, and not as moot as the page says: a tie of two rests is
   made by every match of a part, so the long rests after any split, and a resting order's owner can refresh it with a
   key of its own (IR20-1); the tool's own `order match` writes the long's limit and number there by default. Carrying
   the first landing in both rests closes both. Build it at the next rebuild of the order scripts, with 2; the tool's
   corrections of IR20-1 now.
2. **The price at the resting order's limit on chain.** Agree, with 1, and only with 1: alone, a split still chooses
   which order rests, and so its price. What a sender moves today (IR20-3): the price's band once, and at 500 bp a day
   the same band again every 20 days through the fee; with 1 and 2 the sender picks only the units.
3. **Two race copies.** Agree: keep two at the genesis and measure on testnet-10. Note that a match of two sides behind
   takes both copies of the take, holding every match behind of the library for 20 DAA, which two books apart did not
   (Checked 7); `library copy` is the answer.
4. **`book --fee-bps`.** Agree; checked (Checked 9).
5. **The thirty days held at 500 bp; the lesser of thirty days and 15 % of the notional.** Not yet. For the side paid it
   is sound only where its settle job marks well inside the shorter hold (it marks at a fee clock of 25 days now; three
   days held at 500 bp asks a mark about every two days, each spending that side's own time, review IR19-2). And the
   thirty days do a second thing the page does not say: they bound how fast a reserve's free coins, which its owner may
   not withdraw, can be paid out through a fee its owner set: half of them in about 31 days with thirty days held, in
   about 4 days with three (c, IR20-2). Take the shorter hold only once the take job judges a fee (IR20-2).
6. **Section 13, 2: a default order may be paid.** Agree on chain (one number cannot say "no fee at all"); at the tool,
   `buy` and `sell` with no `--fee-bps` should take only lines of no fee (IR20-4).

## Usability, said plainly

- If you place an order by hand that crosses an older one, expect to pay your own number and your own limit on all but
  its first part (IR20-1). `buy` and `sell` place your crossing order at the level's price and fee, where this does not
  happen.
- If your loop faces a reserve, it does not take that reserve's orders that pay a fee at the market's price, though
  whoever takes one is paid by the reserve that backs your leg (IR20-2); look at `book` and take one by `order match`.
- `buy` and `sell` never take an order behind a reserve, even the best one `book` shows (IR20-6).
- A `buy` with no `--fee-bps` may enter a fee position where a line pays you even 0.01 bp: on the 183 form it has no part,
  and its merges need the other side's key (IR20-4).

## Tests added

- `crates/kpf-protocol/tests/auditIR20_one_book.rs` (7 tests at the engine and in the model; the world of
  `auditOB_one_book.rs` copied):
  - `ir20_1_a_split_match_writes_the_crossing_longs_number_and_limit` (IR20-1, AS BUILT)
  - `ir20_1b_the_resting_longs_owner_refreshes_it_and_the_crossing_shorts_number_is_written` (IR20-1, AS BUILT)
  - `ir20_3_the_sender_picks_the_price_and_the_fee_follows_it` (IR20-3, AS BUILT)
  - `ir20_4_a_default_order_made_a_fee_position_for_a_hundredth_of_a_basis_point` (IR20-4, AS BUILT)
  - `ir20_5_the_fee_proof_is_short_at_limits_above_a_ninth_of_margin_max` (IR20-5, AS BUILT)
  - `ir20_checked_the_fee_at_its_extremes_through_both_matches_and_the_take` (Checked 4 and 5)
  - `ir20_checked_stacks_on_deeper_paths` (Checked 12, IR20-7)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR20_one_book`: 7 passed.
- `crates/kpf-cli/tests/auditIR20_cli.rs` (2 tests, from files, no node):
  - `ir20_2_the_take_job_leaves_a_fee_gift_at_the_markets_price` (IR20-2, AS BUILT)
  - `ir20_6_buy_passes_over_a_reserves_order_unsaid` (IR20-6, AS BUILT)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR20_cli`: 2 passed.
- Run again, unchanged: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditOB_one_book`: 9 passed;
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test one_book_cli`: 4 passed.
- A test that shows a defect passes by asserting the behaviour as built, and says "AS BUILT" where it does. A `[[test]]`
  entry added to each crate's `Cargo.toml`. No script, model, builder, tool code or existing test changed.
