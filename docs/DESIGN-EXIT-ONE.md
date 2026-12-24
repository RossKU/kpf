# Design: one exit, with stops anyone executes (7 December 2026, second writing)

Status: a design on paper by one protocol designer, at branch `par/exit` (first writing `d634321`; this second writing
after review IR12, `docs/audit/REVIEW-IR12-exit-design.md`, at `4bd7b00`). Nothing compiled, run or sent to a node; no
script or source changed (built since: "As built", "As built, the corrections of review IR14" and "As built, the exit's leftovers", at the end). `docs/PRINCIPLES.md` holds over this page. It answers the founder's decision of 7 December
2026 ("closing and selling must be one thing; put it in"), its refinement the same day ("without TP and SL that an
Executor or the counterparty processes automatically, it isn't smooth"), and the direction given during the review
("the cleanest form: merges and other operations take priority and simply invalidate the TP/SL ticket").

## Second writing (IR12): what changed

- **IR12-1 (high), a live fix first.** The three state scripts take `require(tx.daa >= t0)` for every kind: no
  statement lands before its time (4.1). It also closes a hole that exists today on the 249 form (anyone's close of a
  called reserve's side, dated ahead and voided, writes that side's time past `LOCK_TIME_THRESHOLD`: 0.5 KAS locks it
  for good on P249-1, c). Built alone, now, before anything else here.
- **IR12-1, IR12-2: only a key's own time is written.** The user's own statements write the user's time; the
  counterparty executing the user's note has its own time checked and written; a stranger writes none, here and in
  anyone's close of a called reserve's side. No failed execution by another key makes the user's close wait (2.3).
- **IR12-2 (high): the fee is not stake.** The note's coins F are the last entry of the close's outputs, to the stater,
  paid when the close is applied. On a void, a wrong answer or a lapse they stay in the position; every bond is the
  rule's alone. The tool keeps F within the late void's cut, so no failed execution pays anyone (2.7).
- **IR12-3 (high): the room is half the tolerance** (q = g/2, 25 bp at testnet terms: a stop at 9.60 fills at 9.576
  or lower). The user's loop judges an exit by another key at the committee's prices where it holds the members'
  signed prices, else beyond the committee's spread and its margin (26 bp at testnet), not the most spread and it (2.3).
- **IR12-4 (medium): the shade said right.** Up to 2s at the script (0.20 KAS on P183 at s = 10 bp, 0.25 at 12.5), s
  where the user's loop answers first with the members' prices, 0.26 against a loop without them. The 183 watch judges
  by the stater's key in the same build as the two 183 price answers (else 0.66) (2.5).
- **IR12-5 (medium): no fee for waiting on the 249 form.** An exit stated by another key of a side in the position below
  its maintenance and the tolerance more is answered WRONG there, as the 183 form answers every close there. Waiting
  after a crossing then earns only a chance at a liquidation: 0.055 KAS expected in the first hour, against 0.2 (2.6).
- **IR12-6, IR12-9 (medium) and the founder's direction: the ticket is the user's.** It binds the position's fixed part
  and the user's side alone, so the counterparty's hand-over, an addition and the counterparty's statements that come
  back leave it, and every change to the user's side ends it. The user's side time becomes the ticket's counter:
  stamped at the match with the time its orders landed and raised at every applied withdrawal or mark of either side,
  so no act but the user's own brings a dead ticket's bytes back (2.2). The tool still spends every dead note at once.
- **IR12-7 (medium):** each rebuild of a close by both written partly signed first spends the previous partial's coin.
- **IR12-8 (low):** `replace` (three notes) and `placeMany` (nine) in `KpfOfferPlaceBilateral`, four copies of it and
  of the two 249 state scripts by `library copy`; expiry 0, renewed; the rest said where it falls.
- **Sizes (4.2):** the live fix +42 bytes (168 at four times); then one rebuild of 16 scripts, none new, +2,340 (9,380).

Marks: **(c)** computed here with `node -e` from the reference terms of `docs/ECONOMICS-AS-BUILT.md` (P183: one leg of
10 units at 10 KAS, margins 10 KAS, bond R = 2 KAS; P249-1: side A in the position with 10 KAS, side B behind its
reserve, R = 1 KAS; g 50 bp, maintenance 500 bp, liquidation fee 50 bp, grid and max delay 100 DAA, dispute period 600
DAA, bond rate 1,000 bp; 5 % a day); **(m)** measured, with where; **(e)** estimated; **(a)** assumed. Ten DAA a second.
Bytes are given twice, my reading and four times it: plan on the second. F is the coins a note holds; s a citation's
spread; x a price a quorum signed; c the price a cited note says; q the room past a level; T the user's side time.

Words: *the user* is the participant whose side exits; *the counterparty* is the participant on the other side; *an
Executor* is anyone who sends a transaction for a fee (the participant's own loop, a delegate's loop, a stranger's).

## 0. The answer first

1. **One ticket a position side: the exit note.** The user signs it once: a low and a high level (the script knows no
   direction), a time from which anyone may close at the market (none by default), and the fee, its coins. It is the
   offer note that exists (`KpfOfferPlaceBilateral`, tag 31) addressed to a mark no key signs for: no take passes, and
   no new script places, cancels or refunds it. It binds the position's fixed part and the user's side alone (2.1, 2.2).
2. **Anyone executes it** (an Executor, the counterparty, the user's own loop) by stating the user's close (kind 4) at a
   grid time t0 and spending the note, where the stated price is past a level by half the tolerance or t0 is at or
   after the note's time. A close that stands proves that a quorum's prices put the price at or past the level (2.3).
   The fee is paid when the close is applied, and on no other end.
3. **Operations take priority.** A standing ticket blocks nothing. Every change to the user's side (its key, legs or
   entries, a merge, a net, a withdrawal, a mark, its own hand-over) ends it for good; the counterparty's hand-over, an
   addition and statements that come back do not. The panel shows one TP/SL per market; the loop keeps one ticket per
   position side at those levels and replaces a dead one at once (2.9).
4. **The live fix first:** `require(tx.daa >= t0)` in the three state scripts, about +14 bytes each (e), alone (4.1).
5. **Then one rebuild, after `par/mark` and `par/ir10` merge:** 16 scripts, none new, about +2,340 bytes by my reading,
   +9,380 at four times: the exit +1,280 (5,140), the ticket's counter +260 (1,040), the batch +800 (3,200) (4.2).
6. **The Close button closes at once by the user's own statement** (coins about 75 s after t0; the bond in coins).
   Beside it, never waited for: the counterparty's close by both, a sale at a limit, "Close by anyone".
7. **Price and fee.** A stop fills 25 bp past its level (0.24 KAS on 10 units at 9.60); the counterparty's shade is 2s
   at most at the script (0.20 KAS on P183); waiting after a crossing earns it 0.055 KAS in the first hour against 0.2
   for executing at once. F is 0.2 KAS by default; an Executor's costs are about 0.022 a close (c).

## 1. What exists today

| Path | Scripts (file:line) | Who signs | Command (`crates/kpf-cli/src/`) | Ends the position |
|---|---|---|---|---|
| A side's own close (kind 4) | `KpfBiState.sil` 172-184; `KpfBiStateBehind.sil` 165-176 | the side's key, at or after the side's time | `position close` (`lib.rs` 448; `either_cmds.rs` 195) | yes, once 600 DAA pass undisputed |
| A liquidation (kind 3) | the same; `KpfBiAnswerClose.sil` 299-308; `KpfBiAnswerCloseBehind.sil` 275-280 | the other side's key | `position liquidate` | yes |
| A stranger's close of a side behind a called reserve | `KpfBiStateBehind.sil` 13-20, 178-212 | anyone, the reserve shown | `position close --reserve R` (`either_cmds.rs` 114-116) | yes |
| A close by both | `KpfBiCloseBoth.sil` 77-86; `KpfBiCloseBothBehind.sil` 1-12, 107-130 (asks no reserve) | both keys, each over the whole transaction | `position close --both`, both keys given here (`bilateral_cmds.rs` 1364-1377); never written partly signed (292-301) | yes, at once |
| A hand-over | `KpfBiHandOver.sil` 9-13; `KpfBiHandOverBehind.sil` 13-21 | the leaver and the newcomer (the stayer too where the side's backing changes) | `position hand-over [--partial]` | no |
| An offered side, taken | `KpfOfferPlaceBilateral.sil` 151-164; `KpfOfferTakeBilateral.sil` 132-139; `KpfOfferTakeBehind.sil` 190-202, 236-240 | the leaver places; the newcomer takes | `offer place`, `take`, `cancel`, `refund` (`lib.rs` 483-488) | no |
| An order | `KpfOrderPlace`/`KpfOrderMatch`; `KpfOrderPlaceBehind`/`KpfOrderMatchBehind`, the exposure rule in `KpfResTakeLeg` | its owner; a match by anyone | `order place`, `buy`, `sell` | no: it opens a position |

Either side's close ends the whole position, paying each side its due (`KpfBiAnswerClose.sil` 359-372); a side behind
facing a side in the position cannot be offered (`KpfOfferTakeBehind.sil` 198-202); an order never closes; no command
chains these, and the loop's jobs (`bwatch.rs` 107) close nothing at a participant's request.

## 2. The exit

### 2.1 The exit note

A note of tag 31 placed by `KpfOfferPlaceBilateral.place` through an anchor of the registry, as an offer is. Its state
is `blake2b(i9(31) + p33(h) + p33(key) + i9(side) + i9(base) + i9(price) + i9(gift) + p33(to) + i9(expiry))`
(`KpfOfferPlaceBilateral.sil` 95-98); `place` reads neither `h` nor `to` (151-155).

| Field | In an exit note |
|---|---|
| `h` | `hu`, the user's side (2.2): `blake2b(p33(fixed) + i9(T))`, and on the 249 form `+ p33(sid)`, the reserve behind the user's side or 32 zeros |
| `key`, `side` | the user's key and side |
| `base`, `price` | `lo` and `hi`: anyone may close the side at a stated price at or below `lo (1 - g/2)`, or at or above `hi (1 + g/2)`; 0 for none |
| `gift` | 0 |
| `to` | `EXIT_MARK` (24 bytes) and `after` (8 bytes): from grid time `after` anyone may close at the market; 0 for never |
| `expiry` | 0 (2.9): refunded by anyone only after ninety idle days (199-207), and the tool renews it before |
| its coins | the fee F: 0.2 KAS (`place` holds `gift + NOTE_MIN`, 162) up to the late void's cut (2.7) |

`EXIT_MARK` is the first 24 bytes of `blake2b("kpf exit note 1")` (a): with any 8 bytes after it, `to` is no key anyone
holds, so no take passes (`KpfOfferTakeBilateral.sil` 135-137, 166; `KpfOfferTakeBehind.sil` 192-194, 239; review IR12,
Checked 1), and `hu` hashes a shorter preimage than any take's `h`. `cancel` and `refund` serve it unchanged; the tool
replaces it in one transaction (`replace`, 2.9). The levels are public; the price that decides is the committee's
reading, which no counterparty moves by trading with the user. `after` is the user's own: "Close by anyone" writes now.

### 2.2 The ticket's binding: the user's side, with its time as a counter

**The rule (the founder's direction, as recommended).** A ticket ends with its execution, standing or not, and with
every change to the user's side, and with nothing else: (a) the counterparty handing its own side to another key must
not end it (IR12-6: else it ends the stop at will, every 10 s, for a fee); (b) a change of the user's key, legs or
entries, a merge, a net, a withdrawal, a mark or the user's own hand-over ends it; (c) a dead ticket never fires
again, even where the position's bytes come back (IR12-9: the counterparty's hand-over away and back, a withdrawal or
mark at the old entry, an identical position).

**The binding.** `hu = blake2b(p33(fixed) + i9(T) [+ p33(sid)])`, with the note's `key` the user's key at the side's
place. The fixed part closes the terms and the legs with their entries; T is the user's own side time; `sid` its
reserve. Nothing of the counterparty is bound: its key, time, margin and reserve, the position cooldown and both
margins move freely under a live ticket. (a) and (b) follow at once. For (c), T is made a counter by two small changes:

- **(E) a stamp at birth.** A match writes each side's time as the later landing of its two orders
  (`OpTxInputDaaScore`), made even, instead of 0 (`KpfOrderMatch.sil` 278 and its three siblings). It is a past time:
  it holds back only a statement dated before it, so the first statement waits at most one grid time after the match;
  even, it keeps the parity rule (`docs/spec/forms.md`: even or nothing where the side never stated), so merges take it.
- **(D) a step at every applied withdrawal or mark.** The position after a withdrawal (183) or a mark (249, `par/mark`)
  has the other side's time raised to the later of it and the statement's t0, its parity kept, and 2 more; the stater's
  own is written as today. A past time again: it holds nothing.

Who then writes T, and what it does:

| Act | T | The fixed part | The ticket |
|---|---|---|---|
| a match (E) | the orders' later landing, even | new | a new ticket is placed |
| the user's statement of any kind, standing or back | `t0 + 2,601` (a mark given back `t0 + 701`), odd, `t0` at or after T | moves where it stands (withdrawal, mark) | ends |
| the user's hand-over or offer taken | the later of T and the landing and max delay (`KpfBiHandOver.sil` 113-122) | | ends: another key |
| the counterparty's applied withdrawal or mark (D) | the later of T and its t0, and 2 | moves | ends |
| a merge (anyone, one key or both), a net | the later of the two, odd where either was | moves | ends |
| the counterparty's hand-over, an addition, the counterparty's statement that comes back, another key's exit (2.3) | unchanged | unchanged | stands (an execution spends the note) |

So T only rises. Every write of T by another party's act is a time of that act, but a merge's, and a merge moves the
fixed part to legs the user entered. A dead ticket's pair (fixed part, T) so comes back only through the user's own
acts (a statement dated back and voided, its hand-over away and back, positions it enters itself, merged and netted
away), or through two births of identical positions whose later order landed at the same DAA score, which nobody
controls and whose tickets the tool writes at the same market levels.

**The choices, weighed** (bytes against the first writing's `hx`; e):

| Binding | (a) | (b) | (c) | Scripts beyond the exit's | Mine / four times |
|---|---|---|---|---|---|
| `hx`, both keys, margins and cooldowns zeroed (first writing) | ends it | yes | no: three ways back | none | 0 / 0 |
| the position's outpoint | ends it, and so does anyone's addition | yes | yes | none | -60 / -240 |
| `hu` alone | stands | yes | no: the counterparty's withdrawal back at the old entry; an identical position | none | -30 / -120 |
| **`hu` with T as the counter, (D) and (E)** | stands | yes | yes but for the user's own acts and a DAA coincidence | `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind`, four matches | +230 / +920 |
| a counter or birth outpoint in the position's bytes | stands | yes | yes | all 33 that read the two layouts, the matches, the model | +2,500 / +10,000 |

Recommended: `hu` with (D) and (E). The tool still spends every dead note at once (for its coins and the Indexer's
clarity), so the script's guarantee is the second line of defence, not the first.

### 2.3 The executor's statement

`KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind` take a kind 4 whose stater is not the side's key where:

1. **The note is shown** at the second place of `who` (183; the third on 249, the second being the reserve shown or
   the position again), under the position's id, its state rebuilt from `hu`, the side's key and side, and one argument
   more, `xn` (`lo`, `hi`, `after`, `expiry`: 32 bytes); `to` is `EXIT_MARK` and `after`.
2. **The trigger holds**, on the first row's stated price `a` (`said` 116..124) and the terms' tolerance `g`:

```
require(tx.daa >= t0);   // every kind, the live fix (4.1): t0 is never ahead of the lock time
int q = g / 2;           // 2s/(1+s) <= q for every spread s <= g/4 (KpfBiAnswerPriceBehind: spread * 4 <= g)
int ok = 0;
if (after > 0 && t0 >= after) { ok = 1; }
if (lo > 0 && a * BPS <= lo * (BPS - q)) { ok = 1; }
if (hi > 0 && a * BPS >= hi * (BPS + q)) { ok = 1; }
require(ok == 1);
```

   A product past 64 bits fails the script, which is a refusal; prices are held to the limit only at the answer
   (`KpfBiAnswerPriceBehind.sil` 253-254), so nothing passes that way (IR12-8).
3. **The times.** t0 is at or after the user's time, as today (`KpfBiState.sil` 184): the user's own failed close
   still binds its Executors. Where the stater is the counterparty's key, t0 is at or after its own time too, and its
   own time is written as any statement of a key writes it (IR12-1's second path). A stranger writes none: the position
   the statement binds is the position as it was. So does anyone's close of a called reserve's side
   (`KpfBiStateBehind.sil` 176, 277-278, which writes that side's time today): a stranger's failure then holds the side
   only while it stands, a late one a block or two (voided at once), a wrong one 70 to 110 s for R.
4. **The fee.** The last entry of `outs` is flag 1, the stater's key and F, what the note holds; `held` bound in the
   change is the position's coins and F, and the entries sum to no more. The bond is the position's rule for the side
   said, E2's ask included (`KpfBiStateBehind.sil` 244-270), and nothing of F.
5. **The objects.** Under the id: the position and the note in (and a reserve shown), the statement out (and that
   reserve again). Everything else is a close's.

**The answers.** `KpfBiAnswerClose` asks the stater's key for kind 3 alone; `KpfBiAnswerCloseBehind` and
`KpfBiAnswerCloseLegsBehind` drop their kind-4 key check (`KpfBiAnswerCloseBehind.sil` 276-283). For a kind 4 by
another key each takes `outs` as the dues and F's entry, F an argument held by the outs hash, and the 249 two answer
WRONG such a close of a side in the position below its maintenance and the tolerance more (2.6). The state scripts
are the only writers of kind 4 on these forms (IR12, Checked 4). The 183 price answers judge by the stater's key (2.5).

**What a stop close that stands proves.** A note's price c lies within s of each price of a quorum its writer chooses,
and anyone may write and cite one (`KpfEpochTable.sil` 18-30, 94-98), so for a quorum that signed x a cited c lies
between x/(1+s) and x/(1-s), and either answer may land first (IR12-3). A stranger's right price has `a >= c (1 - s)`,
so `x <= a (1+s)/(1-s) <= lo (1-q)(1+s)/(1-s) <= lo` wherever `q >= 2s/(1+s)`, which `q = g/2` is for every `s <= g/4`.
At a stop of 9.60: x at most 9.5952 at s = 10 bp, 9.59997 at 12.5 (c). The counterparty is held to s in its own
favour, which is the user's loss side, so the same bound holds; a take-profit the same, mirrored; the counterparty may
state a take-profit beyond c in the user's favour, which harms nobody. So a stop close that stands proves that a
quorum's prices put the price at or past the level, whoever answers first. A close nobody disputes proves nothing: the
user's loop is the check (2.5).
Since build BAND (`docs/DESIGN-PRICE-BAND.md`, review IR13-11) an answer judges by the band of the
prices a note includes, not by its writer's `c`: a stranger's stop at its line stands only where every included price
is within the spread above the line, `x <= a / (1 - s)` (9.5856 at a stop of 9.60 and s = 10 bp, q - s past the level),
and no note's writer moves that (`auditIR14_exit`, `ir14_3`). The loop states the line once its reading is within the
stater's spread less 5 bp of it, inside that bound.

**What the user sees.** An Executor can state a stop once the committee's price is past the level by q - s (15 bp at
the testnet's s = 10, 25 at s = 0), and it fills at `lo (1 - g/2)` or beyond: a stop at 9.60 fills at 9.576 or lower,
0.24 KAS on 10 units (c). A take-profit fills 25 bp beyond its level in the user's favour. The panel shows where each
level fires and fills; a market that wants less room has a smaller `g` (E5's alternative: `g` per market file).

### 2.4 A note, not the position's bytes

Stops in the position's bytes would change the 183 and 249 layouts (+54 bytes a position), all 33 scripts that read
them, the matches, the model and the Indexer: +2,500 bytes, 10,000 at four times (e), against +1,280 (5,140) for the
exit as a note (4.2); and setting or moving a stop would spend the position, racing every statement, addition and take.

### 2.5 Who executes, and what each may take (IR12-4)

- **Anyone**, the counterparty included (it can already end the position by its own close; the note gives it nothing
  new but the fee). A stranger is held to the spread on both sides.
- **The counterparty's shade.** Its price is right where `a >= c (1 - s)`, and c can be x/(1+s): about 2s below x at
  the script, whoever's answer lands first. On P183's 100 KAS of notional: 0.20 KAS at the testnet's s = 10 bp, 0.25 at
  12.5; 0.10 where the user's loop answers first with the members' prices; 0.26 against a loop without them (c).
- **The 183 form judges by the stater's key**, in one build: `KpfBiAnswerPrice.sil` 251-261 and its holding fee's twin
  (they decide by the side said, so the counterparty stating the user's close would get g: 0.5 KAS), and the 183 watch
  (`bwatch.rs` 968, 1759: `thin::favours_up` by the side said) moved to `thin::stater_favours_up` as
  `bwatch_either.rs` 500, 794. Without the watch's change the counterparty takes 66 bp against the loop (0.66, c).
  Every band in use today stays: a liquidation's stater is the other key, a close's and a withdrawal's the side's own.
- **The user's loop judges an exit by another key.** With the members' signed prices given to it, it answers with the
  note most against the stater. Without them it disputes in the stater's favour beyond the committee's spread and its
  margin, 10 + 16 = 26 bp at testnet, not the most spread and its margin (12 + 16 = 28: `bwatch.rs` 79, 1002-1006): a
  stop at 9.60 then stands undisputed only with the feed within 0.9 bp above the level (2.9 bp at 28) (c).
- **A stranger's risk.** It states at its own feed; two readers were 15.54 bp apart at the most (m:
  `DESIGN-BILATERAL-STEP2.md` 2.8): one statement in a hundred off is 0.02 KAS a statement at a 2 KAS bond (e). A lie
  disputed is undone either way (wrong: R lost; lapsed: the position as it was, F in it).

### 2.6 The execution price (IR12-5)

- **Only the present lands.** t0 is at most the lock time, below the landing (4.1); an apply or a dispute asks the
  landing within the max delay of t0 (`KpfStmtApply.sil` 101-104; `KpfStmtDisputePoint.sil` 131-135). A stater chooses
  when to state, never an earlier price. A gap closes at the first grid price past the level: one grid's move is 5.38
  bp at one standard deviation, 4.29 on average (c).
- **Waiting earns nothing but a chance at a liquidation.** Below the maintenance and the tolerance more, an exit by
  another key is refused on both forms: on 183 every close there (`KpfBiAnswerClose.sil` 329-336), on 249 by this
  change (today a side in the position closes there paying the fee into the counterparty's reserve,
  `KpfBiAnswerCloseBehind.sil` 5-8, 276-283: 0.243 KAS expected in the first hour). From the fill at 9.576 the price
  reaches the liquidation line 9.4241 within an hour 11.7 % of the time, within a day 75 % (c): 0.055 KAS of fee
  expected in the first hour, against 0.2 for executing at once. The user's own loop is its notes' default Executor.
- **The band** (IR12-8). A stop filling between 9.4241 and 9.5238 (P183, P249-1, c) is executed by nobody but the
  user (on 249, with the fee). The tool keeps a stop's fill two grid moves above 9.5238: a stop at 9.558 or more (c).
  A gap past such a stop of more than two grid moves leaves it dead; the side waits for its own close or liquidation.
- **The first crossing as a rule: not recommended** (a point and an answer, about 1,700 bytes, 6,800; a stop nobody
  may ever execute once its first crossing is missed).

### 2.7 The fee (IR12-2)

- **Paid at the application, to the stater** (`KpfStmtApply.sil` 164-174 pays each entry), and never at a void, a
  wrong answer or a lapse: then the position comes back holding F, and the bonds there are the rule's (a dispute posts
  R, not R + F). A late statement takes nothing of F, whatever F is.
- **Where F then goes.** Coins beyond a position's margins are whoever applies its end's (`KpfBiAnswerClose.sil`
  360-361). So the tool keeps F at most the late void's cut, (R - 0.1)/4: 0.475 KAS on P183, 0.225 on P249-1, the note's
  least 0.2 at the least (c). Then no failure of an execution pays even whoever applies the end later: a late one costs
  its stater the cut (credited to the user's margin where the counterparty states and the user is in the position,
  else burned, as the void does today), a wrong one R. Below R = 0.9 KAS (a lesser margin under 4.5 KAS at the 10 %
  bond rate) the least F exceeds the cut, by 0.175 at the most: the tool says so, and renews a note after a failed
  execution three times in a row at the most, and not while a dispute lapses (the members silent).
- **Enough?** An Executor's costs a close are about 0.022 KAS (c, from the fees measured in `ECONOMICS-AS-BUILT.md`),
  its bond is held about 75 s, and with 1 % of wrong verdicts it nets about 0.16 KAS at F = 0.2. The fee is an act's
  pay at a sum the user writes in its own note, like `ENDER_PAY` (`KpfStmtVoid.sil` 49): no role is paid (principle 5).

### 2.8 One entrance: `position exit`, and the Close button

One command for the three kinds of position and both fee switches (principle 7), with the web page's panel the same:

```
kpf position exit --position P --side a|b
    [--now]                      the user's own close at the last grid time (default; today's `position close`)
    [--stop X] [--take Y]        the ticket's levels (the tool writes lo and hi by the side's direction)
    [--after DAA | --anyone]     anyone may close at the market from DAA, or from now (no bond of the user's)
    [--fee KAS]                  the note's coins: 0.2 to the late void's cut
    [--ask-counterparty [--pay-bps N]]  a close by both written partly signed for the counterparty's loop
    [--at PRICE]                 a limit: the side offered (offer place); refused for a side behind, with the reason
    [--cancel | --replace]
```

| The user clicks | What happens | First transaction | Coins | Needs |
|---|---|---|---|---|
| Close | its own close at the last grid time; anyone applies it | 3 to 5 s | about 75 s after t0 | the bond in coins |
| Close by anyone | a note whose time is now; an Executor states it | 10 to 20 s | about 85 s | F; one dispute period watched (a delegate's loop can) |
| Stop / Take profit | a ticket; an Executor states the first grid time it may | within a grid or two of the crossing | about 75 s after it | F |
| Ask the counterparty (optional) | its loop completes a close by both within its terms | 3 to 5 s | at once | a fee agreed; no gain owed by a reserve |
| Sell at a price (optional; a side in the position) | the side offered; a newcomer takes it | when taken | at once | a taker |
| any of the above, disputed | answered with the committee's note | | about 40 s more (m: LIVE-26) | |
| disputed, members silent | the point lapses at t0 + 2,500 with `P_PRICE` (`par/lib`); the user's own close at once after | | about 4.2 min more | |

Times (c) from the 100 DAA grid and max delay and the 600 DAA period; 3 to 5 s an operation (m: LIVE-34 to -36).

**The counterparty's path (IR12-7).** The user's tool builds the close by both at its reading, the payouts moved
`--pay-bps` (5 bp proposed) toward the counterparty, funded by a coin of the user's, and signs it over the whole
transaction (`thb::sign_apart`); the counterparty's loop (job `close-both`) signs it where its payout is at least its
due at its own reading plus its terms. A partial stays valid until the position, the copy of `KpfBiCloseBoth` or that
coin is spent, so each rebuild (at most one a grid time, a minute by default) first spends the previous partial's coin
in a payment to the user that funds the next: the counterparty can send only the latest, one grid's move (5.38 bp at
one standard deviation) against 13.2 bp for a partial a minute old (c). The Close button's statement ends every
partial. On the 249 form only where no reserve owes a gain (`KpfBiCloseBothBehind.sil` 7-12).

**The book, with no price chosen** (as first written): no default book price and no falling price; a limit offer is
the user's own choice, linked to the ticket by the tool, and when either ends the position the other is spent.

### 2.9 One ticket a position side, one TP/SL a market (the founder's direction)

- **What the panel and the loop keep.** The panel holds one stop, one take-profit and one time per market and
  direction; the loop keeps one ticket per position side at those levels (a user facing N counterparties holds N
  positions, principle 2; the merge job folds those with one counterparty: on by default in the participant's own loop, one market a position, `DESIGN-SORT-LIVE.md`, "As built, the merge by default").
  *Since IR22-1's remainder* (`DESIGN-LAYOUT-W3.md`, "As built, a ticket a market"): one ticket per position side and
  market, each on that market's leg at that market's levels, and the merge job folds positions of any markets where no
  stop or take on them keeps nothing (such a stop closes the whole position).
- **Operations take priority.** A standing ticket blocks nothing (no script reads an object it does not spend). An
  execution in flight and an operation both spend the position: the first to land stands; no script can order them.
- **Renewal.** After any act that ends a ticket, one `replace`: the dead note in, the new one out, its coins moved. A
  change of the market's levels: every ticket of the market, three a transaction. New positions: `placeMany`. At every
  start and every change of levels, every other note of the user's is spent, those of ended positions included. A
  ticket has expiry 0 and is renewed before ninety idle days (`KpfOfferPlaceBilateral.sil` 199-207).
- **The user's key.** Renewal needs it online; a delegate executes and disputes but never renews. Without the user, a
  ticket ends only by the counterparty's applied withdrawal (183) or mark (249), each a statement with its bond and at
  most one per 2,601 DAA of its own time (the position is busy under it anyway); a merge or a net, each taking a
  position or a leg away; or a failed execution, costing its stater the cut or R. With the loop on, each leaves the
  stop down 3 to 5 s (m: LIVE-34 to -36) plus the wait for a copy.
- **Batch entries in `KpfOfferPlaceBilateral`** (IR12-8; the review's (c)). `replace(who, ..., olds, news, s)`: one to
  three notes of one key in, at the three places of `who` (`KpfObject.sil` 33-40), none to three out under the same id
  (no anchor), the rest to the key; the key signs once (+500 bytes, 2,000, e). `placeMany`: one anchor in, the anchor
  and one to nine notes out, one signature; nine notes of 0.2 KAS weigh 460,000 of a block's 500,000 grams (c) (+300,
  1,200, e). Moving a stop on ten positions: four transactions, 12 to 20 s, against twenty as first written.
- **Copies.** A statement lands within the max delay or never, and spends a copy of its script: four of
  `KpfBiStateBehind`, `KpfBiStateLegsBehind` and `KpfOfferPlaceBilateral` (`KpfBiState` has four,
  `bilateral_build.rs` 87), written by `library copy` (`par/ir10`, IR10-7) after the genesis, whose storage mass is near
  its bound (483,601 grams at `par/ir10`, m: its commit). Applies, voids and answers keep one copy each: they have no
  deadline, so a queue there delays coins and nothing else (IR12-8).

### 2.10 Interplay

- **The exposure rule.** An exit is a close, not an entry. A limit of a side behind would be an order of tag 32 that
  opens a second position: the panel offers a side behind Close, Stop and Take profit, and no limit.
- **A called reserve.** Anyone closes a side behind it, the reserve shown, now writing no time (2.3).
- **Liquidation, pending statements.** While any statement stands (about 70 s; under a lapsing dispute to t0 + 2,500)
  the position is another object; a stop and a liquidation stated at one grid time race, the first stands.
- **Marks** (`par/mark`: kind 2 on the 249 form, by the side's own key): the exit path is kind 4 only and is written on
  its merged source; a mark moves the entries, so it ends the ticket, and (D) raises the other side's time.
- **Several legs and markets.** The trigger reads the first row; the tool writes levels only where all legs are of one
  market, `after` alone otherwise. The script would take levels on a marked position of several markets (IR12-8), but
  only the user's key places a ticket and a merge across markets ends it, so the guard stays in the tool (in the three
  state scripts it would cost about +25 bytes each, 100).
- **A holding fee** settles in the close's rows; the tool shows the user's net at each level, the fee owed counted.

## 3. Safety

| Attack | Its cost | The user's worst | Against the first writing |
|---|---|---|---|
| A statement dated ahead, to lock a side (IR12-1) | refused: the lock time | nothing | today on 249: a called side locked for good, 0.5 KAS (c) |
| A false exit (a price beyond the band) | R when answered: 2 KAS on P183, 1 on P249-1 | F left in the position; its stop until the loop renews (3 to 5 s); its own close never held | the user's close held 4.3 min, or for good |
| The same, members silent | both bonds back; F stays in the position | as above; the tool stops renewing while disputes lapse | the liar kept F |
| A late exit on purpose | the cut: 0.475 KAS on P183, 0.225 on P249-1 (c), at any F | as above; plus the cut where the counterparty stated and the user is in the position | paid the stater from F = 0.63 (P183) |
| The counterparty's hand-over to a key of its own | nothing gained: the ticket stands | nothing | ended the ticket at will, every 10 s |
| The counterparty's withdrawal or mark, to end the ticket | a statement with its bond, once per 2,601 DAA of its own time | the stop down 3 to 5 s; the position busy under the statement, as today | the same |
| Bringing a dead ticket back (IR12-9) | not possible by any act but the user's own (2.2) | | the counterparty's two hand-overs, 20 s |
| The counterparty waits after a crossing | the fee it does not earn | a liquidation if nobody else executes (0.471 fee; 11.7 % within an hour) | 0.243 KAS expected an hour on 249 |
| The counterparty's shade | its own favour within the spread | 0.20 KAS on P183 at s = 10 (0.25 at 12.5); 0.26 against a loop without the members' prices | said 0.10 to 0.125 |
| A stale partial close by both (IR12-7) | each rebuild spends the last | one grid's move | 13.2 bp after a minute |
| A jam of a copy; spam takes; racing Executors | a fee a jam; no take passes; double spends | a stop a block later, on one of four copies | one copy |

**The user's worst case, against its own close today, P183, 100 KAS of notional (c):**

| | Its own close (today) | A stop by a stranger | A stop by the counterparty |
|---|---|---|---|
| shade | 0.12 (the tool's 12 bp against itself) | none on average; s both ways | 0.20 at s = 10 (0.25 at 12.5); 0.10 where its loop answers first |
| fees | about 0.022 | F: 0.2 | F: 0.2 |
| room past the level | | 25 bp of fill: 0.24 KAS on 10 units at 9.60 | the same |
| delay | the user's own | a grid: 4.29 bp on average, 0.043 KAS | until any Executor acts |
| bond the user holds | 2 KAS | none | none |

## 4. Changes, tests and order

### 4.1 The live fix first: t0 bounded by the present (IR12-1)

- **The line.** `require(tx.daa >= t0);` after `require(t0 % GRID == 0)` in `KpfBiState.sil` 146,
  `KpfBiStateBehind.sil` 139 and `KpfBiStateLegsBehind.sil` 144, for every kind.
- **What it is.** `tx.daa` is the transaction's lock time. The compiler writes `t0 OpDup 0 LOCK_TIME_THRESHOLD OpWithin
  OpVerify OpCheckLockTimeVerify` (review IR9, Checked 1): the lock time must be a DAA score (below 500,000,000,000) of
  at least t0, the copy's input not of the maximum sequence, and the node takes the transaction only in a block of a
  greater DAA score. Live scripts use the same form (`KpfFeePay.sil` 136, `KpfOrderCancelBehind.sil` 149,
  `KpfResTakeLeg.sil` 189, 198), and so do the members for a price (`committee/KpfEpochTable.sil` 77). Not
  `this.ageDaa` (an input's age, `KpfObject.sil` 47) nor `OpTxInputDaaScore` (an input's landing, the past): the lock
  time is the one lower bound on the present, and nothing bounds it above (IR9, Checked 5).
- **No tool change.** `bilateral_state` already writes a lock time of t0 and every input's sequence 0, the stater
  signing the whole (m: `auditT35_void.rs`, `t35_never_ahead`): no honest statement changes.
- **What it closes.** IR12-1's steps for any kind and stater; today's 249 case (a called reserve's side, R/2 = 0.5
  KAS on P249-1, c); a key's own statement dated ahead (its own side locked for good).
- **Cost.** About +14 bytes each (e), 56 at four times. The 183 and 249 manifests, the live library, the genesis and
  the registry's id move (pinned in `either_engine.rs`); positions of a library written before keep the hole, so the
  tool and the Indexer report a side's time more than 2,601 DAA past the present as a lock. `par/mark`'s
  `KpfBiStateBehind` takes the same line at its merge (one line in conflict; its pins move again).

### 4.2 Scripts

| Script | Bytes now (m: manifests) | Change | Mine | Four times |
|---|---|---|---|---|
| `KpfBiState` | 1,919 | live: the lock time. Then: the note at place 2, `hu`, the trigger at g/2, the times of 2.3, F's entry, (D) in a withdrawal's position after | +14; +370 | +56; +1,480 |
| `KpfBiStateBehind` | 2,157 (2,472 at `par/mark`) | the same, the note at place 3, `hu` with the reserve, F's entry (outs of up to 123 bytes), no time by a stranger, (D) in a mark's flag-3 output | +14; +400 | +56; +1,600 |
| `KpfBiStateLegsBehind` | 2,169 | the same, no mark | +14; +360 | +56; +1,440 |
| `KpfBiAnswerClose` | 3,298 | the key for kind 3 alone; F's entry for another key | +45 | +180 |
| `KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind` | 2,871; 2,961 | the kind-4 key check dropped; F's entry; another key's close below the line WRONG | +50 each | +200 each |
| `KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee` | 1,686; 1,687 | whose favour by the stater's key; a stranger at the spread both ways | +45 each | +180 each |
| `KpfStmtVoid` | 1,643 | a 183 statement by neither key voided when late, its cut burned (today `require(sl == EI_SHOWN)`, 217, holds it for good) | -5 | plan on 0 |
| `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind` | 2,189; 2,504 (`par/mark`) | (D): the other side's time in the position after (the apply takes the hash: to be checked at build) | +40 each | +160 each |
| `KpfOrderMatch`, `KpfOrderMatchHoldingFee`, `KpfOrderMatchBehind`, `KpfOrderMatchBehindFee` | 3,061; 3,220; 4,145; 4,284 (`par/ir10`) | (E): each side's time the later landing of the two orders, even | +25 each | +100 each |
| `KpfOfferPlaceBilateral` | 1,789 | `replace` (three) and `placeMany` (nine) | +800 | +3,200 |
| **Total** | | live: 3 scripts. Rebuild: 16 scripts, none new; the 183, 249 and default manifests change | **+42; +2,340** | **+168; +9,380** |

The rebuild splits as the exit (the first nine, without (D)) +1,280 / +5,140, the ticket's counter ((D) in four
scripts, (E) in four) +260 / +1,040, and the batch +800 / +3,200. No size limit is near: at four times the largest
changed script is `KpfOfferPlaceBilateral` at about 4,990 bytes (e), against the live `KpfResApplyLeftFeeBilateral`'s
8,227 and the engine's 1,000,000 a script (review IR12, sizes). Stacks: `KpfBiStateBehind` asked 126 of 244 (m: review
IR12's run); the note adds one argument and about six locals (e); the compiler refuses a script that could pass 244,
so the build will say, and a companion takes the trigger if it must. The exit's transaction gains the note's input
(about +300 bytes, e).

### 4.3 The tool

- **The model** (`kpf-protocol`): an exit module (`ExitNote`, `EXIT_MARK`, `hu`, `trigger_met` at g/2, `to` with
  `after`); the statement's rules of 2.3 in `bilateral.rs` and `either.rs` (times, F's entry, held); the 183 band by the
  stater's key; the close answers' key rule and the 249 line; the void's; (D) in the position after a withdrawal or a
  mark; (E) in a match's position, from the orders' landings (a match then waits for both orders to be accepted: a
  mempool reads an unaccepted input's landing as -1, IR9 Checked 2).
- **Builders and commands:** the ticket by the offer's builders with `to` marked, and `replace`, `placeMany`; the exit
  statement; matches with the stamp; the partial close by both. `position exit` (2.8) says before it signs where each
  level fires and fills, F and its bound, that levels are public, the band, what ends a ticket without the user, and
  the times; `show` of a ticket; `offer place` refuses a `to` that begins with `EXIT_MARK`.
- **The loop:** a job `exits`, on by default and open to a delegate (it states with the funder's key): every ticket of
  the registry whose trigger holds at its feed by q - s and its margin, stated within a budget of bonds, and applied.
  It disputes an exit by another key of its own participant's side beyond the committee's spread and its margin (26 bp
  at testnet), and answers with the members' prices where it holds them. The 183 watch by the stater's key. Renewal as
  2.9, with the user's key; three failed executions in a row at the most. A job `close-both` for the counterparty.
- **`registry sync` and the Indexer:** a ticket told from an offer by its `to`, its levels, live or dead by `hu`; a
  side's time more than 2,601 DAA past the present reported as a lock.

### 4.4 Tests to write

**The live fix** (`kpf-protocol/tests/t0_present.rs`, each of the three state scripts, each kind): a statement locked to
t0 passes; locked to t0 - 1 and signed again, refused by the state script; IR12-1's steps (t0 = 499,999,999,900, lock
time below it) refused; the 249 stranger's close of a called reserve's side dated ahead refused; the copy's input of the
maximum sequence refused; `t35_never_ahead` and the whole default run pass unchanged.

**The exit** (`kpf-protocol/tests/exit_engine.rs`): a stop executed by a stranger on each of the three kinds, applied,
F paid by its entry and the bond back; a take-profit by the counterparty, its own time written; a price one sompi short
of `lo (1 - g/2)` refused and at it taken; `after` refused below it and taken at it; a stranger's failed exit (wrong,
lapsed, late) writes no time, leaves F in the position and nobody's stake, and the user's own close passes at the next
grid time; the counterparty with its own time ahead refused; a late exit nets its stater minus the cut at F = 5 KAS;
the bounds of 2.3 at their edges, with the lowest and highest notes of one quorum; the counterparty's shade beyond s
answered WRONG on 183 (RIGHT before: the defect's test); a point-0 dispute of a right exit answered RIGHT (WRONG
before); on 249 another key's close below the line WRONG and the user's own there with the fee RIGHT; a 183 stranger's
late exit voided (stuck before); every band of today unchanged; no take of a note.

**The binding:** the ticket survives the counterparty's hand-over (183 and 249), an addition by anyone and the
counterparty's statement that comes back; it ends at the user's hand-over, its statement that comes back, a merge, a
net, a withdrawal or mark of either side; the counterparty's two withdrawals back at the old entry do not revive it
(D); a position of identical terms, units, price and reserve after the old one ended does not take its ticket (E);
a match's stamp even, a first statement at the next grid time after it, a merge by nobody's signature taking it;
`replace` of three, `placeMany` of nine within the storage mass, a note of another key refused; sizes and stacks.

**At the command line** (`kpf-cli/tests/exit_cli.rs`): `position exit --stop --take`, `--cancel`, `--replace`; the
loop's `exits` job stating and applying, a delegate's too; renewal after a counterparty's withdrawal in one `replace`;
notes of ended positions spent at start; the 26-bp band; `--ask-counterparty` and `close-both`, a rebuild spending the
last coin; `--anyone` with no bond in coins; `--at` of a side behind refused; the 183 watch by key; the lock report.

### 4.5 Order, and what waits

1. **Now, alone: the live fix** (4.1), on its own branch from the main line: three scripts, pins moved, its tests. It
   closes a hole that exists today.
2. **Now, tool only:** `position exit` over what exists (the own close, the offer, the close by both written partly
   signed with each rebuild spending the last coin, the `close-both` job). No script.
3. **After `par/mark` and `par/ir10` merge:** one rebuild of the 16 scripts of 4.2 on their merged sources
   (`KpfBiStateBehind` and the 249 withdrawal answer from `par/mark`, the two 249 matches from `par/ir10`), four copies
   by `library copy`, the 183 watch by key in the same build. `P_PRICE` (`par/lib`) touches no script here.
4. **Then** the loop's `exits` job, renewal, the Indexer and the web page's panel.

## 5. Questions for the founder

1. **The stop lives in a small signed note beside the position, not inside it.** Recommended: yes (inside, all 33
   scripts that read a position change, and setting a stop competes with every other use of it).
2. **The note is an offer addressed to nobody; the offer script gains "replace three" and "place nine", in four
   copies.** Recommended: yes; without them every ticket of every user goes one a block through one copy.
3. **The fee goes to whoever executes, only when the close is applied, and stays at most what a late execution costs
   its sender** (0.475 KAS on P183, 0.225 on P249-1; 0.2 by default). Recommended: yes. Paid with the bond, as first
   written, a deliberately late statement took most of it at any price.
4. **A stop fills half the tolerance past its level** (25 bp at testnet: a stop at 9.60 fills at 9.576 or lower), so
   that a close that stands proves the members' prices crossed; your loop checks every execution. Recommended: yes (a
   quarter, as first written, proves nothing); a market wanting less room lowers its tolerance.
5. **The close need not be at the first grid time that crossed.** Recommended: not a rule: Executors compete for the
   fee, waiting earns the counterparty no fee on either form now, and the rule can leave a stop nobody may execute.
6. **Anyone may execute, the counterparty included**, which may take up to twice the spread in its own favour (0.20
   KAS on 100 KAS at testnet), less where your loop answers first. The 183 form and its watch judge by who states.
   Recommended: yes to both.
7. **The Close button closes at once by your own statement** (coins in about 75 s; the bond in coins); asking the
   counterparty and selling at a price are beside it, never waited for. Recommended: yes.
8. **A side behind a reserve gets Close, Stop and Take profit, and no sale at a price.** Recommended: yes.
9. **Nobody else's failed execution makes your own close wait;** only your own failed statements do, as today.
   Recommended: yes (first written, anyone could make it wait minutes, or for good).
10. **The ticket is yours.** Only changes to your own side end it; the counterparty handing its side away does not; a
    dead ticket never fires again, because your side's time becomes its counter (stamped when the position is made,
    raised by every withdrawal or mark). Recommended: yes, with the two small changes (six more scripts, about +260
    bytes, 1,040 at four times); without them, the tool's clean-up is the only guard.
11. **One TP/SL per market in the panel;** the loop keeps one ticket per position at those levels and renews it within
    seconds after anything ends it, with your key online (a delegate executes but never renews). Recommended: yes.
12. **Build order:** the lock-time fix now and alone, since it closes a hole that is live today; the front door with no
    script change; the 16 scripts after marks and the IR10 corrections. Recommended: yes.

## As built (8 December 2026)

Built on branch `par/exitb` over the integration of the live t0 fix, marks step 1, the corrections of review IR10 and
of review IR13 and P_PRICE (`55d45a1`), in four commits: the tool alone (`5d57681`), the sixteen scripts with the model
and the builders (`cfc324c`), the artifacts and the pins (`d01a2c5`), the tests and the tool on the scripts (`ade63b3`).
No node was used. The founder accepted the twelve recommendations of section 5 on 8 December 2026; what follows is what
the code does, and where it differs from the sections above, the code holds and the choice is said.

### The plan, rebased on what is there now

- **The live t0 fix (4.1)** was built alone before this (`4819f5b`, "As built, the live t0 fix" in
  `docs/DESIGN-RESERVE-SOUND.md`); it is not built again. The sizes "now" of 4.2 are older than it: the rebuild starts
  from `KpfBiState` 1,932, `KpfBiStateBehind` 2,486 (with the mark), `KpfBiStateLegsBehind` 2,183,
  `KpfBiAnswerWithdrawBehind` 2,504 (marks step 1), `KpfOrderMatchBehind` 4,145 and `KpfOrderMatchBehindFee` 4,284
  (review IR10).
- **Marks step 1** gave the 249 form a kind 2 (`KpfBiStateBehind`, `KpfBiAnswerWithdrawBehind`,
  `KpfBiApplyWithdrawBehind`). (D) is written where the mark's position as it goes on is hashed: the state script's
  flag-3 output and its answer; the apply takes that hash and is unchanged ("to be checked at build", 4.2: it is).
- **Review IR10's** quiet of 20 DAA a copy, the `end` entry of the two 249 matches and the second copies at the genesis
  are untouched: (E) adds the stamp to each match's position and nothing else.
- **Review IR13**: every statement carries the position's legs in its payload; the exit's statement is built by the
  same builders and carries them (`post::legs_bilateral`, `post::legs_either`). The committee and epoch tables of IR13
  are not read by any script changed here.
- **P_PRICE**: a disputed exit's price lapses at t0 + 2,500, within the stater's time t0 + 2,601 where one is written;
  where none is written (a stranger) nothing waits on it.
- **Copies (2.9)**: the genesis cannot hold four of `KpfBiStateBehind`, `KpfBiStateLegsBehind` and
  `KpfOfferPlaceBilateral`: with three more of each its storage mass is 523,603 grams, above a block's 500,000 (m). They
  are `bilateral_build::EXIT_COPIES`, written by `library copy` after the genesis, three more of each in one transaction
  a script (`four_copies_by_library_copy`). The genesis is as before.

### The scripts (sixteen, none new)

| Script | Bytes before | After | Deepest stack seen (of 244) | What changed |
|---|---|---|---|---|
| `KpfBiState` | 1,932 | 2,822 | 115 (an exit) | the exit through the note at the second and third places of `who`; `xn`; the trigger at g/2; who writes a time; the fee's entry; (D) in a withdrawal's position after |
| `KpfBiStateBehind` | 2,486 | 3,491 | 116 (an exit) | the same on 249, the note at the third place; a stranger's close of a called reserve's side writes no time; (D) in a mark's flag-3 output |
| `KpfBiStateLegsBehind` | 2,183 | 3,108 | 133 (an exit) | the same, no mark |
| `KpfBiAnswerClose` | 3,298 | 3,307 | 121 | a close by any key; `ob`, the outputs shown, an exit's last entry read |
| `KpfBiAnswerCloseBehind` | 2,871 | 2,958 | 113 | the same; below the maintenance and the tolerance more the side's own key alone (IR12-5) |
| `KpfBiAnswerCloseLegsBehind` | 2,961 | 3,047 | 122 | the same |
| `KpfBiAnswerPrice` | 1,686 | 1,703 | 113 | whose favour by the stater's key, a stranger at the spread both ways |
| `KpfBiAnswerPriceHoldingFee` | 1,687 | 1,704 | 113 | the same |
| `KpfStmtVoid` | 1,643 | 1,635 | 79 | a 183 statement by neither key voided when late, its cut burned |
| `KpfBiAnswerWithdraw` | 2,189 | 2,273 | 116 | (D): the other side's time raised in the position after |
| `KpfBiAnswerWithdrawBehind` | 2,504 | 2,589 | 108 | (D) in the mark's position after |
| `KpfOrderMatch` | 3,061 | 3,089 | 119 | (E): each side's time the later landing of the two orders, even |
| `KpfOrderMatchHoldingFee` | 3,220 | 3,248 | 119 | (E) |
| `KpfOrderMatchBehind` | 4,145 | 4,173 | 129 | (E) |
| `KpfOrderMatchBehindFee` | 4,284 | 4,312 | 140 | (E) |
| `KpfOfferPlaceBilateral` | 1,789 | 8,241 | 60 | `replace` (one to three notes in, none to three out) and `placeMany` (one to nine notes) |

(m: the artifacts; the stacks from `auditX1_exit.rs` `sizes_and_stacks`, every path of that file on one world, and
from `either_engine.rs` and `bilateral_fee.rs` for the legs close answer, the fee price answer and the two fee
matches.) Every one is within the project's budget of 230. The design's estimate was +2,340 bytes, 9,380 at four
times; measured +9,761, about four times, of which `KpfOfferPlaceBilateral` is +6,452: the loops of `replace` (three) and
`placeMany` (nine) are unrolled, about 386 bytes a note.

**How the scripts differ from 2.3 and 4.2 (the code holds):**

- **The note is checked by its script, not by its slot.** The state script holds the note's input to the position's own
  redeem script with the note's state in it (an object of the same library under the same id), which costs less than
  reading the note's signature script, and binds the same.
- **The fee's entry is read from the outputs shown.** 2.3 had the close answers take F as an argument held by the outs
  hash. An argument an answerer chooses would let anyone answer a right close WRONG by giving another F, so the three
  close answers take `ob`, the outputs, check `blake2b(ob)` against the statement's hash and accept the dues, or the
  dues and one more entry to the stater (kind 4 only). Consequence: a side's own close may end with one more payment to
  itself, of at most what the position holds beyond its margins (whoever applies the close has it otherwise); a
  liquidation's outputs stay exact.
- **The side's own key may spend its note** (its own loop executing its own ticket in one transaction); it writes its
  own time, as its close does.
- **The trigger reads the first row's price** (`said` 116..124), the tolerance from the form (19..27), q = g/2
  rounded down.
- **(D)** is `raised_time(T, t0) = later(T, t0)`, plus one where the parity would change, plus 2; on 183 in the
  withdrawal's first output (the state script and `KpfBiAnswerWithdraw`), on 249 in the mark's flag-3 output (the
  state script and `KpfBiAnswerWithdrawBehind`).
- **(E)** is `OpTxInputDaaScore` of the two order inputs, the later, plus one where odd; a match must wait for both
  orders to be accepted (a mempool reads an unaccepted input's landing otherwise).
- **`replace`** takes the key once and the notes' fields in 104 bytes each (h, side, base, price, gift, to, expiry):
  note i at place i of `who`, the places after the last naming it again, all under one id, the id's outputs exactly the
  new notes; where the coins go is the key's, which signs the whole transaction. **`placeMany`** writes the notes
  first and the anchor last.
- **Storage mass, measured:** a note is an output under a covenant, two storage units, so a note of 0.2 KAS weighs
  200,000 grams (KIP-9: C p^2 / value), four times the 50,000 the design counted (2.9). So `placeMany` places two
  tickets of 0.2 KAS in a transaction (443,400 grams), not nine; nine fit at 0.85 KAS each (466,922 grams); a
  `replace` of three is 144,027 grams (its inputs count). The script keeps nine; the tool places as many as fit.

### The ticket's binding, as built (2.2)

`hu = blake2b(push(fixed) + i9(T))`, on the 249 form `+ push(sid)` (`exit::hu_183`, `exit::hu_249`). The rule holds at
the engine (`auditX1_exit.rs`): the counterparty's hand-over leaves the ticket alive and an execution after it passes;
the user's hand-over, its statement that came back, a merge, and a withdrawal of either side applied (D) each end it,
refused by the model and by the script; the counterparty's two withdrawals, the second back at the old entry, leave the
old legs and entries with A's time risen twice, and the old ticket is refused; a position of the same terms, legs and
entries born later at the engine's match is stamped with its orders' later landing (8,002 there) and the old ticket is
refused on it. The one way back that remains is the design's: two births of identical positions whose later order
landed at the same DAA score.

### The fee, as built (2.7)

The note's coins are the last entry of the close (flag 1, the stater's key, all the note holds), held in the statement
beside the position's coins; `KpfStmtApply` pays them with the dues, and the stater's bond after them. A late exit
voided gives the position back holding the note's coins (a stranger's cut burned, 0.1 KAS to the ender, the stater the
rest of the rule's bond); a lie answered WRONG the same; the dispute's bond is the rule's. The tool keeps F between
0.2 KAS and the late void's cut of the side's close (`exit::fee_cap`).

### The pins (`either_engine.rs`, from the fresh compile)

The default manifest 26004ef0 to a240b3ef (`KpfStmtVoid`), the 183 manifest ab923f5b to 8d182135, the 249 manifest
aa9adc72 to 1d925fb9, the first 94 2f8a2210 to 00d03db6, all 124 774e884f to 3c44ff19, the genesis b0477730 to 4219ca3c,
the registry 03a760c7 to 15ef5c08. The genesis is 12,011 bytes and its storage mass 490,874 grams of 500,000, both as
before. The sizes of the sixteen are pinned as in the table above; `KpfBiState.state` takes 13 arguments (`xn`),
`KpfBiAnswerClose.answer` 21 (`ob`), the offer script has six entries.

### What the founder decides

1. **`placeMany` of nine.** A ticket of 0.2 KAS weighs 200,000 grams of a block's 500,000 (a covenant output is two
   storage units), so one transaction places two tickets of 0.2 KAS, or nine of 0.85 KAS. The script's nine cost 6.4 kB
   of script that every place, cancel, refund and replace of a note now carries (about 0.00006 KAS a transaction at
   the least fee rate). Recommendation: keep the script as built (the tool places as many as fit), and decide the
   default ticket coins with the next fee review: at 0.2 KAS a user with ten positions places five transactions.
2. **Four copies.** The genesis holds no more copies (523,603 grams with them). Recommendation: the library's creator
   runs `library copy` three times after `library create` (three more of `KpfBiStateBehind`, `KpfBiStateLegsBehind`
   and `KpfOfferPlaceBilateral`), and the tool says so; a library written before keeps the old scripts anyway.
3. **A side's own close may carry one more payment to itself** of what the position holds beyond its margins (the
   price of reading an exit's fee from the outputs' shape, not from an argument an answerer could choose).
   Recommendation: accept; that surplus is whoever applies the close's today, and the side applies its own close.

### What the user sees (the tool)

One entrance for the three kinds of position, read from the file: `kpf position exit --position P --side a|b`.

| The user types | What happens | Times (c, design 2.8) |
|---|---|---|
| (nothing more), `--now` | its own close at the last grid time (`position close` of the form, as it is) | first transaction 3 to 5 s; coins about 75 s after t0 |
| `--stop X`, `--take Y`, `--after DAA`, `--anyone`, `--fee KAS`, `--dir DIR` | a ticket: the offer note to the exit's mark, levels by the side's direction (levels only where the legs are of one market), F 0.2 KAS by default, refused above the late void's cut of the side's close; told before it is signed where each level fires and fills, F and its bound, that levels are public, what ends a ticket without the user, the times; a stop that fills within two grid moves (11 bp) of the close band refused unless `--force`; `--dir` keeps one stop, one take-profit and one time a market and direction (`DIR/exits.json`) | placed in one transaction; executed within a grid or two of the crossing, coins about 75 s after |
| `--replace`, `--cancel` | one `replace` transaction (up to three standing tickets in, the new one out, their coins moved); a cancel by file or by folder, dead tickets of the key with it | 3 to 5 s |
| `--execute --ticket T --position P (--price X \| --prices ...) --t0 DAA [--reserve R]` | anyone executes a ticket: the funder states the side's close through it; refused for a dead ticket or a price short of the line; says whose time is written | 3 to 5 s; the fee paid at the apply |
| `--ask-counterparty [--pay-bps 5] [--previous FILE]` | a close by both written partly signed, funded by one coin of the user's; a rebuild first spends the previous partial's coin to the user's own key (IR12-7); on 249 only where no reserve owes a gain; the counterparty lands it with `key sign` | 3 to 5 s; coins at once |
| `--at PRICE` | the side offered (`offer place`); refused for a side behind a reserve | when taken |

`offer place --to` refuses a key that begins with the exit's mark; `show --object TICKET [--position P]` says a ticket,
where its levels fill and whether it is live on P.

The loop (`executor run`), job `exits`, on by default and open to a delegate: a ticket whose trigger holds is executed
at its first grid time (the line, half the tolerance past the level, once the reading is within the stater's spread
less 5 bp of it; the reading past the line; or the time come), others' tickets within `--exit-bonds KAS` (20 a round
by default), the user's own through its note in one transaction; the existing apply job applies it and the fee is
paid then. Every dead ticket is spent at once and renewed in the same `replace` (three a transaction); a side with no
ticket gets one at the folder's levels by `placeMany` (as many as fit a block's storage mass: two of 0.2 KAS); a
ticket a week from ninety idle days is renewed. The 183 watch judges a price by the stater's key, as the 249 one; both
dispute an exit stated by another key of their participant's side beyond the committee's spread and its margin (26 bp
where the epoch table is given, `--epoch-table`; else the most spread and its margin, 28 bp). The readers (the loop,
`registry sync`) rebuild a match's position with its stamp from the two orders' landings, and an exit's statement with
the note's coins.

### Tests

- **At the engine,** `crates/kpf-protocol/tests/auditX1_exit.rs` (15 tests): a stop executed by a stranger, by the
  counterparty and by the user's own key through the note, the time each writes (none, the counterparty's own, the
  user's own), applied with the fee and the bond to the stater; a stranger's stop past the line where the committee's
  price is at the level answered WRONG at its price, RIGHT at the line, the other verdict refused; the counterparty 12 bp
  in its own favour answered WRONG on 183 (by the side said it was right); a late exit voided and a lie answered WRONG,
  the position again holding the note's coins, the bonds the rule's; the counterparty's hand-over leaving the ticket
  alive; the user's hand-over, its statement that came back, a withdrawal of either side and a merge each ending it, by
  the model and the script; a dead ticket never firing again after the counterparty's two withdrawals back at the old
  entry, nor on a position of the same terms born later at the engine's match (stamped 8,002), whose first close passes
  at the next grid time; every line a sompi off refused (the low and high lines, the time, the fee's entry a sompi short
  and a sompi more, the note on the other side, a note of A's time a DAA off); IR12-1 through the note (a stop dated
  ahead refused at the copy alone, the counterparty before its own time refused and at it taken, a stranger's failed
  exit holding nothing); the 249 form (a stranger's stop applied with its fee; another key's exit below the line refused
  by the model and its end answered WRONG, the side's own there with the fee; the counterparty's mark raising A's time);
  the legs form's stop by a stranger applied; point 0 of a stranger's stop answered RIGHT through `ob`; (D) at both
  withdrawal answers; `replace` of three and of two into none, `placeMany` of two at 0.2 KAS and of nine at 0.85 KAS
  (three at 0.2 refused by the storage mass); three more copies of each of `EXIT_COPIES` by `library copy`; the sixteen
  scripts' bytes and stacks.
- **At the command line,** `crates/kpf-cli/tests/exit_cli.rs` (7 tests): the own close on 183 and 249; a ticket placed,
  read back, shown live and dead, a second refused, replaced in one transaction, cancelled by file and by folder with a
  dead one; F above the cut and a stop at the band refused; a short side's levels and "close by anyone"; the close by
  both asked, cosigned, rebuilt on the previous partial's spent coin, on 249 too and refused where a reserve would owe a
  gain; the sale at a limit and its refusal for a side behind; `offer place --to` of the mark refused; an Executor's loop
  executing another key's ticket on 183 (no time written) and applying it with the fee to the Executor; the
  counterparty executing by hand (its own time); a price short of the line refused; a 249 execution; the loop spending a
  dead ticket and placing a new one in one `replace`; the 183 watch disputing the counterparty's 40 bp shade (by the
  side said it stood under 66); match stamps read back from the orders' landings.
- **Moved by the rebuild,** each with its reason: the matches stamped where a test writes the model's match itself;
  the other side's time raised by an applied withdrawal (a leaver's offer note, ended by the stayer's applied
  withdrawal, now stays dead when the entries are struck back: the T34-2 case of re-striking is closed for offers too);
  anyone's close of a called reserve's side writing no time; a stranger's late statement on 183 bytes voided; argument
  counts and sizes; at the command line, a merge's coin after the stamp and an offer's time.
- **The default run:** 1,099 passed, 0 failed (138 binaries); `kpf-artifacts check`: the pinned artifacts match a fresh compile.

### Not built

- The web page's panel (4.5, step 4).
- Built since, in "As built, the exit's leftovers" (at the end of this page): the counterparty's job `close-both`
  (2.8), the partial reaching it on chain; IR12-1 point 3, the tool, the loop and the Indexer reporting a side's time
  past the present as a lock; the Indexer telling a ticket from an offer in its listing; `library create` running the
  three `library copy` transactions itself.

## As built, the corrections of review IR14 (8 December 2026)

Built on branch `par/ir14` over `b34ddc2` and the review (`fac0efd`, `docs/audit/REVIEW-IR14-exit-build.md`). No node
was used. `docs/PRINCIPLES.md` holds over this section; where it differs from the sections above, the code holds and
the choice is said. Six scripts change (the three state scripts and the three close answers); the offer script does
not.

### IR14-1 (high): a failed execution moves nothing of the user's

**The root, at the script.** The review's correction 3 asked that the note's coins, left in the position by a void, a
wrong answer or a lapse, be credited back to the user. Built instead: they never leave the note.

- **An execution writes the ticket again.** `KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind` spend the
  note, as before, and require the id's next output (after a reserve shown) to be that note again: its own script, no
  less value. The statement holds the position's coins alone; `held` no longer counts the note.
- **The fee is the note's `gift`**, a number the user signs, not its coins. `xn` grows to 40 bytes (`lo`, `hi`,
  `after`, `expiry`, the fee), and the note's state is rebuilt with it; the last entry of `outs` is exactly (the
  stater, the fee), a payment (0.1 KAS or more).
- **The fee comes out of the side's own share**, read by the three close answers: where `ob` has one entry more than
  the end's, its last is the fee to the stater, taken from the side said. On 183 bytes, and for a side in the position
  on 249, from its due, which stays a payment. For a side behind, from what the end's note brings its reserve: the
  note holds the fee less, and keeps what the reserve's apply keeps (a note's least, and the payee's least where both
  are behind: the fee is 0.8 KAS at the most there). Where both are behind and the side won, the loser's note also asks
  the fee less, so the loser pays nothing of it. Anything else is answered WRONG.
- **What follows.** A void, a wrong answer or a lapse gives back the position as it was (as the void's credit writes
  it), and the note stands where it stood. Nothing of the user's is ever in the position, so neither the counterparty's
  own close nor whoever applies an end can take it. A side's own close may still end with one more entry to itself, but
  that entry is now paid out of its own due: it takes nothing (the third question of "What the founder decides", above,
  falls away). A stranger's or the counterparty's failure ends no ticket, so nothing is renewed. The side's own key's
  failure writes its own time, which ends the ticket, as before.

**The bound on the fee, by the tool.** `exit::fee_cap(R)` is what a late execution costs a stranger on the bond `R` of
the side's close: `KpfStmtVoid`'s cut of a stater of neither key, `max((R - 0.1)/4, 0.1)` and at most `R - 0.1`. That is
0.1 KAS for R from 0.2 to 0.5 KAS (it was `max(.., 0.2)`, which the cut did not cover). `position exit` writes 0.2 KAS
or the bound where that is less, refuses more, and on a side behind refuses more than 0.8 KAS. The script holds no such
bound, for two reasons:

1. An execution that does not stand pays its fee to nobody, so no bound is needed for safety.
2. A bound at the script would harm. One that refused would let the counterparty disarm a stop by withdrawing its
   margin to lower R. One that clipped the fee would add bytes to three state scripts for nothing.

**The loop.** A side's ticket is renewed three times in a row at the most (`exits-renewals.json` in the loop's folder,
by the position's fixed part, the side and its key). The fourth time the loop places none and alarms every round until
a ticket of that side stands again. Nothing is renewed while a statement or a disputed point stands on the position
(IR14-3).

**Numbers** (`node -e`, from the void's rule and the fees measured in `auditIR14_exit`). A round is one failed
execution. Its exit transaction pays 0.0523 KAS, and the void 0.0063.

| R (KAS) | Fee bound | A stranger, late: loses / gains | The counterparty, late: loses / gains (the user's margin gets) | Stranger and counterparty together | A wrong one: its stater loses | The user, a round |
|---|---|---|---|---|---|---|
| 0.2 | 0.100 | 0.159 / 0 | 0.077 / 0 (+0.025) | -0.159 | 0.2 | 0 |
| 0.4 | 0.100 | 0.159 / 0 | 0.127 / 0 (+0.075) | -0.159 | 0.4 | 0 |
| 0.6 | 0.125 | 0.184 / 0 | 0.177 / 0 (+0.125) | -0.184 | 0.6 | 0 |
| 0.9 | 0.200 | 0.259 / 0 | 0.252 / 0 (+0.200) | -0.259 | 0.9 | 0 |
| 2 | 0.475 | 0.534 / 0 | 0.527 / 0 (+0.475) | -0.534 | 2 | 0 |
| 10 | 2.475 | 2.534 / 0 | 2.527 / 0 (+2.475) | -2.534 | 10 | 0 |

No row gains, because no failed execution pays anybody anything: the fee is paid only by a close that stands. On 249
bytes, where the user is behind its reserve, the counterparty's late cut is burned instead of credited, 0.1 KAS at the
least, and it gains nothing either. The user loses nothing when another key's execution fails, and gains the cut when
the counterparty's was late and the user is in the position. When its own
key's fails (its loop's own execution, landed late), it loses its own cut to the counterparty and one renewal (a
`replace` of one into one, 0.0434 KAS). The loop bounds that to three in a row: at most 0.355 KAS at R = 0.4, 1.555 at
R = 2.

### IR14-5 (medium): a ticket's storage mass, and how the mempool ranks it

- **A ticket holds 1 KAS of the user's own coins** by default (`exit::TICKET_VALUE_DEFAULT`; `--ticket-coins KAS`;
  `place` asks the fee and a note's least at the least). It weighs 40,000 grams, against 200,000 at 0.2 KAS. The coins
  come back at a cancel or a `replace`, and an execution writes them again (IR14-1).
- **Ticket transactions pay every mass the mempool ranks them by** (`FeeMode::Priority`), storage among them. This
  covers a placement, a `placeMany`, a `replace`, a cancel and a refund of tickets (`bilateral_build::notes_fee_mode`:
  any note to the exit's mark), and an exit. An offered side's note pays as before.

Measured (m, `auditIR14_exit`, `ir14_5_ticket_transactions_rank_with_the_floor`; 100 sompi a gram is the floor):

| Transaction | Bytes | Storage (grams) | Fee (KAS) | Rank (sompi a gram) |
|---|---|---|---|---|
| `placeMany` of nine at 1 KAS | 10,868 | 403,400 | 0.4034 | 100 |
| place one at 1 KAS | 9,312 | 83,400 | 0.0834 | 100 |
| `replace` of one into one | 9,358 | 43,400 | 0.0434 | 100 |
| cancel of one | 9,190 | 13,400 | 0.0184 | 100 |
| an exit (183), the ticket written again | 4,960 | 44,994 | 0.0450 | 100 |

As built they ranked at 4 to 9 sompi a gram. The price is the storage. A placement costs 0.083 KAS where it cost 0.019
unranked, and an Executor's exit about 0.045 to 0.052 KAS where it cost 0.010: the ticket written again is 40,000 grams.
That is still well within the fee of 0.2 KAS. "3 to 5 s" (2.9) holds on an idle chain. Under load each ticket
transaction now waits its turn at the floor, as any other does, and the tool says so.

### `placeMany` and `replace`: nine and three, as built

The limit of two each (5,152 bytes), decided on the reviewer's recommendation, was premised on tickets of 0.2 KAS, of
which a block's storage takes two. At 1 KAS nine fit one `placeMany`: 403,400 of 500,000 grams, with room for the funder's change and a ticket
somewhat smaller. So the limits stay, and `KpfOfferPlaceBilateral` stays 8,241 bytes, unchanged. A ticket transaction's
fee is set by its storage mass, not its bytes (above), so the 3,089 bytes of the smaller script would save nothing on a
placement or a renewal. They would save 0.0062 KAS only where compute sets the fee: a cancel, and an offered side's
operations. Placing ten tickets takes two transactions, 0.49 KAS, against five, 0.62 KAS, at two a transaction.

### The lows

- **IR14-2 (one stamp, two positions): guarded by the tool; the script cannot tell the two apart.**
  - Why not at the script. A stamp that rounds to an even time within one grid time of the landing cannot be one to
    one. Nothing in a position that the counterparty's acts leave alone is unique to its birth: binding its key would
    let its hand-over end the ticket (IR12-6). A mark of the birth in the position's bytes would change all 33 scripts
    that read the two layouts (2.2's last row: about +2,500 bytes, +10,000 at four times, estimated, not built).
  - The guard. `position exit --dir` refuses a ticket on a position whose side bytes another position of the folder
    shares, where levels other than the market's are kept for that market and direction. The market's levels, a
    `--replace` (which moves the market's levels) or `--force` pass it, and the tool says so. At the market's levels the
    twins' tickets are alike, so the harm is gone.
- **IR14-3: kept.** The loop's job exits holds a ticket alive where it fits the position a standing statement or a
  disputed point binds, and places none beside it.
- **IR14-4: read back.** A rebuild of the close by both finds the previous partial in `--previous FILE`, in `--dir`, or
  in its own out folder, where it wrote it. It spends its coin first, with no flag needed.
- **IR14-6: told.**
  - `library create` prints the three `library copy --copy NAME --count 3` commands.
  - `library status` reports a script of `EXIT_COPIES` with fewer than four copies.
  - The loop's job exits alarms once while the library holds fewer than four of any. It counts them from the node, or
    from `--scripts DIR` without one.
- **IR14-7: the defaults.**
  - The band. Without `--epoch-table`, the loop judges another key's exit at the committee's spread from a
    `--committee FILE` of it, else at the testnet's terms (10 basis points): 26 with the margin, not 28.
  - The delegate. A delegate's loop runs `exits` by default; it executes, never renews.
  - The budget. `--exit-bonds` (20 KAS) counts the funder's exits of other keys' tickets not yet applied, not a round's
    alone.

### The scripts

| Script | Before (the exit's build) | After | Deepest stack seen (of 244) | What changed |
|---|---|---|---|---|
| `KpfBiState` | 2,822 | 2,804 | 116 | the note written again; `xn` of 40 bytes, the fee its gift; `held` without the note |
| `KpfBiStateBehind` | 3,491 | 3,531 | 116 | the same, the note after a reserve shown |
| `KpfBiStateLegsBehind` | 3,108 | 3,148 | 133 | the same |
| `KpfBiAnswerClose` | 3,307 | 3,505 | 121 | the fee out of the side's due |
| `KpfBiAnswerCloseBehind` | 2,958 | 3,438 | 121 | the fee out of the side's share: its due, or what its note brings its reserve (and asks, both behind, the side winning) |
| `KpfBiAnswerCloseLegsBehind` | 3,047 | 3,539 | 124 | the same |

(m: the artifacts; the stacks from `auditIR14_exit.rs` `sizes_and_stacks_ir14`, every path of that file on one world,
each answer at point 0 of an exit on its form.) All are within the project's budget of 230. In all, +1,232 bytes; the
two 249 answers' +480 and +492 are the fee's three cases built into the note.

### The pins (`either_engine.rs`, from the fresh compile)

The 183 manifest 8d182135 to 19ca2d98 (`KpfBiState`, `KpfBiAnswerClose`), the 249 manifest 1d925fb9 to 910d967a, the first 94
00d03db6 to 08bb50a4, all 124 3c44ff19 to bf492e5c, the genesis 4219ca3c to 7d801bcf, the registry 15ef5c08 to 1b613621.
The default manifest (a240b3ef) does not move: no shared script changed. `kpf-artifacts check`: the pinned artifacts match
a fresh compile.

The genesis is 12,011 bytes and its storage mass 490,874 grams of 500,000 at 11 KAS a copy, as before: the outputs
hold a script's hash, not its bytes. The size pins of the six move as in the table above (`bilateral_fee`,
`bilateral_legs`, `bilateral_step2`, `either_engine`, `auditM1_mark`).

### Tests

- **At the engine,** `crates/kpf-protocol/tests/auditIR14_exit.rs` (10 tests), each test that showed a defect as built
  turned to the corrected behaviour:
  - Three late executions by a stranger on a bond of 0.4 KAS. Each gives back the position exactly as it was and
    leaves the ticket standing, and the stranger loses 0.1 KAS a round. The counterparty's own close taking 0.6 KAS
    more is refused, and an execution in time pays the fee out of A's due.
  - The counterparty's late execution costs it 0.075, to A's margin. The position then holds nothing beyond its
    margins, and the ticket executes again.
  - The fee out of the share on 249: a side behind, both behind won and lost, and the legs form. Each is answered RIGHT
    at point 0, with WRONG refused, and the side behind's stop is applied.
  - Tickets of 1 KAS: nine in one `placeMany`, and every ticket transaction at 100 sompi a gram by the mempool's
    measure.
  - The sizes and stacks of the six scripts.
  - IR14-2 stays at the engine as built, and IR12-3, IR12-6 and IR12-9 hold.
  - `auditX1_exit.rs` (15) moved: the statement holds the position and the bond, the note is written again, A is paid
    its due less the fee, and a late exit voided or a lie answered WRONG gives back the position exactly as it was, with
    the ticket executing again.
- **At the command line,** `crates/kpf-cli/tests/auditIR14_cli.rs` (6):
  - the fee's bound said, and 0.2 refused on a bond of 0.4;
  - three renewals, then the alarm, and the count starting again;
  - the twins' guard;
  - a ticket kept under the counterparty's statement;
  - the rebuild read back from the out folder;
  - the copies told and alarmed;
  - a delegate's exits, the 27-basis-point shade disputed, and the budget counting an exit not yet applied.

  `exit_cli.rs` (7) moved to the fee and the coins. `bwatch::tests::ir14_1_an_exit_and_its_ticket_again_are_read`: an
  exit's statement read holding the position's coins alone, and the ticket again at its output.
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR14_exit`: 10 passed;
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR14_cli`: 6 passed.
- **The default run:** 1,116 passed, 0 failed (140 binaries). The first run found four, mended and run again:
  `bilateral_step2`'s three pinned costs of a statement's round, 2,000 sompi less with `KpfBiState` 18 bytes shorter;
  and `par_tool_cli`'s band of a statement that is no exit, which IR14-7's default had first moved too (it now holds
  for exits by another key alone). `kpf-artifacts check`: the pinned artifacts match a fresh compile.

### What the founder decides

1. **The ticket survives every execution that does not stand, and its fee comes out of the side's own share.** The
   execution writes the note again, and the close pays the fee out of the user's due, or the reserve's share behind
   one. Recommended: yes. Nothing of the user's is at stake on any failure, and a stop is never down because another
   key failed.
2. **A ticket holds 1 KAS of your own coins**, which come back at a cancel or a `replace`. Its transactions pay their
   storage at the floor, about 0.08 KAS to place one (0.045 a ticket in a batch of nine), and an Executor about 0.05
   KAS an exit. Recommended: yes. At 0.2 KAS a ticket weighed five times as much and ranked at a tenth of the floor.
3. **The fee's bound is the tool's, not the script's** (0.1 KAS on small positions, a quarter of the bond less 0.1
   above). Recommended: keep the tool's bound as the default. A script bound would protect nothing now, and one that
   refused would let the counterparty disarm a stop.
4. **`placeMany` nine and `replace` three, as built** (8,241 bytes), against two and two (5,152). Recommended: keep at
   1 KAS tickets. Choose two and two only if tickets go back to 0.2 KAS.
5. **Two positions stamped at one DAA stay alike at the script; the tool guards them.** Recommended: accept. The
   script fix is a birth mark in the position's bytes, all 33 scripts.

## As built, the exit's leftovers (8 December 2026)

Built on branch `par/exitc` over `68c3850`, at the tool, the loop and the Indexer: no `.sil` script, artifact or pin
changed. No node was used. `docs/PRINCIPLES.md` holds over this section; where it differs from the sections above, the
code holds and the choice is said. The four of "Not built" (in "As built", above) are built; the web page's panel is
not.

### How a partial reaches the counterparty: on chain, in its carrier's payload

**The question.** The counterparty's path (2.8) has the user's tool write a close by both partly signed and the
counterparty's loop sign it last. Something has to bring the partial from one machine to the other, and the founder
allows no off-chain communication and no relay.

**The choice: the transaction that kills the previous partial carries the new one.** IR12-7 already has each rebuild
send one transaction of the user's own: the payment that spends the previous partial's coin. That transaction, the
*carrier*, now holds the new partial in its payload. No script reads a payload, and the statements already carry their
legs there (review IR13). It is the simplest way that needs no relay:

- A folder the loop already reads (`--sync-dir`) is the registry's. `registry sync` writes it from the chain, so
  nothing of the user's machine reaches it except through the chain.
- A folder that both machines read is a relay.
- The carrier is a transaction the design sends anyway. The previous partial is dead the moment its carrier lands, and
  the new one is on chain in the same transaction.

**One offset.** A partial cannot spend an output of the transaction that carries it. The partial's signature covers
its coin's outpoint, and that outpoint's id covers the carrier's payload. So:

1. The carrier pays the coin it spends to the user's own key, less its fee.
2. The output it writes funds the partial after the next one.
3. The new partial is funded by the coin the carrier before wrote.

A first partial is funded by a coin of 1 KAS split from the funder's, so it takes two transactions. Every rebuild is
one. Where a carrier's coins hold less than 0.5 KAS, the funder's coin is added to them. The partial's file
(`exit-ask-ID.json`) keeps three things: its coin, the coin its carrier wrote (`next`) and the coins its carrier spent
(`carrier_spends`).

**How the counterparty's loop finds it** (`bwatch::asks_read`, with a node):

1. The position names the user's key. The loop lists that key's coins, one request a round for every position it
   faces.
2. A coin can be of a transaction that the loop's reading of the chain accepted and that the loop has not read. The
   loop follows such a coin to its transaction: the chain block that accepted it, then the blocks that block merged.
   It does this for two coins a round at the most, the newest first.
3. A payload that begins with `kpf exit ask 1` (`exit::AskNote`, borsh) and holds a partial of one of its positions,
   waiting for its key, is written to the loop's folder as a partial's file.

The loop keeps the carriers it read (`close-both-read.json`, the last 1,000). Without a node, the job reads the
folder's partial files alone. The tests run that way.

**What it adds to a node's load.** One `getUtxosByAddresses` a round for the users' addresses. For each new carrier,
a chain block and the blocks it merged (one to ten `getBlock`, e). At most two carriers a round.

**Measured** (m, `exit_rest_cli`): the payload of a close by both on 183 bytes is 2,368 bytes, and on 249 bytes
3,327. Its carrier pays 0.0053 KAS and 0.0072 KAS at the relay floor.

**The limits.**

- The partial is public. Anyone reads the user's proposed payouts. Only the counterparty can sign it: the user signed
  the whole transaction.
- A carrier is read once it is in a block. Until then the loop does not see it.
- A carrier whose accepting block left the loop's store of the chain before the loop read it is not read. The next
  rebuild's carrier is.

### The counterparty's job `close-both` (2.8)

`executor run --dir DIR --keys KEY ... --jobs ...,close-both [--pay-bps 5]`. It is off unless named, because a close by
both ends the participant's position, and that is the participant's own choice. A delegate's loop refuses it: it holds
no key.

The job looks at each position of the folder where one side's key is the participant's (the loop holding it) and the
other side's is not. It takes the partials of that position from the folder, matched by the position's state hash:

1. **The latest alone** (IR12-7). A partial whose coin another partial's carrier spent is dead: it is said so and
   moved to the folder's `spent/`. The live one is judged.
2. **What the participant's key signs is bounded first** (found by the coordinator in the first build). `key sign`
   signs every input left to its key and every signature of its key that a script waits for, over the whole
   transaction. So the job refuses a partial that:
   - leaves any plain coin to a key (a close by both is funded by the user alone: it could otherwise take a coin of
     the participant's);
   - spends anything but this position, one copy of its close's script (`KpfBiCloseBoth`, or the 249 form's
     `KpfBiCloseBothBehind` or `KpfBiCloseBothLegsBehind`) and the user's coins (it could otherwise close a second
     position of the participant's, its payouts counted against this one's due);
   - waits for a signature of the participant's anywhere but in that one copy.
3. **Its terms.** The partial must spend the position as the folder holds it now, and wait for no signature but the
   participant's. The loop's newest reading of each leg's market must be within the max delay. The partial must pay the
   participant at least its due at that reading and `--pay-bps` of the notional more (5 basis points unless said).
4. **Never where a reserve owes a gain** (`KpfBiCloseBothBehind` 7-12). On the 249 form, a partial is refused where, at
   the loop's reading, a reserve would owe a gain. For a side behind its reserve, what the close's note brings that
   reserve counts as its payout.
5. **Landed by `key sign`.** The whole transaction runs in the engine before anything is sent. With a node, its inputs
   are looked up there, so a partial whose coin or position is gone is refused there too.

### A side's time as a lock (IR12-1, point 3)

`exit_cmds::locks_of` reports a side's time as a lock where it is later than a statement of the present writes
(`Bilateral::next_time(now)`: t0 + 2,601 at the reference terms of a 600-DAA dispute period and a 100-DAA max delay).
Only a statement dated ahead of the present writes such a time, and a library written before the live t0 fix still
takes one. The bound is the position's own: a position with a longer dispute period writes a later honest time.

It is reported in three places:

- **`show --object POSITION --daa NOW`** (or `--node`), on both forms. Without a present, `show` says how to give one.
- **The loop**, on every position it watches, as an alarm every round.
- **`registry sync`**, by a line for each locked side, in its listing (`locks`) and in the count.

The line says when the side states again, and that a close by both still ends the position (`KpfBiCloseBoth` reads no
time). A time at or past the lock time's threshold is not read at all: the model refuses such a position, and the
existing alarm of a file that is not read names it.

### The Indexer: a ticket told from an offered side (4.3)

`registry sync` now writes the folder's listing, `DIR/listing.json` (format `kpf-registry-listing/1`), at every
reading. It prints the same as one `TICKET` line each:

- **Every ticket** (an offer note of tag 31 to `EXIT_MARK`): its side and key; its low and high levels, each with the
  price at which it fires (half the tolerance past it); its time (`after`); its fee (`gift`); its coins; its expiry; and
  its state:
  - *live*: its key and `hu` are a position's of the folder now;
  - *live under a statement*: they are those of the position that a standing statement or a disputed point binds,
    which comes back where that statement does not stand (review IR14-3);
  - *dead*: no position of the folder holds that side (it changed, or its position ended).
- **The offered sides**, counted apart from the tickets.
- **The locks.**

The count line says "N offered side(s), M ticket(s) of the exit (L live, D dead)". A transaction's line names a ticket
it made "ticket of the exit". The web page's panel is to read this listing. It is not built.

### `library create` writes the four copies (2.9, review IR14-6)

After the registry, `library create --form bilateral` runs the three `library copy` transactions itself: three more
copies each of `KpfBiStateBehind`, `KpfBiStateLegsBehind` and `KpfOfferPlaceBilateral`, so that four of each stand at
once.

- **How they are built.** Each copy transaction spends the genesis' copy of its script, which it writes again beside
  the three, and the copy of `KpfLibCopy` that the transaction before it wrote. The first is paid by the registry's
  change, each after by the change of the one before. They are built from the genesis in memory, with no node lookup,
  and chained on transactions the node may not have put in a block yet, as the registry is on the genesis.
- **What they cost.** Nine copies of 7 KAS each, at the default carrier of the library without the 171 family, are put away in the library for good (63 KAS; 117 at the 13 KAS a copy of a library written before it).
  The creator also pays the oracle fee and the fee of each transaction.
- **The opt-out.** `--no-copies` leaves the copies to the creator's hand and prints the three commands, as review IR14-6
  had it.
- **Kept.** `library status` still says a script with fewer than four copies, and the loop's job exits still alarms
  while fewer than four stand.

### Tests

- **At the command line,** `crates/kpf-cli/tests/exit_rest_cli.rs` (6 tests):
  - **The latest partial within the terms (183).**
    - A's partial is carried in its carrier's payload and read back whole.
    - A's rebuild's carrier spends the first partial's coin, and the rebuild is funded by the coin the first carrier
      wrote.
    - B's loop says the first partial is dead. At its reading of 10.1 it signs the second, which pays 19.0505 KAS: its
      due of 19 and 5 basis points of 101 KAS.
    - It refuses the same partial with `--pay-bps 6`, and at its reading of 10.05, where its due is 19.5.
    - A delegate's loop refuses the job.
  - **What the participant's key signs.** A partial with a coin of B's among its inputs (paying B its due and the
    terms out of the position, B's coin to A's change) is refused, nothing signed. So is one that splices A's two
    honest partials of two positions into one transaction, paying B 36.30 KAS in all against one position's due of 19.
    The honest partial alone is still signed.
  - **Never where a reserve owes a gain (249).** B, behind its reserve, signs A's partial at its reading of 10 and
    refuses it at 12.
  - **The lock.** A side's time written 71,601 DAA past the present is said by `show --daa` and by the loop's alarm,
    on 183 and on 249. A time within 2,601 DAA of the present is no lock. Without a present, `show` says how to give
    one.
  - **The Indexer's listing.** `DIR/listing.json` holds two tickets (one live; one dead, its side taken by C), one
    offered side counted apart, and a locked side. A ticket read from the chain is then listed live.
  - **`library create`.** Five files of each of the three scripts and five transactions, the registry still the
    second; the loop has no alarm of copies. With `--no-copies`: the three commands, one file each, and the alarm.
- **In the loop's unit tests,** `bwatch::tests::a_carrier_is_read_from_the_chain_into_the_folder`:
  - a carrier listed at a node of a script and accepted in a chain block is read from the block that block merged;
  - it is written as a partial's file, with its coins;
  - a carrier for another key or another position is not written;
  - two are read a round, and none twice.
- **Moved, each with its reason:**
  - `exit_cli.rs`, `a_close_by_both_asked_of_the_counterparty_and_rebuilt`: the rebuild's partial is funded by the
    coin the previous carrier wrote, and the payment that spends the previous partial's coin writes the next one's.
  - `auditIR14_cli.rs`, `ir14_6_the_creator_is_told_and_the_loop_alarms`: it runs with `--no-copies`.
  - The library helpers of `bilateral_cli.rs`, `bilateral2_cli.rs` and `either_cli.rs`: `library create` writes five
    transactions (the genesis, the registry and the three copies), not two.
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test exit_rest_cli`: 6 passed;
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test exit_cli`: 7 passed;
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR14_cli`: 6 passed.
- **The default run:** 1,135 passed, 0 failed (143 binaries). The first run found 13, all in the library helpers of
  `bilateral_cli`, `bilateral2_cli` and `either_cli`, which counted two transactions. They were mended, and those three
  binaries were run again: 14 passed. With the bound on what the participant's key signs (one test more), these were
  run again: `exit_rest_cli` 6, `exit_cli` 7 and `auditIR14_cli` 6 passed, and the tool's unit tests 75.

### What is still not built

- The web page's panel (4.5, step 4).
- Reading a carrier from the node's waiting transactions, before it is in a block.

### What the founder decides

1. **A partial close by both goes on chain, in the payload of the transaction that spends the previous partial's
   coin.** It is public, and only the counterparty can sign it. Recommended: yes. It is the one way with no relay, and
   it costs no transaction the design did not already send. A first partial costs two.
2. **The job `close-both` is off unless the participant names it, and signs only within its own terms** (its due at
   its own reading and 5 basis points more by default). Recommended: yes. A close by both ends the participant's
   position, so the participant should choose to let its loop do that.
3. **`library create` writes the four copies of the exit's scripts by default** (nine copies put away for good, about
   63 KAS at the default carrier), and `--no-copies` leaves them to the creator. Recommended: yes. Without the
   copies every ticket of the registry goes through one copy, and the copies are what a library holds anyway.
4. **The lock is read against the position's own terms** (later than a statement of the present writes there), not a
   fixed 2,601 DAA. Recommended: yes. 2,601 is the reference terms' value, and a longer dispute period writes later
   honest times.
5. **The Indexer's listing (`DIR/listing.json`) is what the web page's panel reads.** Recommended: yes, as its source of
   tickets, their state and the locks; the panel is the next step.

## As built, the corrections of review IR22 (10 December 2026)

Review IR22 (`docs/audit/REVIEW-IR22-cross-feature.md`) read the W3 set across its features; three of its findings are
of the exit's loop and library, built as its "Decisions for the founder" recommend. No script changed.

- **The participant's own ticket executed by a key of no side (IR22-3).** The job `exits` states an execution through a
  ticket by a key that is no side's of the position: the funder where it is none, else the loop's own key of no side,
  `DIR/executor.key.json`, drawn once (a key file in a folder inside a git working tree is refused, and such a ticket is
  then left to another Executor, said). That key signs the statement (`position exit --execute --stater FILE`), the
  funder's coins pay its bond and fee, and the bond and the ticket's fee come back to it at the apply; while one of its
  executions may still be applied (`watch-state.json`'s `executorUntil`, its time, max delay and four dispute periods),
  the loop lists its coins each round and moves each to the funder (one transaction a coin, its own fee). So a part
  writes no time and the side's stop stands on what stays (4.1), where by the side's own key it waited 2,601 DAA. The
  participant's own ticket is stated at the line, as another key's is (a key of no side is held to the spread both
  ways), and the side's own close (a crossed level that keeps nothing) stays the side's own. A statement of the loop's
  own key of no side, or of its funder, is the loop's own: not judged, applied at once, defended where disputed.
  `--withdraw-first` and the 249 fee mark say the gap of the side's stops in their lines.
- **An unproven execution of one's own ticket left undisputed (IR22-7).** A side's close or part stated by another key
  (which only that side's ticket lets it state; anyone's close of a side behind a called reserve counts with it), where
  the side is the loop's and the other side is not: disputed only where the committee's price the loop holds proves it
  WRONG; one proved neither way is left, its level the participant's consent. The counterparty's loop disputes as built.
  The loop's own executions keep less room past a level where it holds the members' prices of that time: the spread
  less the band's width (`executed_at`), so that its line is proved RIGHT.
- **Four copies of the applies (IR22-6).** `EXIT_COPIES` holds `KpfStmtApply`, `KpfBiApplyWithdrawBehind` and
  `KpfBiApplyWithdrawLegsBehind` besides the exit's three: `library create` writes three more of each (six `library
  copy` transactions after the registry, seven with the sort's out), `library status` and the loop's alarm count them
  (the loop with a node counts those it lists, `KpfStmtApply` among them; `library status` all six). `KpfBiState` has
  four from the genesis since review IR3-4 (`FOUR_COPIES`). A library written before takes them by `library copy --copy
  NAME --count 3`. No compiled byte moves.

Tests: `crates/kpf-cli/tests/auditIR22_cli.rs` (`ir22_3_the_loop_executes_its_own_ticket_by_a_key_of_no_side`,
`ir22_7_an_unproven_execution_of_ones_own_ticket_is_not_disputed`); `exit_rest_cli`'s
`library_create_runs_the_three_copies_unless_told_not_to` (nine transactions, seven scripts copied). Run as
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR22_cli`.

## Since reviews A24B and A24C (24 December 2026)

Two sentences of the sections above are no more so. A ticket's fee is paid out of its owner's own coins: its margin or
its due where it is in the position, the ticket's coins where it is behind a reserve, and never a reserve's; so an
execution writes the ticket of a side behind again less its fee, and a failed one leaves that fee in the position for the
next. And a ticket closes a token position only where that has one futures leg. Decisions A24C-F1 and A24C-F6 of
`docs/audit/REVIEW-A24C-reserves.md`, "The fixes, as built".
