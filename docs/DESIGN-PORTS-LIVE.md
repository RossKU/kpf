# Design: options, bids and parts on the live forms (8 December 2026)

Status: a design on paper by one protocol designer, at branch `par/ports` from `21b18dd`. Nothing compiled, run or sent
to a node; no script or source changed. `docs/PRINCIPLES.md` holds over this page. It answers the founder's decision of
7 December 2026 (three kinds of position; the 171-byte family's features ported to the live forms) for the three
features left after marks (`docs/DESIGN-MARK-LIVE.md`: step 1 built, step 2 being built elsewhere) and token legs
(`docs/DESIGN-TOKEN-LIVE.md`: designed, waiting for a testnet run): **options, bids and parts**. It takes the founder's
later decisions as bounds: closing and selling a position are one thing (`docs/DESIGN-EXIT-ONE.md`); the committee
writes a price only on a dispute; a side behind a reserve enters only through its own order that stood in the clear,
which anyone may take first (`docs/RESEARCH-RESERVE-EXPOSURE.md`).

Marks on numbers: **(c)** computed here with `node -e` from the reference terms of `docs/ECONOMICS-AS-BUILT.md`
(maintenance 500 bp, tolerance g 50 bp, liquidation fee 50 bp, bond rate 1,000 bp, grid and max delay 100 DAA, dispute
period 600 DAA, `P_PRICE` 1,800 DAA; ten DAA a second); **(m)** measured or read, with where; **(e)** estimated;
**(a)** assumed. Bytes are given twice: my reading, and the copied part plus four times the new part (MARK-LIVE 3.9's
rule; plan on the second). Stacks are given once, of the engine's 244 against the project's budget of 230: the last
builds' stacks landed at the "mine" column (MARK-LIVE, "As built, step 1"). Fees are at the relay floor, 100 sompi a
gram of a transaction's largest mass; a covenant output of v sompi weighs 4 x 10^12 / v grams of storage (two storage
units: EXIT-ONE, IR14-5), a plain output 10^12 / v.

Words: side A, side B; *the leaver* the side that goes out (whole or a part), *the stayer* the other side, *the
newcomer* whoever takes a side; of an option, *the holder* the side that holds it and *the writer* the side that wrote
it, K its strike, x its premium a unit, D its day; n a leg's units and u the units of a part; R a reserve behind a side.

## 0. The answer first

