# Design: a reserve its facing sides can rely on without trusting its owner (7 December 2026)

Status: a design on paper by one protocol designer, at branch `review/2026-12-07` (`b6cbcf3`). Nothing compiled, run
or sent to a node; no script or source changed. `docs/PRINCIPLES.md` holds over this page, and nothing here asks for
what `docs/GOAL.md` lists under "Not goals". It answers every finding of `docs/audit/REVIEW-IR6-reserve-research.md`
(IR6-1 to IR6-12) on `docs/RESEARCH-RESERVE-SOUND.md`, and the founder's word: the reserve is a must for usability, and
its facing sides must be able to rely on it without trusting its owner. The committee signs every grid time (100 DAA)
and keeps it; a price reaches the chain only when a dispute asks and a citation lands; members may be silent. So every
rule below says what it gives when the committee answers and when it is silent.

Marks: **(c)** computed here, by `node -e` and a small model of the rules below (a reserve, its floors, its claims, the
call), from the reference terms of `docs/ECONOMICS-AS-BUILT.md`; **(m)** measured in a test or run named; **(e)**
estimated. Ten DAA a second; a day is 864,000 DAA. Byte estimates are given twice: my reading, and four times that
growth, because IR6-11 found the last two rebuilds came in three to four times above the papers' estimates. **Plan on
the second column.**

