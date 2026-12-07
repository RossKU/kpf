# Review IR9: the exposure rule as built (7 December 2026)

**Scope.** Commit `6346ded` (branch `review/2026-12-07`): the exposure rule in `KpfResTakeLeg`, `KpfResTakeLegFee` and
`KpfOrderPlaceBehind`, the model and builders (`either.rs`, `either_build.rs`), the tool (`either_cmds.rs`, the loop's
job `take` in `bwatch_either.rs`, `bwatch.rs`, `bsync.rs`), the tests `exposure.rs` and `exposure_cli.rs`, and
`docs/RESEARCH-RESERVE-EXPOSURE.md` (the design, the founder's word, "As built, the exposure rule"). Also read: the other
26 scripts of the family for paths into a reserve's side, the vendored compiler's `tx.daa`, and rusty-kaspa's lock time
and `OpTxInputDaaScore`. Nothing sent to a node. `docs/PRINCIPLES.md` holds over this page.

Marks: **(m)** measured by the test named; **(c)** computed here; **(e)** estimated. Ten DAA a second. Words as the
paper's: side A, side B; R a reserve and B its owner (a participant); C a participant acting with B; D a stranger; the
rest (600 DAA), the open time (600), the quiet (20); the gift `G`.

**What holds.** The lock time works as the paper says: no take is valid before the order's landing and 601 DAA, whoever
sends it, and a time-based lock time or final sequences do not help (Checked 1). Only the two takes add legs to a
reserve's rows (Checked 3). A part or a new price waits again. The findings below are about who gets to race, and when.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR9-1 | high | engine | The owner chooses when the race happens. Its cancel needs no lock time and weighs an eighth of a match; a counter margin 1 bp above the maintenance shuts out every standing order; so every rival must place a fresh crossing order, which the owner sees within the rest and cancels against. A lost race never costs the owner `G`: the deterrence of section 5.4 does not arise. `ir2_3`: C 71.6 (P1), 96.52 (P4); D, ready both times, nothing |
| IR9-2 | medium | CLI | The owner picks an order the facing loops pass over: a fee book of 1 bp a day (every market names it by default), a market the loop has no feed of, an order taken whole whose take and trade at the market both exceed the default budget. Each is said as an alarm; nothing is placed; C's match is built. P4 at the default budget is only traded at the market |
| IR9-3 | medium | engine | An order whose take passes only where the match brings coins into R (R's free coins one sompi short of the new leg's floor). The tool never builds such a match (`match_behind_adding` has no caller in the CLI); C adds one sompi and takes the gift: C 96.52, A 5.08 of 30 |
| IR9-4 | medium | CLI | The loop's crossing order stands once the reserve's order is no longer off the market. The market moves through the limit; the loop neither matches nor cancels; B's rested order is matched with it at the old limit: A short 10 at 20 at 25, a loss of 50 KAS where its margin is 10 |
| IR9-5 | medium | CLI | The take job judges against the feed's newest reading of any age. A reading 30,100 DAA (50 minutes) old is taken as the market, and a crossing order is placed on it |
| IR9-6 | low | reading | The loop's numbers: it waits 100 DAA after a sent match where others wait the 20 of the quiet; its budget is per order with no total, drawn from the coins its dispute bonds use; a trade at the market leaves the participant in a position it did not ask for; a taken position stays open until closed by hand |

---

## IR9-1 (high): the owner chooses when the race happens

**Path.** The rule assumes that once B's order is shown, a rival can take the gift, so that a lost race costs B `G`
(paper 5.4: "What deters is a rival that takes the prize: then a lost race costs B `G`"; line 270). Three facts break it.

1. **A cancel waits for nothing.** `KpfOrderCancelBehind.cancel` (`KpfOrderCancelBehind.sil:109`) has no lock time and
   no time test. It is valid at every moment of the rest, and it lands before any take can (a take is valid from the
   order's landing and 600). It spends only the order. (m: `cb.tx.lock_time == 0`.)
2. **A rival must show its hand first.** A match spends two orders of tag 32. A block's transactions are checked
   against the outputs accepted before that block, not against each other (rusty-kaspa `calculate_utxo_state`), so a
   rival's crossing order lands at least a block before its match: it is on chain before the rest ends. The tool's loop
   places it at its first round after it sees B's order (`bwatch_either.rs:1469-1480`; `exposure_cli.rs`: placed at
   31,100 for a lock time of 31,600), up to a minute early.
3. **The standing book cannot take it.** An order of a side in the position accepts, unless it says more, a counter
   margin of the maintenance (`--margin-cap-bps` defaults to 0, `either_cmds.rs:497`; the script reads 0 as the
   maintenance, `KpfOrderMatchBehind.sil:303-308`). B's order asks 501 bp, one more than the maintenance and well
   within the cap of 1,000. Every order placed before B's order is then refused by the match. Only an order placed
   after B's, with a margin cap of 501 or more, can take it: exactly the order of point 2.

So B places its order, watches the chain for a fresh crossing order at its limit, and cancels if one lands. It loses the
fees of a placement and a cancel, never `G`. When no crossing order shows (the loops down, out of coins, or passing the
order over, IR9-2), C's match, placed long before, is the only one at the rest's end. A rival that places its order in
the last second still races B's cancel and C's match together, two against one; and a cancel is about an eighth of a
match's priority mass, so where it comes to a replacement by fee per gram, B outbids a match at an eighth of its cost.

**Numbers** (m, `auditIR9_exposure.rs`). `ir2_3`'s book (R 100 KAS; A long 10 at 10; B short behind R).

| | B's order | D's crossing order | B's cancel | D's match | Then | C | A | D |
|---|---|---|---|---|---|---|---|---|
| P1 | long 10 at 20, landed 7,000 | landed 7,300 | lands 7,599 | 7,600: a double spend | B places again at 8,000; C's match lands at 8,600 | 71.6 | 30 | 0 |
| P4 | long 1 at 1,900 | the same | the same | the same | the same | 96.52 | 5.08 | 0 |

Priority mass (m): B's cancel 13,400 (2,376 to 2,377 bytes); D's match 107,102 to 110,245 (10,208 to 10,210 bytes);
8.0 to 8.2 times. The standing book (m): D's sell placed at 6,000 takes B's order where B asks the maintenance; where
B asks 501 bp the builder refuses it and `KpfOrderMatchBehind` refuses it at the margin cap; D's fresh order with a cap
of 501 takes it.

**What it changes.** The drain of `ir2_3` no longer needs C to win a race. It needs one moment with no visible rival.
The thresholds of section 5.4 (P1 0.989, P4 0.734) assume a lost race; with the cancel, a try that a rival is ready
for costs about two placements' fees. The paper's own tables say so in passing ("B sees both kinds of orders placed and
may cancel: then nothing is given, which is the aim", line 215; "that costs it fees and harms nobody", line 117), but
miss that this makes every try free. Section 5.3's "C sends first because it planned it: none after the rest" (line
241) is wrong: C's crossing order may stand for an hour, and no rival's may stand unseen.

**Proposed correction.**

1. A cancel of an order that names a reserve is valid only from its landing and the rest and the open time: `cancel`
   reads the order's landing and the lock time, as the take does, where `sid` is not nothing (a refund comes no sooner:
   an expiry is at least that). The shown price is then firm while anyone may take it. About +40 bytes (e). Cost to an
   honest owner: a quote cannot be pulled for two minutes; it is a free option to every taker for its open minute
   (about 13 bp a minute at 5 % a day, the paper's figure): the owner quotes wider.
2. With 1, the owner keeps two slower vetoes, to be said or closed: the jam (its own additions to R every 2 s; about 30
   for the open minute; it stops C too, and the order stays), and spending R so that it no longer passes the take's
   floor (a withdrawal where R holds more than its withdrawal keeps; e, not tested). IR9-3's correction (the taker brings
   the shortfall) turns the second into a cost to the taker, not a veto.