1. **Bids: no bid object on the live forms, and no script now.** What a 171 bid did is served: coins that wait to open
   a position are an order (`KpfOrderPlace`, `KpfOrderPlaceBehind`), matched by anyone and in parts (`KpfOrderMatch*`);
   a sale that waits is an offered side (`KpfOfferPlaceBilateral`, the exit's `--at`), taken at once by `buy`/`sell`;
   the way out at once is the side's own close (`position exit --now`). Not served: a resting order and a resting
   offered side that cross while both wait. The order's owner's loop takes the side (a job of the tool, `cross`). The
   five bid scripts are dropped for good. A script by which anyone matches the two (`KpfOfferMatchBilateral`,
   `KpfOfferMatchBehind`) is built only if testnet books show such pairs left standing (2,600 and 4,300 bytes mine;
   3,800 and 5,900 at four times; e).
2. **Parts: still needed, as an exit of a part; not as a sale of one.** After "close and sell are one", a part is a side
   leaving part of its leg, and the live forms close a side whole. **A part is the side's own withdrawal (183) or mark
   (249) that also cuts its leg by u units**: one rule, the built kind 2 with a cut, no new script, five scripts changed
   (+1,500 bytes mine, +6,000 at four times, e), no output more in the genesis. Its arithmetic is also what the goal's
   fifth row, a default handled in steps, will take. **A part sold to a newcomer** (`KpfOfferTakePart`, `KpfBidHitPart`,
   `KpfBidMatchPart`) **is dropped for good**: it splits the stayer's position by nobody's signature, and it would let a
   counterparty end the other side's exit ticket at will, every few seconds (the attack review IR12-6 closed).
3. **Options: still needed, and served by nothing but the arithmetic.** The shared row answer and model price an option
   leg (`KpfStmtAnswerRow.sil` 247-329; `crates/kpf-protocol/src/thin.rs` 1547-1625), but nothing writes one, no leg has
   a day, and the reserve of the 249 form holds futures alone. **O1, both margins in the position**: one option leg a
   position, of 120 bytes (the futures leg's 111 with the direction `code + 8 K` the shared row answer reads, **its entry
   the strike**, then its day); entered by a match of two orders of an option series at a premium a unit, paid into the
   writer's margin; ended only at its day's price, by either side or by anyone through a ticket timed at the day; the
   writer's liquidation the one end before it. **Three new scripts (8,200 bytes mine, 10,500 at four times, e); no built
   script changes.** **O2, a side behind a reserve**, needs a paper of its own; this page finds its counting rules (1.4).
4. **The worst each adds** (c). A lied part on the 249 form nets its liar toward a lied close and never past it
   (break-even 0.792 with no cut, 0.830 with one unit of ten left; a lied close 0.833); on the 183 form a lied
   withdrawal nets nothing without a cut and 4.69 KAS with one unit left, against a lied close's 10 (0.70 against 0.833).
   An option's holder brings little margin, so its statement's bond is small (break-even 0.973 against a writer's 15 KAS
   with 2 of its own) unless the match writes the writer's margin as the counter margin the holder keeps, which gives
   0.833 back with no margin locked. A written option behind a reserve counted at its strike floors an in-the-money call
   short (in 50,026 of 200,000 random written options a 5 % move passed the floor; none where a call counts at its
   strike and premium).
5. **The genesis** holds 490,874 of 500,000 grams at the fixtures' 11 KAS a copy (136 outputs; 13 KAS a copy by the
   tool's rule; m). Token legs alone take it to about 520,000 at 11 KAS; with options it is 149 outputs, 14 KAS a copy
   and 2,086 KAS locked (c). **What gives: the 171 family's 57 scripts leave the genesis** at the next rebuild that moves
   it anyway: 79 outputs, 8 KAS a copy, 632 KAS locked; with token legs and both steps of options, 92 outputs, 9 KAS,
   828 KAS (c).
6. **The order** (section 6): the drops and the genesis at the next rebuild; parts on the 183 form, then on the 249
   form on the marks' merged scripts; run W3; token legs as designed; options O1, then O2's paper; bid scripts only on
   evidence. Ten questions for the founder, each with a recommendation, are in section 8.

## 1. Options

### 1.1 What the 171 family did

| What | Where (file:line) |
|---|---|
| An option leg of a reserve-backed position: direction 3 (a call side A holds), 4 (a call A wrote), 5 (a put A holds), 6 (a put A wrote), the strike above the code (`code + 8 K`); its expiry, strike and premium a unit in the 32 bytes where a bilateral leg keeps its committee; its entry the market's price (N43) | `contracts/legacy/backed/KpfBackedOpenLegOption.sil` 1-20; `docs/ARCHITECTURE.md` 17.2; `docs/spec/forms.md` 259, 263 |
| Entered by a statement of kind 10 that both keys sign (the reserve's owner first, side A last), the reserve's row a leaf of a tree of 64 places shown by its path | `KpfBackedOpenLegOption.sil` 7-15; ARCHITECTURE 14.3, 17.8j |
| The premium as coins in the position from the entry to the leg's end; never equity of a reserve; a premium received never margin for other legs | ARCHITECTURE 17.3 |
| What a position is asked: two sums a group of legs of one underlying, a held option along one of its two lines, no credit within T of its day; a liquidation due by one price that shows it | ARCHITECTURE 17.4 (N47, N65 to N69, N80) |
| The day: no exercise before it by anybody (N53); the day's price written once into the reserve from the committee's note of that time (`KpfPriceWriteExpiry`), or a fallback that ends the leg at its entry; an ended leg closed by anyone with no statement | `KpfResWriteExpiry.sil` 1-35; `KpfBackedExpireLeg.sil` 1-20; ARCHITECTURE 17.5 |
| The reserve's rows in a tree of keys in order, a head leaf, an expiry's leaf; put in and taken out by the owner, taken out by anyone after the day or under a call | `KpfResPutRowOption.sil` 1-25; `KpfResRemoveRowOption.sil` 1-25; `crates/kpf-protocol/src/ledger.rs` |
| A leg's leaving applied to the reserve, called or not, of one leg or several; a note naming a leaf not in the tree voided; a withdrawal's or a call's trace answered over the option rows | `KpfResApplyLeftOption`, `...Called`, `KpfResApplyLeftManyOption`, `...Called`, `KpfResVoidLeftOption`, `KpfResAnswerRowOption` (each its header) |
| Builders and tests, behind the feature `legacy`; run at the engine only, never on a node | `thin_build.rs` 2648-2770, 3086-3103, 3342-3542, 4610; `auditT15_options`, `auditT17_dated_rows`, `auditT18_option_entry`, `auditT19_options_call_day`, `thin_option`, `research_options` |
| Sizes (m, `contracts/legacy/artifacts/backed/manifest.json`) | eleven scripts, 66,383 bytes; the two payers of several legs 12,780 and 13,487 |

What the reviews left said: an option under a reserve is good while the reserve is not called, and a call ends it at
what it is worth exercised (N48); an option is sold back by a split and a hand-over, not by a leg that cancels it (N61).

### 1.2 What the live forms cover

| Piece | Live | Served? |
|---|---|---|
| An option leg's row: its worth exercised to the gain, the writer asked its underlying's maintenance, the holder keeping that worth whole; an option leaving by its holder's side alone | `KpfStmtAnswerRow.sil` 247-329 (a leg of 111 bytes, `oc` 3 to 6, `strike = dir / 8`); `thin.rs` 1547-1625 (`OPTION_TAG`, `option_dir`, `leg_adds`); the ends read the sums (`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`; `bilateral.rs` 1313-1318) | yes, once a leg exists |
| An option leg written | `KpfOrderMatch` writes one futures leg, side A long (`docs/spec/forms.md` 147-149; `KpfOrderMatch.sil` 148-149: directions 1 and 2, or 11 and 12); the 249 matches the same | no |
| A day | no live leg has one; `KpfPriceWriteExpiry` is live but no command calls it, and the committee writes a price only on a dispute | no |
| A price answer's favour | `KpfBiAnswerPrice.sil` 243-257, `KpfBiAnswerPriceBehind.sil` 245-258: a higher price favours side A where the leg's direction is 1, side B otherwise | wrong for a call A holds |
| Options behind a reserve | the 249 reserve's four rows are futures rows; the payers and the mark's apply refuse a direction other than 1 or 2 (`KpfResApplyLeftBilateral.sil` 179-181; `KpfBiApplyWithdrawBehind.sil` 180-182); the ledger's 36..69 hold `Eu`, `Cr` and `N` where the 171 family kept the tree's root (`docs/spec/forms.md` 370) | no |
| An option side's exit before its day | the offered side takes any position whose fixed part it is shown (`KpfOfferTakeBilateral`): an option side is sold as a futures side is | yes, as its sale |

**Still needed.** An option is a product, not a way out: "close and sell are one" changes only how an option side
leaves before its day (by its sale). The goal names options in its first row and as its fifth item of work
(`docs/GOAL.md` 9, 71), and nothing on the live forms makes one.

### 1.3 What is left: O1, both margins in the position

**The rule.**

1. An option position is a position of 183 bytes with **one option leg**. Side A is the holder (the long order's
   owner), side B the writer; a call or a put. It is never merged or netted (below) and pays no holding fee.
2. **The leg is 120 bytes**: the 111 of a futures leg, its direction `3 + 8 K` (a call A holds) or `5 + 8 K` (a put A
   holds), as `thin::option_dir` and the shared row answer read it; **its entry the strike K**; then `i9(D)`, its day, a
   grid time. With the entry at K an option's gain is what it is worth exercised (`leg_adds`: the worth at the entry is
   nothing), so the match reads no price, and the 171 family's N43 (an entry as a free number) cannot happen.
3. **Entered by a match** of two orders of tag 26 (`KpfOrderPlace` unchanged: it hashes a template and does not read
   it) whose template is an option series: a futures template's 201 bytes and `i9(code) + i9(K) + i9(D)`, 228 bytes.
   `price` is the premium a unit; `margin` the holder's premium and a least, or the writer's margin. No futures match can
   be shown 201 bytes that hash to a series' template, so none takes such orders; `KpfOrderCancel` serves them as built.
4. **The premium** x, between the two limits as a match's price is, moves at the match from the holder's order into
   the writer's margin. The writer's margin is at least the counter margin the holder's order asked, in basis points of
   the strike's notional. **The match writes the writer's margin as the counter margin the holder keeps** (B's ask, at
   130), so that the holder's statements stake twice it at the bond rate, as a futures statement of that size does
   (1.5), with no margin of the holder's locked for the option's life.
5. **Ended only at its day's price.** A close (kind 4) whose `t0` is before D is a wrong row, whoever states it
   (European, as the 171 family's N53). At or after D every row of the leg is priced at D's price whatever `t0`, so a
   close stated at any time after the day pays the day's payoff. Before D the one end is a liquidation of the writer
   below its line; the holder is asked no maintenance and is never liquidated. A withdrawal (kind 2) is taken at any
   time: an option leg entered again at a price telescopes, as `leg_adds` takes off what it was worth at the last entry.
6. **Who ends it**: either side's own close, or anyone through a ticket whose time is D (`after = D`: EXIT-ONE 2.1,
   2.3), paid the ticket's fee out of the side's own share (EXIT-ONE, IR14-1). The tool places such a ticket for each
   side with the position, and no levels (a stop or a take-profit fires a close before the day).
7. **No match within a statement's life of its day**: D at least T after the match's landing, T twice a max delay and
   a dispute period (800 DAA at the reference terms), as the 171 family asked (ARCHITECTURE 17.5).

**Example** (c). P183-O: A holds a call of 10 units, K 10, x 0.5 a unit; A brings 5 KAS of premium and 0.2, B brings 10
and holds 15 after the match.

| The day's price | A's due | A's net | B's due | B's net |
|---|---|---|---|---|
| 9 | 0.20 | -5.00 | 15.00 | +5.00 |
| 10.5 | 5.20 | 0 | 10.00 | 0 |
| 11 | 10.20 | +5.00 | 5.00 | -5.00 |
| 11.5 and above | 15.20 | +10.00 | 0 | -10.00 |

B is below its line above 10.9524 (15 less 10 (p - 10) below 5 % of 10 p): A's loop liquidates it there before the day,
at 11 for 10.75 (the worth exercised and the fee of 0.55), B left 4.45. A gap past 11.5 at the day pays A the writer's
margin and no more, as a gap does on every position of the 183 form.

**The scripts.**

| Script (new) | From (m: manifest) | What it adds | Mine | Four times | Stack (e) |
|---|---|---|---|---|---|
| `KpfOrderMatchOption` | `KpfOrderMatch` 3,089 (stack 119) | the series' 228 bytes; the long order the holder, never marked; the premium into the writer's margin; the writer's margin at least the counter margin asked of the strike's notional; the leg of 120 bytes, entry K, D at least T after the landing; B's ask the writer's margin; the prices promised the sentinels | 3,550 | 4,900 | 130 |
| `KpfBiAnswerRowOption` | `KpfStmtAnswerRow` 2,694 | a leg of 120 bytes; the option branch as built; the second chain with the day; wrong where the kind is 4 and `t0 < D`, or the code is not 3 or 5 | 2,800 | 3,300 | 115 |
| `KpfBiAnswerPriceOption` | `KpfBiAnswerPrice` 1,703 (113) | a leg of 120 bytes; the favour by the code (a call A holds favours A as the price rises, a put A holds as it falls); the committee's price of D's grid time where `t0 >= D` | 1,850 | 2,300 | 118 |
| **O1** | | three new | **8,200** | **10,500** | |

**Why no built script changes** (TOKEN-LIVE 2.5's test, here):

- *Cannot open an option leg's chain* (typed 111 or 129 bytes, or slicing legs by 111): `KpfStmtAnswerRow` (151),
  `KpfBiAnswerRowHoldingFee` (156), `KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee`, `KpfBiMerge` (108, 157),
  `KpfBiNet` (132) and every script of the 249 form. **Why 120 bytes and not 129**: a leg of 129 bytes would be opened
  by the fee leg's row answer, which takes only directions 1 and 2 and would answer every honest option row WRONG.
- *Take it, reading the rows and not the leg*: `KpfBiState` (its statements and the exit's note), `KpfBiAnswerClose`,
  `KpfBiAnswerWithdraw`, `KpfStmtApply`, `KpfStmtDisputePoint`, `KpfStmtVoid`. Wanted: they settle an option by the sums
  the new row answer holds.
- *Take it, the fixed part unopened*: `KpfBiDeposit`, `KpfBiHandOver`, `KpfOfferTakeBilateral`, `KpfBiCloseBoth`.
  Wanted: an addition, a side sold, a close by both.
- **The day's rule is a row's**: a close before the day is a wrong row, which the other side's loop disputes and its own
  answers, as every rule of a statement's content is kept on these forms. The other way, a tag in the fixed part and
  twins of `KpfBiState`, `KpfBiAnswerClose` and `KpfBiAnswerWithdraw` that refuse it outright, costs about +9,600 bytes
  at four times and three names more (e; question 5).

**Model, tool, loop.**

- Model (`bilateral.rs`, `thin.rs`): the series (call or put, K, D; its 228 bytes and hash); the leg of 120 bytes and
  its chains; the match (the premium, the writer's margin, B's ask); a row at or after D at D's price; a close before D
  wrong; the favour by the code. Builders (`bilateral_build.rs`): the series' order, the match, the two answers.
- Tool: `order place --series S.json` (a series' file: the market, call or put, K, D) and `buy`/`sell --series` (the
  price is the premium a unit); `book --series`; `position exit` of an option side (`--at`, its sale, before the day;
  `--now` from the day; the ticket at D placed with the position; levels refused); `show` (the payoff at the day, the
  writer's line).
- The loop: a job `days` (its option positions closed at the first grid time at or after D, by its key or through its
  ticket); the watch disputes a close before the day and judges an option row's price at D's grid time by its feed of
  that time; a disputed price asks the members for D's time. The Indexer: series and option positions.

### 1.4 O2: a side behind a reserve (for its own paper)

What it takes beyond O1, and the counting rules found here (c):

1. **Rows.** An option row is a row of its own, one series a row, never netted with a futures row: a call written
   beside a long future of its market is no hedge below the strike (the 171 family netted the two only by its two sums
   a group, ARCHITECTURE 17.4, which a row of net units cannot carry). A reserve has four rows: one that writes two
   series keeps two markets of futures at the most; more takes the 171 tree (`ledger.rs`), which O2 does not take.
2. **The floor and the keep bend at the strike.** A written call counted as a short future entered at K keeps its worst
   case exactly (the withdrawal's keep: 10 calls at K 8 under a limit of 100 keep 920 KAS, their worst gross loss), but
   floors an in-the-money call short by K / p: over 200,000 random written options (strikes from half to one and a half
   times the price, premiums at least the worth exercised), a 5 % move of the underlying passed a floor of 5 % of n K
   in 50,026, the worst at half the move; counted at K + x for a call, in none. Counted at K + x, the keep falls short
   by the premium (897 against 920 KAS), which the reserve holds as coins. **So a written call's floor counts K + x and
   its keep K; a written put's both K; a held option neither** (it loses nothing beyond its premium, paid at entry).
   The payer must then know x: **a leg of O2 says its premium**, in a length of its own (not 129, a fee leg's).
3. **The move rule.** The payer's own-move rule takes a note's ask as a part of what its leg was entered at: in an
   option row of one series every unit moves alike, so the row's own test is exact; across rows it decides first come or
   shares, never a floor.
4. **The exposure rule.** A side behind's order is open to anyone first, which polices a premium only where a taker can
   tell it is off. Bounds that need no model (a call is worth at least its worth exercised and at most the price) leave a
   wide band: a one-day call at the money on a price of 10 at 80 % a year is worth about 0.17 KAS a unit (0.4 σ √T S);
   a holder's order behind its reserve paying 3 passes every such bound and gives about 2.8 a unit to whoever writes it
   first. The loop's taker then needs an option's value (a volatility it reads), or options behind a reserve wait for
   one.
5. **Scripts** (e): new `KpfOrderMatchBehindOption` (from `KpfOrderMatchBehind` 4,173, stack 129: 4,800 mine, 6,600
   at four times) and `KpfBiAnswerPriceBehindOption` (1,850; 2,300); changed `KpfResTakeLeg` (option rows and the floor of
   point 2: +400, +1,600; its stack 167 to about 180), `KpfResApplyLeftBilateral` (+400, +1,600) and
   `KpfResWithdrawBilateral` (the keep by the code: +200, +800). About 7,650 mine and 12,900 at four times; two names.
6. **Cells** a and b (one side behind) first; cell c with the marks' step 3.

### 1.5 Safety

- **A lied price** is answered as any: disputed, then the committee's note (`docs/RESEARCH-COMMITTEE-ONCHAIN.md`); from
  the day, the note of D's grid time. **The bond** of a statement of the 183 form is twice the lesser margin at the bond
  rate, and no less than twice the counter margin the other side asked of the stater (`docs/spec/forms.md` 220-224;
  `KpfBiState.sil` 291-300). A holder brings its premium and little margin, so without rule 4 its lie that takes the
  writer's 15 KAS stakes little (c; P183-O, q = 1, fees 0.011):

  | The counter margin the holder keeps | Its bond | Break-even |
  |---|---|---|
  | 0.2 KAS (the least) | 0.2 | 0.986 |
  | 2 | 0.4 | 0.973 |
  | 10 | 2 | 0.882 |
  | 15, the writer's margin (rule 4) | 3 | 0.833 (a futures position of 10 and 10: 0.833) |

  Rule 4 writes the 15 as the counter margin the holder keeps, not as margin it brings: the bond is posted in coins at
  the statement, and the holder's withdrawal floor is held at it (it withdraws nothing; a holder has nothing to
  withdraw but what its option is worth, which it keeps whole anyway). To check at build: every reader of the asks on
  this form (`KpfBiState`'s bond, `KpfBiAnswerWithdraw`'s floor, `bilateral.rs` `floor`).
- **The day.** No close lands before it (a wrong row), and none after it is at another price. Whoever gained has the
  reason to close, and the ticket at D lets anyone. **A dispute must find the members' signatures of D's grid time**: a
  close long after the day may not be answerable, and a loser that disputes every close then holds the position, each
  dispute lapsing with both bonds back. The tool closes at the first grid time after D and says so; how long members
  keep a grid time's signature is not known (section 9). The 171 family's fallback (after a long time the leg closes at
  its entry, that is worthless) pays whoever is out of the money for everyone's silence: not proposed for O1.
- **Races.** The day's close and the writer's liquidation at one grid time: the first statement stands, as for any two.
  After the day the two sides and any ticket race; the fee is paid only by the close that stands.
- **A liquidation before the day** closes the option at what it is worth exercised: the holder loses its time value
  (the 171 family's N48, here at the writer's default). Told before a match.
- **The exposure rule, the floor and calls**: none in O1 (no reserve); O2: 1.4.

### 1.6 Economics

- **Who pays what.** The holder pays the premium (a price the two agree at entry, as a match's price is), its
  statements' bonds (returned) and, where an Executor ends it, the ticket's fee; the writer is paid the premium and pays
  what the option is worth at the day. Nobody is paid for a role (principle 5).
- **Costs** (e, at the floor): a series' order about 1.9 kB and its output (5.2 KAS: 7,692 grams), about 0.008 KAS; a
  match about 4.6 kB, 0.012; a close 0.009 (m: 9,025 grams) and its apply about 0.008, or through a ticket 0.045 (m:
  IR14-5) out of the side's share. About 0.04 KAS an option in all, 0.8 % of P183-O's premium (c).
- **Capital.** In O1 the writer locks its margin to the day and the holder its premium alone. O2 (a writer behind a
  reserve) lets one reserve write for many, the 171 family's shape, at the price of 1.4.

### 1.7 With marks and exit tickets

- **Marks.** On the 183 form an option position's withdrawal (kind 2) is the built one and telescopes (rule 5). On the
  249 form the mark's apply refuses an option (`KpfBiApplyWithdrawBehind.sil` 182): no option is marked there before O2,
  as the 171 family marked none (ARCHITECTURE 17.4).
- **Tickets.** An option side's ticket says only `after = D`; levels are refused by the tool, and a close they would
  fire before the day is a wrong row. A sale before the day is `position exit --at`; its note binds the legs (`h`), so a
  withdrawal of either side ends it, as on a futures position.

## 2. Bids

### 2.1 What the 171 family did

| What | Where (file:line) |
|---|---|
| A bid: coins under the registry's id that wait for a whole position of one futures leg of a template (terms, market, scale, limit), of a way, at a price a unit `p`, with `left`, the most coins a unit `cmax`, the least worth a unit `floor`, the most holding fee `fmax` and its time `upto`; opened through an anchor, nobody signing | `contracts/legacy/backed/KpfBidPlace.sil` 1-25, 91-137; ARCHITECTURE 15.14, 15.19 |
| A fill: side A hands its position to the bidder and is paid `P = c + g`, its coins and what its leg gained at `p`, less its fee to `upto`; the bidder does not sign (the bid is its leave) | `KpfBidHit.sil` 139-232 (the bounds 205-214, A signs 217, the bid written again 232) |
| A match by anyone: an offered position and a bid that pays at least its ask; side A paid its ask, the sender a keeper's fee of at most a note's least, nothing where the two keys are one; three objects in, two out | `KpfBidMatch.sil` 116-231 (141-142, 188-189, 194-198); ARCHITECTURE 15.24 |
| Side A's own fill while its position stands offered, no fee | `KpfBidHitOffered.sil` 1-20 |
| Taken back by its key | `KpfBidCancel.sil` 1-20 |
| Model, builders, the reserve's loop, tests | `backed.rs` (`Bid`, `Offer`, `Met`); `thin_build.rs` 4032-4174; `executor run --jobs match`; `auditT21_book`, `auditT24_match`; **on a node** in live run 31 (two pairs met by a loop 6.2 and 18.7 s after each offer) |
| Sizes (m) | five scripts, 7,473 bytes; a match 6,004 bytes, compute mass 9,494, storage 6,226 (ARCHITECTURE 15.24) |

What it was for: "coins that wait for a position (a resting order to open, and the way out at once)" (ARCHITECTURE
15.14), in a family where every position faced a reserve and every entry was signed by two.

### 2.2 What the live forms cover

| The bid's use | Live | Served? |
|---|---|---|
| Coins that wait to open | an order: `KpfOrderPlace.place`, `KpfOrderPlaceBehind.place`, matched by anyone (`KpfOrderMatch.match` and its three siblings), in parts (`left`, `minFill`): a new position, no stock needed | yes |
| The way out at once | the side's own close (`KpfBiState.state`, `KpfBiStateBehind.state`, kind 4; `position exit --now`): coins about 75 s after `t0`, at the committee's grid price, no counterparty needed; a close by both at once (`KpfBiCloseBoth.close`, `--ask-counterparty`) | yes, in 75 s, at the grid price and not a bidder's |
| A sale to whoever pays | `KpfOfferPlaceBilateral.place`, `KpfOfferTakeBilateral.take`, `KpfOfferTakeBehind.take`; `position exit --at` (EXIT-ONE 2.8); `buy`/`sell` take a crossing offered side whole (`crates/kpf-cli/src/bilateral_cmds.rs` 80-84) | yes |
| A resting buy and a resting sale that cross, met by anyone | none (`docs/DESIGN-SWITCHES.md`, Part D, row 9: "a bilateral bid: a note of coins that takes an offered side", not designed) | no |
| The leaver hitting a resting buy while its side stands offered | none: an order is its owner's leave to open a position, not to take a side | no |
| Taking it back | `KpfOrderCancel.cancel`, `refund`; `KpfOrderCancelBehind` | yes |

**Not needed as an object.** After "close and sell are one" the leaver's way out at once is its own close, at the
committee's price and with no spread to a bidder: a bid would only pay it sooner and worse. The order is already the
one resting object (`docs/DESIGN-BILATERAL-REST.md` 3.2: "one resting object, the bilateral order"), and an order that
rests waits for a side as well as for a new position. What is left is one case: an order and an offered side that
cross while both rest, where neither owner's tool saw the other when it placed (a `buy --rest` takes a crossing side
first).

### 2.3 What is left to build

- **No script: a job of the loop, `cross`**, on where the loop holds the order's key. Each round, a resting order of a
  key of its own (tag 26, or tag 32 naming no reserve) that crosses an offered side of its template at the side's
  effective entry (the book's rule; the side's maintenance judged at the feed's reading, as `buy` judges it, T37-9) is
  turned into the taking: `KpfOrderCancel.cancel` (or `KpfOrderCancelBehind.cancel`), then `KpfOfferTakeBilateral.take`
  (or `KpfOfferTakeBehind.take`) by the order's key, then `KpfOrderPlace.place` of the rest at the same limit. The cancel
  goes first, so the order is never filled twice; a side gone in between leaves the order to be placed again. A budget,
  `--cross-budget KAS`. An order that names a reserve is passed over and said: a newcomer behind a reserve takes no side
  (`docs/DESIGN-RESERVE-SOUND.md` 4.6; `KpfOfferTakeBehind.sil` 7-10). `position exit --at` says where a resting order
  crosses the leaver's limit (not built).
- **If anyone is to match** (only where testnet books show crossing pairs left standing): `KpfOfferMatchBilateral`
  (183; from `KpfOfferTakeBilateral` 1,196 and the order's lines of `KpfOrderMatch`: 2,600 mine, 3,800 at four times;
  stack about 125) and `KpfOfferMatchBehind` (249, the leaver in the position: from `KpfOfferTakeBehind` 3,069: 4,300 and
  5,900; about 165; e). Nobody signs; the order's owner stands at the side's place; the leaver is paid the note's price,
  the margin added since the offer and the note's coins less its gift, out of the order's share; the order is written
  again with `left - u`; the sender keeps the order's tip share. Two names more in the genesis.

### 2.4 Safety and economics

- **No price is read**, as in every taking: what the side is worth is the taker's to judge, its loop's by its feed.
- **Races.** `cross`'s three transactions race other takers of the side (the first to land takes it) and a match of the
  order before its cancel lands (then the order is filled and the side left): nothing is lost but fees. A side under a
  statement is another object and is not taken.
- **The exposure rule** is untouched: the newcomer is in the position, and the stayer's reserve, where it has one, is
  not spent (`KpfOfferTakeBehind` shows a reserve only for a leaver behind).
- **Costs** (e): a cancel, a taking and an order again, about 2.3, 3.1 and 1.9 kB, about 0.02 KAS and the new order's
  storage (4,000 grams for 10 KAS), against the 171 match's 0.0095 (m: 9,494 grams). The order's owner pays; its gain is
  what its limit is above the side's effective price.

### 2.5 With marks and exit tickets

- **Marks** (MARK-LIVE 8). An offered side's note binds the legs with their entries (`h`: `KpfOfferTakeBilateral.sil`
  129-130), so a mark or a withdrawal of either side makes it untakeable; the leaver's loop places it again in one
  `replace` (0.043 KAS, m: IR14-5). An order binds a template and no position: a mark leaves it standing.
- **Tickets.** Taking the leaver's side is a hand-over: it ends the leaver's own ticket (another key) and leaves the
  stayer's (the counterparty's hand-over does not end it: EXIT-ONE 2.2, IR12-6). `KpfOfferMatch*` would do the same.

## 3. Parts

### 3.1 What the 171 family did

| What | Where (file:line) |
|---|---|
| A part of an offered position taken: whole units of a position of one futures leg, the part to the taker's key with its coins and price in proportion; the rest side A's, offered for the rest of the price | `contracts/legacy/backed/KpfOfferTakePart.sil` 1-20 |
| A bid filled by a part | `KpfBidHitPart.sil` 1-20 |
| A part met by anyone: the units exactly the bid's `left`, fewer than the position's; the coins split in proportion, each part a note's least or more; the part of the ask rounded up; a match's fee; the part, the rest, the bid and a note for the rest written: three in, four out | `KpfBidMatchPart.sil` 125-255 (167-178, 182-188, 207-211, 216-223, 225-246) |
| Builders and tests | `thin_build.rs` 4100-4110, 4202, 4226; `auditT25_matchpart` (review T25: a part's fee a match's; a position of about 38 lots at a scale of 10^8 refused by 64 bits); **on a node** in live run 32 (a part, a part, then the rest, 8, 22 and 15 s after what made each possible) |
| Sizes (m) | three scripts, 5,956 bytes; a part match 4,457 bytes |

It worked there because the other side was a reserve: side A's position became two positions of A facing one reserve,
whose rows count units over every position it backs and did not change.

### 3.2 What the live forms cover

| A part's use | Live | Served? |
|---|---|---|
| Entering in parts | an order filled in parts (`KpfOrderMatch` writes `left - n` back; `minFill`) | yes |
| Leaving in parts | a close ends the whole position: an end names one leg of one, or every leg (`docs/spec/forms.md` 234-236); a withdrawal (183) or a mark (249) takes out what is above the floor and keeps the size; an offered side is taken whole (`bilateral_cmds.rs` 1379) | no |
| Leaving in parts with the same counterparty | an opposite order matched with it, merged (`KpfBiMerge`) and set off (`KpfBiNet`, `KpfBiNetBehind`) by the loop | yes, with that counterparty alone |
| Leaving in parts with another counterparty | an opposite order makes a second position, each its own (principle 8) | no: both margins stay locked |
| A part sold | none (`docs/DESIGN-STEP3-OFFERED.md` 10.8: "later. It divides the stayer's position by nobody's signature"; `DESIGN-SWITCHES.md` Part D, row 12) | no |

**Still needed, as an exit of a part.** "Close and sell are one" makes a part a part of an exit: the side leaves u of
its n units by the one entrance, at the price a close would have. Today a participant that wants half out closes all
and enters half again: a second fee, a second spread, and for a side behind the exposure rule's minute with its order
open to anyone. And the goal's fifth row, "a position in trouble is reduced part by part" (`docs/GOAL.md` 14), needs the
same cut.

### 3.3 The design: a part is a withdrawal or a mark that cuts its leg

**The rule, the same in every cell.** *A side states a withdrawal of the whole (kind 2) of its own side, by its key,
with a cut u (1 to n - 1 units of its one leg): every leg is entered again at its stated price, each side's gain is
settled where it keeps its margin (MARK-LIVE 3.1), the leg keeps n - u units, both counter margins scale to (n - u) / n
rounded up, and a side in the position takes out up to what is above its floor on the leg that stays.* The piece
leaves at the new entry, so its own gain is nothing and it moves no coin; what moves is what the mark moves. A side
behind takes nothing out; the cut lowers its reserve's floor by the piece's.

- **183 (P1).** `KpfBiState`, kind 2: the cut in `said`'s units (108..116; the leg's place at 16..24 stays nothing, so
  that no row answer takes the leg as one that leaves: `KpfStmtAnswerRow.sil` 174, 265, 342); the amount may be nothing
  where the cut is something (today at least 0.1 KAS, `KpfBiState.sil` 266); the one leg shown, bound to the last row's
  second chain, and the position after written with the cut leg's chain, `blake2b(32 zero bytes + leg[0..85] + (n - u)
  + leg[93..103] + price)` (the statement holds a withdrawal's outputs to what its end computes: review T29-6).
  `KpfBiAnswerWithdraw` the same: the leg shown, the floor at the cut notional, the asks scaled, the other side not
  below its line at the price, as built. One leg in this step.
- **249 (P2).** The mark's three scripts with the cut: `KpfBiStateBehind` (kind 2 with a cut by either side, a side
  behind that lost included: its reserve then pays as R pays a mark), `KpfBiAnswerWithdrawBehind` (as on 183), and
  `KpfBiApplyWithdrawBehind` (the piece out of every reserve behind: the row's units and gross less u, what it was
  entered at less the piece's at the new entry, `F` less the piece's floor, each rounded as a payer rounds; the mark's
  test with the leg at n - u). Where the paying reserve fails the test, the part is given back as a mark is (MARK-LIVE
  3.5), the stater's time `t0 + 701`, and the side closes whole at the next grid time (a close pays its floor at once).
  Cells a and b, one leg, no fee, as the marks' step 1; fee legs and cell c with the marks' steps 2 and 3.
- **A default in steps** (the goal's fifth row; `docs/DESIGN-STEP2-LEGS.md` 3.5; REST 1.6) is a liquidation (kind 3,
  by the other side's key) with the same cut, the side's line kept on what stays. Its own paper, after P1 and P2.

**The scripts** (all changed; none new):

| Script | Bytes now (m) | Change | Mine | Four times | Stack now / after (e) |
|---|---|---|---|---|---|
| `KpfBiState` | 2,804 | kind 2 with a cut; the leg shown; the cut chain in the position after; the amount nothing with a cut | +250 | +1,000 | 116 / 120 |
| `KpfBiAnswerWithdraw` | 2,273 | the leg shown; the cut chain; the floor and the asks at n - u | +350 | +1,400 | 116 / 125 |
| `KpfBiStateBehind` | 3,531 | the same; a side behind that lost may cut | +250 | +1,000 | 116 / 120 |
| `KpfBiAnswerWithdrawBehind` | 2,589 | as `KpfBiAnswerWithdraw` | +350 | +1,400 | 108 / 117 |
| `KpfBiApplyWithdrawBehind` | 4,937 | the piece out of the row and `F`; the test at n - u | +300 | +1,200 | 185 / 195 |
| **P1 and P2** | | five changed | **+1,500** | **+6,000** | |

The apply's stack is the doubt: at 185 it leaves 45 of 230 (MARK-LIVE, "As built, step 1"), and the cut adds a row's
three numbers and `F` (e). Past about 210 the piece leaves by a note of kind 33 instead, applied later by the built
payer (`KpfResApplyLeftBilateral` takes a leg of 111 bytes of any size), as `KpfBiNetBehind` sends its pieces.

**Model, tool, loop.** Model: the withdrawal and the mark with a cut (`bilateral.rs`; `either.rs`: `mark_next`,
`mark_test`, `mark_applied`); the builders `withdraw`, `mark_behind` and `apply_mark_behind` with a cut. Tool:
`position exit --units N` (a part now; with `--amount` for a side in the position, else all above its floor on what
stays), `position withdraw --cut N`, `position mark --cut N`; told before it is signed: what is taken out, the floor on
what stays, that both sides' tickets end (3.6). The loop judges a cut's end, applies or gives back a part on 249 as a
mark, and renews the tickets a cut ended; the Indexer rebuilds the position after a cut. A ticket that fires a part (a
take-profit of half) is not in this step: the note's `xn` would need the units.

### 3.4 Safety

- **A lied part** (c; MARK-LIVE 4.1's book: side A long 10 at 10 with a margin of 10, the truth 10; q = 1, fees 0.011).
  On the 249 form A states 13, the other side behind a reserve with 100 free; A takes out all above its floor on what
  stays, and the other side liquidates what is left at 10:

  | Units left | A's floor at 13 | Net to the liar | Bond | Break-even |
  |---|---|---|---|---|
  | 10 (a mark, no cut) | 7.15 | 22.85 | 6 | 0.792 |
  | 5 | 3.575 | 26.43 | 6 | 0.815 |
  | 2 | 1.43 | 28.57 | 6 | 0.826 |
  | 1 | 0.715 | 29.29 | 6 | 0.830 |
  | a lied close | | 30 | 6 | 0.833 |

  On the 183 form the most a withdrawal moves is what leaves the other side at its line at the lied price (10.5263:
  5.263 KAS). With no cut the liar leaves its floor (5.79), which the other side's liquidation takes back: it nets
  nothing. With 5, 2 and 1 units left it nets 2.38, 4.11 and 4.69 (break-even 0.54, 0.67, 0.70), against a lied close's
  10 (0.833). **A cut moves a lied withdrawal or mark toward a lied close, never past it.**
- **Races.** A part is a statement: while it stands the position is another object, as under a mark (MARK-LIVE 4.5); a
  liquidation and a part of one grid time race, the first stands. On the 249 form a take of R's order between the stood
  part and its apply can make the test fail: given back (MARK-LIVE, "As built, merged with the corrections of review
  IR10", 2).
- **The exposure rule.** A part is no entry: no order, no rest.
- **The floor and calls.** A part takes no floor, writes no claim and calls no reserve (the mark's rule). It lowers `F`
  by the piece's floor, rounded down as a payer rounds, so `F` reads high by a sompi at the most, never low. While either
  reserve is called the part is given back and the side closes whole (anyone's close of a called reserve's side, as
  built).
- **Rounding.** The counter margins scale up (in the asker's favour); units stay whole.

### 3.5 Economics

A part costs what a mark costs (MARK-LIVE 5, e): on the 249 form about 0.029 KAS (the statement 0.009, the apply 0.016,
two copies 0.004); on the 183 form about 0.021 (the statement 0.009, `KpfStmtApply` about 0.008, copies 0.004). Closing
all and entering half again costs about 0.044 KAS and a second spread (12 bp of the half: 0.06 KAS on 50 KAS of
notional), and for a side behind a minute with its order open to anyone (e). The stater pays its statement and posts its
bond (returned); the applier pays the apply.

### 3.6 With marks and exit tickets

- **Marks.** A part is a mark with a cut: its test, its give-back, its grid step, its odd cooldown (MARK-LIVE 3.5, 4.8)
  and its stack. Build it on the marks' merged scripts: the marks' step 2 is changing the same three now.
- **Tickets.** A cut moves the fixed part, so it ends the stater's own ticket (its own act) and the other side's (EXIT-ONE
  2.2, (D): an applied withdrawal or mark of the counterparty ends it, at the cost of a statement and its bond, once per
  2,601 DAA of the stater's time). Each loop renews its own in one `replace`. A standing sale of either side ends with it
  (its note binds the legs).

### 3.7 Why a part sold is dropped

A part sold to a newcomer makes two positions of the stayer's one, splitting its margin and counter margins by a
proportion it did not sign (REST 4.3; STEP3-OFFERED 10.8). On the 249 form with the stayer behind, the split is the 171
family's shape and moves no margin, but the stayer's exit ticket binds the fixed part, which a split changes: **the
leaver and a friend could end the stayer's stop at every max delay, for the fees of a small taking**, the attack review
IR12-6 closed for hand-overs. A part closed by a statement ends it only at a statement's cost, once per 2,601 DAA. The
171 family's other use of parts, a large position sold to several small bids, is served by orders filled in parts on
the way in and by a part on the way out.

## 4. The live library's genesis

The library of the live forms writes 124 names, 136 outputs with the copies of races and statements
(`crates/kpf-protocol/src/bilateral_build.rs` 89-113): 12,011 bytes, storage mass 490,874 grams of a block's 500,000 at
the fixtures' 11 KAS a copy, 415,265 at the tool's least of 13 KAS (m: `either_engine.rs`; the tool's rule asks
4 x 10^12 grams over 450,000 an output). A covenant output weighs 3,636 grams at 11 KAS, 3,077 at 13 (c). Of the 136, 57
are the 171 family's scripts, which no command spends (`thin_artifacts.rs` 101-108): at 13 KAS a copy, 741 KAS locked
for nothing.

| Library (c, from the measured 136) | Outputs | Least copy | Storage at 11 KAS | Locked |
|---|---|---|---|---|
| today | 136 | 13 KAS | 490,874 (m) | 1,768 KAS |
| and token legs (eight names, TOKEN-LIVE 7) | 144 | 13 | about 520,000: past a block | 1,872 |
| and options O1 (three) | 147 | 14 | about 530,900 | 2,058 |
| and O2 (two) | 149 | 14 | about 538,100 | 2,086 |
| today without the 57 | 79 | 8 | about 283,600 | 632 |
| without the 57, with token legs, O1 and O2 | 92 | 9 | about 330,900 | 828 |
| and without the eight shared statement scripts nothing live reaches | 84 | 8 | about 301,800 | 672 |

Parts add no name; bids none (two if `KpfOfferMatch*` is built).

**What gives: the 57 leave the genesis** at the next rebuild that moves it anyway, as every rebuild since the move has
(marks, the corrections of review IR10, the exit). A library is its genesis, so the one without them is another library
(`docs/DESIGN-RESERVE-SOUND.md`, "What moved"), as each of those rebuilds made one; the tool reads a library written
before by the names its genesis wrote (`bilateral_lib_check`, as it reads the libraries of 122 names). What moves:
`bilateral_lib_names` (the 18 shared and the live forms' 49, in their order); the pins of `either_engine.rs` (the first
94, all 124, the genesis, the registry); the tool's counts and its least copy (8 KAS); the tests that put a 171 script
beside a live object in the live library (`auditIR8_rebuildD::ir8_3_...`) move to a library of the feature `legacy`; and
the gap line of `docs/PRINCIPLES.md`. No live script names one of the 57 but in a comment (m: `contracts/*.sil`
searched). The eight shared statement scripts only the 171 and thin families reach (`KpfStmtState`, `KpfStmtDispute`,
`KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtVoidWrongKind`, `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdraw`,
`KpfStmtAnswerClose`, `KpfPriceWriteExpiry`; PRINCIPLES' gaps) may go with them, once a test shows that no live path
reaches them (question 9).

Without it, token legs alone take the fixtures' genesis past a block at 11 KAS (their tests move to 12 or 13 KAS a
copy), and options move the tool's least copy to 14 KAS.

## 5. Tests to write

- **Parts** (`kpf-protocol/tests/parts_engine.rs`; `kpf-cli/tests/parts_cli.rs`): the 183 form and the 249 form's
  cells a and b, cuts of 1 to n - 1 units applied (the leg's units, the asks scaled up, the floors; each reserve's row,
  gross, what it was entered at and `F` to the sompi); every line a sompi or a unit off refused; the amount nothing with
  a cut; a side behind that lost cutting; given back where R fails the test, and while called; a cut and a later close
  telescoping to the sompi; 3.4's lies at the engine (29.29 with one unit left; the 183 form's 4.69); the other side's
  ticket ended and renewed by its loop; sizes and stacks, the apply first.
- **Options O1** (`options_engine.rs`, `options_cli.rs`): a series matched (the premium moved, the leg of 120 bytes,
  B's ask the writer's margin); every built script that opens legs refusing an option position (the row answers of 111
  and 129 bytes, the price answers, merge, net) and every one that reads rows taking it; a close before the day answered
  WRONG at its row, one at and after the day RIGHT at D's price; the writer liquidated before the day at the option's
  worth exercised; a ticket at D executed by a stranger, its fee out of the side's share; 1.3's example to the sompi;
  1.5's bonds; a gap past the writer's margin; sizes and stacks.
- **Bids** (`cross_cli.rs`): the loop's `cross` turning a crossing order into a taking (cancel, take, the rest placed
  again); an order naming a reserve passed over; a side gone in between.
- **The genesis**: the library without the 57 written and checked, its storage mass and least copy pinned; a library
  written before read as such.

## 6. The order of build

1. **Now, no script**: the drops of section 7 recorded (the gap lines of `docs/PRINCIPLES.md`); the loop's job `cross`
   (the tool alone); TOKEN-LIVE's T0 (a week's log of a token's bid), as that page asks.
2. **At the next rebuild that moves the genesis**: the 57 out (section 4). Every later step then fits one block at a
   copy of 9 KAS or more.
3. **Parts P1 (183)**: two scripts changed, no reserve, nothing new in the genesis; it can run on testnet-10 before run
   W3.
4. **Parts P2 (249)**, on the marks' merged scripts (after their step 2, with or before step 3): the same three scripts,
   one rebuild, one review.
5. **Run W3**: the 249 form on a node, marks and parts with it (principle 7: the skeleton before features).
6. **Token legs T1, then T2**, as `docs/DESIGN-TOKEN-LIVE.md` 9 orders them (after W3; the exit has merged).
7. **Options O1**, then O2's paper, then O2 after a testnet run of O1.
8. **Bid scripts** (`KpfOfferMatch*`) only if testnet books show crossing pairs left standing.

**Why this order.** Parts are the one gap a participant meets every day after "close and sell are one" (the exit has no
part); they add no name, the fewest bytes and no object; and their cut is the arithmetic of the goal's second item of
work, "liquidation in steps" (`docs/GOAL.md` 68), which comes before spot tokens (70) and options (71). Token legs
before options keeps the goal's order and are designed already. Options O1 needs no outside feed (the committee prices
the underlying already), so where T0's week shows a token too thin to be worth a first build (TOKEN-LIVE 7: "little for
most users until a liquid token ... has a committee market"), O1 may go first (question 10). Bid scripts come last,
because nothing but a resting pair is missing and a loop closes it.

## 7. What is dropped for good

Never ported; they stay in `contracts/legacy/` as the record, and they leave the genesis (section 4).

- **The bid object**: `KpfBidPlace`, `KpfBidCancel`, `KpfBidHit`, `KpfBidHitOffered`, `KpfBidMatch`. The order is the
  one resting object. The 171 offers (`KpfOfferPlace`, `KpfOfferTake`, `KpfOfferCancel`) are replaced already by the
  offered side.
- **Parts sold**: `KpfOfferTakePart`, `KpfBidHitPart`, `KpfBidMatchPart` (3.7).
- **The 171 option machinery of a priced reserve**: the tree of option rows (`KpfResPutRowOption`,
  `KpfResRemoveRowOption`, `ledger.rs`); the priced trace's option rows (`KpfResAnswerRowOption`: the reserve of the 249
  form takes no statement); the day's price written into a reserve (`KpfResWriteExpiry`, and the shared
  `KpfPriceWriteExpiry` once nothing reads it: the committee writes only on a dispute); the end by a script at a written
  price (`KpfBackedExpireLeg`); the entry by a statement of two signatures (`KpfBackedOpenLegOption`: entries are
  matches); the void of a leaf not in the tree (`KpfResVoidLeftOption`); and the 171 payers of option legs
  (`KpfResApplyLeftOption`, `KpfResApplyLeftOptionCalled`, `KpfResApplyLeftManyOption`,
  `KpfResApplyLeftManyOptionCalled`: O2 changes the 249 payers instead).
- **Model and builders**: `backed.rs`'s `Bid`, `Offer`, `Met`, `MetPart` and its option leg's entry and band;
  `thin_build.rs`'s builders of the above (2648-2770, 3086-3103, 3342-3542, 4032-4226, 4610); the reserve's loop's job
  `match`.

**Kept, not dropped**: the shared option arithmetic (`thin.rs` 1547-1625, `KpfStmtAnswerRow`'s option branch), which O1
uses; and ARCHITECTURE 17.4's two sums a group, the one design that nets options with futures in one position (the
goal's first row): deferred, not dropped.

## 8. Questions for the founder

1. **Is the resting order the one object that waits to buy, with no bid, and a crossing offered side taken by the
   order's owner's loop?** Recommended: yes; a script by which anyone matches the two only if testnet shows such pairs
   left standing.
2. **Are parts sold to a newcomer dropped for good?** Recommended: yes; they split the other side's position without its
   signature and would let a counterparty end your stop at will. **Decided as recommended** (8 December 2026): nothing
   of them is built.
3. **Is a part your own withdrawal or mark that also cuts your leg, from the one exit (`position exit --units N`)?**
   Recommended: yes; one rule on both forms and no new script. **Decided as recommended and built on the 183 form**
   (8 December 2026): "As built, parts on the 183 form (P1)" below; the 249 form waits (P2).
4. **On the 249 form, where the reserve that pays cannot pay the mark from its free coins, is your part given back so
   that you close whole instead?** Recommended: yes in the first step; a part whose note may write a claim is a later
   choice.
5. **Are options first built with both margins in the position, one option leg a position, closed only at its day's
   price or by the writer's liquidation, the day's rule kept by dispute?** Recommended: yes; refusing a close before the
   day at the state script instead costs about +9,600 bytes and three names.
6. **Does the option match write the writer's margin as the counter margin the holder keeps, so that a holder's
   statement stakes what a futures statement of that size stakes?** Recommended: yes; the bond is posted in coins at the
   statement and the holder locks only its premium.
7. **Are options European (closed only from their day) rather than American (the holder closing at any grid time)?**
   Recommended: European, as the 171 family decided (N53); before the day the holder sells its side.
8. **Do options behind a reserve wait for a paper of their own and a testnet run of O1?** Recommended: yes; the floor,
   the keep and the exposure rule's takers each need what 1.4 finds.
9. **Do the 57 scripts of the 171 family, and the eight shared statement scripts nothing live reaches, leave the live
   library's genesis at the next rebuild?** Recommended: yes; the least copy falls from 13 to 8 KAS and the block holds
   every port. **Built** (8 December 2026, the founder's standing instruction to take the recommendation): the 57 and
   all eight left (no live path reaches any of them), 59 names and 71 outputs, the least copy 7 KAS;
   docs/DESIGN-RESERVE-SOUND.md, "As built, the live library without the 171 family".
10. **Is the order parts, then token legs, then options, with bids by the loop alone?** Recommended: yes, with options
    before token legs if a week of a token's bid shows tokens not worth a first build.

## 9. Not known

- Every byte and stack on this page: nothing was compiled. The first doubt is `KpfBiApplyWithdrawBehind` with a cut
  (185 of 230 now); then `KpfOrderMatchOption` (`KpfOrderMatch` once asked 245 of the 244 places with 24 arguments,
  `docs/spec/scripts/KpfOrderMatch.md`; it asks 119 now).
- How long the committee's members keep a grid time's signature: how late an option's day can still be answered.
- Whether option series find holders and writers on testnet; where a volatility for the exposure rule's takers would
  be read from (O2).
- Whether every reader of a library written before the 57 left keeps reading it (the check is by names; to be run).
  Run at the engine on 8 December 2026: the check takes the 124 and the 122, and the readers know a copy by the 59 and
  the 65 that left (docs/DESIGN-RESERVE-SOUND.md, "As built, the live library without the 171 family").
- Whether a node relays an option match and a part's apply at the floor fee, as it relays the heaviest match (15,514
  bytes, m: MARK-LIVE 10).
- The catch probability p and the answering probability q (`docs/ECONOMICS-AS-BUILT.md`), on which every break-even
  above rests.

## As built, parts on the 183 form (P1)

Branch `par/parts1`, over `dcbf920` (8 December 2026). Section 6, item 3: a part on the 183 form (both margins in the
position), one leg, from the one exit, as the founder decided (section 8, questions 2 and 3, taken as recommended).
Where this section and the design above differ, this section is the fact. No node was used.

**What a part is, as built.** The side's own withdrawal of the whole (kind 2) that also cuts the position's one leg by u
units, 1 to n - 1 of its n (base units of the leg; at the command line in the market's units, as an order's
`--units`, or base units with the suffix `s`): every leg is entered again at its stated price and each side's gain is
settled in its margin (as any withdrawal); the leg keeps n - u units at that price; both counter margins scale to
(n - u) / n rounded up; the side takes out nothing or a payment up to what is above its floor on what stays. The cut units leave at the new entry: they move no coin of their own. With nothing taken out the
position as it goes on is the statement's one entry.

**The scripts** (two changed, none new; compiled bytes, version 1; the deepest stack each asked at the engine, of the
engine's 244 and the project's budget of 230; m, `auditP1_part.rs`, `sizes_and_stacks_p1`; the "before" stacks are
review IR14's table in `docs/DESIGN-EXIT-ONE.md`):

| Script | Bytes before → after | 3.3's estimate, mine / four times | Stack before → after |
|---|---|---|---|
| `KpfBiState` | 2,804 → 3,147 (+343) | +250 / +1,000 | 116 → 122 (an exit, `auditIR14_exit.rs`: 118) |
| `KpfBiAnswerWithdraw` | 2,273 → 2,820 (+547) | +350 / +1,400 | 116 → 120 |

`KpfStmtApply` (1,579 bytes) is unchanged: it applies a part's one or two entries as any withdrawal's. `KpfStmtAnswerRow`
and `KpfBiAnswerPrice` are unchanged: a part's row is a withdrawal's, and `said`'s 108..116 is read by a row answer only
for a leg the statement names (16..24), which a withdrawal never does.

- `KpfBiState`: kind 2 with the cut u in `said`'s units (108..116; the leg's place 16..24 stays nothing). Its `form` is
  the terms and the root (122 bytes) or the terms and the one leg (201 bytes), whose chain from 32 zero bytes is the root:
  a part asks the second, which proves a position of one leg of 111 bytes (no holding fee). It holds 0 < u < n and the
  position after to the cut: the second chain `blake2b(32 zero bytes + leg[0..85] + (n - u) + leg[93..103] + price)`,
  the price of the last row; A's ask (121) and B's (130) scaled; the rest as a withdrawal writes it (review T29-6). The
  amount is nothing, the position then the one entry, or a payment (each entry's least, 0.1 KAS); a withdrawal with no
  cut still takes out a payment.
- `KpfBiAnswerWithdraw`: `root` is the root (32 bytes) or, of a part, the one leg (111 bytes) whose chain it is. The
  side's floor is of the n - u units at the row's price (held to the leg's limit: a price above it is answered wrong at
  its row, and the floor's arithmetic stays within 64 bits), with what the side keeps whole, or the counter margin the
  other side asked of it scaled, where that is more, no more than its due. The other side's line is checked on the whole
  leg at the price, as built for a withdrawal (3.4: so a lied part is held to the gain at that line). The outputs are the
  cut leg's chain, both asks scaled, and the amount where it is something. Of a statement that names a leg (which
  `KpfBiState` does not state as a withdrawal) the units are that leg's, not a cut: it is answered wrong with the root
  shown, as before (review T29's twins).

**The scaling of the counter margins.** `ceil(c (n - u) / n)`, toward the side that asked it. Exact below 2^31 units of
the leg; above, n and n - u are first divided by `k = n / 2^31 + 1`, n rounded down and n - u up and held to no more than
n's, so that no product passes 64 bits: never below the exact ceiling, never above the margin, and above the exact by a
part in 2^29 of the margin at the most (100,000 random draws: 22,001 of those of 2^31 units or more above the exact; the
most, 913,443,647 sompi, on a margin near 2^60 sompi). An order is of 2,000,000,000 units at the most, so a leg passes
2^31 only where a net combined two (`KpfBiNet`); one of 5,000,000,000 units is cut at the engine.

**A lesson of the compiler, said here first.** A variable reassigned inside an `if` is moved back to its place at the
branch's end, every binding above it through the alt stack: a `byte[]` reassigned so in `KpfBiState` cost 42 bytes
before anything was computed (measured). Each variable a part reassigns is declared last before its `if`,
in the order the branch reassigns it, and the amount's second entry is cut by an integer (`slice(0, pl)`): the first
build was 3,237 and 2,910 bytes.

**The model** (`bilateral.rs`): `PosWithdraw::cut` and `PosWithdraw::of_cut` (the cut carried as the leaving leg's units
with no market, so that `said` and `read` keep it, `skip` 0), `cut_scaled` and `CUT_SPLIT`; on `Bilateral`
`cut_refusal`, `cut_leg`, `cut_chain`, `cut_asks`, `floor_cut`, `take_max_cut_at`, `take_cut` (`take` is it with no cut),
`took_cut_at` and `after_of` (the position after a withdrawal of any cut), `form_for` and `root_shown`; `take_outs_of`,
`change_refusal_with` and `take_end_right` read the cut. **The builders** (`bilateral_build.rs`): `bilateral_part`;
`bilateral_state` shows the form a part asks, `bilateral_answer_withdraw` the leg.

**The tool.** `position withdraw --cut UNITS` and the one exit's `position exit --units N` (`--amount KAS`, which may be
0, or `--leave KAS`; else all above the floor on what stays), both margins in the position alone. Told before it is
signed: the units cut and kept and the price they are entered at, what is taken out and the most, the floor on what
stays, the two counter margins before and after, and which tickets end (below). Refused before anything is signed: a
cut of all the units (a close: `position exit --now`), of none, more than what is above the floor, a position of
several legs or with a holding fee, `--cut` of a close or a liquidation, `--units` beside another way out, and a part of
a position with a side behind a reserve (`position exit --units`, `position withdraw --cut` of the 249 form: not built,
P2). `statement apply` writes the position after the part and says the leg and the counter margins it goes on with.

**The loop and the Indexer.** The loop judges a part as any withdrawal of the counterparty's, by the model (its end at
point 0: the floor on what stays, the scaled asks, the cut chain; its rows; its price one-sided, review IR4-6), disputes
the first point that is wrong and answers it, the leg shown at point 0; it applies its own part once it stood. The
position after a part is read from the chain by one reader, `Bilateral::after_of`, which `statement apply`, the loop and
the Indexer (`registry sync`) use alike.

**Which tickets end, and why** (3.6; the founder's decision: the user's own operations take priority and end its own
ticket). A ticket binds its side's `hu`, the position's fixed part and the side's time (`docs/DESIGN-EXIT-ONE.md` 2.2).

| Ticket | A part of the side | Why |
|---|---|---|
| the stater's own | ends when the part is stated, whatever becomes of it | its time is written into the position the statement binds, and every end gives that position back; applied, the fixed part changes too (the leg cut and entered again) |
| the other side's | ends when the part is applied | its time is raised (2.2 (D)) and the fixed part changes; a part answered wrong, voided or lapsed gives back the position as bound, on which it stands |
| an offered side of either | ends when the part is applied | its note binds the fixed part |

Each side's loop places its own ticket again at the levels it keeps (`DIR/exits.json`) once it reads the position after
the part: a new fixed part is a new side in the loop's count, so this is a placement, not one of the three renewals in a
row. As with any withdrawal of the counterparty's (2.2 (D)), the other side ends a user's ticket by a part at the cost
of a statement and its bond, once per 2,601 DAA of its own time.

**Safety, as built (3.4), on the 183 form** (c, the model in `auditP1_part.rs`, and again with BigInt from the rules in
`node`): A long 10 at 10 against B, 10 KAS each, the truth 10, the bond 2 KAS. The highest price at which B is not below
its line on the whole leg is 10.52631578 (A's gain there 5.2631578 KAS). A states it, cuts, takes out all above its floor
on what stays; undisputed, B liquidates what stays at 10.

| Units left | A takes out | Back from B's liquidation | Net to the liar | Break-even catch probability |
|---|---|---|---|---|
| 10 (no cut) | 9.47368412 | 0 | -0.52631588 | none: it loses |
| 5 | 12.36842096 | 0 | 2.36842096 | 0.542 |
| 2 | 14.10526306 | 0 | 4.10526306 | 0.672 |
| 1 | 14.68421043 | 0 | 4.68421043 | 0.701 |
| a lied close | | | 10 | 0.833 |

The page's numbers above (2.38, 4.11, 4.69; 0.54, 0.67, 0.70) hold to the hundredth but the first, which as built is
2.37; with no cut the liar does not net nothing but loses 0.53 KAS: its floor on the whole leg (5.79 KAS) is more than
the lied gain (5.26), and B's liquidation at 10 leaves it nothing (the move, the liquidation's fee and the least payment
take the floor). **A cut moves a lied withdrawal toward a lied close, never past it**: the
most it nets is the gain at the other side's line less the liar's floor on what stays.

**Costs** (m, at the relay floor, `auditP1_part.rs`): a part's statement 4,987 bytes, 0.009974 KAS; its apply 2,691
bytes, 0.005611 KAS; 0.002 KAS to each copy run: about 0.0196 KAS in all (3.5's estimate: 0.021). A statement on this
form is 343 bytes longer than before (its script), 0.000686 KAS more, whatever it states. Closing all and entering the
rest again costs a close (its statement alone 4,908 bytes, 0.009816 KAS), its apply, a match and a second spread.

**The pins** (`either_engine.rs`, from the fresh compile; `cargo run -p kpf-artifacts -- check`: pinned artifacts match
a fresh compile):

| Pin | Old | New |
|---|---|---|
| the 183 manifest | 19ca2d98 | 89f8928b |
| the live library's first 29 | cf3c5d8e | 6cc2d2f4 |
| all 59 | 0e58c3a6 | 3f419c20 |
| its genesis's id | 234b143e | 90ca7526 |
| its registry's id | d1696894 | 48a00e73 |
| the library written before: its first 94 | 08bb50a4 | 345d8b6e |
| all 124 | 5a39b195 | bde60f45 |
| its genesis's id | f316101a | 11246cad |
| its registry's id | 189f5931 | cc957523 |
| the sizes of the fourteen and of step 2's five (`bilateral_fee.rs`, `bilateral_legs.rs`, `bilateral_step2.rs`) | 2,804 and 2,273 | 3,147 and 2,820 |
| a late round of a statement at the relay floor (`bilateral_step2.rs`: the least bond's, a time ahead's, a late one's) | 4,402,400; 201,902,800; 99,402,600 sompi | 68,600 more each |

The 249 manifest, the default library's and the 171 family's do not move.

**Merged with the corrections of review IR15** (`docs/DESIGN-MARK-LIVE.md`, "As built, the corrections of review IR15",
which moved the 249 manifest), the pins that both moved are those of the merged compile: all 59 `f64dab83`, its
genesis's id `0ae77c5f`, its registry's `69bd4b49`; of the library written before, all 124 `fc4e643e`, its genesis's id
`7f9088bc`, its registry's `40d6f3d3`. The first 29 (`6cc2d2f4`), the first 94 (`345d8b6e`), the 183 manifest
(`89f8928b`) and the 249 manifest (`e8e6fec5`) are each one branch's.

**The genesis** does not move in size or mass (an output holds a script's hash): 71 outputs, 6,356 bytes, 254,523 grams
of a block's 500,000 at the fixtures' 11 KAS a copy, 399,981 at the tool's least copy of 7 KAS, which stays 7 KAS; the
library written before, 12,011 bytes and 490,874 grams.

**Tests.** `crates/kpf-protocol/tests/auditP1_part.rs`, nine tests at the engine: a part applied and a close after it
telescoping against a close alone to the sompi (at the part's price each side paid the same; at another price they
differ by exactly what the cut units would have moved between the two prices; nothing left over); every line of what a
part writes a sompi or a unit off refused by `KpfBiState` (twenty: either margin, either ask and both unscaled, the
leg's units and entry and the leg uncut, the other side's time, the value held, the amount paid and not paid); the floor
on what stays answered RIGHT at it and WRONG a sompi past it, each other verdict refused; the cut's edges 0, 1, n - 1 and
n (and -1), a withdrawal of nothing with no cut refused; a lied part answered WRONG with the committee's citation; the
counter margins scaled up at random and at the engine past 2^31 units; the other side below its line on the whole leg
(though above it on what stays) answered WRONG, at its line RIGHT; a part of two legs or of a fee leg refused; 3.4's
numbers; sizes and stacks. `crates/kpf-cli/tests/parts_cli.rs`, four tests at the command line: both commands state the
same part and tell it, `--amount 0`, `statement apply` writing the position after; the refusals; the loop applying its
own part and disputing a lied one at its price, and leaving a right one; the Indexer rebuilding the position after a
part read from the chain. Pins moved in `either_engine.rs`, `bilateral_fee.rs`, `bilateral_legs.rs` and
`bilateral_step2.rs`. Run them with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditP1_part` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_cli`. The whole default workspace: 147 test binaries, 1,155 tests, all passed.

**Not built:**

- **P2, a part on the 249 form** (the marks' three scripts with a cut: `KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`,
  `KpfBiApplyWithdrawBehind`). It waits for the corrections of review IR15 to the fee marks, which change those three
  scripts and the loop's job `settle` elsewhere now; both commands refuse a part of a 249 position, "not built".
- **Fee legs.** A leg with a holding fee is 129 bytes and its clock moves with the row; the form and the answer show 111.
  Not free: refused by the model, the tool and `KpfBiState` (no form of 201 bytes has that root).
- **Several legs.** A part cuts the one leg; a position of several is closed whole or netted first.
- **A ticket that fires a part** (a take-profit of half): the note's `xn` would need the units (3.3).
- **A default in steps** (a liquidation with a cut, the goal's fifth row): its own paper, after P1 and P2.
- **No run on a node** (section 6 lets P1 run on testnet-10 before run W3).

**What the founder decides** (each with the recommendation taken here):

1. **The other side's line is checked on the whole leg at the stated price, not on what stays.** A part that leaves the
   other side below its line on the whole leg is answered wrong (the stater liquidates instead), though what stays would
   hold it. Recommended: keep; it is what holds a lied part to the gain at that line (4.68 KAS at the most here, against
   a lied close's 10).
2. **The counter margins above 2^31 units** are scaled through `k`, high by a part in 2^29 of the margin at the most, in
   the asker's favour. Recommended: keep; exact below 2^31, and a leg passes it only through a net.
3. **A side's own part ends its own ticket even where the part does not stand** (its time is written into the position
   the statement binds, as for every statement of its own). Recommended: keep; the side's loop places it again, and a
   side that wants its stop while it cuts places it again by hand.
4. **The prices promised** (139 and 148, read by no script) are kept by a part as a withdrawal keeps them, though the leg
   is smaller. Recommended: keep until a script reads them; recompute them then for a match, a net and a part alike.
5. **Fee legs and several legs.** Recommended: fee legs with P2's fee step, on the twins that show a leg with its clock
   (`KpfBiAnswerRowHoldingFee`); several legs only on evidence that positions of several legs want parts (a net first
   serves most).
6. **The bond of a part** is a withdrawal's, twice the lesser margin before the cut at the rate. Recommended: keep; a
   lie is bounded by the whole leg (1 above), not by what stays.
