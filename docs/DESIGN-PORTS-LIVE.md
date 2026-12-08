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
   withdrawal nets nothing without a cut, 4.69 KAS with one unit left and 5.26 at the most, with one base unit left,
   against a lied close's 10 (0.70 and 0.725 against 0.833; review IR16-3).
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
  below its line at the price, as built, nor the stater below its own (review IR16-1). One leg in this step.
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
  nothing. With 5, 2 and 1 units left it nets 2.38, 4.11 and 4.69 (break-even 0.54, 0.67, 0.70), and at the most, with
  one base unit left, 5.26 (0.725: review IR16-3), against a lied close's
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
- **A part's least, and a side behind's parts at will** (review IR19-3; "As built, the corrections of review IR19").
  Every part ends the other side's exit ticket once applied and holds the position for its statement's life (about 600
  DAA of every 2,601 of the stater's time, 23 %), the class EXIT-ONE 2.2 (D) accepts. A side behind takes nothing out
  and is never liquidated, so as built it could part one base unit at the entry with nothing moved, at will, for 0.0359
  KAS a round. Now a part cuts at least the least, as a mark settles at least the least gain: the tolerance's share of
  the leg (u at least n g / 10,000) and a piece worth 0.2 KAS at the price stated. A side that ends the other's ticket
  by parts cuts its own leg by 0.5 % (at a tolerance of 50 basis points) or more each time: after a day of rounds at
  most 19 % of it is left. The other side's loop places its ticket again each time.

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
  2,601 DAA of the stater's time). Each loop renews its own in one `replace`. A standing sale of the stater's side ends
  when the part is stated, as its ticket does, and one of the other side's when it is applied (its note binds the legs
  and the offering side's time: review IR16-4).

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
   (8 December 2026): "As built, parts on the 183 form (P1)" below; on the 249 form since: "As built, parts on the 249 form
   (P2)".
4. **On the 249 form, where the reserve that pays cannot pay the mark from its free coins, is your part given back so
   that you close whole instead?** Recommended: yes in the first step; a part whose note may write a claim is a later
   choice. **Built as recommended** (8 December 2026, the founder's standing instruction to take the recommendation):
   "As built, parts on the 249 form (P2)" below.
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
| the stater's own offered side | ends when the part is stated, whatever becomes of it, as its ticket (review IR16-4) | its note binds the offering side's own time with the fixed part, and the stater's time is written into the position the statement binds |
| the other side's offered side | ends when the part is applied | its note binds the fixed part and that side's time, which the apply raises |

Each side's loop places its own ticket again at the levels it keeps (`DIR/exits.json`) once it reads the position after
the part: a new fixed part is a new side in the loop's count, so this is a placement, not one of the three renewals in a
row. As with any withdrawal of the counterparty's (2.2 (D)), the other side ends a user's ticket by a part at the cost
of a statement and its bond, once per 2,601 DAA of its own time, and (since review IR19-3) of cutting its own leg by at
least the least each time: the tolerance's share of the leg and a piece worth 0.2 KAS. A side behind its reserve, which
takes nothing out and is never liquidated, can do the same on the 249 form, at the same cost and the same least ("As
built, the corrections of review IR19", IR19-3). The part pays the other side its margin on the cut units at the apply
(IR19-2), so the other side states nothing for it and its own close and ticket are never held back beyond the part's
statement's life.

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
| one base unit (review IR16-3) | 15.26315779 | 0 | 5.26315779 | 0.725 |
| a lied close | | | 10 | 0.833 |

The page's numbers above (2.38, 4.11, 4.69; 0.54, 0.67, 0.70) hold to the hundredth but the first, which as built is
2.37; with no cut the liar does not net nothing but loses 0.53 KAS: its floor on the whole leg (5.79 KAS) is more than
the lied gain (5.26), and B's liquidation at 10 leaves it nothing (the move, the liquidation's fee and the least payment
take the floor). **A cut moves a lied withdrawal toward a lied close, never past it**: the
most it nets is the gain at the other side's line less the liar's floor on what stays, which with one base unit left is
a sompi: 5.26315779 KAS, break-even 0.725 (review IR16-3, stated, applied and ended at the engine).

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
  scripts and the loop's job `settle` elsewhere now; both commands refuse a part of a 249 position, "not built". (Built
  since, with the companion and fee legs: "As built, parts on the 249 form (P2)".)
- **Fee legs.** A leg with a holding fee is 129 bytes and its clock moves with the row; the form and the answer show 111.
  Not free: refused by the model, the tool and `KpfBiState` (no form of 201 bytes has that root).
- **Several legs.** A part cuts the one leg; a position of several is closed whole or netted first.
- **A ticket that fires a part** (a take-profit of half): the note's `xn` would need the units (3.3).
- **A default in steps** (a liquidation with a cut, the goal's fifth row): its own paper, after P1 and P2.
- **No run on a node** (section 6 lets P1 run on testnet-10 before run W3).

**What the founder decides** (each with the recommendation taken here):

1. **The other side's line is checked on the whole leg at the stated price, not on what stays.** A part that leaves the
   other side below its line on the whole leg is answered wrong (the stater liquidates instead), though what stays would
   hold it. Recommended: keep; it is what holds a lied part to the gain at that line (5.26 KAS at the most here, with
   one base unit left, break-even 0.725: review IR16-3; against a lied close's 10).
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

## As built, the corrections of review IR16

Branch `par/ir16`, over `ab16909` (review IR16 on `b564d75`, parts on the 183 form merged with the corrections of review
IR15). The review (docs/audit/REVIEW-IR16-parts-183.md) found two medium and four low; each is closed below. One script
changed (`KpfBiAnswerWithdraw`), the model (`bilateral.rs`), the tool (`position withdraw`, `position exit --units`,
`statement apply`), the loop (`bwatch.rs`, job settle) and the tests. No node was used. Where this section and the
sections above differ, this section is the fact. Marks on numbers as at the top of this page; the book is section 3.4's
(A long 10 at 10 against B, 10 KAS each, the maintenance 5 %, the tolerance 0.5 %, the bond rate 10 %, the dispute
period 600 DAA, the max delay 100) unless said.

### IR16-1 (medium): a side below its own line does not withdraw, nor part

**The rule.** `KpfBiAnswerWithdraw` answers a withdrawal wrong where its stater stands below its own line on the whole
leg at the prices stated: its due below the maintenance less the tolerance of its notional, rounded up, with what it
keeps whole less what the pot (where it is A) or A's margin (where it is B) could not pay it. That is the liquidation's
own test of that side (`KpfBiAnswerClose`), so a side the other side may liquidate does not withdraw; decision 1
applied to the stater, the mirror of the other side's line, which the answer already held. The model the same
(`Bilateral::below_line`, `line_at`; `take_end_right`, `take_cut`), and `position withdraw` and `position exit --units`
refuse it before anything is signed, saying the side's due and its line.

**A plain withdrawal has no such hole, and its verdicts do not change.** A withdrawal with no cut takes out a payment
(`KpfBiState` refuses one of nothing, P1's `the_cuts_edges`), and the floor (the maintenance and the tolerance, at or
above the line) is held to the side's due: a side below its line has its floor at its due, so any payment is wrong by
the floor. The new test is the same verdict there. Only a part, whose amount may be nothing, needed it.

**Numbers** (m, `auditIR16_part.rs`, `ir16_1_a_side_below_its_line_is_answered_wrong`). At 9.05 A's due is 0.5 KAS
and its line 4.0725. As built its part of 9 units with nothing out was RIGHT and then held B's liquidation off (A closed
alone for its 0.5 KAS); now the model refuses it, B's loop at the committee's 9.05 disputes its point 0, and it is
answered WRONG at the engine (RIGHT refused); B's liquidation of A at 9.05 stands, A paid nothing, B 19.5475 KAS and the
fee 0.4525. A plain withdrawal of 0.1 KAS by A there is WRONG, as before. The line exactly, at the engine, each side's
part of 9 units with nothing out:

| Side | At its line | RIGHT there | A sompi of price past it | WRONG there |
|---|---|---|---|---|
| A (long) | 9.42408377 (its due 4.2408377 KAS, its line to the sompi) | yes | 9.42408376 | yes |
| B (short) | 10.52631578 (its due 4.7368422 KAS, its line 4.73684211) | yes | 10.52631579 | yes |

**What else the review found the right statement did.** It held the liquidation off for the statement's life, and let
a losing side end the winner's tickets with no margin to spare. Both need a side not below its line now. A side between
its line and its floor (the dead band, 1 % of the notional at these terms) may still part with nothing out: nobody may
liquidate it there, and a part is how it reduces its leg (the goal's fifth row). Its statement holds the position for
its life, as any statement of a side with margin does, and ends the other side's tickets at the cost of a statement
and its bond, once per 2,601 DAA of its time (2.2 (D), as any withdrawal of the counterparty's). The close's own rule
(the maintenance and the tolerance) would refuse the dead band too: question 1 below.

### IR16-2 (medium): the other side withdraws what the part freed, before the stater may state again

**Not changed: the bond.** A part scales both counter margins, the floor of each side's bond (T29-7, T29-12), and the
stater may take its margin down to its floor on what stays; the other side's margin stays whole. So after A's honest
part of 9 units at 10 taking out all above its floor (9.45 KAS), A's next statement stakes 0.2 KAS, as built.

**Built: said, and withdrawn.**

- `position exit --units` and `position withdraw --cut` say, before signing, the other side's margin that stays, what
  the part frees of it and the bond the stater's next false close stakes against it (`THE OTHER SIDE'S MARGIN`).
  `statement apply` of a part says both sides' bonds against the other's margin, what the side that did not part may
  withdraw, and by when (the stater's time).
- The loop keeps each part of the counterparty's it sees stated on a watched position (its state's `parts`). Once the
  position it writes is in the folder, the side's own loop, job settle (on by default where the loop holds the keys),
  withdraws what the part freed of the side's margin (`Bilateral::part_freed`: the margin less its share of what
  stays, `ceil(m (n - u) / n)`, so that the side keeps the margin it had a unit), no more than what is above its floor
  there, at its feed's newest grid reading moved against it by the spread (as a liquidation's), held to `--bond-max`.
  A loop without the job or the key (a delegate) says it as an alarm, with the amount and the time.
- **The window.** The part's statement writes the stater's time `t0 + 2,601`; the other side's time is raised to `t0`
  and 2 (its parity kept). The part is applied from `t0 + 600`; the withdrawal is stated at the next grid time after the
  loop reads the position, and while it stands nobody else states on the position. In the book: the part at 6,500,
  applied from 7,100, B's withdrawal at 7,200, A's own time 9,101 (its grid time 9,200): about 2,000 DAA, 200 s, from
  the apply to land it.

**Why what the part freed, and not all above the floor** (the review's words). A part does not change the ratio of the
other side's margin to the leg; withdrawing what it freed brings back the ratio of before the part, so the break-even of
the stater's next false close is no higher than before it, or than after a plain withdrawal of the stater's (each bond
and each take scale with the leg). All above the floor would bring it lower still but leave the side 1 % of the
notional above its line (5.5 % against 4.5 %), for the counterparty's liquidation, by an act the side did not choose.
Question 2 below.

**Numbers** (m, `ir16_2_the_other_side_withdraws_what_the_part_freed`, every step at the engine):

| A's next false close (at 20), taking B's margin | A's margin | B's margin | Bond | Break-even |
|---|---|---|---|---|
| on the position as matched | 10 | 10 | 2 KAS | 0.833 |
| after a plain withdrawal of all above A's floor at 10 | 5.5 | 10 | 1.1 KAS | 0.901 |
| after A's part of 9 units, as built | 0.55 | 10 | 0.2 KAS | 0.980 |
| after the part and B's withdrawal of what it freed (9 KAS) | 0.55 | 1 | 0.2 KAS | **0.833** |

At the command line (m, `parts_cli.rs`, `a_part_of_side_b_and_what_it_freed_of_a`; 20 KAS each): B's part of 4 at 9.8
takes out 18.766 KAS; A's 18 KAS stay and B's next false close stakes 0.6468 KAS; A's own loop withdraws 7.2 KAS at
9.78824 (the reading of 9.8 moved against A by 12 basis points) at 31,700, B's time being 33,601.

**The bond floored by the other side's margin: weighed, not built.** In `KpfBiState` it is cheap: the lesser margin
replaced by the other side's, 3,147 → 3,096 bytes (m, compiled). It would give every statement a break-even of 0.833
against the other side's whole margin, after a part or a net alike. Not built, because it changes the rule the bond is
built on (review T29: what a side adds to its own margin moves no bond, so that neither side is asked more than twice
the rate of its own margin to state or to dispute): the other side could raise the stater's bond at will by an addition
(B adds 90 KAS to its 10; A's close, withdrawal or liquidation of B then stakes 20 KAS where it staked 2), holding off a
side's own close and liquidation, and it moves every statement's bond and every pin of them, not only after a part.
Review T32-5's lasting answer, step 4's bond (a share of what a statement pays its stater beyond its margin), serves
nets and parts alike: question 3 below.

### IR16-3 (low): the most a lied part nets

The page's numbers are corrected in place (section 0, 3.4, P1's table and its decision 1): a lied part that leaves one
base unit nets 5.26315779 KAS, the gain at B's line less a sompi (break-even 0.725), not 4.68; never past a lied close's
10 (0.833). The whole table is now run at the engine (m, `ir16_3_the_lied_part_table_at_the_engine_to_one_base_unit`):
each row's part stated and applied, what stays liquidated by B at the truth, what A is paid read from the transactions.

| Left | A takes out | Back | Net | Break-even |
|---|---|---|---|---|
| 5 units | 12.36842096 | 0 | 2.36842096 | 0.542 |
| 2 units | 14.10526306 | 0 | 4.10526306 | 0.672 |
| 1 unit | 14.68421043 | 0 | 4.68421043 | 0.701 |
| 1 base unit | 15.26315779 | 0 | 5.26315779 | 0.725 |

### IR16-4 (low): which offered side ends when

The ticket table of "As built, parts on the 183 form (P1)" and 3.6 are corrected in place: the stater's own offered side
ends when the part is stated, whatever becomes of it, as its ticket does (its note binds the offering side's own time,
which the statement writes into the position it binds); the other side's when the part is applied. The tool's
`TICKETS` line says the same.

### IR16-5 (low): the default amount below the least payment

With no `--amount` (all above the floor on what stays, or that less `--leave`), where that is above nothing and below
0.1 KAS, `position exit --units` and `position withdraw --cut` take nothing out and say so, where they were refused (m,
`parts_cli.rs`: A cuts 1 of 10 at 8.455, 20 KAS each, its due 4.55 KAS and its floor on 9 units 4.5: 0.05 KAS is no
payment; the part with nothing out is stated). `--amount` below the least and above nothing is still refused. The
review's own book (4 of 10 at 9.31) is now refused for IR16-1: A stands below its line there (its due 3.1, its line
4.1895); in the model the case is A's 1 of 10 at 9.47 (all above its floor 0.01235 KAS), m,
`ir16_5_below_the_least_the_part_takes_nothing_out`.

### IR16-6 (low): the tests

| Asked | Done |
|---|---|
| a part of side B | `ir16_checked_a_part_by_side_b_at_its_floor` (engine, kept); `parts_cli.rs`, `a_part_of_side_b_and_what_it_freed_of_a` (the tool, its apply, the other side's loop) |
| a part of a side below its line | `ir16_1_a_side_below_its_line_is_answered_wrong` (engine: the review's book and each side's line to the sompi); `parts_cli.rs`, `the_refusals` (the tool refuses it by either command, and a plain withdrawal) |
| the bond after a part | `ir16_2_the_other_side_withdraws_what_the_part_freed` (engine) |
| the loop sending a dispute | `the_loop_applies_a_part_and_disputes_a_lied_one`: the disputed statement it sends is written, point 2 of the lied part |
| the lied-part table at the engine to one base unit | `ir16_3_the_lied_part_table_at_the_engine_to_one_base_unit` |
| a fee leg refused at the engine | `ir16_6_a_part_of_a_fee_leg_is_refused_by_kpf_bi_state`: a position of one fee leg from `bilateral_match_fee`; the cut said with the form of 201 bytes refused by `KpfBiState`, its plain withdrawal taken |
| the stacks pinned exactly | `sizes_and_stacks_p1` and `ir16_sizes_and_stacks`, `assert_eq` |

### Bytes and stacks

| Script | Bytes before → after | The review's estimate | Deepest stack before → after (of 244; budget 230) |
|---|---|---|---|
| `KpfBiAnswerWithdraw` | 2,820 → 2,894 (+74) | +40 | 120 → 121 |
| `KpfBiState` | 3,147 (unchanged) | | 122 (unchanged) |
| `KpfStmtApply` | 1,579 (unchanged) | | 71 |

The first writing, the stater's test in an `if` of its own beside the other side's, was 2,953: a variable reassigned
inside an `if` costs the bindings above it, and `ok` is deep; the two tests share one `if` now. Of the +74, 35 are the
clamp of what the stater keeps whole, which no live leg uses (no option leg is written on the live forms); kept so that
the test is exactly the liquidation's. An answer of a withdrawal's end is 74 bytes longer, 0.000148 KAS at the relay
floor; a statement does not change.

### The pins

`either_engine.rs`, from the fresh compile (`cargo run -p kpf-artifacts -- check`: pinned artifacts match a fresh
compile):

| Pin | Old | New |
|---|---|---|
| the 183 manifest | 89f8928b | d159e22c |
| the live library's first 29 | 6cc2d2f4 | 3bc45c9c |
| all 59 | f64dab83 | b1a45cb2 |
| its genesis's id | 0ae77c5f | dbae7d20 |
| its registry's id | 69bd4b49 | b15f41dc |
| the library written before: its first 94 | 345d8b6e | a73f26a5 |
| all 124 | fc4e643e | dcbabd08 |
| its genesis's id | 7f9088bc | a061aee8 |
| its registry's id | 40d6f3d3 | b308a912 |
| `KpfBiAnswerWithdraw`'s size among the fourteen and step 2's five (`bilateral_fee.rs`, `bilateral_legs.rs`, `bilateral_step2.rs`) | 2,820 | 2,894 |
| the deepest stacks (`auditP1_part.rs`, `auditIR16_part.rs`; bounded by 230 before, now `assert_eq`) | | `KpfBiState` 122, `KpfBiAnswerWithdraw` 121, `KpfStmtApply` 71 |

Unchanged: the 249 manifest (`e8e6fec5`), the default library's (`a240b3ef`), the 171 family's (`c13cce4d`), and a late
round's fees (`bilateral_step2.rs`: `KpfBiState`, which a statement carries, did not change). **The genesis** does not
move in size or mass (an output holds a script's hash): 71 outputs, 6,356 bytes, 254,523 grams of a block's 500,000 at
the fixtures' 11 KAS a copy, 399,981 at the tool's least copy, which stays 7 KAS; the library written before, 12,011
bytes and 490,874 grams.

### Tests

- `crates/kpf-protocol/tests/auditIR16_part.rs`, 8 tests (it had 6, four AS BUILT and two Checked): the four AS BUILT
  turned into tests of the corrected behaviour (`ir16_1_a_side_below_its_line_is_answered_wrong`,
  `ir16_2_the_other_side_withdraws_what_the_part_freed`, `ir16_3_the_lied_part_table_at_the_engine_to_one_base_unit`,
  `ir16_5_below_the_least_the_part_takes_nothing_out`), `ir16_6_a_part_of_a_fee_leg_is_refused_by_kpf_bi_state` and
  `ir16_sizes_and_stacks` new, the two Checked kept. 8 passed:
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR16_part`.
- `crates/kpf-protocol/tests/auditP1_part.rs`: `sizes_and_stacks_p1` pins the stacks exactly. 9 passed:
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditP1_part`.
- `crates/kpf-cli/tests/parts_cli.rs`, 5 tests (it had 4): the told lines (IR16-2, IR16-4) and the default amount below
  the least (IR16-5) in `a_part_by_position_withdraw_and_position_exit`; a side below its line refused by either command
  and a plain withdrawal (IR16-1) in `the_refusals`; the loop's dispute sent in
  `the_loop_applies_a_part_and_disputes_a_lied_one`; `a_part_of_side_b_and_what_it_freed_of_a` new. 5 passed:
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_cli`.
- Pins moved in `either_engine.rs` (29 passed), `bilateral_step2.rs` (35), `bilateral_fee.rs` (7) and `bilateral_legs.rs`
  (36).
- Every default test binary of the two crates, one at a time, each crate's library and each of its tests as
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p <crate> --test <name>`: `kpf-protocol` 84 binaries, 767 tests; `kpf-cli`
  39 binaries, 241 tests; all passed (1,008 tests).

### For P2

A part on the 249 form (`KpfBiAnswerWithdrawBehind`, not built) carries the stater's line as here: its floor is held
to the due as this answer's was (`if (floor > due)`), so a part with nothing taken out by a side in the position below
its line would be right there too. A mark with no cut is not this case: it takes nothing out only where the side won
at least the least a settle takes, and it moves no exposure. The bond after a part, and the other side's withdrawal of
what the part freed where that side is in the position, carry over the same way.

### What the founder decides (each with the recommendation taken here)

1. **The stater's line, or the close's rule.** A part is answered wrong where its stater is below its maintenance less
   the tolerance (the line, as built), not where it is below the maintenance and the tolerance (the rule a close alone
   is held to). Recommended: the line. Between the two nobody may liquidate the side, and a part is how it reduces its
   leg; what the dead band keeps is that its statement holds the position for its life and ends the other side's
   tickets once per 2,601 DAA of its time, as any statement does. The close's rule would cost about the same bytes (e).
2. **What the other side's loop withdraws after a part: what the part freed** (its margin a unit kept), not all above
   its floor (the review's words). Recommended: what the part freed; it brings the break-even back to what it was
   before the part, and leaves the side's own cushion where it put it. The rest is the side's to withdraw by hand.
3. **The bond floored by the other side's margin is not built** (3,096 bytes, cheaper than as built, but an addition
   of one side's would raise the other's bond at will). Recommended: not built; review T32-5's step 4 bond is the
   lasting answer for nets and parts alike.
4. **The withdrawal rides on the job settle**, on by default for the participant's own loop and never a delegate's (it
   is a statement of the side's own key). Recommended: keep; a delegate alarms with the amount and the time.

## As built, parts on the 249 form (P2)

Branch `par/parts2`, over `b44f181` (marks with both sides behind and the corrections of review IR17 merged). Section 6,
item 4: a part on the 249 form, one leg, with a holding fee or without, in all three cells, as the founder decided
(section 8, questions 2, 3 and 4, taken as recommended). Where this section and the design above differ, this section is
the fact. No node was used. Marks on numbers as at the top of this page; the book is section 3.4's unless said.

**What a part is, as built.** A mark (kind 2) by a side of its own side, by its key, that also cuts the position's one
leg by u of its n units, 1 to n - 1 (`said`'s 108..116, as on the 183 form): the whole leg's gain to the statement's time
is settled where each side keeps its margin, exactly as a mark settles it; the leg goes on with n - u units at the row's
price (a fee leg's clock moved by the whole ticks to `t0`, as the row's second chain moves it); both counter margins scale
to (n - u) / n rounded up (`cut_scaled`, P1's rule); a side in the position takes out nothing or a payment up to what is
above its floor on what stays, a side behind nothing. **Every reserve behind takes the piece out at the new entry, as a
payer takes a leg out**: its row's units and gross less u, its entries less the piece's notional (rounded down), the
ledger's gross less u, its basis less the piece's notional (a long's rounded down, a short's up) and less the piece's
fee's bound where that reserve pays the fee, and `F` less the piece's floor (rounded down, with that bound). The paying
reserve's test is the mark's (IR11-2's other rows, IR15-1's move) with `F` so: the leg's floor at n - u units. Where it
fails, the part is given back as a mark is (the stater's time `t0 + 701`, the reserves as they were, the bond back) and
the side closes whole from the next grid time. A side behind that lost may part too: its own reserve pays the other side
the whole leg's move first.

**Each cell, built** (m, `auditP2_part_behind.rs`):

| Cell | Who parts | Built | Shown at the engine |
|---|---|---|---|
| (a) a side in the position, the other behind | the side in the position (A long, or B short: either way round) | yes, with a holding fee or without | A parts 4 of 10 at 12 taking out 26.04 of its 30 (its floor on 6 units at 12, 3.96): R pays 20; B parts 5 at 8 against RA |
| (b) the same | the side behind (its gain into its reserve, or its loss from it) | yes, with a holding fee or without | B parts 4 at 8 (20 into W); B parts 4 at 12, having lost (W pays A 20) |
| (c) both behind | either side behind (a gain or a loss) | yes, with a holding fee or without | A parts 4 at 12 (RB pays RA 20, both lose the piece); B at 7; a fee the long pays, its bound on the piece (6 KAS) out of RA |

**The stack did not ask for a note of kind 33** (3.3's fallback past about 210): the piece is written in a block of its
own in the apply, whose items leave the stack at its end, so the apply's deepest stack stayed at 185 (the first writing,
the piece's numbers at the function's scope and written with the reserve, asked 208; measured with the compiler's own
analysis, the entry padded until refused, and then at the engine). **Fee legs fit**: the piece's bound is a few items in
the same block.

**The scripts** (four changed, none new; compiled bytes, version 1; the deepest stack each asked at the engine, of the
engine's 244 and the project's budget of 230; m, `auditP2_part_behind.rs`, `sizes_and_stacks`):

| Script | Bytes before → after | 3.3's estimate, mine / four times | Stack before → after |
|---|---|---|---|
| `KpfBiStateBehind` | 3,542 → 3,994 (+452) | +250 / +1,000 | 116 → 118 |
| `KpfBiAnswerWithdrawBehind` | 2,617 → 3,139 (+522) | +350 / +1,400 | 109 → 113 |
| `KpfBiApplyWithdrawBehind` | 5,554 → 6,115 (+561) | +300 / +1,200 | 185 → 185 |
| `KpfResSettleBilateral` | 2,149 → 2,672 (+523) | (not counted in 3.3) | 151 → 153 |
| **all four** | **+2,058** | +900 / +3,600 for the first three | every one within 230 |

- `KpfBiStateBehind`, kind 2 with a cut: `form` is the terms and the one leg (201 bytes, 219 with its holding fee and its
  clock), whose chain from 32 zero bytes is the root; 0 < u < n; the position after has the cut leg's chain, built here
  from the leg and the row's price (a fee leg's clock moved by the whole ticks counted from its clock to `t0`, 1,000,000
  at the most), and the asks at 121 and 130 scaled. The bond is the mark's (E2), unchanged.
- `KpfBiAnswerWithdrawBehind`: `root` is the root (32 bytes) or, of a part, the one leg. A stater in the position is not
  below its own line on the whole leg at the price (review IR16-1, below), and keeps its floor on what stays: the
  maintenance and the tolerance of the n - u units at the row's price (at the leg's limit where above), rounded up, or
  the counter margin asked of it scaled, where that is more, no more than its due. A part has no least gain (it may take
  nothing out whatever the gain); the other side's line, where the side behind states, stays on the whole leg. The
  outputs are the cut leg's chain and both asks scaled.
- `KpfBiApplyWithdrawBehind.apply`: the cut read from `said` (none where it is the leg's size or more: no statement says
  so, and a row that does not say the leg's move gives the part back anyway); the piece's floor out of `F` before the
  free coins are counted; the piece out of the reserve shown (a block). `back` is unchanged.
- `KpfResSettleBilateral.settle` (cell c): in its applied branch, the same piece out of the receiving reserve. It decides
  by the position the apply writes, as before (a part's position after differs from the given-back one as a mark's does).

**The stater's line (review IR16-1) on this form.** "For P2" above foresaw it: the answer held the floor to the due
(`if (floor > due)`), so a part with nothing out by a side in the position below its line was right. **The same hole
exists for a plain mark, in one corner**: a mark that takes nothing out must settle a gain of at least the least, and a
side in the position with a gain is above its line, unless a holding fee it pays nets a large gain by the price (a long
paying a fee, the price far up). Measured (m, `a_stater_below_its_line_is_answered_wrong`): A long 10 at 10 with 5 KAS
paying 50 bp a day, 195 days on at 20: its gain 100 by the price less 97.5 of fee, 2.5 KAS; its due 7.5 below its line of
9; its settle was RIGHT, now WRONG. The check is now in the answer for both (the liquidation's own test of that side,
`KpfBiAnswerCloseBehind`'s `mine < lo`), the model the same (`Either::mark_line`, `mark_floor`, `mark_end_right`,
`mark_max_cut`), and `position withdraw`, `position exit --units` and `position mark --cut` refuse it before anything is
signed. A part by A long 10 at 10 with 5 KAS at 9.5 (its due 0, its line 4.275) is answered WRONG (RIGHT refused); at
A's line to the sompi (9.94764398) RIGHT, a sompi of price past it WRONG.

**Safety, as built** (3.4; c with BigInt in `node` from the rules, and m at the engine,
`a_lied_part_is_answered_wrong_and_nets_no_more_than_a_lied_close`: each part stated at the lie, applied undisputed, what
stays liquidated by B at the truth, what A is paid read from the transactions). A long 10 at 10 with 10 KAS against B
behind R (100 KAS), the truth 10, the lie 13, the bond 6 KAS:

| Units left | A's floor at 13 | A takes out | Back | Net to the liar | Break-even |
|---|---|---|---|---|---|
| 10 (a mark, no cut) | 7.15 | 32.85 | 0 | 22.85 | 0.792 |
| 5 | 3.575 | 36.425 | 0 | 26.425 | 0.815 |
| 2 | 1.43 | 38.57 | 0 | 28.57 | 0.826 |
| 1 | 0.715 | 39.285 | 0 | 29.285 | 0.830 |
| 1 base unit | 0.00000001 | 39.99999999 | 0 | 29.99999999 | 0.833 less a hair |
| a lied close | | | | 30 | 0.833 |

Section 3.4's numbers hold to the sompi. **A lied part nets toward a lied close, never past it.** Said here first: **a
side behind's lied part frees from its reserve's keep the lied gain on the cut units**, which a mark of its leaves
locked (4.1 of docs/DESIGN-MARK-LIVE.md: "a side behind cannot withdraw a gain it banked while the leg is open"): the piece
leaves its row and its basis at the lied price, so its owner may withdraw the lie's move on the u cut units, u/n of the
whole (c): in cell (c), B behind lying at 7 against RA (the bond 6 KAS), 15 KAS with 5 of 10 cut (0.714), 27 with 9
(0.818), 29.99999997 with one base unit left (0.833 less a hair), against B's lied close at 7, 30 (0.833); in cell (b), B
behind W lying as far as A's line allows (9.42408377, A with 10 KAS: 5.759 KAS, the bond 1 KAS), 5.18 with 9 cut
(0.838), against B's own lied close of the same position, A's whole 10 KAS at the bond of 1 (0.909). Never past the same
stater's lied close: a close frees the whole leg, a part u/n of it. Disputed as any mark (its price one-sided; the
counterparty's loop disputes it, `the_loop_applies_disputes_and_withdraws_what_a_part_freed`).

**Telescoping** (m, every cell): a part of u at x then a close at x' against a close alone at x', on two positions alike;
every reserve ends with no row or floor and, in round numbers, no basis (with numbers that round a short's reserve
keeps a sompi of basis a piece and a sompi a close, high and never low, which its owner's withdrawal takes once no row
keeps a unit: review IR19-4), and holds what the close alone leaves it, less (or more) exactly what its
side would have gained on the u cut units from x to x' (the leg's arithmetic, rounded down each); at the part's price the
same to the sompi; a fee leg by exactly the cut units' fee from the part to the close, each statement rounding up.

**Costs** (m): a part's statement of one side behind 6,070 bytes, its fee 0.01214 KAS at the relay floor (the tool's
dry run); its apply with one reserve 8,883 bytes (compute mass 12,313, transient mass 35,532, storage mass 6,499), with
both reserves 13,651 bytes (compute 18,221, transient 54,604, storage 30,141); every statement of this form is 452 bytes
longer, whatever it states.

**The model** (`either.rs`): `Marked::cut`; `Either::part_refusal`, `mark_next_cut` (`mark_next` is it with no cut),
`parted_by` (`marked_by` is it with no cut), `mark_max_cut`, `mark_line`, `mark_floor`; `mark_outs` writes the cut leg's
chain; `mark_refusal` and `mark_end_right` read the cut; `part_piece`, `piece_out`, `mark_test_cut` (`mark_test_fee` is it
with no cut) and `mark_settle_cut` (`mark_settle_fee` likewise); `mark_applied` and `mark_applied_both` pass the cut. **The
builders** (`either_build.rs`): `part_behind` (`mark_behind` is it with no cut); `state_behind_note` shows the leg in the
form where `said` cuts; `answer_withdraw_behind` shows the leg at `root` of a part.

**The tool.** `position exit --units N` of a position of this form is the side's own part: `position withdraw --cut N` of
a side in the position (`--amount KAS`, which may be 0, or `--leave KAS`; else all above its floor on what stays, nothing
where that is below 0.1 KAS: IR16-5) and `position mark --cut N` of a side behind (nothing out); with both sides behind
`position mark --side a|b --cut N` with both reserves and the companion's copy. Told before it is signed: the units cut
and kept and their price, A's gain on the whole leg, what is taken out and the most, the floor on what stays, the counter
margins before and after, **each reserve behind before and after** (its floors, its row's units and entries, what it
holds, as the apply would write it now), which tickets end (P1's table), and, where the side that does not part is in the
position, what the part frees of its margin and what a false close of the stater's then stakes against it (IR16-2).
Refused before anything is signed: a cut of all or none, more than what is above the floor, a side below its own line
(IR16-1: a part and a plain mark), an amount by a side behind, a part the reserve that pays would not pay now (or the
receiving one would not take), `--force` and `--no-wait` (of the 183 form). `statement apply` of a part says the leg and
counter margins it goes on with, each reserve's floors and gross before and after, and what the other side may withdraw
and by when.

**The loop and the Indexer.** A part is judged, disputed, applied or given back as any mark (its end by
`mark_end_right`, its price one-sided, its apply by `mark_applied` / `mark_applied_both`, the reader of an apply by
`mark_next_cut`, `mark_test_cut` and `mark_settle_cut`). **The other side's withdrawal of what a part freed (IR16-2) on
this form**: where a side behind parts and the other side is in the position and watched, the loop keeps the part (its
state's `parts`) and, once the position it writes is in the folder, the side's own loop (job settle) withdraws what the
part freed of its margin (`part_freed`, its margin a unit kept, no more than what is above its floor) by a mark of its
own (`position withdraw --amount`, the reserve behind read from the folder), at its feed's newest grid reading moved
against it by the spread, held to `--bond-max`; without the job or the key, an alarm with the amount and the time. Where
the stater is the side in the position, its counterparty is behind: its reserve's floor fell by the piece's, and a
statement's bond does not read a margin it does not have. The Indexer (`registry sync`) rebuilds the part's statement
(the cut read from the chain), the position after it and the reserve after it.

**Which tickets end, and why**: P1's table holds as it is (a part is a mark, and an applied mark ends both sides'
tickets: docs/DESIGN-MARK-LIVE.md, IR15-4).

**The pins** (`either_engine.rs`, from the fresh compile; `cargo run -p kpf-artifacts -- check`: pinned artifacts match a
fresh compile):

| Pin | Old | New |
|---|---|---|
| the 249 manifest | 9bcdae96 | 8aa0108b |
| the live library: all 60 | fc326812 | bfe23f9d |
| its genesis's id | 0aba21b9 | c0fcfbd9 |
| its registry's id | 1d1559c8 | 6dd6160c |
| the library written before: all 124 | ca5b1cd5 | dbd024ef |
| its genesis's id | 3751e40b | 7bbabae2 |
| its registry's id | e5ef43cf | 56619350 |
| the four scripts' sizes (`either_engine.rs`, `auditM1_mark.rs`, `auditM2_fee_mark.rs`, `auditM3_both_behind.rs`) | 3,542, 2,617, 5,554, 2,149 | 3,994, 3,139, 6,115, 2,672 |
| the companion's deepest stack (`auditM3_both_behind.rs`, `auditIR17_both_behind.rs`) | 151 | 153 |

Unchanged: the first 29 (`3bc45c9c`), the first 94 (`a73f26a5`), the 183 manifest (`d159e22c`), the default manifest,
the 171 family's, the apply's stack pins (185). **The genesis** does not move in size or mass (an output holds a script's
hash): 72 outputs, 6,443 bytes, 258,159 grams of a block's 500,000 at the fixtures' 11 KAS a copy, 405,695 at the tool's
least copy, which stays **7 KAS**; the library written before, 12,011 bytes and 490,874 grams.

**Tests.**

- `crates/kpf-protocol/tests/auditP2_part_behind.rs`, 12 tests at the engine: each cell either way round, a part then a
  close telescoping against a close alone (`cell_a_a_part_by_the_side_in_the_position_telescopes`,
  `cell_a_the_other_way_round_a_short_in_the_position_parts`, `cell_b_a_part_by_the_side_behind`,
  `cell_c_both_behind_parts`, with a fee leg); `fee_legs_with_one_side_behind`; `every_line_a_sompi_off_is_refused` (the
  apply's and the companion's outputs, each reserve's held, basis, floors, the row's units, gross and entries, a sompi or
  a unit each way, and the piece left in the row); `the_cuts_edges` (1 and n - 1 applied; n, n + 1 and -1 refused by
  `KpfBiStateBehind`; the root shown in place of the leg refused; a part's outputs under a mark's `said` refused);
  `a_lied_part_is_answered_wrong_and_nets_no_more_than_a_lied_close` (the committee's citation; the table above at the
  engine); `a_stater_below_its_line_is_answered_wrong` (a part, the line to the sompi, and the plain mark's corner);
  `the_paying_reserve_failing_gives_the_part_back` (R of 22: given back, the side closes whole; R of 24: the mark given
  back, the part applied); `random_books_keep_their_floors` (6,000 random books of every cell: `held - owed >= F` in every
  reserve, the row less exactly the cut, the floors above those of what stays); `sizes_and_stacks`. Run with
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditP2_part_behind`.
- `crates/kpf-cli/tests/parts_behind_cli.rs`, 5 tests at the command line: `a_part_by_either_side_with_one_behind`,
  `the_refusals`, `a_part_of_both_behind`, `the_loop_applies_disputes_and_withdraws_what_a_part_freed` (A's own loop
  applies its part; B's loop disputes a lied one at its price; A's own loop withdraws what B's part freed, 4 KAS, by a
  mark at 8.9892, before B may state again at DAA 33601; an alarm without the job),
  `the_indexer_rebuilds_the_position_and_the_reserve_after_a_part`. Run with
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_behind_cli`.
- `crates/kpf-cli/tests/parts_cli.rs`: `the_refusals` no longer finds the 249 form's part not built; it refuses a flag of
  the other form on each.
- Pins moved in `either_engine.rs`, `auditM1_mark.rs`, `auditM2_fee_mark.rs`, `auditM3_both_behind.rs` and
  `auditIR17_both_behind.rs`.
- Every default test binary of the two crates, one at a time, each crate's library and each of its tests as
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p <crate> --test <name>`: `kpf-protocol` 87 binaries, 795 tests; `kpf-cli` 42
  binaries, 252 tests; all passed (1,047 tests). The first run found one: `help_cli` (the help named `--settle-script` of
  `position exit`, which the exit's flags did not take: added); run again, it and the binaries before it passed. The
  pinned artifacts match a fresh compile.

**Not built:**

- **Several legs**: a part cuts the one leg; a position of several is closed whole or netted first (as on 183).
- **A ticket that fires a part** (a take-profit of half): the note's `xn` would need the units (3.3).
- **A default in steps** (a liquidation with a cut, the goal's fifth row): its own paper.
- **A part's piece by a note of kind 33**: not needed (the stack did not ask for it).
- **A part signed by both sides**: as a mark (DESIGN-MARK-LIVE, question 7: not now).
- **No run on a node**: section 6's run W3 takes marks and parts on the 249 form together.

**What the founder decides** (each built as recommended; the others are alternatives):

1. **A side behind that lost may part**, its own reserve paying the other side the whole leg's move first (3.3's "a side
   behind that lost included"). Its bond is the position's own bound (its own reserve's ask is not staked: review
   IR17-1's class, as its lied close is). Recommended: keep; a side behind must be able to reduce its leg at a loss as
   it closes at one, and its loop's counterparty disputes a lie as it disputes a lied close. The alternative refuses it
   (a side behind cuts only a gain) and leaves it only the whole close.
2. **The paying reserve's test with the leg at n - u**: the piece's floor leaves `F` before the free coins are counted,
   so a part may apply where a mark of the same move is given back (R of 24 KAS: the mark of 20 at 12 given back, the
   part of 4 applied, 0.4 KAS free after it). Recommended: keep; after the part the reserve backs n - u units, and what
   it keeps is the floor of what stays and the same move for its other rows, the mark's rule. The alternative tests at n
   (stricter, the part given back with the mark).
3. **The stater's own line for a plain mark too** (review IR16-1's corner on this form: a fee the side in the position
   pays netting a large gain by the price). Recommended: keep; it is the liquidation's own test of that side, and an
   honest settle meets it everywhere but in that corner, where the side is the other's to liquidate. The alternative
   checks it for a part alone (+0 bytes saved: the test is shared).
4. **A side behind's lied part frees the lie's move on the cut units from its reserve's keep** (u/n of a lied mark's;
   never past the same stater's lied close: 0.818 with 9 of 10 cut in cell c against 0.833; 0.838 in cell b against
   0.909). Recommended: keep, said; it is P1's "a cut moves a lied withdrawal toward a lied close, never past it". The
   alternative (the piece's freed keep held back until the leg's close) would need the reserve to remember the cut
   units' lied part, a new number in its state.
5. **The other side's withdrawal of what a part freed is a mark of its own** (on this form a side in the position
   withdraws by a mark: it settles its gain at the reading too, and asks the reserve's test where it won). Recommended:
   keep; job settle on by default, a delegate alarms. Where the stater is the side in the position, the side behind has
   nothing to withdraw (its reserve's floor fell by the piece's).
6. **Bytes**: +2,058 over the four scripts, every statement of the form 452 bytes longer (about 0.0009 KAS at the relay
   floor). Recommended: keep; the alternative, the piece leaving by a note of kind 33 applied later by the built payer,
   costs a second transaction a part and a payer's spend of every reserve behind, and the stack did not ask for it.

## As built, the corrections of review IR19

Branch `par/ir19`, over `cd56b8e` (review IR19 on `293b0cf`, parts on the 249 form). The review
(docs/audit/REVIEW-IR19-parts-249.md) found two medium and three low; each is closed below. Six scripts changed
(`KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawBehind`, `KpfResWithdrawBilateral` on the 249 form;
`KpfBiState`, `KpfBiAnswerWithdraw` on the 183 form), the model (`bilateral.rs`, `either.rs`, `thin.rs`'s outputs), the
builders, the tool (`position withdraw`, `position exit --units`, `position mark --cut`, `statement apply`), the loop
(`bwatch.rs`, `bwatch_either.rs`: IR16-2's withdrawal removed) and the tests. No node was used. Where this section and
the sections above differ, this section is the fact. Marks on numbers as at the top of this page.

### IR19-1 (medium): only a part shows the leg

**The rule.** `KpfBiStateBehind` takes the form of the terms and the leg (201 bytes, 219 with a holding fee) of a part
alone, a statement of kind 2 whose `said` cuts (108..116 not nothing); every other statement, a plain mark, a close, a
liquidation, an exit, is shown the terms and the root (122 bytes), as before P2. So the note of an end is never written
with a leg's first 32 bytes for its root. `KpfBiState` (183) needed nothing: its ends write payments, not notes.

**Numbers** (m, `auditIR19_part_behind.rs`, `ir19_1_a_close_with_its_leg_for_a_form_is_refused`; the review's book: A
long 10 at 10 with 10 KAS, B short behind R of 100 KAS, the truth 12). B's close as the builder writes it: taken. The
same close shown the leg, with its honest note or with the note whose root is the leg's first 32 bytes: refused (as
built the second was taken and its note no payer took: A's 20 KAS never paid, R's keep 9,999,900 KAS for good). A's own
close and A's plain mark shown the leg: refused. A's part shown the leg: taken; shown the root: refused. 25 bytes (m:
the script compiled without the two `require`s in the form's branch, which are read where the length is not 122, is 25
bytes shorter).

### IR19-2 (medium): the part pays the other side its margin on the cut units

**What was wrong.** IR16-2 restored the break-even of the stater's next false close after a part (the part scales the
counter margins, the floor of every bond, and not the other side's margin) by the other side's own loop withdrawing what
the part freed. That withdrawal is a statement of the side's own key: it writes the side's own time `t0 + 2,601`, before
which neither its close nor its exit ticket is taken, and the counterparty, parting again first each time, kept the side
locked out (the review: about 22 hours for about 11 KAS).

**The options weighed** (c; two books: the 183 book of IR16, A long 10 at 10 against B with 10 KAS each, the asks 5 KAS;
the review's 249 book, A long 10 at 10 in the position with 30 KAS against B behind W, A's ask of B 5 KAS; the part A's
of 9 of 10 units on the 183 form, taking out all above its floor, and B's of 9 of 10 on the 249 form; the break-even of
the stater's next false close, taking the other side's margin, against its bond at 10 %):

| Option | 183 book | 249 book | The side's own exit | Built? |
|---|---|---|---|---|
| before the part | 0.833 | 0.968 | | |
| as built by P2, no withdrawal | 0.980 | 0.993 | | |
| IR16-2's withdrawal (as built) | 0.833 | 0.938 | held 2,601 DAA after each withdrawal; a counterparty parting in steps keeps it held | removed |
| (a) no withdrawal while the side holds a ticket | 0.980 with a ticket | 0.993 with a ticket | free; a side that withdraws by hand is held as before | no |
| (b) withdraw only where what it frees is worth more than the lock | 0.833 or 0.980 by the threshold | 0.938 or 0.993 | held where the threshold is passed; the counterparty chooses when to part, and what a stop misses in 2,601 DAA (260 s) is the price's move, which no threshold of the freed margin bounds | no |
| (c) the stater's bond floored at the counter margin before the cut, written into the position | 0.833 | 0.968 | free | no: see below |
| **(d) the part pays the other side its margin on the cut units** | **0.833** | **0.938** | **free: the side states nothing** | **yes** |

(c) needs a number the other side cannot raise by adding margin, kept from before the cut. On the 249 form, where the
stater is behind, the counter margin asked of it is its bond's floor alone, so its own part could leave it unscaled with
no new number; but on the 183 form it is also the stater's floor, which a part must scale for the stater to take its
margin out, and the 183 moving part has no free byte (the prices promised at 139 and 148 are written by the matches and
bound by an offer's note): a new number there moves the layout of every script of the form. It would also be two rules,
one a form. (d) is one rule on both forms and moves no layout; and a part is a close of u units: a close pays each side
its whole margin, a part pays the side that did not part its margin on the units that leave, the stater choosing its own
amount as before. The side's margin a unit is what it was; nothing of the side's is stated, so its time is only raised
by 2 at the apply (D, as any mark of the other side's raises it) and its close and its ticket's next placement are free
from the apply on.

**The rule, as built.** Where the side that did not state keeps its margin in the position, a part scales that margin as
it scales the counter margins: the side keeps `cut_scaled(m, n, u)`, `ceil(m (n - u) / n)` (P1's split above 2^31
units), m its margin after the part's gain at the stated price; the rest, `f = m - cut_scaled(m, n, u)`, leaves the
position and is paid to that side's key when the part is applied, where it is 0.1 KAS or more; below that it stays in
its margin. On the 183 form (`KpfBiState` writes it, `KpfBiAnswerWithdraw` answers it, `KpfStmtApply` pays it as any
entry) `f` is the statement's last entry, after the stater's amount, and no more than keeps the position at a note's
least (0.2 KAS, which `KpfBiState` asks of the position as it goes on); the position holds the amount and `f` less. On
the 249 form it is a payment only where the stater is behind and the other side in the position (cell b): a second entry
of the mark's outputs after flag 3 (flag 1, the side's key, `f`), which `KpfBiApplyWithdrawBehind` pays at the output
before the stater's when it applies the part, and not where it gives the part back; the reserves are not touched by it.
In cell (a) the other side is behind (its reserve's floor fell by the piece's), in cell (c) both are. The model:
`part_paid`, `part_paid_within` and `Bilateral::part_pays` (`bilateral.rs`), `Marked::paid` and `Outs::mark_paying`
(`either.rs`, `thin.rs`); every reader of a part's position after (`after_of`, `mark_next_cut`: `statement apply`, the
loop, the Indexer) writes the side's margin less `f`.

**The loop.** IR16-2's job (the `parts` record of the loop's state and `part_surplus` on both forms) is removed: the
part does it. A state file that holds `parts` is read as before; the record is not kept again. The tool tells before a
part is signed what stays of the other side's margin and what is paid to its key (`THE OTHER SIDE'S MARGIN (review
IR19-2)`), and `statement apply` what was paid.

**Numbers** (m; `ir19_2_a_part_pays_the_other_side_and_spends_none_of_its_time`, and on the 183 form
`auditIR16_part.rs`, `ir16_2_the_part_pays_the_other_side_what_it_freed`):

| 249 book, at the engine | A's margin | B's false close stakes | Break-even | A's own close |
|---|---|---|---|---|
| before | 30 | 1 KAS | 0.968 | |
| B parts 1 unit at 6,500; applied from 7,110, A's key paid 3 KAS | 27 | 0.9 KAS | 0.968 | taken at 7,200 (as built: refused until 9,900, then held again to 12,501) |
| B parts again at 9,200 (its own time come); A's key paid 3 KAS | 24 | 0.8 KAS | 0.968 | taken at the next grid time after the apply |

| 183 book, at the engine | B's margin | A's false close stakes | Break-even | B's own close |
|---|---|---|---|---|
| before | 10 | 2 KAS | 0.833 | |
| A parts 9 units at 10 taking out 9.45 KAS; applied, B's key paid 9 KAS (the statement's third entry; the position keeps 1.55 KAS) | 1 | 0.2 KAS | 0.833 | taken at its first grid time after the apply, 7,200, before A's own time (9,101); as built B's loop withdrew there, its own time then 9,801 |

On the 183 form the lied-part table of IR16-3 is unchanged (A's nets 2.37 to 5.26 KAS, break-even 0.542 to 0.725): what
B is paid comes out of B's own margin. B is paid 2.37, 3.79, 4.26 and 4.54 KAS in its four rows; in the last, with one
base unit left, the position's least caps it (its share alone 4.74 KAS).

**What is left.** (1) Each part of the counterparty's still ends the side's ticket once applied and holds the position
for its statement's life (about 600 DAA of every 2,601 of the stater's time): EXIT-ONE 2.2 (D)'s class, now at the cost
of cutting at least the least each time (IR19-3). (2) A part that frees less than 0.1 KAS of the side's margin pays
nothing and leaves it in the margin: with the least each part frees at least the tolerance's share of the margin, so
this is a margin below 20 KAS at a tolerance of 50 basis points; a counterparty parting the least every 2,601 DAA leaves
the leg at 61 % after 100 parts (7.2 hours, 3.7 KAS of its statements, applies and copies) with the side's margin whole:
its next false close then stakes 0.61 of the bond before the parts against the same margin. The side withdraws by hand
when it chooses (its own statement, its own time). (3) On the 183 form, where the position as it goes on would hold less
than 0.2 KAS, the side keeps up to 0.2 KAS more than its share.

### IR19-3 (low): a part's least

**The rule.** A part cuts at least the least, as a mark settles at least the least gain: `u` at least `n g / 10,000`
(the tolerance's share of the leg) and the piece worth 0.2 KAS at the price stated, rounded down. `KpfBiState` and
`KpfBiStateBehind` refuse a part below it (a part's price is the row's, which its row answer holds); the model
(`part_least_refusal`) and the tool refuse it before anything is signed and tell the least (`THE LEAST A PART CUTS`).

**Numbers** (m, `ir19_3_a_part_below_the_least_is_refused`; the review's book, the tolerance 50 basis points): the least
of 10 units at 10 is 0.05 of a unit (5,000,000 base units, 0.5 KAS); B's part of one base unit and of the least less one
refused by the model and at the engine; of the least at the entry, nothing moved, stated, RIGHT and applied, A's key
paid 0.15 KAS (its margin on the cut). A side behind that ends the other side's ticket by parts at will now cuts its own
leg by 0.5 % or more each time: after a day of its times (332 parts at 10 DAA a second) at most 19 % of it is left. At 1
KAS a unit the 0.2 KAS is the larger: 0.2 of a unit. A round costs its stater its statement, 0.01278 KAS (0.012132 as
built: every statement of the form is 282 bytes longer), the apply, 0.018012 KAS (0.017728: the payment's output), and
three copies' 0.006: 0.0368 KAS (0.0359), and the least of its leg.

### IR19-4 (low): the owner takes the sompi of basis no row keeps

**The rule.** `KpfResWithdrawBilateral` keeps nothing of a reserve's basis where no row keeps a unit (the ledger's sum
of gross units nothing). The withdrawal is taken only while the reserve owes nothing and is not called, so what claims
ask is not in the basis then, and with no leg no fee's bound is either: the basis is only the sompi a short leg's
notional, rounded up as it leaves (by a part's piece and by the payers alike), left there, which nobody is owed. The
model's `withdrawn` the same. With a leg open the basis is kept as before: high by a sompi a short piece, never low.

**Numbers** (m, `ir19_4_the_owner_takes_the_sompi_of_basis_no_row_keeps`; 10 units and 7 base units at 10.00000003, 4
units and 3 base units cut at 12.00000007, closed at 13.00000011, in cell (a) either way round and in cell (c) with a
fee the short pays, 49.97 basis points a day, ten days and five ticks on): the reserves short in the leg (R in cell (a),
RB in cell (c)) end with 2 sompi of basis, the long ones with none; every row is empty and every floor nothing; each
owner withdraws all its reserve holds at the engine (R 74.79999918 KAS, RB 269.79960122 KAS), the withdrawal's stack 50
of 244 as before. As built R's owner could take all but the 2 sompi, for good. The page's "every reserve ends with no
row, basis or floor" (P2's telescoping) is so of round numbers, and is corrected there; with numbers that round, a
short's reserve ends with a sompi a piece and a sompi a close of basis, which its owner now takes. +4 bytes.

### IR19-5 (low): the tests

| Asked | Done |
|---|---|
| the random books at the engine | `ir19_5_random_books_at_the_engine`: 48 books, each cell, a holding fee either side pays or none, units and base units, entries and prices that round, a cut from the least to n - 1, half with a second position in the leg's row: 46 stated and applied at the engine (2 refused by the model before they were stated, none given back), 14 of them paying the side in the position, 46 cutting a piece whose notional rounds; each the model's outputs, every reserve holding its floors, its row less exactly the cut, the side in the position paid exactly `part_paid` of its margin |
| a piece whose notional rounds, at the engine | `ir19_4_the_owner_takes_the_sompi_of_basis_no_row_keeps`, and 46 of the 48 random books |
| the loop sending the dispute of a lied part | `parts_behind_cli.rs`, `the_loop_applies_and_disputes_a_part_and_the_part_pays_the_other_side`: the disputed statement B's loop sends is written, point 2 of the lied part |
| decision 4's numbers at the engine | `ir19_checked_a_lied_part_takes_the_lie_on_the_cut_units_and_no_more` (the review's, kept) |
| the AS BUILT tests | turned into tests of the corrected behaviour (`ir19_1` to `ir19_4` above) |

### Bytes and stacks

| Script | Bytes before → after | Why | Deepest stack before → after (of 244; budget 230) |
|---|---|---|---|
| `KpfBiStateBehind` | 3,994 → 4,276 (+282) | IR19-1 25, IR19-2 about 120, IR19-3 137 (m: compiled without each) | 118 → 120 |
| `KpfBiAnswerWithdrawBehind` | 3,139 → 3,281 (+142) | IR19-2 | 113 → 114 |
| `KpfBiApplyWithdrawBehind` | 6,115 → 6,163 (+48) | IR19-2: the payment's output | 185 → 185 |
| `KpfResWithdrawBilateral` | 2,020 → 2,024 (+4) | IR19-4 | 50 → 50 |
| `KpfResSettleBilateral` | 2,672 (unchanged) | | 153 |
| `KpfBiState` | 3,147 → 3,418 (+271) | IR19-2 with the position's least, IR19-3 | 122 → 134 |
| `KpfBiAnswerWithdraw` | 2,894 → 3,094 (+200) | IR19-2 with the position's least | 121 → 122 |
| `KpfStmtApply` | 1,579 (unchanged) | applies a part's third entry as any payment | 71 |

The stacks are measured over every path the tests run (`auditIR19_part_behind.rs`,
`ir19_checked_stacks_on_every_path_of_a_part`, 30 paths with the side behind's end answered now among them;
`auditP1_part.rs`, `auditIR16_part.rs`, `auditP2_part_behind.rs`) and pinned exactly. Every statement of the 249 form is
282 bytes longer (a part's statement of a side behind 0.01278 KAS at the relay floor, 0.012132 before), every statement
of the 183 form 271 bytes (0.000542 KAS more: `bilateral_step2.rs`'s late rounds, 2.020256 and 0.995254 KAS, the least
bond's 0.045252); a part's apply that pays the side in the position 0.018012 KAS (0.017728). The first writing of the
183 statement, with a variable for each entry's length and `f` reassigned in two branches, was 3,469 bytes and the 249
one 4,513: the lengths are now computed (`41 * ((f + f) / (f + 1))`, 41 where `f` is something and 0 where nothing) and
`f` set once, scaled by `(side - o)` squared, which is 1 where the stater is not the side `o` and 0 where it is; the
least is held in units (`u` at least `n g / 10,000`) rather than as two notionals (209 bytes).

### The pins

`either_engine.rs`, from the fresh compile (`cargo run -p kpf-artifacts -- check`: pinned artifacts match a fresh
compile):

| Pin | Old | New |
|---|---|---|
| the 183 manifest | d159e22c | 322db3ea |
| the 249 manifest | 8aa0108b | 7c58355b |
| the live library's first 29 | 3bc45c9c | eaf984b8 |
| all 60 | bfe23f9d | 3d91427b |
| its genesis's id | c0fcfbd9 | bb536a44 |
| its registry's id | 6dd6160c | f4b5c310 |
| the library written before: its first 94 | a73f26a5 | 9175b4ca |
| all 124 | dbd024ef | cd003bc1 |
| its genesis's id | 7bbabae2 | 6e3a979f |
| its registry's id | 56619350 | 73fe6171 |
| the sizes (`either_engine.rs`, `auditM1_mark.rs`, `auditM2_fee_mark.rs`, `auditM3_both_behind.rs`, `auditP2_part_behind.rs`, `auditIR19_part_behind.rs`; `bilateral_fee.rs`, `bilateral_legs.rs`, `bilateral_step2.rs`, `auditIR16_part.rs`) | 3,994, 3,139, 6,115, 2,020; 3,147, 2,894 | 4,276, 3,281, 6,163, 2,024; 3,418, 3,094 |
| the deepest stacks (`auditP2_part_behind.rs`, `auditIR19_part_behind.rs`; `auditP1_part.rs`, `auditIR16_part.rs`) | 118, 113; 122, 121 | 120, 114; 134, 122 |
| a late round of a 183 statement at the relay floor (`bilateral_step2.rs`: a time ahead's, a late one's, the least bond's, and the own rounds) | 201,971,400; 99,471,200; 4,471,000 sompi | 54,200 more each |

Unchanged: the default manifest (`a240b3ef`), the 171 family's (`c13cce4d`). **The genesis** does not move in size or
mass (an output holds a script's hash): 72 outputs, 6,443 bytes, 258,159 grams of a block's 500,000 at the fixtures' 11
KAS a copy, 405,695 at the tool's least copy, which stays **7 KAS**; the library written before, 12,011 bytes and
490,874 grams.

**After the merge with one book a market** (docs/DESIGN-ONE-BOOK.md; the integration head at f09c0d6), the pins of the
merged compile, which are the ones in force: the 183 manifest ce4296bb (e787a2b8 of one book alone), the 249 manifest
8cc31cdb (6a654763), the live library of 55 names: its first 28 32a85284 (69e6ba0b), all 55 2d6bee11 (4ef22869), its
genesis 99e42d5b (28e299f3: 65 outputs, 5,834 bytes, 232,706 grams at 11 KAS a copy, 426,625 at the least copy of **6
KAS**, as one book left them) and its registry bdcfac99 (f8e6ee79); the list written before, of 119: its first 93
b76a43b6 (a1d71d78), all 119 4b5b0082 (51c8bf9d), its genesis d572072b (c181b0ba: 11,402 bytes, 465,419 grams) and its
registry 24704b5e (5eefe808). The scripts' sizes and stacks above do not move with the merge (one book changes the order
scripts alone); the tests of this section run on the one book's orders (`auditIR19_part_behind.rs`: one take, one
match, each order's fee).

### Tests

- `crates/kpf-protocol/tests/auditIR19_part_behind.rs`, 9 tests (it had 8, four AS BUILT and four Checked): the four AS
  BUILT turned into tests of the corrected behaviour (`ir19_1_a_close_with_its_leg_for_a_form_is_refused`,
  `ir19_2_a_part_pays_the_other_side_and_spends_none_of_its_time`, `ir19_3_a_part_below_the_least_is_refused`,
  `ir19_4_the_owner_takes_the_sompi_of_basis_no_row_keeps`), `ir19_5_random_books_at_the_engine` new, the four Checked
  kept (the stacks pinned exactly, the side behind's end answered among the paths, the four sizes and the reserve
  withdrawal's pinned). 9 passed:
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR19_part_behind`.
- `crates/kpf-protocol/tests/auditP2_part_behind.rs`, 12 tests, to the corrected behaviour: cell (b)'s part pays A 4 KAS
  (A goes on with 6 of its 10; at 12, 20 of its 50), the fee leg's 6 KAS; the cut's edges are the least (5,000,000 base
  units) and n - 1, a base unit and the least less one refused by the model and by `KpfBiStateBehind`; the helpers check
  that the side in the position is paid exactly what the model says at every apply, and the telescoping counts it in
  every cell. 12 passed: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditP2_part_behind`.
- `crates/kpf-protocol/tests/auditP1_part.rs`, 9 tests: the part pays B 3.2 KAS in the telescoping (B's side of it
  counts it); four lines more refused by `KpfBiState` (B paid a sompi more, a sompi less, nothing, or to A's key); the
  edges the least and n - 1. 9 passed: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditP1_part`.
- `crates/kpf-protocol/tests/auditIR16_part.rs`, 8 tests: `ir16_2_the_other_side_withdraws_what_the_part_freed` is
  `ir16_2_the_part_pays_the_other_side_what_it_freed` (the table above); IR16-3's nets unchanged and what B is paid
  asserted; IR16-5's part pays B 1.53 KAS; the many parts keep the pot less what each part paid, their least cuts found
  by each rule of the least. 8 passed: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR16_part`.
- `crates/kpf-cli/tests/parts_behind_cli.rs`, 5 tests: the told lines (what stays of A's margin and what is paid it, the
  least); `the_loop_applies_disputes_and_withdraws_what_a_part_freed` is
  `the_loop_applies_and_disputes_a_part_and_the_part_pays_the_other_side` (the dispute B's loop sends written, point 2
  of the lied part; B's part's two outputs and the apply paying A's key 4 KAS; A's loop, with job settle or without,
  sending nothing). 5 passed: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test parts_behind_cli`.
- `crates/kpf-cli/tests/parts_cli.rs`, 5 tests: the told lines and `statement apply`'s on the 183 form (B paid 7.2 KAS,
  its margin 10.8), the part with nothing out two entries (the position and B's);
  `a_part_of_side_b_and_what_it_freed_of_a` is `a_part_of_side_b_pays_a_what_it_freed` (the statement's three entries,
  A's 10.8 and B's next false close's 0.6468 KAS; A's loop sends nothing). 5 passed: `CARGO_BUILD_JOBS=2 cargo test
  --jobs 2 -p kpf-cli --test parts_cli`.
- Pins moved in `either_engine.rs`, `auditM1_mark.rs`, `auditM2_fee_mark.rs`, `auditM3_both_behind.rs`,
  `bilateral_fee.rs`, `bilateral_legs.rs` and `bilateral_step2.rs`.
- Every default test binary of the two crates, one at a time, each crate's library and each of its tests as
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p <crate> --test <name>`: `kpf-protocol` 88 binaries, 804 tests; `kpf-cli`
  42 binaries, 252 tests; all passed (1,056 tests). The pinned artifacts match a fresh compile. After the merge with one book a
  market: `kpf-protocol` 89 binaries, 813 tests; `kpf-cli` 43 binaries, 256 tests; all passed (1,069 tests), the pinned
  artifacts matching a fresh compile of the merge.

### What the founder decides (each with the recommendation taken here)

1. **A part pays the side that did not part its margin on the cut units** (IR19-2, option d), in place of that side's
   own withdrawal. Recommended: keep; it is IR16-2's protection with nothing stated by the side, on both forms by one
   rule, and it is what a close of the u units would pay. The alternatives: (a) leaves a side with a ticket at a
   break-even of 0.98 after a part; (c) asks a new number in both moving parts.
2. **What frees less than 0.1 KAS stays in the side's margin** (no output below a payment). Recommended: keep, said; the
   side withdraws by hand. The alternative, the rest carried in the position until it reaches a payment, needs a number
   in the position.
3. **On the 183 form the payment leaves the position a note's least** (0.2 KAS). Recommended: keep (`KpfBiState` asks
   it of every position as it goes on).
4. **A part's least** (IR19-3): the tolerance's share of the leg and 0.2 KAS of notional, on both forms. Recommended:
   keep; it costs a part of a small leg nothing it would do (a close does it whole), and it turns a side behind's parts
   at will into parts that spend its own leg. The alternative, no least, leaves EXIT-ONE 2.2 (D)'s class open to a side
   behind at 0.0359 KAS a round with nothing moved.
5. **The basis no row keeps is the owner's** (IR19-4). Recommended: keep; with no leg and nothing owed it is rounding.
6. **Only a part shows the leg** (IR19-1). Recommended: keep.