Words: side A, side B; R a reserve, B its owner (a participant); **a facing side**: the other side of a position whose
side is behind R (a participant like any other; R is no party). **The floor** of a leg: the coins R keeps for that
leg's facing side until the leg leaves (IR6's "earmark"). `F`: the sum of R's floors. **Free coins**: what R holds
beyond `F` and beyond what it owes on senior claims. **The window**: the first `maxDelay + disputePeriod` DAA of a
position after a reserve takes its leg (700 DAA, 70 s, at the testnet's terms). C is a participant acting with B.

## 0. The design in short

1. **The floor.** Each leg R takes gets a floor: `max(the market's maintenance, 5 %)` of its notional at entry, plus
   the thirty days of any holding fee R pays on it. `F` sits in the ledger's free 18..27. R never holds less than `F`.
   At the leg's end the floor pays the facing side's gain up to its size, at once, whether R is called or not.
2. **Beyond the floor**, a facing side is paid from R's free coins at once, or R is called (as built). Free coins are
   the owner's to give: this is said, not hidden.
3. **Two ranks of claim.** A gain beyond the floor is senior (note kind 33) or junior (new kind 35). Junior: a net's
   gain beyond the floors, and any close of a position whose entry was disputed and not answered. A junior claim is
   paid only after one day, only from free coins, and never calls R.
4. **A close by both pays at most the floor** (IR6-2). A larger gain closes by a statement.
5. **The window.** For 70 s after a reserve takes a leg, the position takes only the entry's dispute, its answer and
   an addition. The entry time `E` is kept in the position's free 138..147, from the match's landing; nothing moves
   it. A hand-over or an offer taken by a newcomer behind a reserve is refused; the plain form (close, then enter)
   serves (IR6-3).
6. **The entry dispute** (IR6's hybrid). Anyone may dispute a reserve's entry within the window. The reference is the
   committee's price at the entry's own grid time, brought by a citation. An entry beyond the citation's spread in
   R's disfavour is moved to the spread, and the facing side's stake (half its floor) pays the answer. If nobody
   answers, the entry is marked: its gain beyond the floor is junior; its floor stays.
7. **The call shares fairly under silence** (IR6-4). Each senior claim first counts up to `K` times its floor, `K` fixed
   when R is called; the rest counts after. First parts are paid as they fall due, with no wait for rows to empty.
8. **No standing reference price.** The index at listing, a shared reference object and the last cited price were
   weighed and not kept: stale under silence, an object every take would touch, and no better in the worst case
   (section 3).
9. **The tool.** Each facing side's loop follows its reserve, disputes off-market entries within 70 s, and closes and
   enters again when its gain beyond the floor passes the limit its participant chose.
10. **Two builds.** Rebuild D: the floors and the ranks, which need no price. Then the entry dispute, once members are
    measured answering on testnet-10.

**What an honest facing side gets in the worst case** (c; section 6):

| Book | As built | Committee answers, a watcher disputes in the window | Silent |
|---|---|---|---|
| `ir2_3`'s (A owed 30 KAS at 13; R held 100) | 1.6 | **30** on every path IR6 names | **5.1**: its floor (5) and its 10 KAS margin back; 30 where C's gain is larger than R's free coins, or where A closes within the day |
| Ten facing sides of 100 KAS, 10 % move, R at its gate (each owed 10) | 9.43 | 9.43; 9.44 if the owner first gives its free coins away | 9.43; **5.88** if the owner first gives its free coins away |

**Capital** (c; ten legs of 100 KAS, a 10 % move): one-sided, 97.3 KAS to enter and 103 to pay everyone, against 50
and 100 with margins in positions; set off within one market, 61 to enter and 61 to pay every facing side in full
(R is called where winners come first; 85.3 with no call), against 50 and 100. The reserve now costs more than margins
in positions at entry, and saves only on a set-off book that must survive a move.

---

## 1. What each IR6 finding gets

| Finding | Answer here | Section |
|---|---|---|
| IR6-1 (critical) the floor is sized at the owner's price and paid at once | Said plainly: free coins are the owner's to give. Where the committee answers, an off-market entry is re-priced in its window, so its floor and its gain are honest. Under silence the floor stays the one promise | 2, 4.6, 6 |
| IR6-2 (high) close by both and net ask any amount | A close by both pays at most the floor; a net's gain beyond the floors is junior | 4.3 |
| IR6-3 (high) the day aged, skipped, or put on an honest leg | No day rule. A 70 s window from the match's landing, kept in the position; merges, nets and hand-overs refused inside it; newcomer-behind cells refused | 4.4 |
| IR6-4 (high) shares by what a claim asks; a call held open | First parts capped at `K` times the floor; paid as due | 4.5 |
| IR6-5 (medium) the floor falls with leverage | `max(maintenance, 5 %)`; and the tool's close-at-limit | 4.1, 4.8 |
| IR6-6 (medium) capital restated | Recomputed with this design's rules | 6.3 |
| IR6-7 (medium) the fee's thirty days are not held | They are part of the floor | 4.1 |
| IR6-8 (medium) honest costs | Listed with numbers | 7 |
| IR6-9 (medium) a third default for the band | Adopted: a disputed entry not answered is marked; its gain beyond the floor is junior | 4.6 |
| IR6-10 (low) bookkeeping | `F` back to nothing, `back` counts `F`, senior against senior, the ledger's 36..69 reused, kind 35 | 4.7 |
| IR6-11 (low) estimates come in low | Every estimate also at four times | 5 |
| IR6-12 (low) a third way of keeping margin | Not used: no coin of a side behind sits in a position; the floor is a rule, not a switch or a fee | 4.1, 8 |

## 2. The promises, in both worlds

| Promise | Committee answers | Committee silent |
|---|---|---|
| **P1, the floor.** At its leg's end a facing side is paid its gain up to the floor, and its own margin is its own. Nothing the owner signs, no other leg's note, no lie on another position and no call takes it. (A false price on the side's own position is its own to dispute, as on any position) | holds | holds |
| **P2, the order.** No junior claim is paid ahead of a senior one; a junior claim waits a day; in a call, a claim's first part is capped by its floor, not by what it asks | holds | holds |
| **P3, entries judged.** An entry disputed in its window and beyond the citation's spread in R's disfavour is moved to the spread before any coin leaves | holds where anyone disputes within 70 s | **does not hold**: a disputed entry is only marked (its gain beyond the floor junior) |
| **P4, the budget.** No script reads more than it reads today; no transaction passes a standard transaction's mass | holds | holds |

What no rule here gives, in either world: a gain beyond the floor that accrues after the owner has given its free
coins away. In `ir2_3`'s book, if the market is at 10 when C's take is paid, A is owed nothing yet; it is owed 30 only
later. A margin in the position does not promise that either (B's 5 KAS pays A 5 of 30). Venues protect it by marking
every position at one price after every fill; here that would need the committee on every take, which the founder's
constraint rules out. The facing side's own close at its limit bounds it (4.8).

## 3. The reference price: what was weighed

The brief proposed sizing floors and the gate at a price no single party sets, and counting an off-market entry's gap
at once as the giver's loss. Four sources were weighed.

| Source | Under silence | Staleness and its cost to honest users | Bytes and contention | Kept? |
|---|---|---|---|---|
| **The market's index at listing** (decision 8: the limit is ten times it) | the same as answering: it never moves | After a move `d` since listing, an honest take on the side that pays more than the index has its gap `(d - band)` counted as a loss at once: 19.9 KAS on a 100 KAS leg at `d` = 20 %, four times its floor (c). Floors sized at it are a third of the maintenance after a threefold rise | none (the limit is in every leg) | no |
| **A market reference object** moved by any citation that lands | never moves | moves only at disputes, which are rare in quiet times | every take of every reserve in that market spends it: one spend a block (`RESEARCH-KASPA-PLATFORM.md` 1.5), an object every take touches (`GOAL.md`) | no |
| **The last cited price, per reserve row, with its age** | never moves | as the index after a long silence; a band growing with age makes it protect nothing just when the committee is away | rows grow 18 bytes each; every script that hashes rows changes; a citation to refresh | no |
| **The committee's price at the entry's own grid time, brought by a dispute** | no price; the entry is marked instead | none: it is the price of that moment | one citation, only where disputed | **yes** |

Why the floor stays sized at the entry price (re-priced where judged off), not at a reference:

- It is what a side in the position would be asked as its counter margin at the match (principle 8: the same floor
  either way).
- A reference does not change the worst case. The owner gives its free coins through a large leg at a moderate price
  as easily as through a tiny leg at an absurd one. On a market listed at ten times its index (limit 100, index 10),
  19 units at 100 make a floor of 95, and A is paid 6.6 of 30 (c), the same as one unit at 1,900 on the testnet's
  market. What closes this is judging the entry, not sizing the floor.

Why the gap is re-priced rather than counted at once. The venues' rule (the gap is the giver's loss at once) lets the
giver give "what it could have withdrawn". Here the owner's withdrawal keeps every short unit at its market's limit
and the basis, which while legs are open is about all R holds (`KpfResWithdrawBilateral.sil` 99-128). Counting the gap
at once would let it give all its free coins; moving the entry to the band (as CME's Rule 588 does,
`RESEARCH-RESERVE-ELSEWHERE.md` 1.2) lets it give nothing beyond the band. So the faithful form of the venues' rule
here is re-pricing.

---

## 4. The rules

Each rule gives: what it is, the state bytes, the scripts, and both worlds. Sizes and fees are in section 5; numbers in
section 6.

### 4.1 The floor (IR6-1's basis, IR6-5, IR6-7)

**What.** Each leg R takes has a floor:

```
e(leg) = ceil(f x wof(n, x, scale) / 10,000) + b
f      = max(mmr of the terms, 500)          // basis points; the terms are in every position and reserve
b      = the leg's thirty days of holding fee, where R pays it (as `either::kept` counts it at the take); else 0
```

- **Takes** (`KpfResTakeLeg`, `KpfResTakeLegFee`): `F += e`, and `held - owed >= F` after it, beside the rows' gate as
  built. The rows' hedge exception (`gneed <= gneed0`) stays; it does not excuse `F`: a hedge brings its own floor.
- **Payers** (the three of the 249 form): each leaving leg's floor comes off `F` (rounded down a piece, so `F` reads
  high by at most a sompi a piece, never low; nothing where every row's gross is nothing). The note is paid
  `min(asked, floors of its legs)` at once, called or not. The rest is the gain beyond the floor (4.2).
- **The withdrawal** keeps `held >= owed + F` beside its keep; **`back`** asks the same (IR6-10).
- **Invariant**: `held >= F` at every output of R. Coins leave R only as a floor paid with its own leg leaving, from
  free coins, or by a withdrawal above the keep.
- **A hedge at the floors** (IR6-8, 1): the take counts coins the owner adds in the same transaction (today the
  output may hold more, but `held` is written as it was: `KpfResTakeLeg.sil` 248-256). So a hedge needs no separate
  addition.

**State.** The ledger's 18..27 (inside the hashed 9..36 push, written by no script today): `F`. Nothing else: the
floor is computed from the leg and the terms wherever it is needed, so no note and no row changes for it.

**Why 5 % and not the maintenance alone.** The maintenance is a market file's number and may be low (IR6-5: 0.5 KAS on
a 100 KAS leg at 0.5 %). At 5 % the floor holds half of a 10 % gain at any leverage. Its cost: on a market whose
maintenance is 1 %, a reserve asks five times what a side in the position must bring. Founder's question 1.

**Both worlds.** The same: no price is read.

### 4.2 Senior and junior claims (what is left of IR6's notice and junior rule)

**What.** A note's gain beyond its floor is:

- **senior** (kind 33, as today): every statement on a position not marked (4.6), anyone's close of a called
  reserve's position, a liquidation. Paid at once from free coins, `held - F - (owed - J)`, where the as-built
  own-move rule (E4 (4b), IR5-2) passes, its rows counted **beyond their floors** (what the rows on the note's side
  would ask at the note's move, less their floors). Otherwise R is called and it is a claim (4.5).
- **junior** (kind 35, new): a net's gain beyond the floors of the legs it sets off (4.3), and any close of a position
  marked as disputed (4.6). It is a junior claim at once. It is paid only once the claim object is a day old
  (`KpfObject`'s `ageb`, as the thirty-day sweep is held), and only from free coins: `min(its rest, held - F - (owed -
  J))`, in part if need be. It never calls R. Under a call it is paid only after every senior claim is whole.

**What the day gives.** Facing sides with a gain already accrued have a day to close first; their claims are then
senior to the junior one. It protects nothing that accrues after the junior claim is paid. A notice before senior
gains (the research's 260 s) is not kept: it would let a thin set-off reserve avoid a call (61 KAS in place of 85),
at four minutes and 0.01 KAS for every winner (founder's question 8).

**State.** The ledger's 36..69 is a 33-byte push that this form copies and never reads (IR6-10:
`KpfResApplyLeftBilateral.sil` 106, 295; `KpfResCallPayBilateral.sil` 120, 229). It becomes `0x20` and four numbers of
8 bytes: **`J`** (37..45, what junior claims ask, part of what R owes), **`K`** (45..53), **`A1`** (53..61), **`A2`**
(61..69), the last three of the call (4.5). All are nothing at the opening, so `KpfResOpenBilateral` is unchanged. A
claim (a note with no leg) holds its leg's floor in the first 8 bytes of its root; the other 24 stay zero (today 32
zero bytes). Kind 35 is free (34 is `LEGS_TAG`, IR6-10).

**Both worlds.** The same.

### 4.3 A close by both and a net (IR6-2)

- **A close by both** (`KpfBiCloseBothBehind`, `...LegsBehind`) asks at most the floors of its legs where the note
  asks a reserve. The floors are computed from the legs and the position's terms, so no reserve is shown. A larger
  gain closes by a statement (about 75 s and E2's bond). The two signers can no longer ask any amount.
- **A net** (`KpfBiNetBehind`, `KpfBiNetHoldingFeeBehind`) writes kind 35: the floors of the two pieces are paid at
  once, the rest is junior.

**Both worlds.** The same. In `ir2_3`'s book the 10,000 KAS close by both of IR6-2 becomes 5 KAS (C's floor); A is
paid 30 (c).

### 4.4 The entry time and the window (IR6-3)

**What.**

- **The entry time `E`**, in the position's 138..147 (A's price promised, always the sentinel 0 today). The match
  writes 0, as now. The first script that spends the position writes there the position input's DAA score, which is
  then the match's landing; every later writer copies it; a merge writes the later of the two. Nothing else moves it,
  so a stranger's addition does not make a position young.
- **The window**: until `E + W`, `W = maxDelay + disputePeriod` from the position's 93..111 (700 DAA at the testnet's
  terms). Inside it the position takes only the entry's dispute, its answer, and an addition. A statement asks
  `t0 >= E + W`. A close by both, a net, a merge, a hand-over and an offer's take ask a coin landed at `E + W` or
  later, as `KpfBiDepositBehind.sil` 104 and `KpfBiMergeBehind.sil` 266 already read a coin's score as a floor on now.
  On a position marked as disputed the same tests ask `E + W + disputePeriod` (1,300 DAA), so that an answering
  committee has re-priced the entry before anyone can leave.
- **A merge** is refused where either position is inside its window or marked; it writes the later `E`.
- **A hand-over or an offer's take whose newcomer is behind a reserve is refused.** That cell took a leg into a new
  reserve at the leg's old entry, which skipped any judgement of the price (IR6-3 (b)) and let the newcomer's owner be
  paid beside the transaction for taking a losing leg into its reserve. The plain form serves: the leaver closes, the
  newcomer enters by a match, which has its own window. `KpfResTakeHandOver` retires.

**Why it answers IR6-3.** (a) There is no day to wait out: rank depends on the kind of the note, not on age.
(b) Skipped: closed. (c) A merge cannot make anything young: nothing but the window depends on `E`, and merges are
refused inside it.

**State.** 138..147 as above. No size change.

**Both worlds.** The same.

### 4.5 The call (IR6-4)

**What.** When a senior note's gain beyond its floor cannot be paid, R is called, as built. Then:

- **`K`** is fixed: `max(10,000, floor((held - F) x 10,000 / Fc))` basis points, `Fc` every floor at that moment (the
  calling leg's included). It is what R held for claims per unit of floor when it was called.
- Each senior claim `i` (gain beyond floor `a`, floor `e`) has a **first part** `a1 = min(a, K e / 10,000)` and a
  **rest** `a2 = a - a1`. R counts `A1 += a1` and `A2 += a2` as it writes the claim.
- `W' = held - F + what the call has paid` (9..18). `W'` only grows: a leg leaving under the call pays at most its
  floor, which comes off `F`, and losers' coins come in.
- **As due, while rows are open**: a claim may be paid `floor(a1 x min(1, W' / (A1 + K F / 10,000))) - paid`. Open legs
  can add at most `K` times their floors to `A1`, so this part never has to be taken back.
- **Once no row has a unit**: also `floor(a2 x min(1, (W' - A1) / A2))` where `W' > A1`. Then junior claims share what
  is left by what they ask.
- Floors are paid at once, called or not (4.1).

**Why it answers IR6-4.** (a) A claim's size counts only after every claim has had its part in proportion to its
floor: a lie at the market's limit ranks as one more claim of its floor. (b) First parts are paid as they fall due: a
dispute that keeps one row open no longer holds every claim unpaid.

**Numbers** (c; R at its gate, 86.3 KAS, ten legs of 100 KAS, floors 50; a liar asks 900 KAS; honest sides owed 10
each):

| Honest claims | The liar is paid | Each honest side is paid |
|---|---|---|
| 1 | 84.3 | 10 (whole) |
| 5 | 44.3 | 10 (whole) |
| 9 | 9.43 | 9.43 (as with no liar) |

`ir2_4`'s ten sides at 15 % are paid 9.43 KAS each, as built (c).

**State.** `K`, `A1`, `A2` in the ledger's 36..69 (4.2); nothing outside a call. The claim's floor in its root.

**Both worlds.** The same.

### 4.6 The entry dispute (IR6's hybrid; IR6-1 and IR6-9)

**What.**

- **The stake.** At the match nothing changes. The facing side's stake is `B = max(0.2 KAS, half the leg's floor at
  entry)`: the first part of its margin in the position, or, where it is behind its own reserve R', taken from R''s
  free coins at the answer as far as they go. No coin of a side behind sits in the position (IR6-12).
- **The dispute** (`KpfBiDisputeEntryBehind`, new): anyone, within the window, posts a bond of `B`, names the side whose
  reserve the price disfavours, spends the position and writes it again with `E` and the mark **D** in 147..156 (B's
  price promised, `MARGIN_MAX` today; D is `MARGIN_MAX - 1`). It writes a point holding the bond (tag 36). A dispute
  that lands after `E + W` is dismissed by anyone, as a late dispute is today (a quarter of its bond to the facing
  side, a quarter to who dismisses, half burned).
- **The answer** (`KpfBiAnswerEntryBehind`, new): a citation of the committee's price `c` and spread `s` of the leg's
  market at `T = E` rounded down to the grid. Where R's side pays the price (it is long), the entry is off above
  `ceil(c (10,000 + s) / 10,000)`; where R's side receives it (short), below `floor(c (10,000 - s) / 10,000)`. This is
  E5's rule (the stater's favour held to the spread) applied to the side that gains from the entry.
  - **Not off**: the mark goes back to `MARGIN_MAX`; the disputer's bond as at any right answer (a quarter to the
    answerer, a quarter to the facing side, half to the committee's pool).
  - **Off**: the leg's entry is written at the spread's edge and the position's root again; a **re-price note** (tag
    37) goes to R, and to R' where the facing side is behind; the facing side's stake goes half to the answerer and
    half to the pool; the disputer's bond comes back; the mark goes back to `MARGIN_MAX`.
  - **No answer within the point's dispute period**: the point lapses and the disputer's bond comes back. The mark D
    stays.
  - **A late answer**, with no point: possible while the price of `T` can still be written and cited (the epoch
    table that serves `T` stands, within two epochs; a citation reads its block for about twelve hours:
    `DESIGN-BOND-BEHIND.md` 1.3). Off: re-priced, the stake paid as above. Not off: the mark cleared, nothing paid.
- **The re-price note** is applied to its reserve by anyone (`KpfResRepriceBilateral`, new, a payer's row path): the
  row's entries and the basis by the difference between the old and new entry, `F` by the difference of the floors,
  none below nothing. Split from the answer so that the citation's transaction spends no reserve and its stack stays
  near the price answers' 113. Until it is applied, `F`, the row's entries and the basis read high, which only makes
  R stricter.
- **What the mark D does**: the position's exits wait 1,300 DAA (4.4); every note of it is kind 35 (4.2); merges, nets
  and hand-overs are refused. The floor is paid at once as for any leg (founder's question 2).

**Both worlds.**

- **Answering, with a watcher**: an entry more than the spread off is moved to the spread before any coin leaves. The
  owner can then give only the spread a round: a round's gift is at most `s / f` of the leg's floor, which the gate
  took from free coins; at the spread (10 bp) and a 5 % floor, 2 % of free coins a round, at least 70 s a round
  (c; IR6's table 5 gives 2.4 % at 12 bp). An honest facing side is paid 30 on every path of `ir2_3`'s book (6.1).
- **Silent**: the entry is marked. Its gain beyond the floor is junior and waits a day; its floor is paid. The owner
  can still give all its free coins through the floor of a large off-market leg (A is paid 5.1 to 6.6 of 30). This is
  the plain limit of a reserve with no price.
- **A griefer** under silence marks an honest entry for one dispute's fee (about 0.01 KAS; its bond comes back): that
  leg's gain beyond its floor waits a day and ranks junior. Its floor and its trade are untouched. Under an answering
  committee the griefer loses its bond.
- **What deters an attempt** (c): `p* = G / (G + S + f)`. The stake is half the floor, so for IR6-1's one unit at 1,900
  (C's gain 96.5, stake 47.5) an attempt loses where it is caught more than 0.67 of the time; for `ir2_3`'s 10 at 20
  (gain 71.6, stake 5) above 0.934. The protection is the re-pricing itself; the stake pays the answer.

### 4.7 Bookkeeping (IR6-10)

- `F` is written nothing where every row's gross is nothing (rounded pieces cannot leave it high for good).
- `back` and the withdrawal ask `held >= owed + F`.
- A senior gain is tested against senior claims only (`owed - J`); a junior claim never blocks a senior one.
- The junior count and the call's numbers live in the ledger's unread 36..69; the ledger stays 69 bytes, so no new
  library of readers. `KpfResOpenBilateral` and the chain readers must still be checked to write and read 32 zero bytes
  there (IR6-10 asks it; not traced here).
- Kind 35 for a junior note, tag 36 for an entry's point, 37 for a re-price note: none is used in `contracts/` today
  (checked by reading the constants).

### 4.8 The tool (no bytes)

- Each facing side's loop follows the reserve it faces (one output). It judges every take of that reserve against its
  feed's reading of the entry's grid time, disputes beyond the spread within the window, and answers with members'
  signed prices where it holds them.
- `--credit KAS` (the research's 3f, IR6-5's change): the loop closes and enters again when its gain beyond the floor
  passes that limit. It costs about 0.12 KAS a time on a 100 KAS leg (the shade and fees, IR6-5) and bounds what the
  side leaves unprotected to the limit.
- `show` of a reserve prints `F`, each floor, free coins, `J`, the marks, and the told line (section 9).
- The owner's loop adds coins in the same transaction as a hedge where the floors bind.

---

## 5. Scripts, sizes, stacks, transactions

**Changed** (bytes and deepest stack as built, m, from `contracts/artifacts/either/manifest.json` and the pages of
`docs/spec/scripts/`; growth e):

| Script | Bytes | Stack of 244 | What changes | + my reading | + four times |
|---|---|---|---|---|---|
| `KpfResTakeLeg` | 3,365 | 157 | the floor, `F`, coins added counted | 140 | 560 |
| `KpfResTakeLegFee` | 3,517 | 164 | the same and the fee's thirty days | 160 | 640 |
| `KpfResApplyLeftBilateral` | 3,867 | 125 | floor at once; senior or junior; the own-move rule beyond floors; claims with their floor; a junior claim's day; `K`, `A1`, `A2` at the call | 540 | 2,160 |
| `KpfResApplyLeftManyBilateral` | 6,229 | 127 | the same, six legs | 640 | 2,560 |
| `KpfResApplyLeftFeeBilateral` | 7,739 | 130 | the same with the fee | 700 | 2,800 |
| `KpfResCallPayBilateral` | 2,181 | 134 | two parts, as due; juniors last | 420 | 1,680 |
| `KpfResWithdrawBilateral` | 1,926 | 50 | `F` in the withdrawal and `back` | 30 | 120 |
| `KpfBiStateBehind`, `...LegsBehind` | 2,157; 2,169 | 126; 128 | `E`, the window, kind 35 where marked | 100 | 400 |
| `KpfBiCloseBothBehind`, `...LegsBehind` | 776; 790 | 49; 51 | the window; ask at most the floors | 100; 190 | 400; 760 |
| `KpfBiNetBehind`, `KpfBiNetHoldingFeeBehind` | 2,869; 4,547 | 143; 153 | the window, refused if marked, `E`, kind 35 | 120 | 480 |
| `KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind` | 2,970; 3,111 | **188; 197** | the window for both, refused if marked, the later `E` | 130 | 520 |
| `KpfBiDepositBehind` | 589 | 34 | `E` where it is 0 | 40 | 160 |
| `KpfBiHandOverBehind`, `KpfOfferTakeBehind` | 1,710; 2,033 | 93; 119 | newcomer behind refused (the take's address goes), the window, `E` | about -60 | about -250 |
| `KpfBiAnswerCloseBehind`, `...LegsBehind` | 2,871; 2,961 | 112; 121 | the note's kind from the mark | 30 | 120 |

**New**: `KpfBiDisputeEntryBehind` (dispute, dismiss, lapse; `KpfStmtDisputePoint` is 2,763 with a position written
again) 3,000 to 4,500 bytes, stack about 120 to 150; `KpfBiAnswerEntryBehind` (`KpfBiAnswerPriceBehind` is 1,703, plus
the leg and root written again and the re-price notes) 2,500 to 4,000, stack about 130 to 160;
`KpfResRepriceBilateral` (a payer's row path) 2,500 to 4,000, stack about 125. **Retired**: `KpfResTakeHandOver`
(3,368). Unchanged: the match (`KpfOrderMatchBehind`, `...Fee`: their library scripts change with the take's address,
their artifacts do not), the open, the price answers.

**Stack.** The merges are the first to measure: 188 and 197 of 244 before the change. If they pass about 230, the
window test moves to a coin's score read once, or the merge with a fee is split.

**The library.** Three names in, one out: about +6,700 storage mass at its genesis at 12 KAS a copy (IR6's figure for
two names), about 446,700 of a block's 500,000 (c from 439,960, m). The tool's least a copy may rise to 13 KAS.

**Transactions and fees** at the relay floor (compute about 1.4 to 1.6 grams a byte, as measured):

| Transaction | Bytes (four times) | Fee | When |
|---|---|---|---|
| A match of two sides behind (the heaviest) | 15,246 (m) to about 16,400; transient about 65,500 of 100,000 | about 0.022 KAS | every such entry |
| A note of one leg applied | 5,988 (m) to about 8,150 | about 0.0125 KAS (+0.003) | every end |
| A junior claim paid after its day | about 8,000 | about 0.012 KAS and 0.002 to the copy | nets, marked entries |
| An entry dispute | about 5,000 to 6,500 (disputes measured 3,659 to 4,515, LIVE-34) | about 0.01 KAS; its bond held up to 130 s | where disputed |
| An entry answer with its citation | about 10,500 to 12,000 (LIVE-26's 8,900 less its 1,686-byte answer, plus the new one) | about 0.02 KAS, and a price note of 6,131 bytes once a market and grid time (about 0.015) | where disputed |
| A re-price note applied | about 6,000 to 7,500 | about 0.01 KAS | where judged off |

Nothing is paid in quiet times. A judged-off entry costs about 0.05 KAS in all, paid from the facing side's stake
(2.5 KAS on a 100 KAS leg, half to the answerer).

---

## 6. Numbers

All (c) from the model; the reference terms (maintenance 5 %, gate 5.5 % of a row's net and 3.13 % of its gross,
8.63 % one-sided; a side behind brings 1 KAS a position, 0.8 into R; R's own 1 KAS). "Answering" means a watcher
disputes in the window and members answer; "silent, disputed" means the dispute lapses; "silent, undisputed" means
nobody disputes (also what answering gives where nobody watches).

### 6.1 `ir2_3`'s book

R holds 100 KAS. A is long 10 at 10 in the position with 10 KAS; R is short behind B; A's floor 5. C takes B's order
off the market and closes at 10 once its window allows. The market then goes to 13: A is owed 30.

| Path | Answering | Silent, disputed | Silent, undisputed |
|---|---|---|---|
| As built | | | A 1.6, C 100 |
| P1: 10 at 20 (C's floor 10) | **A 30**, C 0.1, C's stake 5 to the answer | A 30 if A closes within the day (C 71.6); **5.8** if A's gain comes after C's junior claim is paid (C 95.8) | A 30, C 71.6: C's gain beyond its floor (90) is more than R's free coins (85.8), so R is called and A's claim counts first up to `K` times its floor |
| P1 sized to fit: 10 at 19 | A 30 | A 30 within the day; 11.6 after | **A 11.6**, C 90 |
| P2: P1 held a day | as P1 (no day rule) | as P1 | as P1 |
| P3: entered elsewhere, taken by R through an offer | refused | refused | refused |
| P4: 1 unit at 1,900 (floor 95) | **A 30**, C 0.01, C's stake 47.5 | **A 6.6**, C 95 | **A 5.08**, C 96.5 |
| P5: at-market leg, close by both asking 10,000 | A 30, C 5 (its floor) | the same | the same |
| P6: a ten-times market, 19 units at 100 (floor 95) | A 30 | A 6.6 | A 5.08 |

So A is paid at least its floor and its margin back in every world, and 30 on every path when the committee answers
and anyone watches. Under silence a determined owner gives its free coins away, and A keeps its floor.

### 6.2 Ten facing sides, a 10 % move

Ten facing sides each long 10 at 10 (100 KAS) in their positions with 10 KAS; R short behind each, at its gate (86.3
KAS), floors 50. The price goes up 10 %: each is owed 10.

| Case | Answering | Silent |
|---|---|---|
| No attack: R is called at the first note by the own-move rule; each paid | 9.43 | 9.43 |
| The owner first gives its free coins (36.3) through one off-market leg | 9.44 | **5.88** (floor 5 and 0.88) |
| One facing side lies (asks 900 KAS) and the lie stands | the lie loses its bond where disputed and answered (E2: break-even 0.833 at 1,000 bp) | honest sides 9.43 each, as with no liar; the liar its floor and one share. With no move the liar takes what the owner had beyond the floors (94.3 KAS); no honest side loses a coin |

**What a lie reaches**: its own floor at once, and a share counted as one more claim of its floor. Never another
side's floor. With no other claim, the owner's free coins (under silence it is the owner's own loop that must dispute).

### 6.3 Capital against margins in positions (IR6-6 restated)

Ten legs of 100 KAS, a 10 % move; (A) the least to enter, (B) what pays every facing side.

| | (A) enter | (B) pay every facing side | Margins in positions (A) / (B) |
|---|---|---|---|
| One-sided | 97.3 (the gate binds; floors 50) | 103 | 50 / 100 |
| Set off within one market | 61 (floors bind) | 61 in either order: where winners come first R is called and every claim is paid in full as losers' coins come in; **85.3** with no call (the own-move rule as built does not count the 0.8 KAS each later note brings; IR6's 82 leaves that rule out) | 50 / 100 |

Other sizes (set off, N = 10): legs of 10 KAS, 16 against 5 and 10; legs of 1,000 KAS, 511 against 500 and 1,000, 761
with no call (c). As IR6-6 says: at entry a reserve now costs more than margins in positions; it saves only to
survive a move, on a book set off within one market, above about 25 KAS a leg.

---

## 7. What honest participants pay (IR6-8)

1. **A hedge at the floors** needs coins; the owner adds them in the same transaction as the take.
2. **No exit in the first 70 s** after a reserve takes a leg (a close, a net, a merge, a hand-over, a liquidation of a
   side in the position). The feed's log shows at most 1.04 % in 70 s (`RESEARCH-COVER.md` 3.4), so what a side in
   the position cannot pay in that time falls on the reserve rarely.
3. **A close by both pays at most the floor**; a larger gain closes by a statement (75 s, a bond of a fifth of the
   gain for 70 s).
4. **A net's gain beyond the floors waits a day** and ranks junior.
5. **Under silence anyone can mark an honest entry** for about 0.01 KAS. Its gain beyond the floor then waits a day and
   ranks junior; its exits wait 130 s. Its floor stays.
6. **The stake**: half the floor of a facing side's margin (2.5 KAS on 100 KAS) is at stake while its entry can be
   judged. A taker of a reserve's order that was more than the spread off the committee's price loses it and the
   windfall. Takers should check a reserve's orders against their feed.
7. **A reserve's resting order matched after the market moved beyond the spread** is moved in the reserve's favour
   where disputed: its owner places orders again after moves.
8. **Floors are gross**: a set-off book enters with 61 KAS (42.3 as built; 50 in positions).
9. **The 5 % floor** where a market's maintenance is lower (founder's question 1).
10. **One senior claim the reserve cannot cover calls it** (as built): every position of it may then be closed by
    anyone at the market. Floors are paid at once and first parts as due.
11. **A newcomer behind a reserve cannot take a side by hand-over or offer**: it enters by a match after the leaver
    closes (two operations, about 0.05 KAS and the shade).
12. **Fees**: about +0.003 KAS a note applied, +0.0015 KAS the heaviest match; 0.012 KAS more for each junior claim.

## 8. What is left, said plainly

- **Under silence, free coins are the owner's to give.** A facing side is sure of its floor and its own margin, and of
  its gain beyond the floor only while the reserve holds free coins and the owner does not give them away.
- **With an answering committee, a watcher is still needed** within 70 s of each take. One running loop of any facing
  side protects them all.
- **Gains that accrue after a gift** are protected by no rule (section 2); the facing side's own close at its limit
  bounds them.
- **Inside the band** the owner can give the spread a round (about 2 % of free coins a round, at least 70 s each).
- **Prices on one's own position** are checked only where disputed and answered, as for every position (`ECONOMICS`,
  rows 2 and 8).
- **Principles**: three parties; a reserve is where one side keeps its margin; no new switch (the floor, the window and
  the dispute are rules for everyone); no role is paid (the answerer is paid for an act from the stake of the side
  judged off, as a price answer is); no fund shared by everyone (a call shares one reserve among its own claimants);
  principle 8's two ways keep the same floor. No word of the table is used.

## 9. The line told before signing

Printed by `order place` of tag 32, `buy` and `sell` that face a reserve, and `show` of a reserve:

> **Your floor is kept in the reserve for you whatever its owner does:** your gain up to 5 % of your trade's value at
> entry (5 KAS on a 100 KAS trade), and thirty days of any holding fee it owes you, paid when you close. Your own
> margin is yours. **Above your floor**, you are paid from what the reserve holds free at that time, and its owner may
> give that away; your loop closes and enters again when your gain passes the limit you set. **If the committee
> answers** and anyone disputes within 70 seconds, an entry the reserve takes off the committee's price is moved back
> to it; if someone disputes and nobody answers, that entry's gain beyond its floor waits a day. A false price on your
> own position is yours to dispute, as on any position. You cannot close in the first 70 seconds.

Until the entry dispute is built (step 4 of section 10), the sentence that begins "If the committee answers" reads in
its place: "Nothing checks the price of an entry the reserve takes."

## 10. The build order

| | Piece | Where | Green at the engine by |
|---|---|---|---|
| 0 | This paper read by one reviewer | `docs/audit/` | findings answered |
| 1 | The model: `e(leg)`, `F`, kinds 33 and 35, the junior day, `E` and the window, the call's `K`, `A1`, `A2` and parts as due, the mark, re-pricing | `either.rs` | random books of 4,000 sequences: `held >= F` at every step; every facing side paid at least `min(gain, floor)` and its margin; `W'` never falls under a call; section 6's tables reproduced |
| 2 | **Rebuild D**: section 5's changed scripts, `KpfResTakeHandOver` retired. `E`, the window and the reading of the mark come in here, so that step 4 adds only its three new scripts | `contracts/`, artifacts | `ir2_3` at the script: A at least 5 on every path, P5 turned (a close by both asking 10,000 refused; asking 5 taken: A 30); IR6-3 turned (an offer to a newcomer behind refused; a merge inside the window refused; a dust addition leaves `E`); IR6-4 turned (section 4.5's table; a claim's first part paid while a disputed row stays open); IR6-7 (a 15 KAS fee bound held at the cap); `ir2_4` unchanged (9.43 each); a set-off book at 61 pays every side in full in either order; a hedge with coins in the same take; sizes and stacks printed, the merges first |
| 3 | The tool: follow, dispute, close at the limit, `show`, the told line | `kpf-cli` | the loop's tests: an entry off its feed disputed in the round it lands |
| 4 | **The entry dispute** (after W3 below shows members answering) | `contracts/`, artifacts | an entry 1 % off: disputed and answered off (re-priced to the spread, the stake paid, the re-price note applied, `F` and the basis right); answered not off (mark cleared, the bond split); unanswered (marked, notes kind 35, exits at 1,300 DAA); a late dispute dismissed; a late answer; `ir2_3` P1, P4 and P6 with an answer: A 30; the answer's transient mass with two reserves printed |
| 5 | One review at the engine | `docs/audit/` | its findings |
| 6 | Testnet-10 runs | node | section 11 |

## 11. What to measure on testnet-10

- **Seconds from a take landing to a facing loop's dispute** (a listening loop disputed a lie in 4.9 s, LIVE-36; the
  window is 70 s), and the share of takes nobody disputes over a week.
- **Members answering entry disputes** (run W3 of `ECONOMICS` C): the share answered within the point's period;
  seconds; late answers within two epochs.
- **The answer's and the re-price note's bytes, compute and transient mass**, with one and two reserves.
- **Honest takes judged off at the spread**: how often a reserve's resting order is more than the spread off at its
  match, and what takers lose.
- **A set-off book after a 10 % move**: losers' liquidation times; whether R is called at 61; parts paid as due.
- **Under silence** (no member signs): a staged off-market take, disputed and lapsing; the mark, the junior day; a
  lie on one of ten positions against section 6.2.
- **The merges' stack** after rebuild D.

## 12. Questions for the founder

Each says, in everyday words, what changes and what it costs. The recommendation is what is built if you say nothing.

1. **How much of each trade's gain must a reserve keep aside for the other side?** Recommended: **5 % of the trade's
   value, or the market's maintenance if higher.** It is promised whatever the owner does. More (say 10 %) protects
   more, and the owner locks 5 KAS more for each 100 KAS trade. On a market whose maintenance is 1 %, a reserve then
   asks five times what a side in the position brings; the other way is the maintenance alone, which on such a market
   promises 1 KAS on a 100 KAS trade.
2. **When an entry is disputed and the committee does not answer, does the other side keep its kept-aside part?**
   Recommended: **yes, it keeps it.** Then nobody can take an honest side's part away with a cheap dispute, but an
   owner can still give its free coins away through a far-off entry while the committee is silent. The other way
   stops that, and lets anyone push an honest side's part behind others for about 0.01 KAS.
3. **How far from the committee's price may a reserve's entry be before it is moved back?** Recommended: **the
   committee's spread** (about 0.1 %), the same rule closes have had since E5. An owner can then pass about 2 % of its
   free coins to a friend a round. The other way is the market's tolerance (0.5 %): about 10 % a round, more room for
   honest takers of slightly old orders.
4. **How long do the "second-rank" gains wait** (a net's gain beyond the kept-aside part, and any gain on a disputed
   entry)? Recommended: **one day**, so that others can close first. Honest nets wait a day for that part. The other
   way is about four minutes, which protects only sides whose loop is running at that moment.
5. **May a close signed by both sides pay more than the kept-aside part?** Recommended: **no**; a larger gain closes by a
   statement (about 75 s and a bond). Otherwise two friendly signers could ask any amount, ranked second and paid
   after a day.
6. **May a newcomer behind a reserve take over a side by hand-over or offer?** Recommended: **not for now**; it closes
   and enters again (about 0.05 KAS more). Allowing it again needs the committee's price in that step.
7. **When to build the dispute of entries?** Recommended: **after members are seen answering on testnet-10.** Until
   then the kept-aside part is the only promise, and the line told says so.
8. **Should ordinary gains beyond the kept-aside part wait a few minutes before payment?** Recommended: **no.** Waiting
   would let a reserve with a balanced book hold 61 KAS instead of 85 without being called after a 10 % move, and
   would cost every winner four minutes and about 0.01 KAS.
9. **Should a reserve be able to promise a larger kept-aside part of its own choosing?** Recommended: **not now.** It
   needs the reserve shown in more steps; a participant wanting more today runs the close-at-limit in its loop.

## 13. Not known

1. Every size of section 5: nothing was compiled. The merges' stack (188, 197) is the nearest to the limit.
2. Whether `KpfResOpenBilateral` and the chain readers write and read 32 zero bytes at the ledger's 36..69 (IR6-10).
3. How long members keep their signatures and how long an epoch is, which bound late answers.
4. Whether the answer, the re-price note and a later end of the same position always meet in an order the deltas
   allow (they commute by reading; not traced through every payer).
5. The share of honest takes the spread judges off, which decides question 3 in practice.