3. The tool's default margin cap of an order of a side in the position becomes the cap a reserve's order may ask (twice
   the floor's rate), so that the standing book can take any reserve's order. Tool only.
4. Without 1: the loop places its crossing order as late as it can still land before the rest's end (about 20 DAA
   before), not at its first round. That narrows the window to react from a minute to two seconds; it does not close it.
5. The paper's 5.3 and 5.4, and the as-built line "a rival taker wins the gift", say that this holds only for a firm
   order.

**As corrected** (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR9"): an order that names a
reserve is firm. `KpfOrderCancelBehind` cancels it no sooner than 1,200 DAA after it landed, its reserve shown, written
again as it was, and 40 DAA unspent, so a jam stops every take and the cancel alike and ends with 20 DAA in which every
take may land first; anyone refunds it only once it is ninety days idle (1,418 to 1,772 bytes). A reserve's order asks
the maintenance of counter margin and no more (`KpfResTakeLeg`, `KpfResTakeLegFee`, 3,603 to 3,612 and 3,756 to 3,765),
so the standing book takes it. Measured: B's cancel refused at 7,599 and 8,199; D's match lands at 7,600: D 71.6 (P4
96.52), A 30 (5.08), C nothing.

## IR9-2 (medium): orders the facing loop passes over

**Path.** The founder's word makes every loop a taker "from the first day". The owner chooses the order, and four kinds
are not taken by a loop with its defaults (`executor run --keys`, job `take`, budget 100 KAS). Each is said as an alarm
in the loop's output; nothing is placed; C's match of each is built at the rest's end.

| Order behind R | The loop | Where | C's match |
|---|---|---|---|
| long 10 at 20 in the fee book of 1 bp a day, which every market names by default (`market_books`, `bilateral_cmds.rs:347-354`) | "an order of a fee book, which the loop does not take" | `bwatch_either.rs:1365-1368` | built (`KpfOrderMatchBehindFee`, `KpfResTakeLegFee`) |
| long 10 at 20 on a second market of the same committee and terms (R's id binds no market, the paper's gap) | "not judged: the feed of its market has no reading" | `bwatch_either.rs:1350-1353` | built; R takes it in a new row |
| long 12 at 200 on a book at 100, whole only, asking the cap of counter margin | "not taken: a take, or a trade at the market, asks more than --take-budget 100 KAS" | `bwatch_either.rs:1455-1466` | built |
| P4: long 1 at 1,900 on a book at 10 | its crossing order at 10, the market: a trade there, not a take | `bwatch_either.rs:1462` | (a trade at the market is a visible order: IR9-1) |

**Numbers** (c, the terms of the test: maintenance 5 %, bond rate 1,000 bp, so a close's bond counted twice is 20 % of
the gain). The take of 12 at 200 asks 240 KAS of counter margin and 240 of bond; its trade at 100 asks 120. P4's take
asks 95 and 378 (473); its trade 0.50. With the default budget the loop takes a whole order only where its gift is at
most about 333 KAS at twice the market's price (`0.3 G <= 100`), 250 where the order asks the cap. An order holds at
most 2,000,000,000 base units (20 units at a scale of 10^8), so the whole-only case needs a market above about 50 KAS a
unit; at 10 KAS a unit a trade at the market always fits 100 KAS.

**Proposed correction.**

1. The loop takes a fee book's order as it takes another (the builders and both fee scripts exist; at the rest's end
   the fee's clock rule of review T40-3 is met).
2. The paper's fix for the market: a reserve takes legs only on markets its opening names (its id or its ledger). Until
   then, a loop facing a reserve learns that reserve's markets from its orders' terms and asks a feed for each, and
   says, at its start, which it cannot judge.
3. The paper's "taking in parts" (section 6), now: an order that names a reserve has a min fill of at most a tenth of
   what is left and holds two positions' leasts, so that a loop takes a part within its budget. And the default budget
   is said in words beside the gift it covers.

**As corrected** (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR9"): the loop takes a fee
book's order by the fee twins; names, every round, each market of a reserve it faces that it holds no feed of, and
places nothing at a price it cannot read; weighs 64 prices from the reserve's limit toward the market and the units each
allows within the budget, so a whole-only order is taken short of its limit (12 at 112.5 for 97.5 KAS) and P4 is taken
at 305.3125 for 74.3 KAS. A trade at the market is of the whole order only.

## IR9-3 (medium): an order only a match that brings coins takes

**Path.** A take counts coins the transaction brings into R (rebuild D: a hedge brings coins for its own floor,
`KpfResTakeLeg.sil:248`), from whoever funds it. B sizes its order so that the new leg's floor is one sompi more than R
holds free. A match that brings nothing is refused at the floors (`KpfResTakeLeg.sil:295-296`). The tool builds only
matches that bring nothing: `match_behind_adding` (`either_build.rs:170`) has no caller in the CLI, and the loop and
`order match` call `match_behind`. C's match brings the sompi.

**Numbers** (m, `ir9_3_an_order_only_a_match_that_adds_coins_takes`). R holds 100 KAS, owes nothing, keeps A's floor
of 5: 95 free. B's order: long 1 unit at 1,900 KAS and 20 sompi; its floor 95 KAS and 1 sompi. The tool's match: the
builder refuses it ("the floors"); shown to the scripts with R's holding unchanged, the take refuses it. C's match brings
1 sompi and lands at 7,600. C closes at 10 and is paid 96.52; A closes at 13 and is paid 5.08 of 30. A trade at the
market still passes (the floor of a leg at 10 is 0.50), but it gives no gift and is seen (IR9-1).

**Proposed correction.** `order match` and the loop compute the least the take needs (`take_adding` with the least
`added` that passes) and bring it where the gain at the market covers it; the line told says so. No script change. The
taker's coins go into R up to the new leg's floor and come back with that floor at its close, paid at once, unless R is
called before.

**As corrected** (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR9"): the tool builds the
match that brings the shortfall, and the rule stands (rebuild D's hedge brings its own floor). `take_shortfall` gives
the least; `order match` refuses with the amount and brings it with `--add-max`; the loop brings it only where its gain
beyond it is above 0.1 KAS, else takes at a price whose floor the reserve holds. At the engine a stranger brings the
sompi and lands first: D about 96.5, C nothing.

## IR9-4 (medium): the loop's crossing order stands once the price is no longer off

**Path.** Each round the loop judges the reserve's order first and skips it where it is no longer off the market
(`let Some(gain) = off_market(...) else { continue };`, `bwatch_either.rs:1358`), before it looks at its own crossing
order (1376). It cancels its crossing order only when the aim is gone (1321-1333). The crossing order has no expiry and
no min fill (1469), and it takes a side behind. So when the market moves through the reserve's limit, the loop's order
stays on the book at the old limit, and B's own order, rested and still standing, is matched with it by anyone.

**Numbers** (m, `ir9_4_the_crossing_order_stands_when_the_market_moves_through_it`). B's order long 10 at 20 lands at
31,000; the feed reads 10; the loop places A's short 10 at 20 with 10 KAS of margin. The feed moves to 25. At 31,700
and at 32,000 the loop neither takes nor cancels, and says nothing of its order. `order match` of B's order and A's
crossing order at 32,000 is built: A short 10 at 20 with the market at 25, a loss of 50 KAS where its margin is 10.

B's strategy is a free option: an order just beyond the band (the tolerance and `--margin-bps`); cancel before the rest's
end where the market stands still (IR9-1); keep it where the market runs toward and through the limit. With several
orders, each crossing order is sized to the whole budget (IR9-6).

**Proposed correction.** Each round, where the aim is no longer off the market by the band, the loop cancels its
crossing order, as it does where the aim is gone; and it places its crossing order late (IR9-1, correction 4), so that
it stands seconds, not a minute.

**As corrected** (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR9"): the loop places its
crossing order 100 DAA before the rest's end, judges the order every round against a present reading, and cancels its
crossing order once the order is no longer off by the band. The firm time binds only an order that names a reserve; the
loop's names none, so it is cancelled at any moment. Measured: placed at 31,500, cancelled at 31,560 after the market
moved to 25.

## IR9-5 (medium): a reading of any age is the market

**Path.** The take job's price is `newest(w, market)` (`bwatch.rs:942-946`): the last line of the feed log on the grid,
among its last 200 lines, whatever its age. The statement path holds a reading to the max delay less 60 DAA (review
T31-3, `grid_tick_of`, `reserve_cmds.rs:2964-2970`). A feed that stopped an hour ago makes the loop sell to a reserve's
buy that is above the old price and below the present one.

**Numbers** (m, `ir9_5_a_stale_feed_reading_is_taken_as_the_market`). The feed's only reading is of DAA 1,000; the
round is at 31,100, 30,100 DAA (50 minutes) later. The loop says "100.0 % off the market's 10 KAS (your feed at DAA
1000)" and places its crossing order at 20. Where the market stands at 25, that is IR9-4's loss.

**Proposed correction.** Judge only against a reading no older than the max delay less 60 DAA (as `grid_tick_of`), and
judge again at the match against a reading of the rest's end; say the age of the reading in the line told.

**As corrected** (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR9"): the take job judges
only against a reading no older than 150 DAA (a grid interval and a half), at every round to the match, and says the age
it refuses: a reading 30,500 DAA old places nothing.

## IR9-6 (low): the loop's other numbers

- **The wait after a sent match.** The loop does not send a match again for 100 DAA after it sent one
  (`TAKE_WAIT`, `bwatch_either.rs:1222`, 1390). The quiet is 20. Where B's addition to R beats the loop's match in the
  race, everyone may take 2 s after it lands; the loop waits 10 s. Correction: resend at once where R's output changed,
  or wait no more than the quiet.
- **The budget has no total.** `--take-budget` is per order (`bwatch_either.rs:1290`, 1459); each crossing order draws
  its coins from the pool the loop's dispute bonds draw on (1474; 527). Ten orders of a reserve take up to 1,000 KAS of
  the participant's coins at the default. Correction: one budget for all crossing orders and takes not yet closed, and
  the bonds of `--bond-max` kept before any take.
- **A trade at the market is a position.** Where the budget covers no take, the loop trades the order at the market
  (1462): the participant then holds a position it did not ask for, at the counter margin the owner chose (from the
  maintenance), which nothing in the loop closes. B can repeat it. Correction: say it as a position entered, and close
  it, or make it a job the participant turns on.
- **A taken position stays open.** The loop closes a position by itself only where its reserve is called; the gain of a
  take is "brought in by your close" by hand. Correction: state the close at the next grid reading, or say plainly that
  the gain is at market risk until then.

**As corrected** (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR9"): the match is sent again
after 20 DAA (the quiet); one budget counts every standing crossing order and every position taken and not closed; the
take uses no coin the watched positions' disputes may ask (`--bond-max` and fees at the least); the position a take or a
trade at the market made is closed by the participant's own statement at the next time of the grid, or an alarm says its
gain is at the market's risk.

---

## Checked, no finding

1. **Lock time.** `require(tx.daa >= X)` compiles to `X OpDup 0 LOCK_TIME_THRESHOLD OpWithin OpVerify
   OpCheckLockTimeVerify` (the vendored compiler, `compile_require_tx_daa_statement`). rusty-kaspa's
   `check_tx_is_finalized` takes a transaction only where its lock time is below the block's DAA score, or where every
   input's sequence is the maximum; `OpCheckLockTimeVerify` refuses a lock time of the other kind (a time) and an input
   whose own sequence is the maximum. So no take lands before the order's landing and 601, whoever sends it; nobody's
   transaction is valid earlier than another's. The landing read is the accepting chain block's DAA score.
2. **A take chained in a mempool.** `OpTxInputDaaScore` pushes an input's DAA score as a signed number, and a mempool
   fills an output not yet accepted with `UNACCEPTED_DAA_SCORE` (the largest number): it reads -1. A mempool can so hold
   a take chained on an order that has not landed. A block reads the real landing and refuses it. Information only.
3. **Paths into a reserve's side.** Rows grow only in `KpfResTakeLeg` and `KpfResTakeLegFee` (`KpfResTakeLeg.sil:302`);
   the three payers take legs out. Both matches hold the take's address (`TAKE_SPK`, `KpfOrderMatchBehind.sil:144`).
   Merges show no reserve and move no price; a net takes pieces out at their entries by notes; a hand-over and an
   offer's take refuse a newcomer behind (`exposure.rs` test 9); a close by both asks a reserve nothing; only the owner
   adds to R (`KpfBackedDeposit`: side A signs). The 171 family enters a side behind by `KpfBackedOpenLeg`, a statement
   both sign, outside the rule (it retires); a side facing one of its reserves has no exposure rule.
4. **The take reads the right order.** `jo` is an object of R's id whose state is an order of R's owner naming R in the
   side's direction (`KpfResTakeLeg.sil:160-171`); the stray guard leaves only the two orders and the reserves (201;
   `KpfOrderMatchBehind.sil:220`); the two orders are of two keys (179). A part's rest and a re-placed order are new
   outputs with new landings: an order cancelled at 599 and placed again waits again from its new landing.
5. **Expiry.** The take holds `e >= landed + 1,200` (`KpfResTakeLeg.sil:189-190`). No script refuses a match after the
   expiry (a script cannot bound the present from above; the refund is the end, `KpfOrderCancelBehind.sil:127`), and
   `order match` does not refuse it. The loop keeps such an order in view until 600 after its lock time, which counts
   the reserve's quiet (`bwatch_either.rs:1448`), so the owner's jam through the open minute does not hide it from the
   loop. Any other tool must do the same: an order is live until refunded or spent.
6. **The quiet.** Nobody but the owner can jam R for long: others spend R only by applying a note to it, once a note, or
   by a take. The owner's jam stops its friend too (`exposure.rs` test 5).
7. **The terms in the clear.** A reserve's order that shows other bytes than its terms is taken by nobody (the take
   hashes the 201 or 210 bytes); a reserve's order with the hash alone is refused (`KpfOrderPlaceBehind.sil:150`).
8. **The reverse hole** is closed (`exposure.rs` test 3).
9. **Registries made before `6346ded`** keep the take without the rule; a reserve there is not held to it.
   Information only.

## Usability, said plainly

- Every trade of a side behind a reserve waits at least a minute after its order lands, and fills at its own limit.
  `buy`/`sell --reserve` rest; with `--submit --node` they wait up to two minutes. An order filled in parts waits a
  minute again after each part.
- A reserve takes at most one leg every 2 s, and every note anyone applies to it delays every take by 2 s. A reserve
  backing dozens of sides takes at most about 30 legs a minute.
- The owner's hedges wait a minute and are open to the first taker. Liquidations are not touched: a side behind is never
  liquidated (its reserve is called), and a facing side is liquidated by a statement, which takes nothing from an order.
- A participant facing a reserve has, by default, a loop that places crossing orders with its coins (100 KAS each, no
  total) and may enter positions at the market it did not choose (IR9-6).

## Tests added

- `crates/kpf-protocol/tests/auditIR9_exposure.rs` (3 tests, engine):
  - `ir9_1_the_owner_cancels_when_a_rival_shows_its_crossing_order` (IR9-1)
  - `ir9_1_a_counter_margin_above_the_maintenance_shuts_out_the_standing_book` (IR9-1)
  - `ir9_3_an_order_only_a_match_that_adds_coins_takes` (IR9-3)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR9_exposure`: 3 passed.
- `crates/kpf-cli/tests/auditIR9_exposure_cli.rs` (3 tests, command line, no node):
  - `ir9_2_orders_the_facing_loop_passes_over` (IR9-2)
  - `ir9_4_the_crossing_order_stands_when_the_market_moves_through_it` (IR9-4)
  - `ir9_5_a_stale_feed_reading_is_taken_as_the_market` (IR9-5)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR9_exposure_cli`: 3 passed.
- Each test passes when the path it shows works. `[[test]]` entries added to both crates' `Cargo.toml`. No script,
  model, builder, tool code or existing test changed; `exposure` (13) and `exposure_cli` (2) still pass.

**As corrected** (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR9"): the six tests are
turned to show the attacks refused or the loop's behaviour fixed, and five are added for the jam and the honest paths:
`auditIR9_exposure` of five tests, `auditIR9_exposure_cli` of six.
