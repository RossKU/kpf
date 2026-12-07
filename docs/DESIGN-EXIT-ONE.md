# Design: one exit, with stops anyone executes (7 December 2026)

Status: a design on paper by one protocol designer, at branch `par/exit` from `944c2ef`. Nothing compiled, run or sent
to a node; no script or source changed. `docs/PRINCIPLES.md` holds over this page. It answers the founder's decision of
7 December 2026 ("closing and selling must be one thing; put it in") and its refinement the same day ("without TP and
SL that an Executor or the counterparty processes automatically, it isn't smooth").

Marks: **(c)** computed here with `node -e` from the reference terms of `docs/ECONOMICS-AS-BUILT.md` (P183: one leg of 10
units at 10 KAS, margins 10 KAS, bond 2 KAS; P249-1: side A in the position with 10 KAS, side B behind its reserve,
bond 1 KAS; g 50 bp, maintenance 500 bp, liquidation fee 50 bp, grid and max delay 100 DAA, dispute period 600 DAA, bond
rate 1,000 bp; 5 % a day for the price's moves); **(m)** measured elsewhere, with where; **(e)** estimated; **(a)**
assumed. Ten DAA a second. Byte estimates are given twice, my reading and four times it: plan on the second.

Words: *the user* is the participant whose side exits; *the counterparty* is the participant on the other side; *an
Executor* is anyone who sends a transaction for a fee (the participant's own loop, a delegate's loop, a stranger's).

## 0. The answer first

1. **One exit object a side: the exit note.** The user signs it once. It holds a low level and a high level (a long puts
   its stop low and its take-profit high, a short the reverse; the script knows no direction), a time from which anyone
   may close at the market (the Close button's "now", or a timeout; none by default), and the fee, which is the coins it
   holds. It is the offer note that exists (`KpfOfferPlaceBilateral`, tag 31), addressed to a mark no key can sign for:
   placing, cancelling and refunding it need no new script, and no offer script can take it. The user replaces it
   (cancel and place) or cancels it at any time with its own key.
2. **Anyone executes it**: an Executor, the counterparty, the user's own loop. The executor states the user's close
   (kind 4) at a grid time t0 and spends the note in the same transaction. The state script admits it only where the
   stated price is past a level by a quarter of the tolerance (12.5 bp at g = 50), or t0 is at or after the note's
   time. The price is disputed and answered as today. Every stater but the user is held to the committee's spread in
   its own favour, and a spread is at most a quarter of the tolerance, so a stop close that stands proves the
   committee's price crossed the level (2.2). The note's coins join the stater's bond: the fee is paid with the bond
   when the close is applied, and lost with it if the close is answered wrong. This is the liquidation's machinery
   (kind 3: another stater, a price checked by disputes), opened to user-chosen levels and to any stater.
3. **The smallest change: nine scripts, none new**, about +1,000 bytes by my reading, +4,140 at four times (4.1): the
   three state scripts take the note; the three close answers stop asking a close's stater to be the side's key (the
   state scripts are the gate); the 183 form's two price answers judge for whoever states, as the 249 form's do; and
   `KpfStmtVoid` ends a stranger's late statement on the 183 form. Holding the stops in the position's bytes instead
   changes all 33 scripts that read the 183- or 249-byte forms, and setting a stop would spend the position (2.3).
4. **The Close button closes at once by the user's own statement** (today's `position close`): coins about 75 s after
   the grid time (c). It needs the bond in coins (2 KAS on P183). Two optional ways are offered beside it, and the user
   waits for neither: the counterparty's close by both (one transaction, about 4 s; no script change: written partly
   signed, completed by the counterparty's loop) and a sale at a limit (the offer that exists). "Close by anyone"
   places a note whose time is now, for a user who leaves or lacks the bond.
5. **Price risk.** A stater chooses only when to state, never an earlier price: only the present grid time lands. A
   counterparty that waits past a crossed stop gains nothing on average (the price is a martingale) but a chance at the
   liquidation fee: 0.033 KAS an hour on P183 (c), against the 0.2 KAS any Executor earns by stating at the first
   crossing. Requiring the first crossing is not recommended (2.5). The counterparty's shade is the spread at most
   (on the 183 form once its price answers judge by who states, 2.4): 10 bp on testnet, 12.5 bp at most, 0.10 to 0.125
   KAS on P183 (c), the same as its own close today.
6. **The fee**: 0.2 KAS by default, a note's least. An Executor's costs are about 0.022 KAS a close (c), so the fee is
   about nine times its costs; to the user it is 20 bp of P183's notional, 2 bp of ten times that.
7. **What waits**: `KpfBiStateBehind` changes on `par/mark` (kind 2), so its exit path is written on top of that branch;
   the offer note and the library's copies wait for the corrections of review IR10 (4.4).

## 1. What exists today

| Path | Scripts (file:line) | Who signs | Command (`crates/kpf-cli/src/`) | Ends the position |
|---|---|---|---|---|
| A side's own close (kind 4) | `KpfBiState.sil` 172-184; `KpfBiStateBehind.sil` 165-176 | the side's key, at or after the side's time | `position close` (`lib.rs` 448; `either_cmds.rs` 195) | yes, once 600 DAA pass undisputed |
| A liquidation (kind 3) | the same; `KpfBiAnswerClose.sil` 299-308; `KpfBiAnswerCloseBehind.sil` 275-280 | the other side's key | `position liquidate` | yes |
| A stranger's close of a side behind a called reserve | `KpfBiStateBehind.sil` 13-20, 178-212 | anyone, the reserve shown | `position close --reserve R` (`either_cmds.rs` 114-116) | yes |
| A close by both | `KpfBiCloseBoth.sil` 77-86; `KpfBiCloseBothBehind.sil` 1-12, 107-130 (asks no reserve) | both keys, each over the whole transaction | `position close --both`, both keys given here (`bilateral_cmds.rs` 1364-1377; `either_cmds.rs` 194); never written partly signed (`bilateral_cmds.rs` 292-301) | yes, at once |
| A hand-over | `KpfBiHandOver.sil` 7-11; `KpfBiHandOverBehind.sil` 13-21 | the leaver and the newcomer, and the stayer where a leaver is behind | `position hand-over [--partial]` | no: the side changes hands |
| An offered side, taken | `KpfOfferPlaceBilateral.sil` 151-164; `KpfOfferTakeBilateral.sil` 132-139; `KpfOfferTakeBehind.sil` 190-202, 236-240 | the leaver places; the newcomer takes alone (with the stayer where the leaver is behind) | `offer place`, `offer take`, `offer cancel`, `offer refund` (`lib.rs` 483-488) | no |
| An order | `KpfOrderPlace`/`KpfOrderMatch`; `KpfOrderPlaceBehind`/`KpfOrderMatchBehind` with the exposure rule in `KpfResTakeLeg` | its owner; a match by anyone | `order place`, `buy`, `sell` | no: it opens another position |

The facts of the brief, read again: a close is the side's own key's except anyone's close of a side behind a called
reserve (above); an offer is never taken by the position's other key ("a position of one owner",
`KpfOfferTakeBilateral.sil` 132-139, `KpfOfferTakeBehind.sil` 190-196); a close by both needs both keys and, on the 249
form, asks no reserve anything, so a gain a reserve owes closes only by a statement. Three more that shape the design:

- **Either side's close ends the whole position**: the end pays each side its due (`KpfBiAnswerClose.sil` 359-372). So
  the counterparty can already end a position by its own close at any grid time its own time allows.
- **A side behind a reserve facing a side in the position cannot be offered**: the newcomer must be in the position
  and face a side behind (`KpfOfferTakeBehind.sil` 198-202). Its exits are statements and the close by both.
- **An order never closes.** It opens a position with whoever matches it; legs are made one only between the same two
  participants (`PRINCIPLES.md`, gaps). "Selling on the book" is an offered side: for a side behind facing a side in
  the position it is not possible, and facing a side behind it needs the stayer's signature.

**No command chains them.** Each command above sends one transaction of its own. The loop's jobs are keep, watch,
liquidate, merge, net, offers and take (`bwatch.rs` 107): none closes a side at its owner's request; others' loops close
only the positions of a called reserve.

## 2. The exit

### 2.1 The exit note

It is a note of tag 31 placed by `KpfOfferPlaceBilateral.place` through an anchor of the registry, as an offer is. Its
state is `blake2b(i9(31) + p33(h) + p33(key) + i9(side) + i9(base) + i9(price) + i9(gift) + p33(to) + i9(expiry))`
(`KpfOfferPlaceBilateral.sil` 95-98); `place` reads neither `h` nor `to` (151-155).

| Field | In an exit note |
|---|---|
| `h` | `hx`: the position's hash with both margins, the position cooldown **and both sides' times** written as zeros (an offer's `h` keeps the leaver's own time: `KpfOfferTakeBilateral.sil` 129) |
| `key`, `side` | the user's key and side |
| `base` | `lo`: anyone may close the side at a stated price at or below `lo (1 - g/4)`; 0 for none |
| `price` | `hi`: the same at or above `hi (1 + g/4)`; 0 for none |
| `gift` | 0 |
| `to` | `EXIT_MARK` (24 bytes) and `after` (8 bytes): from grid time `after` anyone may close at the market; 0 for never |
| `expiry` | from when anyone may refund it, 0.1 KAS of it to the sender (`KpfOfferPlaceBilateral.sil` 188-218); 0: ninety days idle |
| its coins | the fee, all of it to whoever executes: a note's least, 0.2 KAS, or more (`place` holds `gift + NOTE_MIN`, 162) |

`EXIT_MARK` is the first 24 bytes of `blake2b("kpf exit note 1")` (a): with any 8 bytes after it, `to` is an x
coordinate of no point, or of one whose secret no one knows. A take asks the newcomer to sign as `to` where `to` is not zeros
(`KpfOfferTakeBilateral.sil` 135-137, 166; `KpfOfferTakeBehind.sil` 192-194, 239), so no take passes; and `hx` is not
the `h` a take builds. `cancel` (the user, all back) and `refund` serve it unchanged.

What it survives, by the zeros: an addition to either margin, a statement of either side that comes back (wrong,
lapsed, late), the other side's statements. What ends it, by the key or the fixed part: a hand-over or a taken offer, a
merge, a net, a withdrawal on the 183 form (it moves the entries, so the legs' root), a mark on the 249 form (branch
`par/mark`). The user's tool then signs a new note; the stale one is cancelled, or refunded at its expiry.

**The timeout is the user's**, written in its own note (`after`): not a library's number nor a pair's, since nothing but
the user's own position is at stake. The tool proposes now for "Close by anyone", and one grid time more than whatever
the user waits for first (an offer, the counterparty) where it asks for those. No exposure-rule wait applies: that rule
binds an order behind a reserve, and an exit is a close (2.8).

The levels are public: the place's arguments are in its transaction, and the Indexer reads them as an offer's. Nothing
is gained by hunting them: the price that decides is the committee's reading of the market, which no counterparty
moves by trading with the user.

### 2.2 The executor's statement

`KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind` take a kind 4 whose stater is not the side's key where:

1. **The note is shown**: at the second place of `who` (183; the third on 249, the second being the reserve shown or the
   position again), under the position's id, its state rebuilt from `hx`, the side's key and side, and one argument
   more, `xn` (its levels, `to` and expiry, 64 bytes); `to` begins with `EXIT_MARK`.
2. **The trigger holds**, on the first row's stated price `a` (`said` 116..124) and the terms' tolerance `g` (`form`
   19..27); prices are at most the limit, 10^14 sompi, so `a * BPS` stays below 2^63:

```
int q = g / 4;   // the most spread a citation may carry (KpfBiAnswerPriceBehind: spread * 4 <= g)
int ok = 0;
if (after > 0 && t0 >= after) { ok = 1; }
if (lo > 0 && a * BPS <= lo * (BPS - q)) { ok = 1; }
if (hi > 0 && a * BPS >= hi * (BPS + q)) { ok = 1; }
require(ok == 1);
```

3. **The note ends**: under the id, in the position and the note (and the reserve shown), out the statement (and that
   reserve again, as it was).
4. **The bond** is the position's rule for the side said, E2's ask included (`KpfBiStateBehind.sil` 244-270), plus all
   the note holds. The statement object holds the position's coins and that bond.
5. **The time**: t0 at or after the side's time, and the side's time written, as for the side's own close and for a
   stranger's close today (`KpfBiStateBehind.sil` 176, 276-278). Without it, a losing side could keep its position under
   failed statements of its own executors and hold its liquidation off (`DESIGN-BILATERAL-STEP2.md` 2.3).
6. Everything else is a close's: the outputs, the note to a reserve, the bond's reserve shown where the ask exceeds what
   the position holds (review IR5-3).

**Why a stop close that stands proves the committee's price crossed.** The price point (2i) is answered as today, the
committee's price `c` of t0 in a citation of spread `s <= g/4`. A stater other than the user may lie at most `s` from
`c` in its own favour: the counterparty's favour is the user's loss, and a stranger is held to `s` on both sides
(`KpfBiAnswerPriceBehind.sil` 247-263). For a long's stop, a right price has `a >= c (1 - s)`, and the trigger has
`a <= lo (1 - g/4)`, so `c <= lo (1 - g/4) / (1 - s) <= lo`. For a short's stop and for take-profits the same, mirrored.
One exception, harmless: the counterparty may state the user's take-profit up to `g` beyond `c` in the user's favour;
then `c` may be short of `hi`, and the user is paid more than the committee's price. A trigger not met at `c` is
therefore never a close the user is harmed by: either the script refuses it, or its price is WRONG.

**What the user sees of the room** (c): the stop fires once the committee's price is past the level by `g/4 - s` (2.5
bp at the testnet's spread of 10; 12.5 at a spread of 0) and fills at `lo (1 - g/4)` or beyond: a stop at 9.60 fills at
9.588 or lower, 0.12 KAS on 10 units. A take-profit fills `g/4` beyond its level in the user's favour. A market with a
smaller `g` has a smaller room (E5's alternative: `g` per market file).

**The fee, through the existing ends.** The note's coins are in the bond, so: applied, the stater is paid its bond and
the fee (`KpfStmtApply.sil` 188-192); disputed and answered right, the same and a quarter of the disputer's bond; answered
wrong, lost with the bond, half to whoever answered and the rest to the copy; lapsed (members silent), back to the
stater with its bond while the position comes back without the note; late, the stater keeps what `KpfStmtVoid` leaves
it (the void counts the whole stake of a stater that is neither key). No end script changes for the fee.

**The answers.** The price point as today, the 183 form's two answers judged for whoever states (2.4). The end (point
0): `KpfBiAnswerClose` asks the stater's key only for kind 3; `KpfBiAnswerCloseBehind` and `KpfBiAnswerCloseLegsBehind`
drop their kind-4 key check (`KpfBiAnswerCloseBehind.sil` 281-283). The state scripts are the only writers of a kind-4
change, so the gate stays where it is. Without this, a griefer disputing point 0 of a right exit wins.

### 2.3 A note, not the position's bytes

| | The exit note (recommended) | The stops in the position's bytes |
|---|---|---|
| What changes | 9 scripts; no layout; one argument more in the three state scripts | the 183 and 249 layouts (+54 bytes a position for two sides' `lo`, `hi`, `after`); all 33 scripts that read them (14 of 183, 19 of 249) and the writers (matches); the model, the Indexer, every builder |
| Setting or moving a stop | a note of its own: races nothing | spends the position: races every statement, addition and take; needs its own entry and cooldown rules |
| Bytes, mine / four times | +1,000 / +4,140 | +2,500 / +10,000 (e), and a new entry |
| The fee | the note's coins | from the margin: a new output in every close answer |

### 2.4 Who executes, and what each may take

- **Anyone.** The counterparty included: it can already end the position by its own close at a grid time it may state
  (section 1), at the same band, so the note gives it nothing new but the fee. A stranger is held to the spread on both
  sides; the user's own key never needs the note.
- **The 183 form's band must follow the 249 form's.** `KpfBiAnswerPrice.sil` 251-261 (and the holding fee's twin)
  decide whose favour by the side said: a counterparty stating the user's close would get `g` (50 bp, 0.5 KAS on P183)
  against the user. Judged by the stater's key, as `KpfBiAnswerPriceBehind.sil` 255-262, it gets the spread at most.
  Every statement that exists today keeps its band (a liquidation's stater is the other key; a close's and a
  withdrawal's is the side's own).
- **A stranger's risk.** It states at its own feed; the members' signed prices are kept, not published, until a dispute
  (`RESEARCH-COMMITTEE-ONCHAIN.md` 52). Two readers of a grid time were 7.27 bp apart at the 99th of a hundred and 15.54
  at the most (m: `DESIGN-BILATERAL-STEP2.md` 2.8), the testnet's committee signs at a spread of 10: if one statement in
  a hundred is off by more, that is 0.02 KAS a statement at a 2 KAS bond (e), a tenth of the fee.
- **A lie with a bond the liar would gladly lose.** A disputed lie is undone either way: answered wrong (bond lost) or
  lapsed (the position as it was). A lie stands only where nobody disputes it for 700 DAA, as any statement today; the
  note changes who may state, not who may lie.

### 2.5 The execution price

- **Only the present lands.** A statement lands within the max delay of its t0, else nobody applies or disputes it and
  `KpfStmtVoid` ends it (`KpfStmtApply.sil` 100-104; `KpfStmtDisputePoint.sil` 131-135). With t0 on the grid of 100 and
  a max delay of 100, a stater chooses when to state, never an earlier price.
- **A gap** closes at the first grid price past the level. One grid's move at 5 % a day: 5.38 bp at one standard
  deviation, 4.29 bp on average (c).
- **Waiting.** The price is a martingale: a stater that waits after a crossing moves the user's result by nothing on
  average and adds variance. Its one sure gain is a liquidation fee if the price reaches the line first. P183, stop at
  9.60: the liquidation line is 9.4241 (c). The chance the price gets there within 10 s is nil, within an hour 7.0 %,
  within a day 71 % (c): 0.033 KAS an hour of waiting (c), against the 0.2 KAS any Executor earns by stating at the
  first grid time it sees. With one Executor watching, a stop executes within a grid or two of its crossing; with none,
  a stop is only as good as the counterparty's interest, and the user's own loop is the guarantee.
- **The first crossing as a rule** (an earlier crossing t0' proven by a citation of t0', which members can sign: they
  sign every grid time and keep it) is **not recommended**. It costs a point and an answer (about 1,700 bytes; 6,800),
  the note's start time bound into the statement, and liveness: once its first crossing is missed, no later close
  passes, and the stop is dead while the user still needs it. A window after the first crossing has the same end.
- **The 183 form's band.** A side between its maintenance less and more the tolerance neither closes nor is liquidated
  (`KpfBiAnswerClose.sil` 329-336; `DESIGN-BILATERAL-STEP2.md` 2.6): on P183 between 9.4241 and 9.5238 (c). A stop there
  cannot execute; the tool keeps a stop at least `g/4` and two grid moves above the close line. On the 249 form such a
  close pays the liquidation fee (`KpfBiAnswerCloseBehind.sil` 281-283) and passes.

### 2.6 The fee, and whether it is enough

An Executor's costs a close (c, from the measured fees of `ECONOMICS-AS-BUILT.md`): a statement 0.009 KAS and its copy's
0.002, an application about 0.009 and 0.002: 0.022 KAS. Its bond (2 KAS on P183, 1 on P249-1, a fifth of a gain a
reserve owes under E2: 6 KAS on a gain of 30) is held about 75 s. With the 1 % of wrong verdicts above, the fee of 0.2
leaves about 0.16 KAS a close (c). A take-profit the counterparty would rather not see executed is executed by Executors
for that. The fee is an act's pay, at a sum the user writes in its own note, like `ENDER_PAY` (`KpfStmtVoid.sil` 49,
184-190): no role is paid (principle 5).

### 2.7 One entrance: `position exit`, and the Close button

One command for the three kinds of position and both fee switches (principle 7), with the web page's panel the same:

```
kpf position exit --position P --side a|b
    [--now]                      the user's own close at the last grid time (default; today's `position close`)
    [--stop X] [--take Y]        the exit note's levels (the tool writes lo and hi by the side's direction)
    [--after DAA | --anyone]     anyone may close at the market from DAA, or from now (no bond of the user's)
    [--fee KAS]                  the note's coins, 0.2 at least
    [--ask-counterparty [--pay-bps N]]  a close by both written partly signed for the counterparty's loop
    [--at PRICE]                 a limit: the side offered (offer place); refused for a side behind, with the reason
    [--cancel | --replace]
```

What the user sees, with times (c, from 100 DAA grid and max delay, 600 DAA period, 3 to 5 s an operation, m: LIVE-34
to -36):

| The user clicks | What happens | First transaction | Coins | Needs |
|---|---|---|---|---|
| Close | its own close at the last grid time; anyone applies it | 3 to 5 s | about 75 s after t0 | the bond in coins |
| Close by anyone | a note whose time is now; an Executor states it | 10 to 20 s | about 85 s | the note's 0.2 KAS |
| Stop / Take profit | a note; an Executor states the first grid time past the level | within a grid of the crossing | about 75 s after it | the note |
| Ask the counterparty (optional) | its loop completes a close by both at a price within its terms | 3 to 5 s | at once | a fee agreed; no gain owed by a reserve |
| Sell at a price (optional; a side in the position) | the side offered; a newcomer takes it | when taken | at once | a taker |
| any of the above, disputed | answered with the committee's note | | about 40 s more (m: LIVE-26) | |
| disputed, members silent | the point lapses at max(600, `P_PRICE` 1,800) DAA (branch `par/lib`), the position comes back | | the next close from t0 + 2,601, about 4.5 min | |

**The counterparty's path, one signature each, no script change.** The user's tool builds the close by both at its
reading, the payouts moved `--pay-bps` (5 bp proposed) toward the counterparty, funded by the user's coin, and signs it
over the whole transaction (`thb::sign_apart`, as `position hand-over --partial`). The counterparty's loop, a new job
`close-both`, signs it where its payout is at least its due at its own reading plus its terms, and sends it. Limits: the
partial names the copy of `KpfBiCloseBoth` and the position's output, so any spend of either makes it stale (the tool
builds it again each grid time); on the 249 form only where no reserve owes a gain (`KpfBiCloseBothBehind.sil` 7-12).
The smallest script change that frees it from the copy would be a consent signed as a message (`checkMsgSig`, as
`committee/KpfEpochTable.sil` 94) in the three close-by-both scripts: about +250 bytes each (1,000): not now.

**The book, with no price chosen.** No default book price and no falling (Dutch) price. The user's own close is a sale
at the committee's price less the tool's shade of 12 bp and about 0.02 KAS of fees (0.142 KAS on P183, c); any offer
below that gives the difference away, and a newcomer takes an offer only below the side's worth. The window is about 14
bp, while the price moves 5.4 bp a grid (c), so an offer stands for a grid or two and must be placed again each time: two
transactions every 10 s to gain nothing over the Close button. A limit offer stays the user's own choice of price,
linked to the note by the tool: when either ends the position, the other is cancelled, or refunded at its expiry.

### 2.8 Interplay

- **The exposure rule.** An exit is a close at a checked price, not an entry, so neither rests nor is firm. Only the
  optional limit of a side behind would be an order of tag 32: it rests 600 DAA before any take and is firm 1,200 DAA
  (`RESEARCH-RESERVE-EXPOSURE.md`, IR9-1), and it opens a second position rather than closing; review IR10-2 adds that
  such an order is not refunded at its expiry and may be matched later. So the panel offers a side behind Close, Stop
  and Take profit, and no limit.
- **A called reserve.** Anyone may already close a side behind a called reserve (no note needed). A note of a side
  facing a called reserve is executed as any; the claimants' loops may use either path.
- **Liquidation.** While an exit statement stands (about 70 s; under a lapsing dispute up to t0 + 2,500 with
  `P_PRICE`) the position is another object and nobody liquidates it, as under any statement today. A stop and a
  liquidation stated at one grid time race; the first to land stands.
- **A pending statement or dispute** of either side holds every exit until it ends, as it holds every close.
- **`P_PRICE`** (branch `par/lib`): a silent dispute of an exit's price holds the position to t0 + 2,500, inside the
  side's time t0 + 2,601 by 101 DAA (review IR11-10's count); the user's next close waits about 4.5 min.
- **Marks** (branch `par/mark`: kind 2 on the 249 form, in `KpfBiStateBehind`): the exit path is kind 4 only and is
  written on top of it; a mark enters the legs again, so the note ends and the tool signs a new one.
- **Several legs.** The 183 form's statement and `KpfBiStateLegsBehind` take the note as above. The trigger reads the
  first row; the tool writes levels only where all legs are of one market, and `after` alone for a position of several
  markets.
- **A holding fee** settles in the close's rows as in any close; the tool shows the user's net at each level, the fee
  owed counted.
- **Copies.** A statement spends a copy of its script; the live library writes four of `KpfBiState` and of
  `KpfStmtDisputePoint`, two of each take, and one of each other script (`bilateral_build.rs` 87, 125-138). A move that
  crosses many stops in one market at one grid time waits on one copy of `KpfBiStateBehind` a block, and one copy can
  be jammed as review IR10-1 jams `KpfOrderMatchBehind`'s: the 249 forms' two state scripts need four copies each (4.4).

## 3. Safety

| Attack | Its cost | The user's worst | Against today |
|---|---|---|---|
| A false exit statement, to kill the user's stop (a price beyond the band) | its bond when answered: 2 KAS on P183, 1 on P249-1 (c) | the note (0.2 KAS) and its stop until it signs another; its own close waits to t0 + 2,601 (4.3 min) | new; bounded by the notes the user places |
| The same with members silent | a dispute lapses: both bonds back, and the liar keeps the 0.2 of the note | as above | under silence every close is held off by disputes today |
| Spam takes of a note | none possible: no key signs as `to` | nothing | |
| Racing the timeout close | Executors race; the first lands, the others are double spends | nothing: one close at the market | |
| The counterparty refuses the close by both, then states the user's close shaded | its own favour within the spread | 0.10 KAS on P183 at the testnet's spread, 0.125 at most (c) | the same as its own close today |
| The counterparty waits after a crossed stop | the fee it does not earn | the variance of the wait; a liquidation (0.47 KAS fee on P183, c) if no Executor watches | today there is no stop at all |
| A late exit statement on purpose | 0.1 KAS and a quarter of the rest of its stake, the note's 0.2 inside the stake | the note; its own close waits | the void's rule as built |
| A jam of the copy of `KpfBiStateBehind` | a fee a jam | a stop delayed a block a jam | as IR10-1 for takes |
| A stale note on an identical position (same keys, terms, legs) | | both positions are the user's and equal: an equal close | |

**The user's worst case, against its own close today, P183, 100 KAS of notional (c):**

| | Its own close (today) | A stop by a stranger | A stop by the counterparty |
|---|---|---|---|
| shade | 0.12 (the tool's 12 bp against itself) | none on average; at most 0.10 (the spread) | at most 0.10 at the testnet's spread, 0.125 |
| fees | about 0.022 | the note: 0.2 | the note: 0.2 |
| room past the level | | 12.5 bp of fill, 0.12 KAS on 10 units at 9.60 | the same |
| delay | the user's own | a grid: 4.29 bp on average, 0.041 KAS (c) | until any Executor acts |
| bond the user holds | 2 KAS | none | none |

## 4. Changes, tests and order

### 4.1 Scripts

| Script | Bytes now (manifests) | Change | Mine | Four times |
|---|---|---|---|---|
| `KpfBiState` | 1,919 | the note at place 1, `hx`, the trigger, the bond, two objects under the id | +300 | +1,200 |
| `KpfBiStateBehind` | 2,157 (2,510 on paper with marks) | the same, the note at place 2 beside the reserve's place | +320 | +1,280 |
| `KpfBiStateLegsBehind` | 2,169 | the same | +320 | +1,280 |
| `KpfBiAnswerClose` | 3,298 | the key checked for kind 3 alone | +5 | +20 |
| `KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind` | 2,871; 2,961 | the kind-4 key check dropped | -15 each | plan on 0 |
| `KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee` | 1,686; 1,687 | whose favour by the stater's key, a stranger at the spread on both sides | +45 each | +180 each |
| `KpfStmtVoid` | 1,643 | a 183 statement by neither key ended when late (today it cannot be: its `require(sl == EI_SHOWN)`, line 217, would hold the position for good) | -5 | plan on 0 |
| **Total** | | nine scripts, none new; the 183, 249 and default manifests change | **+1,000** | **+4,140** |

The stack: the three state scripts take one argument more (17 in `KpfBiStateBehind`); if the deepest place passes the
engine's 244, the trigger moves to a companion as the marks' design allows for. The exit statement's transaction gains
an input of a note (about +300 bytes, +0.0003 KAS at the floor, e).

### 4.2 The tool

- The model (`kpf-protocol`): an exit module (`ExitNote`, `EXIT_MARK`, `hx`, `trigger_met`, `to` with `after`), the
  statement's check in `bilateral.rs` and `either.rs`, the 183 band by the stater's key, the close answers' key rule,
  the void's.
- Builders: the note placed, cancelled and refunded by the offer's builders with `to` marked; the exit statement of
  the three state scripts with the note's place; `position close --both` written partly signed.
- Commands: `position exit` (2.7), saying before it signs the room past each level, the fee, that the levels are
  public, the 183 band and the times; `show` of a note; `offer place` refuses a `to` that begins with `EXIT_MARK`.
- The loop: a job `exits`, on by default and open to a delegate (it states with the funder's key, needing none of the
  participant's): each round, every note of the registry whose trigger holds at its feed's newest reading no older than
  150 DAA (as IR9-5), or at the committee's note of that time where the folder holds one, stated at that reading within
  a budget of bonds, and applied; a job `close-both` for the counterparty's side (`--close-both-bps`); the user's own
  loop signs a new note after one is spent by a statement that did not stand, and cancels notes and offers whose
  position ended.
- `registry sync` and the Indexer: an exit note told from an offer by its `to`, its levels shown, a stale one said.

### 4.3 Tests to write

At the engine (`kpf-protocol/tests/exit_engine.rs`): a stop executed by a stranger on each of the three kinds,
applied, the fee paid with the bond; a take-profit by the counterparty; a stated price one sompi short of
`lo (1 - g/4)` refused and at it taken; `after` refused at t0 below it and taken at it; a note of another position,
another key, an unmarked `to` (an offer), a position handed over or merged refused, an addition taken; the note spent
once; the bounds of 2.2 at their edges (a price right at `c (1 - s)` with `c` at `lo`); the counterparty's shade beyond
the spread answered WRONG on the 183 form (RIGHT before the change: the test of the defect); a point-0 dispute of a
right exit answered RIGHT (WRONG before); a late stranger's exit on the 183 form voided (stuck before); every band of
today unchanged (a liquidation, a close and a withdrawal of the side's own key, each form); no take of a note passes;
the side's time written and the counterparty liquidating meanwhile; the sizes and stacks.

At the command line (`kpf-cli/tests/exit_cli.rs`): `position exit --stop --take`, `--cancel`, `--replace` and what is
told; the loop's `exits` job stating at the next grid time and applying, a delegate's too; `--ask-counterparty` and the
counterparty's `close-both` job signing within its terms and refusing outside them; `--anyone` with no bond in coins;
`--at` of a side behind refused with its reason.

### 4.4 Order, and what waits

1. **Now, tool only**: `position exit` over what exists (the own close, the offer, the close by both written partly
   signed, the `close-both` job), the times told. No script; no wait.
2. **After `par/mark` and the corrections of review IR10**: one rebuild of the nine scripts. `KpfBiStateBehind` is
   changed by marks, so the exit path is written on its merged source; the offer note's reuse waits for whatever IR10's
   corrections do to orders and offers (expiry and refund); the four copies of the 249 forms' state scripts wait for
   `library copy` of the live library (IR10-7) or go into the genesis (six copies more raise its least a copy, e).
   `P_PRICE` (`par/lib`) touches no script here.
3. **Then the loop's `exits` job, the Indexer and the web page's panel.**

## 5. Questions for the founder

1. **The stop lives in a small signed note beside the position, not inside the position.** Recommended: yes. Nine
   scripts change by about 1,000 bytes (4,140 at four times); inside the position, all 33 scripts that read it change
   and setting a stop would compete with every other use of the position.
2. **The note is an offer addressed to nobody, so the existing offer script places and cancels it.** Recommended: yes.
   A kind of note of its own would be a new script of about 1,800 bytes (7,200) for the same thing.
3. **The Executor's fee is what the user puts in the note, 0.2 KAS at least, paid with the Executor's bond when the
   close stands.** Recommended: yes. Taking it from the margin would change what every close pays out (the three close
   answers and the three state scripts again), and would differ between a side in the position and a side behind.
4. **A stop fills a quarter of the tolerance past its level (12.5 bp at testnet terms), so that a close that stands
   proves the committee's price really crossed.** The other way fills at the level but may fire when the committee's
   price is up to the spread short of it. Recommended: the quarter, as you asked that a trigger not met be wrong; a
   market that wants less room lowers its tolerance.
5. **The close need not be at the first grid time that crossed.** Executors compete for the fee, so it is close to the
   first in practice; making it a rule costs a new answer and can leave a stop nobody may ever execute. Recommended: not
   a rule.
6. **Anyone may execute, the counterparty included**, which may take no more than the committee's spread in its own
   favour, the same as when it closes for itself. For that the 183 form's price check must judge by who states, as the
   249 form's does. Recommended: yes to both.
7. **The Close button closes at once by your own statement** (coins in about 75 s; you need the bond in coins). Asking
   the counterparty (about 4 s) and selling at a price are offered beside it and never waited for; "Close by anyone"
   is for leaving or lacking the bond. Recommended: yes.
8. **A side behind a reserve gets Close, Stop and Take profit, and no sale at a price**, because an order there waits a
   minute, cannot be pulled for two, and opens a second position instead of closing. Recommended: yes.
9. **A failed exit statement makes your own close wait up to 4.3 minutes**, which stops a losing side from holding off
   its liquidation through executors of its own. Recommended: keep it; tell it before a note is signed.
10. **Build order**: the front door now with no script change, the nine scripts after marks and the IR10 corrections.
    Recommended: yes.
