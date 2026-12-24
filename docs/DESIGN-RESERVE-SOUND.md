# Design: a reserve its facing sides can rely on without trusting its owner (7 December 2026)

**Amended after review IR7 (7 December 2026).** This page now answers `docs/audit/REVIEW-IR7-reserve-design.md`
(IR7-1 to IR7-12) as well as IR6. What changed:

- **Rebuild D has no price, no window and no junior rank.** A net is senior (IR7-3, change 2). With nets senior,
  nothing in rebuild D writes a junior note, so the junior rank, the entry time, the window and the mark move to step 4,
  where they are used (IR7-12). The merges, the scripts nearest the stack limit, are not changed in rebuild D.
- **A call shares by floor weight** (IR7-3, IR7-6): each claim is paid its ask or the same multiple of its floor as
  every other claim not yet whole, whichever is less, open legs counted at their floors. `K`, `A1` and `A2` are gone:
  the level is computed at each payment from numbers the ledger keeps, so nothing large is stored and the one product
  is split as the call already splits (IR7-10).
- **A hedge brings coins for its own floor** and passes whatever the reserve owes; coins added at a take are counted
  (IR7-9).
- **The ledger's bytes checked** (IR7-10): 18..27 is read by no script of this form and holds `F`; 36..69 is the option
  rows' root constant today, so the opening writes 32 zero bytes there, and the readers listed in 4.5 change with it.
- **The summary and the told line restated** (IR7-8, IR7-11, IR7-12): the floor is the one promise in every world;
  three ways an owner gives its free coins with no off-market price are named with their pace; the fee's thirty days
  and "5 % whatever your order asked" are said.
- **Step 4, the entry dispute, redesigned**, still not before members are seen answering on testnet-10: a re-priced
  position cannot end before its re-price note is applied together with it (IR7-1); the disputer's bond is 1 KAS, and a
  disputer that is right gets a quarter of the stake, which is the amount the entry was moved, up to the side's margin
  (IR7-2); the window (2 minutes) and the members' period (10 minutes) are numbers of the library, not of the pair
  (IR7-4); no statement and no addition lands in the window, and the dispute names no side (IR7-5); an entry is off only
  beyond the spread and 10 bp of both grid prices around its landing (IR7-7); a note of a disputed entry nobody
  answered waits a day and is then paid as any note, by floor weight in a call, never first come (IR7-3, IR7-9).
- **Numbers recomputed** (section 7). The worst an honest facing side gets in `ir2_3`'s book is 5.08 KAS in rebuild D
  and under silence; under an answering committee 5.8, once the owner has given its free coins away at the band (hours),
  or 14.28 at once through a thin pair at the market on a 30 % move. Capital to pay every side with no call: 110.2 KAS
  one-sided (the paper said 103) and 82 set off (the paper said 85.3).

Status: a design on paper by one protocol designer, at branch `review/2026-12-07` (`730016a`). Nothing compiled, run
or sent to a node; no script or source changed. `docs/PRINCIPLES.md` holds over this page, and nothing here asks for
what `docs/GOAL.md` lists under "Not goals". The committee signs every grid time (100 DAA) and keeps it; a price reaches
the chain only when a dispute asks and a citation lands in the window; members may be silent. So every rule below says
what it gives when the committee answers and when it is silent.

Marks: **(c)** computed here, by `node -e` and a small model of the rules below (a reserve, its floors, its claims, the
call by floor weight, the day of a marked note), from the reference terms of `docs/ECONOMICS-AS-BUILT.md`; the model
reproduces the paper's and IR7's numbers before the changes; **(m)** measured in a test or run named; **(e)**
estimated. Ten DAA a second; a day is 864,000 DAA. Byte estimates are given twice: my reading, and four times that
growth, because IR6-11 found the last two rebuilds came in three to four times above the papers' estimates. **Plan on
the second column.** Stacks are given the same way.

Words: side A, side B; R a reserve, B its owner (a participant); **a facing side**: the other side of a position whose
side is behind R (a participant like any other; R is no party). **The floor** of a leg: the coins R keeps for that
leg's facing side until the leg leaves. `F`: the sum of R's floors of open legs. **Free coins**: what R holds beyond
`F` and beyond what it owes on claims. C is a participant acting with B. **Rebuild D**: the part with no price (section
4). **Step 4**: the entry dispute (section 5).

## 0. The design in short

**Rebuild D** (no price; buildable now):

1. **The floor.** Each leg R takes gets a floor: `max(the market's maintenance, 5 %)` of its notional at entry, plus
   thirty days of any holding fee R pays on it. `F` sits in the ledger's 18..27. Outside a call R never holds less than
   `F` beyond what it owes. At the leg's end the floor pays the facing side's gain up to its size, at once, called or
   not.
2. **Beyond the floor** a note is paid at once from free coins where the move rule passes (every row on the note's side
   counted beyond its floors); otherwise R is called and the rest is a claim. Free coins are the owner's to give: this
   is said, not hidden.
3. **A close by both pays at most the floors.** A larger gain closes by a statement (IR6-2). A net is senior.
4. **The call shares by floor weight.** Each claim is paid `min(its ask, L x its floor)`, `L` the level the coins
   cover with every open leg counted at its floor. Paid as due; a part is never taken back (IR6-4, IR7-6).
5. **A newcomer behind a reserve does not take a side by hand-over or offer**; it closes and enters (IR6-3).
6. **Nothing judges an entry's price.** The told line says so.

**Step 4** (not before members are seen answering on testnet-10):

7. **The window**: for 2 minutes after a reserve takes a leg, the position takes only the entry's dispute and its
   answer. Members have 10 minutes to answer. Both are library numbers (IR7-4, IR7-5).
8. **The entry dispute**: anyone posts 1 KAS. The answer cites the committee's prices at the two grid times around the
   landing; an entry beyond the spread and 10 bp of both, in the disfavour of a side behind a reserve, is moved to that
   band. The facing side loses as much again as the move, up to its margin; a quarter goes to the disputer (IR7-2,
   IR7-7).
9. **The re-price is fixed in order**: the position cannot end until each reserve's re-price note is applied together
   with it (IR7-1).
10. **Silence**: a disputed entry nobody answers is marked; the marker pays the marked side 0.2 KAS; the position's
    notes wait a day and then are paid as any note, by floor weight in a call (IR7-3, IR7-9).

**What an honest facing side gets in the worst case** (c; section 7). "Worst" is over every path found by IR6, IR7
and this page, for a side that does not use the loop's close at its limit:

| Book | As built | Rebuild D, any committee | Step 4, members answer within 10 min, a watcher disputes within 2 min | Step 4, members silent |
|---|---|---|---|---|
| `ir2_3`'s (A owed 30 KAS at 13; R held 100) | 1.6 | **5.08**, in one transaction (an off-market entry; IR6-1) | **14.28** at once (a thin pair at the market, on this 30 % move); **5.8** once the owner has given its free coins away at the band (half in about 34 minutes) | **5.08**, disputed or not |
| Ten facing sides of 100 KAS, a 10 % move, R at its gate (each owed 10) | 9.43 | **5.51** (an off-market entry whose floor takes the free coins) | **5.8** once the owner has given its free coins away at the band (hours); 9.43 at once (no off-market entry stands, and a thin pair needs coins beyond the gate, which then pay it) | **5.51**, disputed or not |

With no attack every row is paid as IR6's tables say (A 30; 9.43 each). In every world the floor (5 KAS) and the
side's own margin are sure; what an answering committee changes is the pace at which free coins can be given away, from
one transaction to hours. **A facing side whose loop closes when its gain reaches its floor is paid that gain from its
floor, in every world** (section 7.5), at about 0.12 KAS a step on 100 KAS, as long as the price does not pass the
floor before its close is stated; going on needs the owner to take it again.

**Capital** (c; ten legs of 100 KAS, a 10 % move): one-sided, 97.3 KAS to enter, 103 to pay every side in full by a
call, 110.2 to pay every side with no call; set off within one market, 61 to enter, 61 to pay every side by a call (the
book then ends), 82 with no call. Margins in positions: 50 and 100. The reserve costs more than margins in positions
at entry, and saves only on a set-off book that must survive a move.

---

## 1. What each finding gets

### 1.1 IR7

| Finding | Answer here | Section | Closed? |
|---|---|---|---|
| IR7-1 (critical) a re-price note applied late takes other legs' floors | The answer writes "re-price pending" into the position; no exit, merge, net or hand-over takes it; the re-price note is applied only together with its position and its reserve, so its leg is always still there | 5.5 | closed |
| IR7-2 (high) the bond chosen by the colluder; a right disputer unpaid | Bond 1 KAS, whatever the leg. Stake = the amount the entry was moved, up to the facing side's margin; a quarter to the disputer. A too-low entry is deterred only by being caught (said) | 5.4 | closed but for too-low entries, said |
| IR7-3 (high) anyone makes a gain junior; juniors first come | (a) a lapsed point pays the marked side 0.2 KAS of the bond; (b) a net is senior; (c) a marked note waits a day and is then applied as any note (the move rule; in a call by floor weight, beside every other claim): never first come, and a mark cannot push an honest gain behind a colluder's | 4.3, 5.6 | closed |
| IR7-4 (medium) members have 60 s, set by the pair | The window (1,200 DAA) and the point's period (6,000 DAA) are library numbers; a disputed position's exits wait for the answer or the point's end | 5.1 | closed where members answer within 10 minutes; W3 sizes the number |
| IR7-5 (medium) the position kept from the dispute | (a) every exit asks a coin landed at `E + W` or later, a statement too; (b) no addition in the window; (c) the dispute names no side: the answer judges both | 5.1, 5.2 | closed |
| IR7-6 (medium) `K` pinned at 1; second tier by ask | No `K`. One level by floor weight, capped by ask; open legs counted at their floors. A leg held open by disputes holds a part of every claim until it closes (said) | 4.4 | closed for the share; the held leg said |
| IR7-7 (medium) honest takes judged off by the grid's lag | Two grid times around the landing; off only beyond the spread and 10 bp of both; the stake is the move, not half the floor | 5.3, 7.4 | closed with numbers; slow takers in a fast market still at risk (said) |
| IR7-8 (medium) "30 on every path" holds only on IR6's paths | Summary and told line restated. Three ways with no off-market price (a thin pair, the band a round, a fee at the cap) named with their pace | 0, 7, 9, 10 | said; no rule closes them; the loop's close at its limit bounds them |
| IR7-9 (medium) a junior freezes its reserve | No count of marked gains in what R owes: a marked note waits unapplied, its leg still in R. A hedge brings its own floor and passes whatever R owes | 4.1, 5.6 | closed |
| IR7-10 (low) bookkeeping | 18..27 read by no script of this form; 36..69 written zero by a changed opening, readers listed; no `K`, products split; the stake from R' through its re-price note, as far as its free coins go; 82, not 85.3 | 4.5, 5.4, 7.3 | closed |
| IR7-11 (low) the fee's thirty days | Told: beyond thirty days the fee is a gain beyond the floor; at the cap the floor is 20 % of the notional; the loop closes and enters again before thirty days | 4.1, 10 | said |
| IR7-12 (low) 5 % only; the window costs 70 s for nothing; the told line | 5 % whatever the order asked, told at the order; no window in rebuild D; the told line restated | 3, 4.7, 10 | closed |

### 1.2 IR6, after the amendment

| Finding | Status |
|---|---|
| IR6-1 (critical) the floor sized at the owner's price | Rebuild D: said, not closed. Step 4 with members answering within 10 minutes and a watcher within 2: off-market entries moved back; the band, thin pairs and fees remain (IR7-8), at a pace. Silent: not closed, said |
| IR6-2 (high) close by both and net ask any amount | Closed for the close by both. The net needs no rule of its own (IR7-3): it asks what two entries locked |
| IR6-3 (high) the day aged, skipped, put on an honest leg | No day rule for seniors; newcomer-behind cells refused (rebuild D); in step 4 merges refused in the window and on a marked position |
| IR6-4 (high) shares by ask; a call held open | One level by floor weight, paid as due |
| IR6-5 (medium) the floor falls with leverage | `max(maintenance, 5 %)`; the loop's close at its limit |
| IR6-6 (medium) capital | Restated (7.3) |
| IR6-7 (medium) the fee's thirty days | In the floor; beyond them told (IR7-11) |
| IR6-8 (medium) honest costs | Listed again with IR7's additions (section 8) |
| IR6-9 (medium) a third default | Adopted in step 4, smaller: an unanswered disputed entry is marked and its notes wait a day; in a call they share by floor weight like any claim (5.6) |
| IR6-10 (low) bookkeeping | Closed (4.5) |
| IR6-11 (low) estimates low | Every estimate also at four times, stacks too |
| IR6-12 (low) a third way of keeping margin | No coin of a side behind sits in a position; the stake of a side behind comes through its reserve's re-price note |

## 2. The promises, in both worlds

| Promise | Rebuild D | Step 4, committee answers | Step 4, committee silent |
|---|---|---|---|
| **P1, the floor.** At its leg's end a facing side is paid its gain up to its floor, and its own margin is its own. Nothing the owner signs, no other leg's note, no lie on another position, no call and no re-price takes it | holds, at once | holds, at once | holds; a day late where the entry was disputed and not answered |
| **P2, the share.** In a call, no claim gets a larger multiple of its floor than another claim that is not yet paid in full; no claim is paid more than it asks; a part paid is never taken back. | holds | holds | holds |
| **P3, entries judged.** An entry beyond the band of both grid prices around its landing, in the disfavour of a side behind a reserve, is moved to the band before any coin leaves | **not built**: nothing judges an entry | holds where anyone disputes within 2 minutes and members answer within 10 | **does not hold**: a disputed entry is only marked |
| **P4, the budget.** No transaction passes a standard transaction's mass; no script's stack passes 230 of 244 | holds (e) | holds (e) | holds (e) |

What no rule gives, in any world: a gain beyond the floor that accrues after the owner has given its free coins away.
In `ir2_3`'s book, if the market is at 10 when C's take is paid, A is owed nothing yet; it is owed 30 only later. A
margin in the position does not promise that either (B's 5 KAS pays A 5 of 30). Venues protect it by marking every
position at one price after every fill; here that would need the committee on every take, which the founder's
constraint rules out. What bounds it is the facing side's own close at its limit (4.8, 7.5).

The owner can give its free coins away with no off-market price (IR7-8), so no committee stops these:

| Way | Pace (c) | What stops it |
|---|---|---|
| A thin pair at the market: two colluders, one long and one short facing R, each with the least margin. On a move past twice the floor, the winner's gain beyond its floor is a claim and the loser's margin is all R gets (before a call only B may liquidate a side in the position) | at once, on a market move | nothing; it is a bet that pays only on a move |
| The band a round: an entry at the edge of what step 4 accepts, closed after the window | 4 % of free coins a round at a band of 20 bp; half in 17 rounds (34 minutes at 2 minutes a round) | nothing; in rebuild D there is no band, so the whole of the free coins in one round |
| A holding fee at the cap that R pays a colluder | 2.5 % of free coins a day; 75 % in thirty days | nothing |

## 3. The reference price: what was weighed

The brief proposed sizing floors and the gate at a price no single party sets, and counting an off-market entry's gap
at once as the giver's loss. Four sources were weighed.

| Source | Under silence | Staleness and its cost to honest users | Bytes and contention | Kept? |
|---|---|---|---|---|
| **The market's index at listing** (decision 8: the limit is ten times it) | the same as answering: it never moves | After a move `d` since listing, an honest take on the side that pays more than the index has its gap `(d - band)` counted as a loss at once: 19.9 KAS on a 100 KAS leg at `d` = 20 %, four times its floor (c). Floors sized at it are a third of the maintenance after a threefold rise | none (the limit is in every leg) | no |
| **A market reference object** moved by any citation that lands | never moves | moves only at disputes, which are rare in quiet times | every take of every reserve in that market spends it: one spend a block (`RESEARCH-KASPA-PLATFORM.md` 1.5), an object every take touches (`GOAL.md`) | no |
| **The last cited price, per reserve row, with its age** | never moves | as the index after a long silence; a band growing with age makes it protect nothing just when the committee is away | rows grow 18 bytes each; every script that hashes rows changes; a citation to refresh | no |
| **The committee's prices at the grid times around the entry's landing, brought by a dispute** (step 4) | no price; the entry is marked instead | none: the prices of that moment | two citations, only where disputed and judged off | **yes** |

Why the floor stays sized at the entry price (re-priced where judged off), not at a reference:

- It is what a side in the position is asked as its counter margin at the match **where the facing side's order asks
  the least** (5 % at the reference terms). An order may ask more: in a position that larger counter margin is kept for
  it; behind a reserve the floor stays 5 % (IR7-12). Principle 8's two ways keep the same amount only at the least.
  The order says so before it is signed (founder's question 2).
- A reference does not change the worst case. The owner gives its free coins through a large leg at a moderate price
  as easily as through a tiny leg at an absurd one. On a market listed at ten times its index (limit 100, index 10),
  19 units at 100 make a floor of 95, and A is paid 5.08 of 30 (c), the same as one unit at 1,900 on the testnet's
  market. What closes this is judging the entry, not sizing the floor.

Why the gap is re-priced rather than counted at once. The venues' rule (the gap is the giver's loss at once) lets the
giver give "what it could have withdrawn". Here the owner's withdrawal keeps every short unit at its market's limit
and the basis, which while legs are open is about all R holds (`KpfResWithdrawBilateral.sil` 99-128). Counting the gap
at once would let it give all its free coins; moving the entry to the band (as CME's Rule 588 does,
`RESEARCH-RESERVE-ELSEWHERE.md` 1.2) lets it give nothing beyond the band. So the faithful form of the venues' rule
here is re-pricing.

---

## 4. Rebuild D: the rules with no price

Each rule gives what it is, the state bytes, the scripts, and both worlds. Sizes are in section 6, numbers in section 7,
the scripts' build steps in section 11. Rebuild D reads no price, so every rule here is the same in both worlds.

### 4.1 The floor (IR6-1's basis, IR6-5, IR6-7, IR7-9, IR7-11)

**What.** Each leg R takes has a floor:

```
e(leg) = up(wof(n, x, sc), f) + b
f      = max(iAt(terms, 10), 500)   // the terms' maintenance, in basis points; 500 is 5 %
b      = `bound`: the leg's thirty days of holding fee where R pays it, as KpfResTakeLegFee already computes it
         for the basis (KpfResTakeLegFee.sil 201-210); else 0
up(w, q) = ceil(w x q / 10,000), split as KpfResTakeLeg's `up` is
```

- **Takes** (`KpfResTakeLeg`, `KpfResTakeLegFee`): `F' = F + e`. Coins the owner adds in the same transaction are
  counted: `held' = held + (output value - input value)` (today the output may hold more, but `held` is written as it
  was: `KpfResTakeLeg.sil` 248-256). Every take asks `held' - owed >= F'`. The rows' gate stays as built, its hedge
  exception too (`gneed <= gneed0`); the hedge exception excuses the rows, never `F`: **a hedge brings coins for its
  own floor** where free coins are short, and then passes whatever R owes (IR7-9).
- **Payers** (the three of the 249 form): each leaving leg's floor comes off `F`, and `F` is written nothing where the
  ledger's sum of gross units becomes nothing. A piece of a leg (a net) has its floor rounded down, so `F` reads high by
  at most a sompi a piece, never low. The note is paid `min(asked, the floors of its legs)` at once, called or not.
- **The withdrawal** asks `held - amount >= max(keep, F)` beside its other tests (it already asks that R owes nothing
  and is not called); **`back`** asks `held >= owed + F` (and 4.4).
- **Invariant**: `held >= F` at every output of R; outside a call `held - owed >= F`. Coins leave R only as a floor
  paid with its own leg leaving, from free coins, as a share of a call from beyond `F`, or by a withdrawal above
  `max(keep, F)`.

**The fee's thirty days** (IR7-11). `b` is thirty days of the fee from the take. A fee leg of this form has no end, so
past thirty days the fee owed is a gain beyond the floor. At the cap (50 bp a day) a leg of ninety days owes 45 % of
its notional in fee, of which the floor holds 15 %. The floor also pays the price gain, up to its whole size: a fee leg
at the cap has a floor of 20 % of its notional for any gain. The loop closes and enters again a fee leg before its
thirty days (about 0.12 KAS a time on 100 KAS).

**State.** `F` at the ledger's 18..27 (push byte at 18, the number at 19..27), inside the hashed 9..36. No other byte.
The floor is computed from the leg and the terms wherever it is needed, so no row and no note of a leg changes for it.

**Why 5 % and not the maintenance alone.** The maintenance is a market file's number and may be low (IR6-5: 0.5 KAS on
a 100 KAS leg at 0.5 %). At 5 % the floor holds half of a 10 % gain at any leverage. Its cost: on a market whose
maintenance is 1 %, a reserve asks five times what a side in the position must bring (founder's question 1).

### 4.2 Paying a note: the floor at once, the rest senior

**What.** A note of the 249 form (kind 33) is applied by its payer:

- Its legs leave R's rows as built; their floors come off `F` (4.1); `pay0 = min(asked, floors)` is paid at once,
  called or not; `rest = asked - pay0`.
- **R not called**: `rest` is paid at once where `rest <= free = held - F - owed` and the move rule passes. **The move
  rule** is the as-built own-move rule (E4 (4b), IR5-2) with each row counted **beyond its floors**: free coins after
  the note must be at least `x x asked / nn - x x f / 10,000`, the first part rounded up and the second down, `x` the
  as-built sum over the rows on the note's side of their net's part of what their legs were entered at, `nn` the
  note's notional at entry. A row's floors are at least `f` times its entries, so the rule never credits a row more
  floor than it has.
- Otherwise R is called and `rest` is a **claim**: a note with no leg whose root holds `i8(e) + i8(capped) + i8(N) +
  8 zero bytes` (today 32 zero bytes), `e` the floors of its legs, `capped` 1 where the claim is counted in `Cr`
  (4.4), `N` the ledger's call count.
- **R called**: `pay0` at once, `rest` a claim.
- A claim applied while R is not called (after `back`) is paid whole, at most `held - F`, and what it is paid comes off
  `Cr`.
- A note with no key (another reserve's payer, both sides behind): its legs leave, their floors come off `F`, nothing
  is paid, as built.

Every note of rebuild D is senior. There is no kind 35 in rebuild D (IR7-3, change 2; IR7-9).

**State.** `F`; `Eu` and `Cr` under a call (4.4); the claim's root.

### 4.3 A close by both and a net (IR6-2, IR7-3)

- **A close by both** (`KpfBiCloseBothBehind`, `...LegsBehind`) asks at most the floors of its legs where its note asks
  a reserve. The floors are computed from the legs and the position's terms, which the script is shown, so no reserve
  is shown. A larger gain closes by a statement (about 75 s and E2's bond). Two signers can no longer ask any amount.
- **A net** (`KpfBiNetBehind`, `KpfBiNetHoldingFeeBehind`) is unchanged: its note is senior and paid as any note
  (4.2). A net asks what two entries locked, which two statements at the market would ask together; an off-market entry
  is what step 4's dispute is for. The paper's rule (its gain junior) only made honest sides wait (IR7-3: a
  stranger's net of A's two legs in `ir2_3`'s book now pays A 30 at once, not 11.5 at once and 18.5 after a day).

**Numbers** (c). In `ir2_3`'s book the 10,000 KAS close by both of IR6-2 is refused; asking 5 (C's floor) it is
taken, and A is paid 30.

### 4.4 The call: one level by floor weight (IR6-4, IR7-6, IR7-10)

**What.** When a note's rest cannot be paid at once, R is called, as built. Then each claim `i` (rest `a_i`, floor
`e_i`) is paid

```
min(a_i, L x e_i)
L = (W' - Cr) / (Eu + F)
W' = held - F + d1            // what R holds beyond its open floors, plus what the call has paid claims
Eu = the floors of the claims not yet counted whole
Cr = the asks of the claims counted whole (capped)
```

- **Paid as due, while rows are open.** Every open leg is counted at its floor in `Eu + F`, so a claim it may later
  write is held a part. `L` never falls: a leg that leaves with a claim moves its floor from `F` to `Eu`, or its ask
  into `Cr` where that ask is at most `L` times its floor; a loser's coins and floors released raise `W'`; a payment
  moves coins from `held` to `d1`. So a part paid is never taken back.
- **Capped.** A claim whose ask is at most `L` times its floor is counted whole: `Eu -= e_i`, `Cr += a_i`. Its payer
  marks it (the root's `capped`); `L` then rises for the others. A claim is tested at its writing and at each payment.
- **Ended by its key** with a part written off: its floor leaves `Eu`, what it was paid joins `Cr`.
- **Never below `F`.** A share is paid from `held - F`; floors are paid only with their own legs.
- **The call ends** where every claim is paid or ended and no row has a unit (as built): called, owed, `d1`, `d2`,
  `Eu`, `Cr` back to nothing.
- **`back`** (a reserve made whole before any share, uncalled by anyone, as built) asks `held >= owed + F`, writes
  `Cr = owed`, `Eu` nothing and the call count `N` one more. Every claim left then counts whole, and is paid whole by
  the payer's claim path, which takes what it pays off `Cr`. A claim's root holds the `N` of its writing; under a later
  call, a claim of an earlier `N` counts whole whatever its mark says, so no mark goes stale.

**Why it answers IR6-4 and IR7-6.** A claim's ask counts only up to the level every other unfilled claim has reached
per unit of floor: a lie at the market's limit takes `L` times its floor, as an honest claim of the same floor does.
Idle floors (an at-market colluder pair kept open) count in `Eu + F` while they are open and release their part when
they close at no move, so they cannot pin anything. A leg held open by disputes holds its part of every claim until it
closes: said, not closed (section 9).

**Overflow** (IR7-10). No `K` is stored. The share's one product `(W' - Cr) x e_i / (Eu + F)` is computed with the
split units of `KpfResCallPayBilateral.sil` 155-167: `Eu + F` rounded up and `e_i` rounded down to a unit of a
thousand, a million and so on, so that both are below 3,000,000,000; then `(q / o) x h + ((q % o) x h) / o`. Since
`e_i <= Eu + F`, the first product is at most `q`, the second below 9 x 10^18. Rounding only pays less.

**Numbers** (c; R at its gate, 86.3 KAS, ten legs of 100 KAS, floors 50; a liar asks 900 KAS; honest sides owed 10
each):

| Honest claims | The liar is paid | Each honest side is paid |
|---|---|---|
| 1 | 84.3 | 10 (whole) |
| 5 | 44.3 | 10 (whole) |
| 9 | 9.43 | 9.43 (as with no liar) |

IR7-6's book (R 100, A owed 30 at 13, a liar L at the market asking 900, a colluder pair in a second market with
floors 90): while the pair's legs are open A is paid 0.08 as due; once they close at no move, A 30, L 73.2 (c; the
paper's rule gave A 11.83). `ir2_4`'s ten sides at 15 % are paid 9.43 KAS each, as built (c).

**State.** `Eu` at 37..45, `Cr` at 45..53 and `N` at 61..69 of the ledger (4.5); a claim's floor, mark and `N` in its
root.

### 4.5 The ledger's bytes (IR6-10, IR7-10)

The 69 bytes of a reserve's books (`Reserve::books_head`), hashed as
`gb[0..9] + p33(blake2b(rows)) + gb[36..69] + p33(blake2b(gb[9..36]))`:

| Bytes | As built, this form | Rebuild D | Step 4 |
|---|---|---|---|
| 0..9 | `i9`: the sum of gross units | the same | the same |
| 9..18 | `i9(d1)`: what the call has paid claims (`KpfResCallPayBilateral` reads 10) | the same | the same |
| 18..27 | `i9(0)`: written by the opening, copied by every script of this form, read by none (checked: the takes, the payers and the withdrawal copy 9..69; the call's pay writes `gb.slice(18, 27)` back as it was, line 227) | **`i9(F)`** | the same |
| 27..36 | `i9(d2)`: what claims wrote off (read at 28) | the same | the same |
| 36..69 | `0x20` and the option rows' root, the constant `cc9fc119...2d50` (`KpfResOpenBilateral.sil` 164-165; `Reserve::root_opened`), copied by every script of this form, read by none | **`0x20`, `Eu` (37..45), `Cr` (45..53), 8 zero bytes (53..61), the call count `N` (61..69)**; the opening writes `0x20` and 32 zero bytes | the same |

This form takes futures legs only, so it has no option rows; when options come to the 249 form, their root needs a
place again (a wider ledger then). The model's `Claims::owed2` (`reserve.rs` 274-284) is the 171 family's second class;
the bilateral form names that place `floors`.

**What changes with it** (IR7-10's check, traced by reading):

- `KpfResOpenBilateral`: 36..69 written `0x20` and `z32`, not the constant. Its artifact and the manifest.
- `either.rs` `reserve_of_parts` (1432-1445: reads 9, 18, 27 and the root at 37..69) and `reserve_opened_of`
  (1449-1453: the opened books with `root_opened`).
- `posobj.rs` `reserve_of` (275-289: the claims' three numbers and the root) and `encode` (410-416: a reserve whose
  root is not `root_opened` is written with its root and `dgross`, so a bilateral reserve's books are then always
  written whole: correct, a few bytes longer in a folder).
- `crates/kpf-cli/src/bwatch_either.rs` (134, 199, 216, 224, 230, 237: through `reserve_of_parts` and
  `reserve_opened_of`).
- `either_build.rs` (179, 451, 488, 510, 564, 824, 841: every builder passes `books_head`).
- `thin_build.rs` 3867 is the 171 family's and is not touched.

### 4.6 Hand-overs and offers to a newcomer behind (IR6-3)

A hand-over or an offer's take whose newcomer is behind a reserve is refused. That cell took a leg into a new reserve
at the leg's old entry, which skipped any judgement of the price and let the newcomer's owner be paid beside the
transaction for taking a losing leg into its reserve. The plain form serves: the leaver closes, the newcomer enters by
a match. `KpfResTakeHandOver` retires; `KpfBiHandOverBehind` and `KpfOfferTakeBehind` lose the newcomer-behind branch
and that script's address.

### 4.7 What rebuild D does not have

No window, no entry time, no mark, no day for a marked note, no reading of a price at entry (IR7-12). An honest side
can leave a reserve's trade at once. Nothing judges the price of an entry the reserve takes, and the told line says
so. The merges (stack 188 and 197 of 244) are not changed.

### 4.8 The tool (no bytes)

- Each facing side's loop follows the reserve it faces (one output).
- `--credit KAS` (the research's 3f, IR6-5): the loop closes and enters again when its gain beyond the floor passes
  that limit; at `--credit 0` it closes when its gain reaches its floor less what the price moves in about 10 s. It
  costs about 0.12 KAS a time on a 100 KAS leg (the shade and fees). It bounds what the side leaves unprotected to the
  limit. A re-entry needs R's owner's order: where R has no free coins for a new floor, the side is paid and finds
  another order.
- A fee leg: closed and entered again before its thirty days.
- `show` of a reserve prints `F`, each floor, free coins, under a call `L`, `Eu`, `Cr`, and the told line (section
  10).
- The owner's loop adds coins in the same transaction as a hedge where the floors bind.

---

## 5. Step 4: the entry dispute (not before members are seen answering on testnet-10)

Nothing here is built before W3 shows members answering entry disputes on testnet-10 within the point's period
(section 12). It closes IR6-1 against off-market entries where members answer in time and a watcher disputes; under
silence it does not, as before.

### 5.1 The entry time, the window and the mark (IR7-4, IR7-5 (a), (b))

**Library numbers**, the same for every market and whatever the pair sets (IR7-4):

| Number | Value | Sized from |
|---|---|---|
| `W_ENTRY`, the window | 1,200 DAA (2 minutes) | a listening loop disputed a lie in 4.9 s (LIVE-36): about 24 times that |
| `P_ENTRY`, the entry point's period | 6,000 DAA (10 minutes) | not measured (W3 not run); to be set from W3 before step 4 is built |
| `DAY` | 864,000 DAA | the wait of a marked note |
| `DISPUTE_BOND` | 1 KAS | an answer with two citations and its price notes cost about 0.05 KAS |
| `LAPSE_PAY` | 0.2 KAS | paid to the marked side where a point lapses |
| `TAKE_BAND` | 10 bp | added to the citation's spread (5.3) |

**The position's bytes** (both are sentinels today, written by the match and the merges):

| Bytes | Today | Step 4 |
|---|---|---|
| 138..147 (139) | A's price promised: always 0 | **`E`, the entry time.** 0 until the first spend; every script that spends a 249 position and finds 0 writes the position input's landing score (`OpTxInputDaaScore`), which is then the match's landing; every later writer copies it; a merge writes 1 (both windows have passed, or it is refused) |
| 147..156 (148) | B's price promised: always `MARGIN_MAX` | **The mark.** `MARGIN_MAX`: clear. `MARGIN_MAX - 1` or `- 2`: one or two re-price notes pending (5.5). Any lower number `T_p` (`E + W_ENTRY + P_ENTRY`, 7,200 DAA after the entry): disputed; open until a coin has landed at `T_p`, lapsed after |

**The window.** Until `E + W_ENTRY` the position takes only the entry's dispute and its answer. Every other script
that spends it asks a coin of the transaction landed at `E + W_ENTRY` or later: a statement (IR7-5 (a): today it asks
only that `t0` is on the grid, `KpfBiStateBehind.sil` 135-139, 176), a close by both, a net, a merge, a hand-over, an
offer's take, **and an addition** (IR7-5 (b): `KpfBiDepositBehind` is anyone's, unsigned, and each addition is a turn
of the output a dispute must win). So nothing contends with a dispute inside the window.

**The mark.** While the point is open (`T_p` not reached) every exit is refused. While a re-price is pending every
exit, merge, net and hand-over is refused. Once lapsed, exits pass and write notes of kind 35 (5.6); merges, nets and
hand-overs stay refused.

### 5.2 The dispute (IR7-2, IR7-5 (c))

`KpfBiDisputeEntryBehind` (new): anyone, signing for its bond only, spends the position, posts `DISPUTE_BOND`, writes
`E` and the mark `T_p = E + W_ENTRY + P_ENTRY`, and writes a point (tag 36) holding the bond and the disputer's key.
`T_p` is fixed from the entry, not from coins the disputer chooses: a dispute that lands in the window leaves members
at least `P_ENTRY`, and a colluder cannot dispute first with old coins to make the point lapse at once. **The dispute
names no side**: the answer judges the entry for both sides (IR7-5 (c): a wrong-side dispute can no longer hold the mark
while the right one is shut out). A second dispute is refused while the mark is not clear; it is not needed, since the
first, by anyone, is judged for both.

- **Late**: a dispute whose point landed after `E + W_ENTRY` is dismissed by anyone (`OpTxInputDaaScore` of the point
  against `E + W_ENTRY`): the mark cleared; the bond a quarter to the facing side, a quarter to whoever dismisses, half
  burned, as a late dispute is today.
- **Lapse**: no answer by `T_p`: anyone lapses the point; the bond goes back to the disputer less `LAPSE_PAY` to the
  facing side whose entry was marked (IR7-3, change 3). The mark stays.

### 5.3 The answer: two grid times and a band (IR7-7)

`KpfBiAnswerEntryBehind` (new): citations of the committee's price and spread of the leg's market at `T0` = `E` rounded
down to the grid and `T1 = T0 + 100`. For a citation `(c, s)` the band is `[c (10,000 - s - 10) / 10,000, c (10,000 + s
+ 10) / 10,000]` (`TAKE_BAND` 10 bp; `s` at most the terms' `g / 4`, as E5).

- **Off**: the entry is above both bands while the long side is behind a reserve, or below both while the short side is
  behind a reserve. Two citations are cited.
- **Not off**: one citation whose band holds the entry, or the side the entry disfavours is in the position (it agreed
  to its own price; nothing of a reserve's is at stake).
- **A late answer**, after a lapse: possible while the position is open and the price of `T0` can still be cited
  (about twelve hours: `DESIGN-BOND-BEHIND.md` 1.3). Off: as below. Not off: the mark cleared, nothing paid (the bond
  went back at the lapse).

**Numbers** (c and e: 10 s moves taken as normal at the day's volatility; the committee's price taken as the market's
at each grid time; spread 10 bp; a resting order of R taken after the market crossed it; share of honest takes judged
off, and the mean loss in basis points of the notional):

| Daily volatility | Landing within 5 s of the crossing | 30 s after: the paper's rule (one grid time, the spread) | 30 s after: two grid times, the spread | 30 s after: two grid times, the spread and 10 bp |
|---|---|---|---|---|
| 3 % | 0 % | 2.6 % (0.09 bp) | 1.7 % (0.06 bp) | **0.01 %** (0.0006 bp) |
| 5 % | 0 % (the paper's rule 0.04 %) | 12.4 % (1.0 bp) | 9.0 % (0.7 bp) | **0.6 %** (0.03 bp) |
| 10 % | 0 % (the paper's rule 1.6 %) | 28 % (6.0 bp) | 22 % (4.4 bp) | **9 %** (1.4 bp) |

A take judged off loses the move and as much again (5.4): the excess beyond the band, twice; not half the floor. The
cost of the 10 bp: the band a round is 20 bp in place of 10, so the owner can give 4 % of its free coins a round in
place of 2 % (section 2).

### 5.4 The stake and who is paid (IR7-2, IR6-12, IR7-10)

| Outcome | The disputer's bond (1 KAS) | The facing side's stake `S` |
|---|---|---|
| Not off | a quarter to the answerer, a quarter to the facing side, half to the committee's pool (as any right answer) | none |
| Off | back | `S` = what the re-price moves (`|x - x'| x units`), up to the facing side's margin in the position; a quarter to the disputer, a quarter to the answerer, half to the committee's pool |
| Lapsed | back, less 0.2 KAS to the marked facing side | none |
| Late, dismissed | a quarter to the facing side, a quarter to whoever dismisses, half burned | none |

- **The facing side behind its own reserve R'**: its stake is asked by R''s re-price note and paid by R''s re-price
  from R''s free coins (`held - F - owed`), where R' is not called, as far as they go; never from R''s floors. So the
  answer spends no reserve (IR7-10).
- **Deterrence** (c): `p* = G / (G + S + fees)`. A too-high entry (IR6-1's one unit at 1,900, C's margin the least, 95
  KAS): `G` 96.5, `S` 95, `p*` 0.50: the attempt loses where it is caught half the time. **A too-low entry** (R short 10
  at 1 while the market is 10, C long; C's least margin 0.5 KAS): `p*` 0.994. Such an entry is deterred only by being
  caught; the protection is the re-price itself.
- A right disputer earns a quarter of `S`; its fee is about 0.01 KAS, so disputes pay where `S` is above about 0.04
  KAS (an entry about 4 bp beyond the band on 100 KAS).

### 5.5 The re-price, fixed in order (IR7-1)

- The answer "off" writes the leg at the nearer band edge and the position's root again, takes `S` where the facing
  side is in the position, and writes **one re-price note (tag 37) for each reserve behind the position** (one or two),
  each holding: the reserve's id; the position's fixed part (its terms and the new root of its legs) and `E`; the leg's
  units, old entry and new entry; and, for R' only, `S` and the keys it pays. The mark becomes `MARGIN_MAX - k`, `k` the
  number of notes.
- `KpfResRepriceBilateral` (new) spends **the note, its reserve and the position together**: the note must name that
  position (its fixed part and `E`) and that reserve. It moves the row's entries and the basis by the difference of
  the two notionals and `F` by the difference of the two floors (never below nothing), pays `S` where the note asks it
  (5.4), and writes the position again with `k - 1` (the mark clear at nothing). It works on a called reserve too (`F`
  falls, `L` rises).
- **Why IR7-1 is closed.** No exit, merge, net or hand-over takes a position with a re-price pending (5.1), and a
  called reserve's positions are closed by statements, which are exits. So the leg is in its reserve's row whenever its
  note is applied, and no reset of `F` or the row can come between. The note can touch no other leg, because it is
  applied only with its own position. Anyone applies it; a facing side that wants to leave applies it first (about 0.01
  KAS).

### 5.6 A note of a marked position: a day (IR6-9, IR7-3, IR7-9)

- A statement, a close by both, or an answer that writes the note of a position whose point **lapsed** writes kind 35
  in place of 33.
- **A day.** No payer applies a note of kind 35 before it is `DAY` old (the note object's age, `ageb`, as the
  thirty-day sweep is held). Until then its legs stay in R's rows and their floors in `F`: R reads stricter, never
  looser. It holds no count in what R owes, so it freezes nothing (IR7-9).
- **After its day** it is applied as any note (4.2): floors at once, the rest at once where the move rule passes;
  otherwise R is called and the rest is a claim like any other, shared by floor weight (4.4). Never first come.
- **What the day gives.** A side with a gain already accrued has a day to close first, and is paid ahead of the marked
  note. It protects nothing that accrues after the marked note is paid.
- **The cost to an honest marked side** (a griefer under silence): its note, floor included, waits a day; its exits
  wait for the point (12 minutes from its entry); it is paid 0.2 KAS by the marker.
- **Two changes from IR7-3's proposal, and why** (IR7 placed them in rebuild D; with nets senior they belong here).
  IR7 asked that a marked gain never call R and be paid after every senior claim in a call. (1) Never calling R needs
  a second call among marked claims (its own `K`, its counts) and leaves a marked claim R cannot pay with no end,
  which is IR7-9's freeze. After its day a marked note here calls R as any note does. (2) Ranking marked claims last
  lets an owner mark every honest take under silence (0.2 KAS each) and leave its own colluder undisputed: in
  `ir2_3`'s book, B marks A while C's off-market claim is unmarked, and A gets 5 in place of 30 (c). Shared by floor
  weight, A gets 30 and C 71.6, the numbers IR7 asked for; ten marked sides get 9.43 each, beside a liar too. What
  ranking last would have given: 6.6 in place of 5.08 in P4 where a watcher disputed under silence (c). The worst case
  is the floor either way.

### 5.7 Both worlds, with step 4

- **Answering, with a watcher**: an entry beyond the band is moved to it before any coin leaves. The owner can give
  the band a round: 4 % of free coins a round at a spread of 10 bp, a round every 2 minutes at least (half in about 34
  minutes). An honest facing side is paid 30 on P1 to P6 of `ir2_3`'s book (7.1); the ways of section 2 remain.
- **Silent**: the entry is marked; its note, floor included, waits a day. The owner can still give all its free coins
  through the floor of a large off-market leg (A 5.08 of 30, disputed or not). This is the plain limit of a reserve
  with no price.
- **A griefer** under an answering committee loses 1 KAS a dispute; under silence 0.2 KAS and the fees a mark.

---

## 6. Scripts, sizes, stacks, transactions

Bytes and deepest stack as built (m: `contracts/artifacts/either/manifest.json`; stacks from `docs/spec/scripts/` and
the tests' `stack::deepest`); growth (e) at my reading and at four times.

### 6.1 Rebuild D

| Script | Bytes | Stack of 244 | What changes | + my reading | + four times | Stack, mine / four times |
|---|---|---|---|---|---|---|
| `KpfResOpenBilateral` | 802 | small | 36..69 written zero | -30 | -30 | unchanged |
| `KpfResTakeLeg` | 3,365 | 157 | the floor, `F`, coins added, the test | +150 | +600 | 161 / 173 |
| `KpfResTakeLegFee` | 3,517 | 164 | the same with `bound` | +160 | +640 | 169 / 184 |
| `KpfResApplyLeftBilateral` | 3,867 | 125 | floor off `F` and paid at once; the move rule beyond floors; claims with floor and mark; `Eu`, `Cr`; the claim path within `held - F` | +550 | +2,200 | 135 / 165 |
| `KpfResApplyLeftManyBilateral` | 6,229 | 127 | the same over six legs | +650 | +2,600 | 137 / 167 |
| `KpfResApplyLeftFeeBilateral` | 7,739 | 130 | the same with the fee | +700 | +2,800 | 140 / 170 |
| `KpfResCallPayBilateral` | 2,181 | 134 | the level by floor (split units), capped, as due while rows are open, never below `F`, the end | +450 | +1,800 | 146 / 182 |
| `KpfResWithdrawBilateral` | 1,926 | 50 | `F` in the withdrawal and `back`; at `back` `Cr = owed`, `Eu` nothing, `N` one more | +70 | +280 | 54 / 66 |
| `KpfBiCloseBothBehind`, `...LegsBehind` | 776; 790 | 49; 51 | ask at most the floors (the form and the legs shown) | +100; +200 | +400; +800 | 54 / 69; 57 / 75 |
| `KpfBiHandOverBehind`, `KpfOfferTakeBehind` | 1,710; 2,033 | 93; 119 | the newcomer-behind branch and the take's address go | about -60 | about -60 | unchanged or less |
| `KpfResTakeHandOver` | 3,368 | | retired | -3,368 | -3,368 | |

Unchanged: the match (`KpfOrderMatchBehind`, `...Fee`: their library scripts hold the take's address, their artifacts
do not change), nets, merges, deposits, statements, every answer.

**The library** (m 76,535 bytes, 29 names): about 76,000 at my reading, about 84,700 at four times; one name less. The
genesis holds the scripts' addresses, not their bytes, so its storage mass falls by one output (from about 440,000 of
a block's 500,000; c from 439,960, m).

**Stack.** None of rebuild D's scripts passes about 185 even at four times. The most at risk is the call's pay, by its
arithmetic, not by its stack.

**Transactions** (bytes at four times; fees at the relay floor, about 1.4 to 1.6 grams a byte, as measured):

| Transaction | Bytes | Fee | When |
|---|---|---|---|
| A match of two sides behind (the heaviest) | 15,246 (m) to about 16,450; transient about 65,800 of 100,000 | about 0.023 KAS | every such entry |
| A note of one leg applied | 5,988 (m) to about 8,200 | about 0.0125 KAS (+0.003) | every end |
| A note of six fee legs applied | about 13,000 to 14,000; transient about 54,000 | about 0.02 KAS | rare |
| A share of a call paid | about 4,500 to 6,300 (e) | about 0.009 KAS | under a call, each payment |

### 6.2 Step 4

| Script | Base | What | Bytes, mine / four times | Stack, mine / four times |
|---|---|---|---|---|
| `KpfBiDisputeEntryBehind` (new: dispute, dismiss, lapse) | `KpfStmtDisputePoint` 2,763 | the position written with `E` and the mark; the point; the three outcomes of the bond | 3,600 / 6,000 | 125 / 150 |
| `KpfBiAnswerEntryBehind` (new) | `KpfBiAnswerPriceBehind` 1,703 | two citations, the band, the leg and root written, `S`, one or two re-price notes, the mark | 3,600 / 9,300 | 135 / 175 |
| `KpfResRepriceBilateral` (new) | a payer's row path | the note, the reserve and the position; the deltas; `S` from R'; the mark | 3,500 / 6,000 | 130 / 160 |
| Every script that spends a 249 position (statements, closes by both, nets, merges, deposits, hand-overs, offers' takes, the answers of closes) | as built | `E`, the window, the mark, kind 35 where lapsed | +100 to +130 each / +400 to +520 | the merges 188 and 197 grow about 6 to 10: **about 200 to 235** |
| The three payers | rebuild D | kind 35 waits its day | +40 / +160 each | +1 / +4 |

**The merges are the first to measure in step 4.** If either passes 230, the window's test reads one coin's score
once, or the merge with a fee is split.

| Transaction | Bytes (four times) | Fee | When |
|---|---|---|---|
| An entry dispute | about 5,000 to 7,500 (disputes measured 3,659 to 4,515, LIVE-34) | about 0.01 KAS; its bond 1 KAS held up to 12 minutes | where disputed |
| An entry answer with two citations | about 14,000 to 17,000; transient about 60,000 | about 0.025 KAS, and up to two price notes of 6,131 bytes (about 0.015 each) | where disputed |
| A re-price applied | about 9,000 to 11,000 | about 0.015 KAS | where judged off, one or two |

Nothing is paid in quiet times. A judged-off entry costs about 0.07 KAS in all, paid from the stake.

---

## 7. Numbers

All (c) from the model; the reference terms (maintenance 5 %, gate 5.5 % of a row's net and 3.13 % of its gross,
8.63 % one-sided; a side behind brings 1 KAS a position, 0.8 into R at its note; R's own 1 KAS). "Answering" means a
watcher disputes within 2 minutes and members answer within 10 (step 4); "silent, disputed" means the point lapses;
"undisputed" is also rebuild D, and answering where nobody watches.

### 7.1 `ir2_3`'s book

R holds 100 KAS. A is long 10 at 10 in the position with 10 KAS; R is short behind B; A's floor 5. C takes B's order
off the market and closes at 10. The market then goes to 13: A is owed 30.

| Path | Rebuild D, and undisputed | Step 4 answering | Step 4 silent, disputed |
|---|---|---|---|
| As built | A 1.6, C 100 | | |
| P1: 10 at 20 (C's floor 10) | **A 30**, C 71.6: C's rest (90) is more than R's free coins (85.8), so R is called; A's claim is counted whole at the level | A 30; C's entry moved to 10.02, C 0.2, and its stake 10 (its whole margin) to the disputer, the answerer and the pool | A 30, C 71.6, whether A closes within C's day or after |
| P1 sized to fit: 10 at 19 | **A 11.6**, C 90 | A 30 | A 30 within the day; 11.6 after |
| P3: entered elsewhere, taken by R through an offer | refused | refused | refused |
| P4: 1 unit at 1,900 (floor 95) | **A 5.08**, C 96.52 | **A 30**, C 0.02, C's stake 95 (its margin) | **A 5.08**, C 96.52 (C's note waits a day; A within it is called and shares by floor with C) |
| P5: at-market leg, close by both asking 10,000 | refused; asking 5: A 30 | the same | the same |
| P6: a ten-times market, 19 units at 100 (floor 95) | A 5.08 | A 30 | A 5.08 |
| A stranger merges and nets A's two legs (long 10 at 10, short 10 at 13) | A 30 at once (senior) | the same | the same |
| A liar L at the market asks 900, the lie stands | A 30, L 71.6 | the lie loses its bond where disputed and answered (E2) | A 30, L 71.6 |
| The same, with a colluder pair in a second market (floors 90) | A 0.08 as due while the pair is open; A 30, L 73.2 once it closes | the same | the same |
| A thin pair at the market, 95 units each at 10 (floors 47.5 each), the 30 % move | **A 14.28** (C1 135.6; C2 loses its 47.5) | **A 14.28** | A 14.28 |
| The same at a 10 % move (A owed 10) | A 10 | A 10 | A 10 |
| The band a round until free coins are gone (step 4 only) | (no band: P4 at once) | **A 5.8** (its floor and its own note's 0.8) | |

### 7.2 Ten facing sides, a 10 % move

Ten facing sides each long 10 at 10 (100 KAS) in their positions with 10 KAS; R short behind each, at its gate (86.3
KAS), floors 50. The price goes up 10 %: each is owed 10.

| Case | Rebuild D, and undisputed | Step 4 answering | Step 4 silent, disputed |
|---|---|---|---|
| No attack: R is called at the first note by the move rule (its row's 90 units ask 45 beyond their floors, 32.1 free after the note); each paid | 9.43 | 9.43 | 9.43 |
| The owner first gives its free coins (36.3) through one off-market leg, paid at once | 5.8 | moved back: 9.43 | 5.8 where the honest close after the gift's day; 9.43 within it |
| The same through an off-market leg whose floor takes the free coins (its rest a claim beside the honest ones) | **5.51** | moved back: 9.43 | 5.51 |
| One facing side lies (asks 900 KAS) and the lie stands | 9.43; the liar its floor and one share | the lie loses its bond where disputed and answered | 9.43 |
| A thin pair at the market | refused at the gate: the pair's second leg asks the gate more and R is at it. With 31.3 KAS added for it (floors 18.15 each, in a second market), each honest side 10 | the same | the same |
| The band a round until free coins are gone | (no band) | **5.8** (after hours) | |

**What a lie reaches**: its own floor at once, and the level times its floor. Never another side's floor. With no
other claim, the owner's free coins.

### 7.3 Capital against margins in positions (IR6-6, IR7-10)

Ten legs of 100 KAS, a 10 % move. (A) the least to enter; (B) what pays every facing side in full; +11 KAS in every
reserve column (1 KAS a position and R's own).

| | (A) enter | (B) by a call (the book ends) | (B) with no call |
|---|---|---|---|
| One-sided | 97.3 (the gate binds; floors 50) | 103 | **110.2**: the move rule calls R at the first note unless 49.2 KAS are free beyond the floors |
| Set off within one market | 61 (the floors bind) | 61: called at the first winner; every claim paid in full as losers' coins come in; every position then closed by anyone | **82** (IR7's figure; the paper's 85.3 was wrong): R must hold `50 + 4.2 k` at the k-th winner |
| As built, behind (IR7's Table 3) | 97.3 / 42.3 | | 103 / 57 |
| Margins in positions | 50 | | 100 |

At 71 KAS (60 in R) the set-off book is called at the third winner; at 81 at the fifth; from 82 not at all (c). The
reserve costs more than margins in positions at entry; it saves only on a book set off within one market that must
survive a move.

### 7.4 Honest takes judged off (step 4)

Section 5.3's table. A taker whose take lands within 5 s of the market crossing the order is judged off in no case at a
daily volatility up to 10 %. One that lands 30 s after is judged off 0.01 %, 0.6 % and 9 % of the time at 3, 5 and 10 %
a day, and loses on average 0.0006, 0.03 and 1.4 bp of its notional.

### 7.5 The loop's close at the floor

A facing side whose loop closes when its gain reaches its floor (less what the price moves in about 10 s) is paid every
step from that floor, at once, in every world, whatever the owner does with free coins: in `ir2_3`'s book, six steps of
5 % from 10 to 13 are six closes of about 5 KAS each, 30 in all, less about 0.7 KAS of shade and fees (c, e). Each step
asks R's owner's order to enter again; where R has no free coins for a new floor, the side is paid and goes elsewhere.

---

## 8. What honest participants pay (IR6-8, with IR7)

Rebuild D:

1. **A take needs free coins for its floor.** A hedge at the floors needs coins: the owner adds them in the same
   transaction as the take.
2. **A close by both pays at most the floor**; a larger gain closes by a statement (75 s, a bond of a fifth of the
   gain).
3. **The 5 % floor** where a market's maintenance is lower (founder's question 1), and **5 % whatever counter margin
   the facing side's order asked** (founder's question 2).
4. **One claim the reserve cannot cover calls it** (as built): every position of it may then be closed by anyone at the
   market. Floors are paid at once and shares as due by floor weight. A leg held open by disputes holds a part of every
   claim until it closes.
5. **A newcomer behind a reserve cannot take a side by hand-over or offer**: it enters by a match after the leaver
   closes (two operations, about 0.05 KAS and the shade).
6. **Floors are gross**: a set-off book enters with 61 KAS (42.3 as built; 50 in positions).
7. **A fee leg** holds thirty days of fee in its floor; beyond them the fee is a gain beyond the floor; the loop closes
   and enters again before thirty days (about 0.12 KAS a time on 100 KAS).
8. **Fees**: about +0.003 KAS a note applied, +0.003 KAS the heaviest match.

Step 4 adds:

9. **No exit and no addition in the first 2 minutes** after a reserve takes a leg. The feed's log shows at most 1.04 %
   in 70 s (`RESEARCH-COVER.md` 3.4); at 5 % a day a 2-minute move is 0.19 % at one standard deviation.
10. **A disputed entry's exits wait for the answer**, up to 12 minutes from the entry.
11. **Under silence anyone can mark an honest entry** for 0.2 KAS paid to the marked side and the fees. Its note, floor
    included, then waits a day.
12. **A taker of a reserve's order beyond the band of both grid prices** loses the windfall and as much again (7.4).
    Takers should land within seconds of the crossing.
13. **A reserve's resting order matched after the market moved beyond the band** is moved back in the reserve's favour
    where disputed; the owner's loop may profit from disputing such takes, by the excess beyond the band.
14. **The disputer's bond**: 1 KAS, held up to 12 minutes; back where right, with a quarter of the stake.

## 9. What is left, said plainly

- **The floor is the one promise.** In every world a facing side is sure of its floor at its leg's end and of its own
  margin. Beyond the floor it is paid only from what is free when its close is applied, and the owner may give that
  away: in rebuild D at once through an off-market entry; with step 4 and an answering committee at a pace (the band a
  round: half in about 34 minutes), or at once on a move through a thin pair at the market, or by a holding fee at the
  cap (2.5 % a day). No rule here closes these (IR7-8). The loop's close at the floor pays the side from its floor at
  each step (7.5).
- **Gains that accrue after a gift** are protected by no rule (section 2).
- **A too-low entry is deterred only by being caught** (5.4): its stake is the side's least margin.
- **Under silence IR6-1 stays open**: a disputed entry is only marked.
- **Members' answer time is not measured** (W3). `P_ENTRY` is 10 minutes until it is.
- **A slow taker in a fast market** (30 s late at 10 % a day) is judged off 9 % of the time, losing 1.4 bp on average.
- **A leg held open by lapsing disputes** (under silence anyone's close of it lapses: `ECONOMICS-AS-BUILT.md` row 5)
  holds its part of every claim in a call until it closes.
- **Before a call only B may liquidate a side in the position** of R's positions (`ECONOMICS-AS-BUILT.md` 2c), which is
  what lets a thin pair's loser stay past its margin. Letting anyone liquidate such a side would close most of the thin
  pair's gift and let a stranger liquidate an honest side at a lie under silence; not proposed here.
- **Prices on one's own position** are checked only where disputed and answered, as for every position (`ECONOMICS`,
  rows 2 and 8).
- **Principles**: three parties; a reserve is where one side keeps its margin; no new switch (the floor, the share,
  the window and the dispute are rules for everyone); no role is paid (the disputer and the answerer are paid for an
  act from the stake of the side judged off, as a price answer is); no fund shared by everyone (a call shares one
  reserve among its own claimants). No word of the table is used.

## 10. The line told before signing

Printed by `order place` of tag 32, `buy` and `sell` that face a reserve, and `show` of a reserve. **Rebuild D:**

> **Kept for you whatever the reserve's owner does:** when your trade ends, the reserve pays your gain up to your floor,
> once your close is applied: 5 % of your trade's value at entry (5 KAS on a 100 KAS trade; the market's maintenance
> where higher), whatever counter margin your order asks, plus thirty days of any holding fee it owes you. Your own
> margin is yours. **Beyond your floor nothing is sure.** You are paid from what the reserve holds free when your close
> is applied, and its owner can give that away at any time: **nothing checks the price of a trade the reserve takes.**
> If the reserve cannot pay every gain, each is paid its floor and then the same multiple of its floor as the others,
> never more than it asks. A holding fee owed past thirty days is a gain beyond your floor. A close you and the owner
> both sign pays at most your floor; a larger gain closes by a statement (about 75 seconds and a bond). Your loop closes
> when your gain beyond your floor passes the limit you set, and enters again where the reserve's owner offers it
> (about 0.12 KAS a time on 100 KAS); at a limit of nothing each close is paid from your floor, as long as the price
> does not pass your floor before your close is stated. A false price on your own position is yours to dispute, as on
> any position.

**Once step 4 is built**, the words from "and its owner can give that away" to the end of that sentence read instead:

> and its owner can give that away, at a pace where members answer and at once where they do not. **Where members
> answer within 10 minutes** and anyone disputes within 2 minutes, an entry the reserve takes beyond the committee's
> spread and 0.1 % of its prices just before and just after the trade landed is moved back, and the side that took it
> loses as much again, up to its margin. You cannot leave or add to a reserve's trade in its first 2 minutes. If your
> entry is disputed, you leave only once members answer, or 12 minutes after your trade landed; if nobody answers, what
> the reserve pays you on it, your floor included, waits a day, and the disputer pays you 0.2 KAS.

## 11. The build order

| | Piece | Where | Green by |
|---|---|---|---|
| 0 | This paper read by one reviewer | `docs/audit/` | findings answered |
| 1 | The model of rebuild D | `either.rs`, `reserve.rs`; tests in `either_model.rs` | 11.1 |
| 2 | **Rebuild D**: section 6.1's scripts | `contracts/`, artifacts; tests in a new `crates/kpf-protocol/tests/auditIR7_rebuildD.rs` | 11.2, 11.3 |
| 3 | The tool: follow, close at the limit, `show`, the told line | `kpf-cli` | the loop's tests: a close at the floor in the round the price reaches it; the told line printed by the three commands |
| 4 | **Step 4**, after W3 shows members answering within `P_ENTRY` | `contracts/`, artifacts | 11.4 |
| 5 | One review at the engine | `docs/audit/` | its findings |
| 6 | Testnet-10 runs | node | section 12 |

### 11.1 Step 1: the model

- `Reserve` of the bilateral form gains `floors` (18..27), `eu` (37..45), `cr` (45..53) and `calls` (`N`, 61..69);
  `books_head` writes them for this form, 53..61 zero; `reserve_opened_of` writes 36..69 zero; `floor_of(leg, terms,
  fee)`.
- `take`, `take_fee`: `F`, coins added, the test of 4.1. `left_d` and its twins: 4.2. `share_paid`: the level of 4.4.
- Tests, in `crates/kpf-protocol/tests/either_model.rs`:
  - `floors_random_books`: 4,000 random sequences (takes, hedges, closes at random prices and at the limit, nets,
    calls, shares in random orders, withdrawals, `back`). Assert at every step: `held >= F`; outside a call `held -
    owed >= F`; each facing side paid at least `min(gain, floor)` and its own margin; under a call `L` never falls; no
    claim's paid above `min(ask, L x floor)` at that step; nothing paid beyond what came in.
  - `floors_tables`: section 7's rebuild D column to the sompi: P1 (A 30, C 71.6), P1 at 19 (11.6, 90), P4 (5.08,
    96.52), P5 (30), the stranger's net (30), the liar (30, 71.6), the liar beside an idle pair (0.08 as due, then 30
    and 73.2), the thin pair (10 at 10 %; 14.28 at 30 %), ten sides (9.43; 5.8 and 5.51 after a gift; a thin pair
    refused at the gate, and with coins added for it 10), section 4.4's table, `ir2_4` at 15 % (9.43), capital (97.3,
    103, 110.2; 61, 61, 82).
  - `level_arithmetic_in_64_bits`: floors of 1 sompi and of 10^17 sompi beside 10^6 KAS free; the split share equals
    the i128 share rounded down, or is less by at most one unit of the split.

### 11.2 Step 2: each script of rebuild D

The test names are of `auditIR7_rebuildD.rs` unless said. Each test asserts the script's verdict, the outputs' values
and the model's equal result, and prints the deepest stack with `stack::deepest`.

1. **`KpfResOpenBilateral`.** Rule: 36..69 is `0x20` and 32 zero bytes. Reads and writes as today. Test
   `d_open_writes_zero_books`: the opened state equals `either::reserve_opened_of`; `posobj` decodes and encodes it
   back; `bwatch_either` follows it.
2. **`KpfResTakeLeg`.** Rule: 4.1's floor, `F' = F + e`, `held' = held + added`, `held' - owed >= F'`. Reads: `tpl`
   (terms at 0..90, `f` at 10), `gbook` 19..27, `smoving` 67 and 76, the reserve's input and output values. Writes:
   `gbook` 18..27, `smoving` 67..75. Tests: `d_take_adds_its_floor` (R of 100 KAS takes 10 at 10: 19..27 reads
   500,000,000); `d_take_beyond_free_coins_refused` (F 95 of 100: a floor of 6 refused, of 5 taken);
   `d_hedge_brings_its_floor` (`F` equal to `held`: a hedge with nothing added refused; with its floor added, taken,
   `held` written with the coins); `d_floor_is_the_maintenance_where_higher` (terms at 800 bp: floor 8 KAS; at 100 bp:
   5 KAS).
3. **`KpfResTakeLegFee`.** Rule: as 2, `e` plus `bound` where R pays. Tests: `d_fee_leg_floor_holds_thirty_days` (the
   cap, 50 bp a day, on 100 KAS, R paying: floor 20 KAS); `d_fee_leg_received_has_the_plain_floor` (R receiving: 5).
4. **`KpfResApplyLeftBilateral`.** Rule: 4.2 and 4.4's writing of a claim. Reads: `terms` 10; `gbook` 1, 10, 19, 37,
   45, 61; `moving` 67, 76, 85, 121, 130; the note. Writes: `gbook` 0..9, 18..27, 36..69; `moving` 67, 76, 85, 121, 130;
   the claim's root. Tests: `d_floor_paid_at_once_called_or_not` (R called: a note asking 3 on a floor of 5 is paid 3;
   asking 8, 5 at once and a claim of 3 whose root holds 5); `d_ir2_3_p1` (A 30, C 71.6); `d_ir2_3_p1_at_19` (A 11.6, C
   90); `d_ir2_3_p4` (A 5.08, C 96.52); `d_move_rule_beyond_floors_calls_r` (ten sides at 10 %: R called by the first
   note; each paid 9.43 after the shares); `d_f_resets_when_rows_empty`; `d_claim_path_keeps_f` (after `back`, a claim
   is paid whole, at most `held - F`, and `Cr` falls by it).
5. **`KpfResApplyLeftManyBilateral`.** Rule: as 4 over up to six legs, their floors summed. Test:
   `d_strangers_net_is_senior` (A's legs long 10 at 10 and short 10 at 13, merged and netted unsigned: floors 11.5 and
   the rest 18.5 paid at once; A 30).
6. **`KpfResApplyLeftFeeBilateral`.** Rule: as 5 with `bound` a leg. Test: `d_fee_note_pays_its_floor_with_the_fee` (a
   fee leg at the cap closed on its first day: its gain up to 20 KAS at once).
7. **`KpfResCallPayBilateral`.** Rule: 4.4; a claim whose `N` is below the ledger's counts whole. Reads: `gbook` 1, 10,
   19, 28, 37, 45, 61; `moving` 67, 76, 85, 130; the claim.
   Writes: `gbook` 9..18, 27..36, 36..69; `moving` 67, 76, 121, 130; the claim (paid, root). Pays while rows are open;
   ends a claim by a small part, unsigned, only where no row has a unit and nothing is owed to R (as built). Tests:
   `d_call_shares_by_floor` (4.4's table: 84.3, 44.3, 9.43 for the liar; 10, 10, 9.43 for each honest side);
   `d_idle_floors_do_not_pin_the_share` (0.08 as due while the pair is open; A 30, L 73.2 after);
   `d_ir2_4_unchanged` (9.43 each at 15 %); `d_part_paid_as_due_never_taken_back` (ten claims paid in random orders
   between notes: no claim's paid above its final share); `d_level_products_split` (a claim of floor 10^17 sompi beside
   one of 1 sompi: no overflow, the model's figure); `d_write_off_raises_the_level` (a key ends its claim: `Eu` falls,
   `Cr` grows by what it was paid, the next share is larger).
8. **`KpfResWithdrawBilateral`.** Rule: withdraw `held - amount >= max(keep, F)`; `back` `held >= owed + F`, then
   `Cr = owed`, `Eu` nothing, `N` one more (4.4). Reads: `gbook` 10, 19, 28, 37..69; `moving` 67, 76, 130. Writes:
   `gbook` 36..69; `moving` 67 (withdraw) or 130 (`back`). Tests: `d_withdrawal_keeps_f` (a withdrawal leaving
   `held` below `F` refused, one leaving it at `F` taken where the keep allows); `d_back_counts_f` (`back` refused at
   `owed + F - 1`, taken at `owed + F`; `Cr` equals `owed` after it); `d_old_claim_counts_whole_under_a_new_call` (after
   `back` a new call comes before an old claim is paid: the old claim, of an earlier `N`, is paid whole; the new
   claims share what is left by floor).
9. **`KpfBiCloseBothBehind`, `KpfBiCloseBothLegsBehind`.** Rule: where the note asks a reserve, `asked` at most the
   floors of its legs. Reads: the position's form (terms and root) and its legs. Tests:
   `d_ir6_2_close_by_both_beyond_the_floor_refused` (P5: 10,000 refused, 5 taken, A 30);
   `d_close_by_both_of_six_legs_at_their_floors`.
10. **`KpfBiHandOverBehind`, `KpfOfferTakeBehind`; `KpfResTakeHandOver` retired.** Test:
    `d_ir6_3_newcomer_behind_refused` (both refused; the plain form, a close and a match, taken).
11. **All of them.** Test `d_sizes_and_stacks`: prints every changed script's bytes and deepest stack; asserts each
    stack below 230; the match of two sides behind below 100,000 transient mass; the library's genesis below 500,000
    storage mass.

### 11.3 Green criteria for rebuild D

1. Every test of 11.1 and 11.2 passes with the numbers given.
2. Every existing test of this form passes, or its changed number is listed with its reason in the commit. Expected:
   `ir2_3` turns from 1.6 to at least 5.08 on every path; the tests of rebuild C whose claims were paid by ask now pay
   by floor; `ir2_4` stays 9.43.
3. No changed script's stack at or above 230 of 244. If one is, it is split before anything else is built.
4. The manifest and `SHA256SUMS` rebuilt; each script's size compared with 6.1's four-times column, and any script above
   it reported with its cause.
5. `tools/check-words.py` finds nothing in the changed files.
6. Step 5's review at the engine before testnet-10.

### 11.4 Step 4, when it comes

Tests (engine): an entry 1 % off, disputed and answered off (re-priced to the band; `S` paid a quarter each to the
disputer and the answerer; re-price pending; every exit refused until the note is applied with the position; then
`F`, the row and the basis right); the same with both sides behind (two notes; `S` from R' as far as its free coins
go); IR7-1's sequence (a re-price note left unapplied: the position cannot close, so no reset comes between: refused);
answered not off (mark cleared, the bond split); one citation within its band: not off; unanswered (lapsed: 0.2 KAS to
the marked side; notes of kind 35; a payer refuses them before a day; after it, shared by floor in a call: P4 gives A
5.08, and B marking A beside C's undisputed claim gives A 30); a late dispute dismissed; a late answer; a statement
dated ahead and an addition inside the window refused (IR7-5); a dispute names no side; `ir2_3` P1, P4 and P6 with an
answer: A 30; the answer's transient mass with two reserves printed; the merges' stack printed first. Green: as 11.3,
with the merges below 230.

## 12. What to measure on testnet-10

- **Seconds from a take landing to a facing loop's dispute** (a listening loop disputed a lie in 4.9 s, LIVE-36), and
  the share of takes nobody disputes over a week: sizes `W_ENTRY`.
- **Members answering entry disputes** (run W3 of `ECONOMICS` C): the share answered within `P_ENTRY`; seconds; late
  answers within two epochs: sizes `P_ENTRY`, and decides whether step 4 is built.
- **Rebuild D's sizes, stacks and transient masses**, and the merges' stack before step 4.
- **A call by floor weight** with ten facing sides and a lie at the limit, under silence (no member signs): section
  7.2's rows.
- **A set-off book after a 10 % move**: losers' liquidation times; whether R is called at 61; parts paid as due.
- **Honest takes judged off at the band** (after step 4): how often a reserve's resting order is beyond the band of both
  grid prices at its landing, and what takers lose.

## 13. Questions for the founder

Each says, in everyday words, what changes and what it costs. The recommendation is what is built if you say nothing.

**For rebuild D (now):**

1. **How much of each trade's gain must a reserve keep aside for the other side?** Recommended: **5 % of the trade's
   value, or the market's maintenance if higher.** It is promised whatever the owner does. More (say 10 %) protects
   more, and the owner locks 5 KAS more for each 100 KAS trade. On a market whose maintenance is 1 %, a reserve then
   asks five times what a side in the position brings.
2. **When the other side's order asks for more margin than 5 %, should a reserve keep that larger amount aside?**
   Recommended: **not now; tell the other side at its order** that facing a reserve it is kept 5 %. Keeping more would
   need every close to carry the amount, a change to every note.
3. **May a close signed by both sides pay more than the kept-aside part?** Recommended: **no**; a larger gain closes by
   a statement (about 75 seconds and a bond). Otherwise two friendly signers could ask any amount.
4. **When a reserve cannot pay everyone, how is it shared?** Recommended: **each gets its kept-aside part, then the
   same multiple of that part as the others, never more than it asked.** A false claim of any size then gets no more
   than an honest one of the same trade size. The other way (in proportion to what is asked) lets a large lie take most.
5. **May a newcomer behind a reserve take over a side by hand-over or offer?** Recommended: **not for now**; it closes
   and enters again (about 0.05 KAS more).
6. **Should ordinary gains beyond the kept-aside part wait a few minutes before payment?** Recommended: **no.** It
   would let a reserve with a balanced book hold 61 KAS instead of 82 without being called after a 10 % move, and would
   cost every winner minutes and about 0.01 KAS.
7. **When to build the check of entry prices?** Recommended: **after members are seen answering on testnet-10 within
   10 minutes.** Until then the kept-aside part is the only promise, and the line told says that nothing checks the
   price of a reserve's trade.

**For step 4 (decided now so that its builder has them):**

8. **How long may anyone dispute a reserve's new trade, and how long do members get to answer?** Recommended: **2
   minutes and 10 minutes, the same for every market**, revised from testnet-10. Nobody can leave such a trade in its
   first 2 minutes; a disputed one waits for the answer.
9. **How far from the committee's price may a reserve's trade be before it is moved back?** Recommended: **the
   committee's spread plus 0.1 %, checked at its prices just before and just after the trade landed.** Fast honest
   takers are then never caught; an owner can pass about 4 % of its free coins to a friend each 2 minutes. With the
   spread alone it is 2 %, but a taker landing 30 seconds late in a market moving 5 % a day is caught 9 % of the time
   in place of 0.6 %.
10. **What does the side that took a far-off trade lose?** Recommended: **as much again as the trade was moved, up to
    its margin.** Honest takers caught by a small move lose little; a large gift attempt loses about what it hoped to
    gain. A trade far below the market still risks little beyond being moved back.
11. **What does someone who disputes put up, and what do they get?** Recommended: **1 KAS; back with a quarter of what
    the other side loses when right; lost when wrong; back less 0.2 KAS, paid to the side it disputed, when members do
    not answer.**
12. **When nobody answers a dispute, what happens to that trade's payment?** Recommended: **it waits a day, then is
    paid as any other, and where the reserve cannot pay everyone it shares like the others.** The kept-aside part is
    still paid, a day late. Putting it behind the others would let an owner push honest trades behind its friends'
    for 0.2 KAS each.

## 14. Not known

1. Every size of section 6: nothing was compiled. In rebuild D the call's pay is the most at risk by its arithmetic; in
   step 4 the merges, by their stack.
2. Whether any reader of a bilateral reserve's books exists beyond those of 4.5 (traced by reading `crates/`; the
   Indexer's own code, if it keeps a copy, was not found).
3. Members' answer time and how long they keep their signatures and an epoch is, which bound `P_ENTRY` and late answers.
4. Whether the answer with two citations and two reserves' notes stays below a standard transaction's mass with room:
   about 60,000 of 100,000 transient (e).
5. The share of honest takes judged off in practice, which decides question 9.
6. Whether R''s free coins are there to pay a stake when the facing side is behind R' (5.4): nothing makes them be.

---

## As built, rebuild D (7 December 2026)

Built at branch `review/2026-12-07` from `b991d98`, in the working tree; not committed, not sent to a node. Rebuild D
only: no window, no entry time, no mark, no price read at entry (step 4 is not built). The founder's defaults of
section 13 are taken. Marks as above: **(m)** measured by the tests named.

### What was built, script by script

Bytes are `contracts/artifacts/either/manifest.json`'s before (`b991d98`) and after; stacks are the deepest the tests
measured (`auditIR7_rebuildD.rs` prints them), of 244.

| Script | Rule | Bytes | Stack | 6.1's four-times column |
|---|---|---|---|---|
| `KpfResOpenBilateral` | the ledger's 36..69 written `0x20` and 32 zero bytes, not the option rows' root | 802 to 771 | 45 | within |
| `KpfResTakeLeg` | the leg's floor `up(w, max(mmr, 500))` into `F` (ledger 19..27); coins the output holds beyond the input counted in what R holds; `held - owed >= F` beside the rows' gate, a hedge too | 3,365 to 3,499 | 163 to 166 | +134 of +600 |
| `KpfResTakeLegFee` | the same, the floor with thirty days of a fee R pays | 3,517 to 3,656 | 170 | +139 of +640 |
| `KpfResApplyLeftBilateral` | each leg's floor (rounded down) off `F`, `F` nothing where the rows empty; the floor paid at once, called or not; the whole ask only where R, not called, holds it beyond its floors and claims and the move rule passes with each row counted beyond its floors (`x` at the floor's rate taken off); the rest a claim whose root holds its floor, its mark and the call count, counted whole at its writing where the level covers it (`Cr`) or its floor into `Eu`; a claim outside a call paid at most `held - F`, leaving `Cr` | 3,867 to 4,760 | 138 | +893 of +2,200 |
| `KpfResApplyLeftManyBilateral` | the same over two to six legs | 6,229 to 7,136 | 151 | +907 of +2,600 |
| `KpfResApplyLeftFeeBilateral` | the same, a fee leg's floor with its thirty days | 7,739 to 8,227 | 137 | +488 of +2,800 |
| `KpfResCallPayBilateral` | as due while rows are open: a claim counted whole (marked, or of a call count below R's) its ask, another `min(ask, (W' - Cr) e / (Eu + F))`, the product split (4.4); newly counted whole its floor leaves `Eu`, its ask joins `Cr`; never below `F`; an end by key: its floor leaves `Eu`, what it was paid joins `Cr`; the unsigned sweep only with the rows empty and at a final level (below); the call ends with its last claim, rows open or not; the counter claim's root shown | 2,181 to 3,095 | 159 | +914 of +1,800 |
| `KpfResWithdrawBilateral` | the withdrawal keeps `max(keep, F)`; `back` asks `held >= owed + F`, writes `Cr = owed`, `Eu` nothing, `N` one more | 1,926 to 2,020 | 50 | +94 of +280 |
| `KpfBiCloseBothBehind`, `KpfBiCloseBothLegsBehind` | the note asks the reserve nothing (`asked == 0`): the choice below | 776 and 790, unchanged | 49, 51 | |
| `KpfBiHandOverBehind`, `KpfOfferTakeBehind` | the newcomer-behind branch, its take's address and the arguments `toSid` (`nSid`) and `ta` gone; the side's reserve is written nothing | 3,003 to 2,705, 3,334 to 3,069 | as before or less | about -60 (more went: the constructor's address) |
| `KpfResTakeHandOver` | retired to `contracts/legacy/` | 3,368 to none | | |
| `KpfOrderMatchBehind`, `KpfOrderMatchBehindFee` | source unchanged; their artifacts change, for they hold the take's address (6.1 said they would not) | 3,178, 3,317 | 128 | |

The family is 28 scripts (79,129 to 78,736 bytes); the library of a bilateral registry 122 names (was 123), 125 outputs
with the second copies (126). Its genesis's storage mass (m, `auditT39_either::library_genesis_masses`): 436,627 at 12 KAS a
copy (439,960 before), 439,960 with a fee pool (443,293), 476,319 at 11 KAS (479,955). Every stack is below 185 of 244;
none reaches 230 (`d_sizes_and_stacks`). A match of two sides behind, both orders resting: 15,514 bytes, transient mass
62,056 of 100,000 (15,246 and 60,984 before); a hedge bringing its floor 10,106 bytes.

The model (`either.rs`): `floor_bps`, `floor_in`, `floor_out`, `floors_out`, `level_share`, `claim_root`,
`claim_parts`, `claim_with`, `take_adding`, `Reserve::{floors, eu, cr, calls, with_floors, with_level, free,
level_of}`; `apply_fees`, `own_move_calls_legs`, `share_of_claim`, `brought_back`, `withdrawn`, `closed_both`,
`newcomer_ok`, `reserve_opened`, `reserve_opened_of` changed. `F` is kept where the 171 family keeps `Claims::owed2`;
`Eu`, `Cr` and `N` in the 32 bytes where it keeps its option rows' root. `EitherNote::is_claim` reads a claim's last
eight bytes of nothing (a chain of legs ends so only by chance). The builders: `match_behind_adding`,
`close_both_behind_as`; the hand-over's and the offer's builders lost the newcomer's reserve; the payer shows a note
with no leg its root in the place of its leg (32 bytes); the call's pay shows the claim's root and the counter's. The
tool: the hand-over and the offer refuse `--reserve`/`--take`; `position close --both` refuses where its note would
ask a reserve anything; `show` of a reserve prints its floors, its free coins, its call count and, called, its level;
the watch reads the new arguments; `--end` is a switch.

### Choices where the paper did not fit

1. **A close by both pays nothing out of a reserve** (in place of 4.3's "at most the floors"; the coordinator's change
   from `docs/RESEARCH-RESERVE-EXPOSURE.md`, section 4, F1). The floor's bound let two colluders enter at the market
   and close by both in rounds, at no price and no wait: in `ir2_3`'s book 59.31, 25.41 and 11.15 KAS of R's free
   coins in three rounds (the research's table), A then about 6 of 30. Built first as the paper says (the two scripts
   1,119 and 3,256 bytes, their legs shown), then replaced: `asked == 0` where the note asks a reserve, and the two
   scripts are their size before rebuild D. A gain a reserve owes closes by a statement (about 75 s and a bond of a
   fifth of what it asks, back when applied). `d_close_by_both_asks_no_reserve` shows 10,000 KAS, the floor (10 KAS)
   and one sompi refused, at no move nothing asked taken, and A then paid 30.
2. **The sweep only at a final level** (a finding of this build). With parts paid by the level, an unsigned sweep of a
   claim whose part is below a note's least, made before another claim is counted whole, ends it at a level that
   counting the other would raise, and the rise falls to the reserve's owner when the call ends. In
   `an_early_sweep_refused`: X asks 1 KAS on a floor of 90, Y 25 on a floor of 5, 3 KAS held: Y's part 0.158 at the
   level 3/95 would be swept; once X is counted whole Y is due 2 KAS. So the unsigned sweep is allowed only where no
   row has a unit and the claim is counted whole or the last not counted whole (`Eu` its floor alone), or the reserve
   and the claim are thirty days old (anyone could have tested every claim meanwhile; without this two claims to
   reserves, which no key ends, would wait for each other for good: the limit the engine's `call_book` found); before
   that the claim waits, its key ends it (`--end`), or coins added raise the level. Cost: `KpfResCallPayBilateral` +24 bytes (with the thirty days below);
   a dust claim of a call with several claims is ended by its key, not by a stranger.
3. **The call ends with its last claim paid or ended, rows open or not.** 4.4 says "and no row has a unit (as built)";
   with parts paid as due, a call whose claims are all paid before its last row closes would then never end, and
   `back` cannot uncall it (a share was paid). So the as-built end (what was paid and written off equals what is owed)
   stands, wherever the rows are.
4. **A part below a note's least waits while a row has a unit.** The paper's "A is paid 0.08 as due while the pair is
   open" (4.4, 7.1) is due, not paid: 0.08 KAS is below a note's least. A is paid it at the end, by its key or by the
   sweep. The tests assert the due (8,000,000 sompi) and the end (30 KAS).
5. **P6 of 7.1 is refused by the rows' gate.** 19 units at 100 ask 140 KAS of R's 100 (the gate since rebuild C); the
   most one round passes is 14 units at 100 (floor 70): A 6.77, C 94.83 (`floors_tables`). A second round finds R
   called. P4 stays the worst (5.08).
6. **The thin pair beside ten sides** needs 31.33 KAS added (the gate asks 31.3269 of the pair's first leg; the paper's
   31.3), and its legs closed at no move before the ten sides are paid 10 each.
7. **Rounding.** The paper's 5.51 is 5.50984936 (a sompi more for some, by the order of the parts); its 14.28 is
   14.27619048 and C1's 135.6 is 135.62380952. The move rule's first part is rounded down as built (the paper: up), a
   sompi at the most.
8. **"A write-off raises the level"** (11.2, 7) holds against the claim standing, not absolutely: a key's end takes its
   part at the level of that moment, so the others' level is unchanged then and higher once floors held open are
   released (`d_write_off_raises_the_level`: A2 is paid 88.16 more where it would have had 46.2 with A1's claim
   standing).
9. **The told line** (section 10) is `TOLD_FLOOR` in `either_cmds.rs`, printed by `order place` and `buy`/`sell` that
   face a reserve (in the limits) and by `show` of a reserve; its close-by-both sentence reads "pays nothing out of the
   reserve: a gain it owes you closes by a statement". The loop's sentence (`--credit`) is step 3's and not printed.
10. **Not built in the tool:** the watch rebuilds a take whose output holds coins added only where nothing was added
    (a hedge with coins is then read from the folder, not rebuilt); `--credit` and the floor's close (4.8).

### The honest side's worst case, measured at the engine

| Book | As built | Rebuild D (m) |
|---|---|---|
| `ir2_3`'s (A owed 30 at 13; R 100): the colluder's 10 at 20 | A 1.6, C 100 | **A 30**, C 71.6 (`ir2_3_...`, `d_ir2_3_p1`) |
| the same, sized to fit (10 at 19) | | A 11.6, C 90 (`d_ir2_3_p1_at_19`) |
| the owner's worst (1 unit at 1,900, floor 95) | | **A 5.08** (its floor and 0.08 its key takes), C 96.52 (`ir2_3_...`, `d_ir2_3_p4`) |
| ten sides of 100 KAS, R at its gate, a 10 % move, no attack | 9.43 | 9.43 each (`d_move_rule_beyond_floors_calls_r`) |
| the same after the owner's gift through a floor (1 unit at 726) | | **5.50984936 each**, the gift 40.0015 (`d_ten_sides_worst_case`) |
| `ir2_4` (15 %) | 9.43 | 9.43 each: 5 at once and 4.43 by the level (`ir2_4_...`, `d_ir2_4_unchanged`) |
| a liar asking 900 beside 1, 5, 9 honest claims | | liar 84.3, 44.3, 9.43; honest 10, 10, 9.43 (`d_call_shares_by_floor`) |
| IR7-6's idle pair | A 11.83 (the paper's first rule) | A 30, L 73.2 once the pair closes (`d_idle_floors_do_not_pin_the_share`) |

Capital (7.3) reproduces in the model to the tenth: one-sided 97.3, 103, 110.2; set off 61, 61, 82 (`floors_tables`).

### Tests

- New: `crates/kpf-protocol/tests/auditIR7_rebuildD.rs`, 30 tests at the engine (11.2's names; the close-by-both
  pair renamed `d_close_by_both_asks_no_reserve` and `d_close_by_both_of_six_legs_asks_no_reserve`; plus
  `d_ten_sides_worst_case`); `either_model.rs` five more (`floors_tables`, `level_arithmetic_in_64_bits`,
  `floors_random_books`: 4,000 books, `an_early_sweep_refused` and `claims_to_reserves_swept_at_thirty_days`).
- Turned: `auditIR2_econ::ir2_3` (1.6 to at least 5.08: 30 on P1, 5.08 at the owner's worst) and `ir2_4` (9.43 kept, its
  floor at once). Every older test that showed "nothing paid, the whole ask a claim" now shows the floor paid at once
  and the rest a claim; shares by ask became shares by floor; each says so in its doc comment with its numbers. The
  hand-over and offer tests of a newcomer behind show it refused (model and script) and the plain form taken; the doors
  they showed closed stay closed.
- Counts: the whole default workspace suite, 1,494 tests in 149 binaries, all pass (1,459 before: 30 new in
  `auditIR7_rebuildD`, 5 more in `either_model`, now 19). Among the turned: `auditIR2_econ` 6, `either_engine` 27,
  `par_script` 7, `auditIR1_call` 6, `auditIR4_rebuildB` 10, `auditIR5_rebuildC` 7, `auditT39_either` 7,
  `auditT41_either` 9, `auditT42_either` 6, `either_cli` 11, `either_watch_cli` 9. `cargo run -p kpf-artifacts -- check`:
  the pinned artifacts match a fresh compile.

After rebuild D: **the exposure rule**, built in place of step 4's entry dispute (`docs/RESEARCH-RESERVE-EXPOSURE.md`,
"As built, the exposure rule"). A side behind a reserve enters only through its own order that stood 600 DAA in the
clear; the reserve's output stands 20 DAA before a take; the told floor line (`TOLD_FLOOR`) no longer says that nothing
checks the price of a trade the reserve takes: every such price was open to anyone for a minute.

---

## As built, the corrections of review IR8 (7 December 2026)

Built at branch `par/ir8` from `b62992f` (rebuild D, `362f527`, and review IR8,
`docs/audit/REVIEW-IR8-rebuild-D.md`); not sent to a node. Marks as above: **(m)** measured by the tests named, in
`crates/kpf-protocol/tests/auditIR8_rebuildD.rs`.

### What was built

| Script | Rule | Bytes | Stack |
|---|---|---|---|
| `KpfResCallPayBilateral` | the claim's root, and the counter claim's of a sweep by age, held to a claim's (`claimRoot`): bytes 9..16 and 24..32 nothing, as a payer writes it (IR8-1, IR8-2) | 3,095 to 3,148 | 162 (the sweep by age, its counter shown); 161 in `auditIR7_rebuildD` (159 before) |
| `KpfBackedOpen` | a dispute period of nothing refused (IR8-3) | 684 to 697 | |
| `KpfBackedOpenLeg` | a reserve whose dispute period is nothing refused (IR8-3) | 3,342 to 3,355 | 239, as before |
| `KpfBackedOpenLegOption` | the same (IR8-3) | 4,421 to 4,434 | |

The family of a switch a side is 28 scripts, 79,025 bytes (78,972 before, with the exposure rule; 78,789 and 78,736 at
`par/ir8`, without it). Three scripts of the default library
change (78 scripts, 39 bytes more), and so its manifest (`contracts/artifacts/manifest.json`, whose hash
`either_engine::built_scripts_unchanged` holds). The library genesis of a bilateral registry is as before: its storage
mass 436,627 at 12 KAS a copy, 439,960 with a fee pool, 476,319 at 11 KAS (m, `auditT39_either::library_genesis_masses`;
the outputs hold a script's hash, not the script). An entry stated by `KpfBackedOpenLeg` is 6,149 bytes (6,136).

The model and the builders follow. `EitherNote::is_claim` reads a claim's root as the call's pay does (bytes 9..16 and
24..32 nothing; before, 24..32 alone), so `share_of_claim` refuses an end note as the claim or as the counter claim.
`thin_build::position_open` refuses a dispute period of nothing, and `open_leg_state_until` and
`open_leg_option_state` a reserve of one; `position_open_as` builds an opening as given, for whoever tests what the
script refuses.

### Choices

1. **The claim's root by its bytes, not a tag** (IR8-1's correction gave both). A claim's root keeps its layout (its
   floor, its mark, its call count, eight bytes of nothing), and the call's pay asks fifteen of its bytes to be nothing:
   9..16 (the mark is one byte) and 24..32. A note a leg left has the chain of its legs at its root, a hash of one leg or
   more (a position of this form holds one to six; a net leaves one or more), so it passes once in 2^120: an owner and a
   colluder who make legs at will to find one search 2^120 chains. The review's eight bytes alone left 2^64, within reach
   of whoever owns hash power. A tag (`blake2b(i9(CLAIM_TAG) + ...)`) leaves no such chance but asks the claim's three
   numbers shown in four scripts (about 40 bytes each), the payers' roots written again and every reader of a claim
   changed; the bytes ask one script, 53 bytes, and nothing else. The payers needed nothing: a note with no leg is a
   claim there only with its side's place nothing, and an end note's is 1 or 2.
2. **The 171 family's door closed at the opening.** A reserve of this form is told by its dispute period of nothing
   (`KpfResOpenBilateral` writes it; `KpfResOpen` asks 600 DAA or more, and both are in the reserve's id). A position of
   171 bytes names a reserve by an id that holds its own periods, so with `KpfBackedOpen` refusing a period of nothing no
   such position names a reserve of this form. `KpfBackedOpenLeg` and `KpfBackedOpenLegOption` refuse such a reserve
   too, so that the leg's door does not lean on the opening alone.

### The 171 exit, traced (reading)

Before this correction a coin could leave R through `F`. The leg's way in was a statement of kind 10 on a position of a
dispute period of nothing. `KpfStmtApply` applies a statement once it stood its dispute period (`ageb >= 0` here), so
that statement stood at once, undisputed, and its first output writes whatever state it says under the registry's id.
Such a state is any object of the registry:

- a ledger note of tag 6 of the 171 leg in R's row, asking all R holds: `KpfResApplyLeft` (R not called) pays
  `min(ask, held)` to its key, with no regard to `F`, which it does not read;
- a note of this form of an honest side's leg in R's row, asking anything: `KpfResApplyLeftBilateral` pays its floor
  at once out of `F` and takes its units out of the row, so that the honest side's own note is refused after.

Without such a statement (a statement of `KpfStmtState` asks 600 DAA of the position) the 171 leg left only by
`KpfBackedCancelLeg`, a note asking nothing. Now none enters. The other scripts of the 171 family were read, not run, on
a reserve of this form: those of option rows and expiries ask a path to a tree's root at 36..69, which R's level root
is not; `KpfStmtState` asks 600 DAA; its payers, voids, IOUs, marks, calls and bids ask an object that only a position of
171 bytes naming R, or a statement on R, writes. `KpfBackedDeposit` takes it, as designed (the owner's addition,
review T39-5).

### Tests

`auditIR8_rebuildD.rs`, its three tests turned and two added, each at the engine:

- `ir8_1_end_note_refused_as_a_claim`: D's end note (a lie at 100 that stood) shown to the call's pay as a claim,
  refused by the model and at the engine (as built before: D 86.1 at once, A 5 of 30). The honest path: D's note through
  the payer (0.5 at once, a claim of 89.5); A's claim counted whole paid whole (A 30); C and D paid the same multiple of
  their floors, 58.95238095 on 10 and 2.94761905 on 0.5 (the last ended takes the rounding, a sompi); the call ends.
- `ir8_1_call_not_ended_early_the_claim_paid`: D's note sized to end the call early, refused. The honest path: C ends
  its claim by its key, the call stands, A's claim is paid whole (A 30), the call ends with its last claim.
- `ir8_2_an_end_note_refused_as_the_counter_claim`: IR4-1's book; an end note of the payee shown at place 2 refused by
  the model and at the engine; the payee's real claim swept at thirty days, written again as it was.
- `ir8_3_a_171_position_and_leg_refused_on_a_reserve_of_this_form`: `KpfBackedOpen` of a dispute period of nothing
  naming R, and `KpfBackedOpenLeg` into R with such a position shown, refused by the builders and at the engine.
- `ir8_3_a_171_reserve_still_opens_a_position_and_a_leg`: a reserve of `KpfResOpen` (600 DAA) backs a position of
  171 bytes of 600 DAA and takes its leg.

Turned beside them: `auditT1_builders::t1b_fixed_f64_...` (a position of a dispute period of nothing is no longer opened
under the id of its own terms either) and `auditT30_statements::i_a_position_of_a_dispute_period_below_600_...` (the
attacker's position of a period of nothing refused by the builder and at the engine; one of a block is opened in its
place, and the statements on it, of 0, 1 and 599 DAA refused and of 600 taken, are as before). Pins: the sizes held in
`auditT1_builders`, `auditT3_legtime`, `auditT6_claims` and `either_engine`, the entry's bytes in `auditT3_legtime`,
and the default manifest's hash in `either_engine`, follow.

Counts: the whole default workspace suite, 1,499 tests in 150 binaries, all pass (1,497 at `b62992f`: two more in
`auditIR8_rebuildD`, now 5). `cargo run -p kpf-artifacts -- check`: the pinned artifacts match a fresh compile.

Brought onto the exposure rule (`c3864d0`): `auditIR8_rebuildD`'s orders show their terms whole at their placement, as
the other files' do. The whole default workspace suite, 1,514 tests in 152 binaries, all pass (1,509 at `c3864d0`);
`cargo run -p kpf-artifacts -- check`: the pinned artifacts match a fresh compile.

## As built, the 171 family to legacy (7 December 2026)

The founder's decision of 7 December 2026: there are three kinds of position and no more. Both margins in the
position (183 bytes); one side in the position and one behind its own reserve; both behind their own reserves (these
two of 249 bytes). The 171-byte family (one side behind a reserve, side A fixed in the position and side B fixed
behind) moves to `contracts/legacy/` now, ahead of porting its features (options, token legs, bids, marks, parts) to
the 249 form. The founder: losing those features for now does not matter (no users; testnet only). Branch
`par/legacy`, from `68559d9`.

### Inventory

**Scripts of the 171 family alone (57), moved to `contracts/legacy/backed/`.** Its positions: `KpfBackedOpen`,
`KpfBackedHandOver`, `KpfBackedMerge`, `KpfBackedCloseEmpty`, `KpfBackedNet`, `KpfBackedPayOwed`. The answers of a
position's statements: `KpfBackedAnswerRow`, `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerSplit`,
`KpfBackedAnswerMark`, `KpfBackedAnswerTokenOut`, `KpfBackedAnswerOpenLeg`. Its legs: `KpfBackedOpenLeg`,
`KpfBackedOpenLegOption`, `KpfBackedCancelLeg`, `KpfBackedExpireLeg`, `KpfBackedDepositToken`, `KpfBackedPayVaultNote`.
Its reserve: `KpfResOpen`, `KpfResAnswerWithdraw`, `KpfResAnswerRow`, `KpfResAnswerRowOption`, `KpfResAnswerPrice`,
`KpfResAnswerCall`, `KpfResVoidWithdrawByNote`, `KpfResVoidWithdrawByOpenLeg`, `KpfResPutRowOption`,
`KpfResRemoveRowOption`, `KpfResWriteExpiry`, `KpfResPayIou`. Its notes: `KpfResApplyLeft`, `KpfResApplyLeftCalled`,
`KpfResApplyLeftMany`, `KpfResApplyLeftManyCalled`, `KpfResApplyLeftOption`, `KpfResApplyLeftOptionCalled`,
`KpfResApplyLeftManyOption`, `KpfResApplyLeftManyOptionCalled`, `KpfResApplyMark`, `KpfResApplyMarkCalled`,
`KpfResVoidLeft`, `KpfResVoidLeftOption`. Its calls: `KpfResCallClose`, `KpfResCallCloseOneLeg`, `KpfResCallPay`,
`KpfResCallVoidOpenLeg`. Its offers and bids: `KpfOfferPlace`, `KpfOfferTake`, `KpfOfferTakePart`, `KpfOfferCancel`,
`KpfBidPlace`, `KpfBidHit`, `KpfBidHitPart`, `KpfBidHitOffered`, `KpfBidMatch`, `KpfBidMatchPart`, `KpfBidCancel`.
Its library is the default library (`library create` with no form: the 75 of `thin_artifacts::SCRIPTS`), its registry
the anchors of tag 7 (`registry create`).

**Shared with the 183 and 249 forms, kept live (21 in `contracts/`, and the committee's four in
`contracts/committee/`).** The objects' own scripts `KpfObject`, `KpfPriceNote` and `KpfFeePool`. The price notes
`KpfPriceWrite` (the loops write the committee's note with it), `KpfPriceCite` (every answer of a price cites through
it; the 183 and 249 answers are compiled with its address) and `KpfPriceWriteExpiry`. The statement machinery
`KpfStmtApply`, `KpfStmtDisputePoint`, `KpfStmtAnswerRow` and `KpfStmtVoid`, which the 183 and 249 statements use, and
`KpfStmtState`, `KpfStmtDispute`, `KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtVoidWrongKind`, `KpfStmtAnswerPrice`,
`KpfStmtAnswerWithdraw` and `KpfStmtAnswerClose`, which no live command calls (only objects of the 171 family and of
the thin position family reach them; kept as the statement machinery, a gap in `docs/PRINCIPLES.md`, as is
`KpfPriceWriteExpiry`). `KpfLibCopy`, `KpfFeeSweep` and `KpfFeePay`, which every library has. And `KpfBackedDeposit`: of
the 171 family's name, it is the owner's addition to a reserve of the 249 form too (review T39-5; `reserve deposit`,
the loop and the Indexer read it), so it stays (`thin_artifacts::SHARED` lists the eighteen operations of these).

**Model and builder code.** Of the 171 family: `backed.rs` (the reserve-backed position), `backed_row.rs` (its row),
`holding.rs` (the fee of B.5), `ledger.rs` (option rows), `posobj.rs` (its files), the parts of `reserve.rs` that
answer a withdrawal, a call and the ledger, and ninety-six builders of `thin_build.rs` (those that name one of the 57,
or call one that does: `reserve_open`, `position_open`, `open_leg_state`, the appliers, the calls, the offers and bids,
the marks, the tokens). They stay compiled at the crate root, as the earlier families' code stays: the 249 form takes
the reserve's codec (`reserve::Reserve`, `RowHead`, `gross_rate_up`), `backed::rate_up` and `rate_down`, and
`posobj`'s reserve codec, and the shared builders (`reserve_deposit`, the price notes, the fees) live beside them. What
the live code shares: `thin.rs` (the statement, its outputs, a leg's bytes), `thin_read.rs` (`pushes`,
`spender_args`), `cross.rs`, `state.rs`, the committee's modules.

**Command line.** `reserve_cmds.rs` is the 171 family's: every command of it, and the reserve's loop
(`executor run --reserve`: keep, watch, apply, void, lapse, dismiss, notes, expire, liquidate, dispute, answer, match,
take over a reserve's folder). The live commands still take its helpers (the grid's ticks, the feed's readings, the
late coin, `candles_cmd`, `index_of`, `feed_held`, `worst_of`, `void_told`). `tcmds.rs`'s commands of the default library
(`library create`, `copy`, `check`, `status`, `registry create`, `fees sweep`, `fees pay`); `xcmds.rs`'s reading of the
default library's registry (`registry sync`, and the bilateral loop's `--sync-dir` of such a registry); `ncmds.rs`'s
`price write --statement`; `reserve_cmds::registry_read_cmd` (`registry read`).

**Tests.** Of the 171 family alone: listed under "Tests" below. Of shared machinery on a carrier of the 171 family:
kept or rewritten, listed there too.

**Documents that described the 171 family as live:** `docs/ARCHITECTURE.md` (its design), `docs/DESIGN-SWITCHES.md`
(B.5 and `--reserve` of its reserve), `docs/RUNBOOK.md`, `docs/ECONOMICS-AS-BUILT.md`,
`docs/DESIGN-STATEMENT-HARDENING.md`, `docs/DESIGN-STEP1-HARDENING.md`, `docs/DESIGN-WHOLE.md`,
`docs/THREAT_MODEL-WHOLE.md`, `docs/DESIGN-SHARD-SERVICES.md`, `docs/DESIGN-BOND-BEHIND.md`,
`docs/DESIGN-RESERVE-EITHER-SIDE.md`, and the pages of its scripts in `docs/spec/scripts/`.

### What moved, and what did not change

- **Sources.** The 57 by `git mv` to `contracts/legacy/backed/`, not a byte changed (`thin_artifacts::source_path` says
  where a source is). 68 sources stand in `contracts/`: the 19 of both margins in the position, the 28 of a switch a
  side and the 21 shared.
- **Artifacts.** The 57 compiled artifacts by `git mv` to `contracts/legacy/artifacts/backed/`, each byte for byte as it
  was, with a manifest (`kpf-artifacts/backed-1`) and `SHA256SUMS` of their own, written by `generate_backed` of
  `kpf-artifacts` as `generate_thin` compiled them (`KpfResAnswerPrice` with the pinned `KpfPriceCite`'s address,
  `KpfResWriteExpiry` with the pinned fee pool's parts). `backed_artifacts.rs` reads them; `thin_artifacts::base` and
  the kit find them as before, so a library of the 75 is built as it was. The default library's manifest
  (`contracts/artifacts/manifest.json`) lost the 57 entries and nothing else.
- **The libraries.** The library of the live forms (`library create --form bilateral`, `bilateral_lib_names`) still
  writes the 75 before the bilateral family's, the 57 among them, in their order: a library is its genesis, and one
  written without them would be another library, with another id and mass, and the libraries on testnet-10 would no
  longer pass `bilateral_lib_check`. So its bytes are those of before; no command spends the 57 copies in it. The
  default library of the 75 alone is out of `library create`'s live forms: `library create` with no `--form` is
  refused. No artifact of a shared script changed.

The digests (sha256 of each file as `kpf-artifacts` writes it), before (`68559d9`) and after:

| File | Before | After |
|---|---|---|
| `contracts/artifacts/bilateral/manifest.json` (183) | `261e59ce…3bc3857` | the same |
| `contracts/artifacts/either/manifest.json` (249) | `80ded36f…f1da` | the same |
| `contracts/artifacts/committee/manifest.json` | `ecf155f3…f6a4` | the same |
| `contracts/artifacts/bilateral/SHA256SUMS`, `either/SHA256SUMS` | `1f81b73e…`, `35a1f3a9…` | the same |
| `contracts/artifacts/manifest.json` (the default library's) | `16e2d87a…5b90` | `40f188d6…55eb` (57 entries out) |
| `contracts/artifacts/SHA256SUMS` | `9d7aeebe…e9f1` | `797124f9…4376` |
| `contracts/legacy/artifacts/backed/manifest.json` | (none) | `c13cce4d…5488` |
| `contracts/legacy/artifacts/backed/SHA256SUMS` | (none) | `4af9903c…1f53` |

The library of the live forms, pinned in `either_engine.rs` (`the_library_of_the_live_forms_is_the_one_before_the_171_family_moved`),
measured at `68559d9` and the same after: the 122 names in their order; the 94 scripts written before the 249 form's,
their code `f85c4f86…a7ea`; all 122, `d03f12db…17b8`; its genesis of one copy each at 11 KAS for one funder
`ce1ec76d…7298`, 11,663 bytes, storage mass 476,328; a registry of four anchors of it `15d017f8…08e2`. (The branch of
the exposure rule's corrections changes the 249 form's scripts: merged, the second and the genesis's lines move with
them, and the first and the 183 manifest stay. Merged with the corrections of review IR9: the 249 manifest
`dbd7d9d7…b574`, its `SHA256SUMS` `09660bd8…896f`; all 122, `c067902c…05ba`; the genesis `71293c39…8e13`, 11,663 bytes,
storage mass 476,328 as before; the registry `481e2747…d966`. With the corrections of review IR10
(docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR10"): the 249 manifest `7693b2fd…d8ea`, its
`SHA256SUMS` `e195058e…561c`; all 122, `d6e478a6…a2d1`; the genesis, two copies more, `8d427664…8a24`, 11,837 bytes,
storage mass 483,601; the registry `b34af074…aea9`.) (With `P_PRICE` the shared `KpfStmtDisputePoint`
moves the default manifest, the first 94, all 122, the genesis and the registry again, and the roll one epoch back the
committee's manifest: `docs/RESEARCH-COMMITTEE-ONCHAIN.md`, section 10.6. Marks on the live forms, step 1, move the 249
manifest, the whole library, the genesis and the registry again: docs/DESIGN-MARK-LIVE.md, "As built, step 1"; the two
merged, "As built, merged with P_PRICE" there; the live t0 fix below. Merged with the corrections of review
IR10 on top of all of them: the 249 manifest `aa9adc72…bf3e`, its `SHA256SUMS` `cc0ad4f0…c32e`; all 124,
`c36641d4…a760`; the genesis, the two copies more, `4f125ac3…f9ad`, 12,011 bytes, storage mass 490,874 at 11 KAS a
copy; the registry `b18c73d8…516d`; the tool's least copy 13 KAS, by its rule for 136 outputs.)

### The tool

Every command and flag that makes or works a position of the 171 family answers one line, in the tool's REFUSED
shape (`entrance::legacy_171`): "REFUSED: WHAT is of the 171-byte family (side A always in the position, side B always
behind a reserve), which moved to contracts/legacy/ by the founder's decision of 7 December 2026, ahead of porting its
features to the form of 249 bytes. Three kinds of position stand: …".

- Refused whole (`REFUSED_171`, 32 commands, dispatched only to refuse): `position open`, `mark`, `split`, `pay-owed`;
  `leg open`, `cancel`, `close`, `expire`, `token-in`, `token-out`, `token-sold`, `vault-pay`; `statement end-by-note`;
  `offer sweep`; `bid place`, `hit`, `match`, `cancel`; `reserve call`, `call-close`, `call-end`, `row`, `expiry`
  (a reserve of the 249 form given to the three calls has its own refusal, as before); `market risk`; `library copy`,
  `check`, `status`; `registry create`, `read`; `fees sweep`, `pay`; `price write-expiry`.
- Refused by a file or a flag: `show`, `position deposit|withdraw|close|liquidate|hand-over|merge`, `leg net`, the six
  `statement` verbs and `statement kill`, `offer place|take|cancel`, `key sign`, given a file of the family (every file
  that is no bilateral object's); `reserve open` with no `--form bilateral`; `reserve deposit|withdraw|apply-note|back`
  of a file that is no reserve or note of the 249 form; `buy`/`sell --reserve` of a reserve that is not of the 249 form;
  `book --reserve` and `--form reserve-backed`; `library create` with no `--form`; `executor run --reserve` (the
  reserve's loop) and `--position`/`--statement` of the family's file; `price write --statement`; `registry sync` of
  the default library's registry, and the bilateral loop's `--sync-dir` of one.
- `buy`/`sell --reserve FILE` has one sense: my side behind my own reserve of the 249 form (`either_cmds::route`).
- The loop and the readers: the reserve's loop is refused; the bilateral loop follows a bilateral registry alone; the
  chain readers read the live manifest (`thin_read::call_of`, `read_tx`), in which the 57 are not. The feature
  `legacy` keeps the default registry's reading and `price write --statement` for that family's tests.
- The help: its first part says the three kinds, that a side's reserve is its own (`--reserve MY-RESERVE.json`), and
  that the 171 family is legacy, listing what is refused; the family's sections are gone; `book`, `show`, `statement
  kill`, the reserve's commands of the 249 form, the markets, `registry sync`, the committee, the keys and the node
  stand. Both parts of the help are held to the dispatcher as the live kinds (`help_cli.rs`).

### Tests

- **Behind the feature `legacy`, whole files (28, `required-features`):** of `kpf-protocol` `auditT2_vault`,
  `auditT3_legtime`, `auditT5_trace`, `auditT6_claims`, `auditT7_second`, `auditT9_keys`, `auditT13_rows`,
  `auditT15_options`, `auditT17_dated_rows`, `auditT18_option_entry`, `auditT19_options_call_day`, `auditT20_offer`,
  `auditT21_book`, `auditT23_step1`, `auditT23_notes`, `auditT24_match`, `auditT25_matchpart`, `auditT27_open`, `auditT30_statements`,
  `auditT38_resfee`, `crow_model`, `fee_model`, `holding_model`, `holding_engine`, `thin_withdraw`, `thin_rows`,
  `thin_option` (358 tests); of `kpf-cli` `clearing_cli` and the files it holds (33).
- **Behind the feature, test by test (`#[cfg(feature = "legacy")]`, 136):** `auditT1_builders` 109 (the reserve, its
  notes, calls, entries, options, tokens, marks, parts, joins and hand-overs, and the pins of their sizes),
  `auditT23_rate` 8 (its two of the rate on the gross, which the 249 form takes, stay), `auditT31_step1` 13, `auditIR8_rebuildD` 1 (`ir8_3_a_171_reserve_still_opens_a_position_and_a_leg`), `switches_cli`
  3 (the reserve-backed `buy`s and the book of both forms; its world builds the family's part with the feature alone),
  `indexer_cli` 1 (the reserve-backed reader), `committee_cli` 1 (the default library with a fee pool).
- **Deleted:** none. The pins of the 57's sizes go behind the feature with their tests; the backed manifest pins
  every byte of the 57 now.
- **Rewritten onto the 183 form:** review T27's three tests of `sign_apart` (a signature made apart serves its
  transaction and its place only; an output is of a registry only where the transaction gives it that id; a coin is
  not signed as a signature a script waits for), written over the family's hand-over, opening and entry, are in
  `auditT29_bilateral.rs` over a bilateral hand-over signed first by either key and a close by both
  (`a9_*`); the old three go behind the feature with the rest of `auditT27_open` (`lib_check` and `registry_check` over
  a position of the family, Z4, L6). `thin_fees`'s three tests that took a copy of
  `KpfBackedHandOver` as the copy a sweep or `KpfLibCopy` works on take `KpfStmtApply`'s.
- **Kept on a carrier of the family, their subject shared:** `auditT1_builders`' F51 to F55 and R30 (the statement's
  committed `held`, a fabricated trace, a point answered right, the flags, a note under the library's id, two copies of
  the citation: on the default library's genesis); `auditT31_step1::r4_the_burn_output_is_spent_by_nothing`;
  `stmt_void_refund` whole (`KpfStmtVoid`'s every branch); `bilateral_step1::two_forms_apart` and
  `bilateral_paid_beside_a_payer`, `bilateral_step2::two2_registry`, `auditIR7_rebuildD::d_open_writes_zero_books`,
  `auditIR8_rebuildD::ir8_3_a_171_position_and_leg_refused_on_a_reserve_of_this_form` (a script of the family beside or
  on an object of the live forms, which the library of the live forms still holds); `auditT1_tests`' A0 and A3 (every
  script of the library holds itself to go on); `thin_probe_tests`' model hashes; `thin_position` and
  `thin_statement` (the shared statement scripts); the research models (numbers only).
- **Added:** `either_engine::the_library_of_the_live_forms_is_the_one_before_the_171_family_moved` (above);
  `help_cli::the_171_family_is_refused_in_one_line` (each of the 32 and each command given the family's file or flag
  answers the one line, and the live kinds are dispatched); the three `a9_*` of `auditT29_bilateral`. Changed:
  `either_engine::built_scripts_unchanged` pins the default manifest after and the backed manifest; `thin_model`'s
  manifest test reads both manifests and both sums; `help_cli` runs the main help as the live kinds; `bilateral4_cli`
  reads the help's new words and the book's refusal.

Counts: at `68559d9` the default workspace suite listed 1,520 tests in 150 test binaries (1,514 at review IR8's end, and
review IR9's six). After: 998 tests in 122 binaries, all pass (1,520, less 527 behind the feature: 391 in the 28
files, 136 one by one; and 5 added). `cargo run -p kpf-artifacts -- check`: the pinned artifacts match a fresh
compile. Run as `CARGO_BUILD_JOBS=2 cargo test --workspace --jobs 2`.

### The legacy suite rerun (8 December 2026)

Branch `par/legtest`, from `c58e041`. Since the move the live library changed (marks step 1, the corrections of reviews
IR10, IR13 and IR14, the exit build) and only `auditT3_legtime` had been rerun with the feature. Every test binary of
`kpf-protocol` and of `kpf-cli` was run with `--features legacy` (one at a time as
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --features legacy --test <name>`, then the crate whole): `kpf-protocol`
1,380 passed and 1 failed in 121 results; `kpf-cli` 239 passed and 103 failed in 52 (and `auditC16_cli` did not compile).
All of it was drift of the tests, not of the library; no `.sil` script, artifact, library code or default-run behaviour
changed.

- **Protocol (1).** `auditT1_builders::t1b_r59_the_sizes_of_the_scripts_that_changed`: `KpfStmtVoid` is 1,635 bytes since
  the exit's second step (1,643 before; docs/DESIGN-EXIT-ONE.md, its table of sizes). The pin moved.
- **The tool's words, in the files of the earlier families (10).** `auditC9_cli` and `auditC11_cli` to `auditC16_cli` (9
  tests) and `oracle_cli` (1). `auditC16_cli` did not compile (a `vec!` of a `&str` and a `String`, since the naming batch of
  2 December). The tests read words the tool no longer says: `market create` prints "its members sign a price where a
  statement is disputed" (not "no party states a price"); it warns of a market with no index (decision 8), so the seven
  files pass `--index 100000` as `committee_cli` does; the refusal reads "the tolerance must be at least 4 times the
  spread" (not "g must be ..."); "in the position" and "a position is priced for one time" (not "account"). In
  `oracle_cli` the naming batch had turned the file name `judge-stake` (the oracle family's own stake) into "charge
  stake", and the batch's `legacy lapse-settle` is not what the watch's hint says (`kpf lapse-settle`, left as it is).
- **A default-run file (1).** `help_cli::the_171_family_is_refused_in_one_line`: with the feature, `price write --statement`
  is kept for the family's tests (above), so the line is skipped when the feature is on; the default run is unchanged.
- **Refused by design (91), behind a new feature `legacy-cli`** (it turns on `legacy`; `crates/kpf-cli/Cargo.toml`). These
  make a library of the family at the command line, and `library create` with no `--form` is refused in one line, with the
  feature or without it: `auditT1_cli` (48) and `clearing_cli` (33) whole, `committee_cli` (6, where the list above
  says one), `indexer_cli` (1) and `switches_cli` (3) one by one. `switches_cli::a_bilateral_buy_meets_each_resting_level_at_its_price`
  failed under `legacy` only because its world built the family's part with that feature; it builds it with `legacy-cli`
  now and passes in every build. The 91 compile with `--features legacy-cli` and are run by no build: nothing in the tool
  serves them.

After: `kpf-protocol` 1,381 passed, 0 failed (121 results); `kpf-cli` 251 passed, 0 failed (50 results: the two whole
files left the feature `legacy`). 342 tests in `kpf-cli` before, 251 and 91 after. The default build compiles all test
binaries (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace --no-run`), and the default run of each file touched
passes (`auditT1_builders` 31, `help_cli` 5, `committee_cli` 7, `indexer_cli` 5, `switches_cli` 2).

## As built, the live t0 fix (8 December 2026)

Built at branch `push/clean` from `a580db2`; not sent to a node. It is the first item of review IR12 (IR12-1, high:
`docs/audit/REVIEW-IR12-exit-design.md` on branch `par/exit`, not merged), whose design (`docs/DESIGN-EXIT-ONE.md` on
the same branch, "Second writing" and 4.1) asks for it alone, ahead of the rest. `docs/PRINCIPLES.md` holds over this
page. Marks: **(m)** measured by the tests named, in `crates/kpf-protocol/tests/auditIR12_t0_future.rs`.

### The flaw

The three state scripts held a statement's time `t0` to 0 up to `LOCK_TIME_THRESHOLD` on the grid and to the stater's
side time, never to the present. A statement dated ahead lands before its time, so nobody can dispute or apply it, and
anyone voids it (`KpfStmtVoid`). The void gives the position back as the statement bound it, with the stater's side time
written at `t0` + 2,601. On the 249 form today the stater may be a stranger: anyone's close of a side behind a called
reserve writes that side's time. A stranger dated at 499,999,999,900 therefore leaves the side's time past
`LOCK_TIME_THRESHOLD` for about 0.5 KAS (IR12-1's number on its reference position), and nobody can close, hand over or
liquidate that side on that position again.

### What was built

`require(tx.daa >= t0);` right after `require(t0 % GRID == 0);`, for every kind, with one line of comment in each script:

| Script | Bytes before | Bytes after |
|---|---|---|
| `KpfBiState` (183 form) | 1,919 | 1,932 (+13) |
| `KpfBiStateBehind` (249 form, one leg) | 2,472 | 2,486 (+14) |
| `KpfBiStateLegsBehind` (249 form, several legs) | 2,169 | 2,183 (+14) |
| `KpfStmtState` (the default library's statement machinery) | 2,023 | 2,037 (+14) |

**What the line is.** The compiler writes `t0 OpDup 0 LOCK_TIME_THRESHOLD OpWithin OpVerify OpCheckLockTimeVerify`
(`compile_require_tx_daa_statement` of the vendored compiler). The script's input passes only if the transaction's lock
time is a DAA score, is `t0` or later, and the input is not of the maximum sequence. The node then takes the transaction
only in a block of a greater DAA score than its lock time (a lock time is final only below the block's score, and a
transaction whose every input is final is the one exception, which this input rules out). So `t0` is at most the lock
time, and the lock time is below the DAA at which the statement lands: a lower bound on the present, as `KpfFeePay`,
`KpfOrderCancelBehind`, `KpfResTakeLeg` and `committee/KpfEpochTable` (`attest`) use it. Not `this.ageDaa` (an input's
age) nor `OpTxInputDaaScore` (an input's landing, which is the past). Nothing bounds the lock time from above, and
nothing needs to: an honest statement never has a `t0` in the future, since no price of the future is signed.

**`KpfStmtState`.** Its statements have no side time to write, so a void gives the object back unchanged and a statement
dated ahead costs its stater only its bond. It has the same missing line, and one rule for every statement script is
simpler than two. No command of the live forms (183 and 249 bytes) states through it.

**The builders already lock every statement to `t0`.** `bilateral_state` (the 183 form), `state_behind_shown` and
`state_behind` (the 249 form, the legs form, a stranger's close, a mark, each `end_behind*`), `stmt_state` and `state_raw`
(`KpfStmtState`) all call `d.lock(st.t0)`, which keeps the greater of the locks a draft has, and give every input the
sequence 0. No tool or model change was needed, and `t35_never_ahead` passes unchanged. (m, `every_builder_locks_a_statement_to_t0`:
each builder's statement at four times, the last 499,999,999,900: the lock time is `t0`, every sequence 0.)

### Tests (m, `auditIR12_t0_future.rs`, 6)

Each case is run at the engine, with the statement built by the tool's own builder, then locked to the present (6,520
against a `t0` ahead) and signed again, which is what an attacker's transaction is, since a node takes no lock time above
the present. A statement dated ahead (6,600, 1,000,000, 499,999,999,900) is refused at the copy of the state script and
at no other input; the same statement locked to its `t0` is taken by the script (a node holds it until the DAA passes it);
one DAA short of `t0`, a lock time of nothing, and the copy's input of the maximum sequence are each refused at the copy
alone; a lock time equal to `t0`, and later, is taken.

- `a_strangers_close_of_a_called_reserves_side_dated_ahead_is_refused`: the case that exists today (IR1's called book:
  R called by B's note, C's position, the funder stating anyone's close of R's side): at the present grid time taken.
- `a_sides_own_close_a_liquidation_and_a_mark_dated_ahead_are_refused_on_the_249_form`: each side's own close, B's
  liquidation of A at 8.3, A's mark (kind 2) at 12.
- `the_183_form_refuses_a_close_a_liquidation_and_a_withdrawal_dated_ahead`.
- `the_legs_form_refuses_a_close_and_a_liquidation_dated_ahead`: two legs merged, each side's close, A's liquidation of B.
- `kpf_stmt_state_refuses_a_withdrawal_dated_ahead`.
- `every_builder_locks_a_statement_to_t0`.

Against the artifacts of `a580db2` (the four compiled scripts swapped back for the run, then restored) the first five
fail at their first refusal (the lock time one DAA short of `t0`), and the sixth, which tests only the tool, passes: the tests would
have caught the flaw.

### Pins

Re-pinned from the fresh compile (`kpf-artifacts write`; `kpf-artifacts check` says the pinned artifacts match a fresh
compile). In `either_engine.rs`: the 183 manifest `261e59ce` to `ab923f5b`, the 249 manifest `1f82e856` to `1a22aab8`,
the default manifest `11a84c86` to `c0a8f498`, the first 94 of the library `91f939ef` to `b034e972`, all 124 `85fd0bef`
to `6258dd5b`, the genesis `dc3cfbbb` to `bea8e588` (11,837 bytes and storage mass 483,601 as before: the outputs hold a
script's hash, not the script), the registry `f10313d5` to `bc5eac33`. The backed manifest (`c13cce4d`) is unchanged.
The four scripts' sizes are pinned in `either_engine::sizes_and_masses` (the 249 pair), `auditM1_mark::sizes_and_stacks`,
`bilateral_fee`, `bilateral_legs` and `bilateral_step2` (`KpfBiState` 1,919 to 1,932) and in the size tables of
`auditT1_builders.rs` and `auditT5_trace.rs` (`KpfStmtState` 2,023 to 2,037; those behind the feature `legacy` too, which
were changed and not run). The statements cost 13 and 14 bytes more in every transaction that carries the script: the cost
tables of `bilateral_step2` (a round of a statement and its void, 2,600 sompi more) and `stmt_void_refund` (2,800 more) move
by that. One test composed a statement and a void into one transaction by hand, `auditT35_void::t35_two_voids_one_transaction`: the
transaction now takes the statement's lock time, `t0`.

Default run: 1,057 passed, 0 failed (132 binaries; 1,051 and 131 before, and the six of `auditIR12_t0_future`); the pinned
artifacts match a fresh compile.

### What this does not do

- A library already written holds the old copies: a copy is fixed at its genesis, so a position of a library written
  before keeps the hole. A new library has the fix. The tool and the Indexer do not yet report a side's time more than
  2,601 DAA past the present as a lock (IR12-1, point 3).
- The other items of review IR12 (IR12-2 to IR12-9 and the exit design) are not built.
- Two scripts of the retired 171 family in `contracts/legacy/`, `KpfResStateBilateral` and
  `KpfResStateShortBilateral`, have the same missing line. They are not live and not changed.

## As built, the live library without the 171 family (8 December 2026)

Built at branch `par/libdrop` from `29a2d74`; not sent to a node. `docs/PRINCIPLES.md` holds over this page. It is
question 9 of `docs/DESIGN-PORTS-LIVE.md` (section 0, item 5; section 4), which recommends that the 171 family's
fifty-seven scripts leave the live library's genesis at the next rebuild, with the eight shared scripts that no live
object reaches once it is checked that nothing live reaches them. The founder's standing instruction is to take the
recommendation. No `.sil` source and no artifact changed: the library is a list of names, and its genesis is what moved.
Marks: **(m)** measured by the tests named; **(c)** computed.

### What left the genesis

`bilateral_build::bilateral_lib_names` wrote the default library's 75 (`thin_artifacts::SCRIPTS`, its last 75: the
eighteen of `SHARED` and the fifty-seven of `backed_artifacts::BACKED`), then the nineteen of both margins in the
position (`BILATERAL`) and the thirty of a side behind its own reserve (`EITHER`): 124 names. It writes now the ten of
`SHARED` that a live object reaches, then the nineteen and the thirty: 59 names. What left, 65 names
(`bilateral_build::lib_left_names`): the fifty-seven, and the eight of `bilateral_build::LEFT_SHARED`. The ten kept:
`KpfPriceWrite` (the loops write the committee's note with it), `KpfPriceCite` (every price answer of the live forms
cites through it, and is compiled with its address), `KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDisputePoint` and
`KpfStmtAnswerRow` (the statement machinery of the 183 and 249 statements), `KpfBackedDeposit` (`reserve deposit` of the
249 form), `KpfLibCopy` (`library copy`), and `KpfFeeSweep` and `KpfFeePay` (they collect the oracle fee left in every
copy; not built at the command line for this library, and its only way to those fees). The default library (`library
create` with no `--form`, refused), its manifest, the 171 family's artifacts under `contracts/legacy/` and the feature
`legacy` are as they were.

### The eight, checked

Each was searched for in the live sources (`contracts/*.sil`, `contracts/committee/*.sil`), in the constructors that
`kpf-artifacts` compiles into the live scripts, and in the Rust of the live builders (`bilateral_build`,
`either_build`), the loops (`bwatch`, `bwatch_either`), the Indexer (`bsync`), `library check` and `library status`,
and the bilateral registry. No live script holds the address or hash of any of them (the live families are compiled with
`KpfPriceCite`'s address alone, and the 249 match with its take's); the live `.sil` sources name them in comments only.
No live builder, loop, watch, reader or library command names any of them. All eight left; none stayed.

| Script | What it is | Where it is named, and why that is not live |
|---|---|---|
| `KpfStmtState` | The statement of an object of 138 or 171 bytes, or of a reserve of the 171 family | `legacy pos-take` (a thin position, whose scripts no library of the live forms writes) and the 171 family's builders and loop (refused). The live statements are `KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind` (`post::STATE_SCRIPTS`). A reserve of the 249 form keeps a dispute period of nothing so that it states nothing on it, in a library written before |
| `KpfStmtDispute` | A whole dispute, of kind 1 alone (`require(kind == 1)`) | The live state scripts write kinds 2 to 4 only (`KpfBiState` 2 to 4, `KpfBiStateBehind` 2, 3 or 4, `KpfBiStateLegsBehind` 3 or 4), disputed point by point through `KpfStmtDisputePoint`. The committee's dispute reader lists its address beside `KpfStmtDisputePoint`'s (`posts::DISPUTE_SCRIPTS`, `post::dispute_of`); a whole dispute asks no price, so no member posts for one. The reader is left as it is, for libraries written before. Also `legacy change-dispute`, `change-lapse` and the thin family's loop |
| `KpfStmtAnswerWithdrawTwoLegs` | The answer of kind 1 on a thin position | `legacy take-answer` |
| `KpfStmtVoidWrongKind` | The void of kind 1 stated on a position | `thin_build::void_wrong_kind` alone |
| `KpfStmtAnswerPrice` | The answer of a price point of an object of 138, 171 or 180 bytes | The 171 family's loop (refused). The live price answers are `KpfBiAnswerPrice*`; it holds `KpfPriceCite`'s address, not the other way |
| `KpfStmtAnswerWithdraw` | The answer of a withdrawal of 138 bytes | The 171 family's loop |
| `KpfStmtAnswerClose` | The answer of a leg's close of 138 bytes | The 171 family's loop |
| `KpfPriceWriteExpiry` | The price note of an option's day, written beside a fee pool | `price write-expiry` (refused) and the 171 family's loop |

They stay compiled among the shared artifacts (the default library and the feature `legacy` write them), and the
tests that show them beside a live object run on a library written before (below), where they still stand.

### The genesis, before and after

| | Before (124 names) | After (59 names) |
|---|---|---|
| Outputs (the change, one copy of each, a second `KpfPriceCite`, second copies of `RACE_COPIES`, three more of each of `FOUR_COPIES`) | 136 | 71 (m) |
| Bytes | 12,011 (m) | 6,356 (m) |
| Storage mass at the fixtures' 11 KAS a copy, of a block's 500,000 | 490,874 (m) | 254,523 (m) |
| The tool's least copy (`bilateral_lib_copy_least`: outputs by its rule x 4 x 10^12 / 450,000, rounded up to a KAS) | 13 KAS ((124 + 12): 12.09) | 7 KAS ((59 + 12): 6.31) (m) |
| Storage mass at the least copy | 415,265 at 13 KAS (m) | 399,981 at 7 KAS (m) |
| Within a block at one copy each | 11 KAS, not 10 (m) | 6 KAS, not 5 (m) |
| KAS locked by the genesis at the least copy | 135 copies x 13: 1,755 KAS | 70 x 7: 490 KAS (c) |
| KAS locked with four copies of each of the exit's three scripts (`EXIT_COPIES`; `library copy --count 3` of each, nine copies more) | 144 x 13: 1,872 KAS | 79 x 7: 553 KAS (c) |

A copy at 7 KAS weighs 5,714 grams of storage where one at 13 weighs 3,077 (c); an operation spends its copy and writes
it again with the oracle fee more, so its own storage mass hardly moves.

### Pins, old to new

Re-pinned in `either_engine.rs` (`the_library_of_the_live_forms_without_the_171_family`): the names 124 to 59; the first
94 (`08bb50a4`, the scripts before the 249 form's) to the first 29 (`cf3c5d8e`); all 124 (`5a39b195`) to all 59
(`0e58c3a6`); the genesis `f316101a` (12,011 bytes, 490,874) to `234b143e` (6,356 bytes, 254,523); the registry of four
anchors `189f5931` to `d1696894`; the least copy 13 to 7 KAS, and the genesis at it. The old values stay pinned as the
library written before (`a_library_of_the_live_forms_written_before_is_the_one_it_was_and_is_read`). The manifests do
not move: the default `a240b3ef`, the 183 `19ca2d98`, the 249 `7dcc212f`, the backed `c13cce4d`;
`cargo run -p kpf-artifacts -- check` says the pinned artifacts match a fresh compile. Counts: `bilateral_lib_names()`
59 where it was 124 (`bilateral_step1`, `bilateral_step2`, `bilateral_legs`, `bilateral_offer`, `bilateral_fee`,
`auditT39_either`), the least copy 7 KAS (`bilateral_fee`, `bilateral_offer`), a genesis within a block at 6 KAS and not
at 5 (`bilateral_fee`, `bilateral_offer`, `bilateral_legs`; it was 11 and 10), and the tool's words "59 scripts" and
"7 KAS a copy" (`bilateral_cli`, `bilateral2_cli`, `bilateral3_cli`, `bilateral4_cli`, `either_cli`, `fee_cli`), the
copies `library copy` writes at 7 KAS (`auditIR10_cli`), and the Indexer's folder of 70 copies where it held 135
(`indexer_cli`). The tool's help (`bilateral4_cli` reads it) and `library create`'s line say the 59 and nothing of the
171 family.

### Libraries written before

A library is its genesis, and those on testnet-10 hold the 65. They are read as before:

- `bilateral_lib_check` names a copy by every name a library of the live forms may hold (`bilateral_lib_known`: the 59,
  then the 65), asks every one of the 59 (less the later scripts a library written before them lacks, as before), and
  asks the 65 all or none: a library with some and not all is refused at the first missing. A library of 124 and one of
  122 (before the two of a mark) are taken, and every library of fewer that was read before is read (m).
- The readers know a copy by `bilateral_lib_known`: `bilateral_lib_scripts`, the loop's `spender_of` and `under_id`
  (what a transaction made under a library's id is its objects, not a copy), `copies_spent`, `key sign`, and the
  Indexer's addresses, listing and walk (`bsync`), so a folder kept of a library written before reads as it did.
- `--lib` says what its genesis wrote, counted as written (124 of a library written before, with a note that the 65 are
  there and no command spends them; 59 of a new one).
- What writes or lists by name takes the 59: the genesis, `library copy --copy NAME` (a script of the 65 is not
  copied), and `library status` (a library written before shows its 59; no command spends the other 65).

### Tests

- **Added (m):** `either_engine::the_library_of_the_live_forms_without_the_171_family` (the 59 in their order, the 65
  out, no copy of them in the genesis, the pins and the least copy above) and
  `either_engine::a_library_of_the_live_forms_written_before_is_the_one_it_was_and_is_read` (the 124 byte for byte as
  pinned before, read with the 65; the 122 read; three libraries with some of the 65 and not all, and the 59 with one of
  them, refused).
- **On a library written before** (`world_before`, the 124 of `bilateral_lib_names_before`), since a new library holds
  no copy of the script they show beside a live object: `either_engine::reserve_takes_no_statement` (its
  `KpfStmtState` part), `auditT39_either::t39_2_no_withdrawal_is_stated_on_this_form`,
  `auditIR12_t0_future::kpf_stmt_state_refuses_a_withdrawal_dated_ahead`, `auditIR8_rebuildD::ir8_3_*` (both),
  `bilateral_step1::bilateral_paid_beside_a_payer`, `bilateral_step2::two2_registry` and `two2_points`.
- **Over every name a library may hold** (`bilateral_lib_known`): `bilateral_step1::two_forms_apart` and
  `auditT32_legs::t32_forms_three_legs`, so the four of `LISTED` and the 65 are still held to refuse a live position.
- **Counts moved:** listed under "Pins" above; `auditT39_either::library_genesis_masses` prints the 59, the 60 and the
  124 written before, with and without a fee pool.

Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test either_engine` (and each file named). With the
feature `legacy`: `kpf-protocol` 1,391 passed, 0 failed (121 results; 1,381 at the suite's rerun above), `kpf-cli` 255
passed, 0 failed (51 results; 251); nothing under the feature needed a change beyond the files above (the library of the
live forms is the same with the feature or without it, review IR10-8). `cargo run -p kpf-artifacts -- write` changed no
file, and `cargo run -p kpf-artifacts -- check` says the pinned artifacts match a fresh compile. The whole default
workspace: 1,942 tests in 223 results, all pass (1,922 in one run; the twenty of ten `kpf-cli` files that failed in it
ran while the build directory's `kpf` binary was another branch's, and pass, 39 of 39, run again alone).

## Decisions 380 to 389 (the fixes of review A24F, 24 December 2026)

`docs/audit/REVIEW-A24F-payment-fixes.md` holds the findings, the bytes and the tests.

380. **A ticket that cuts brings its whole fee where both sides are behind** (A24F-1; `KpfBiStateBehind`,
     `KpfBiStateLegsBehind`). The review's rule, "the position's surplus only where the ticket cannot pay its fee itself",
     does not close the hole: a ticket has two levels, so one holding a fee and a note's least cuts at one with its own coins
     and, short now, at the other with the other side's. A close ends the position, so it takes nothing from a next execution
     of anyone's, and it keeps the surplus first. With one side in the position nobody else's ticket reads the surplus, and
     nothing changes. What stays: with both behind, a ticket that cuts loses a fee at each failure, so it is dead after as
     many as it holds; each costs whoever causes it a quarter of its bond.
381. **A call stands 3,600 DAA, counted from when the called reserve landed** (A24F-2; `KpfResWithdrawBilateral.back`). The
     four payers write 1 at 130, and only where the reserve was not called. `back` takes two steps: the first, by anyone,
     writes in its place when the reserve's output landed; the second, 3,600 DAA after that, is `back` as it was. Not the
     landing of the calling note, as first decided: whoever closes first applies its own note when it likes. It would let it
     lie for six minutes, unseen, for the reserve is not called yet, and then call the reserve and undo the call in one
     block: the same race. A claim of an earlier call calls again too, and its landing is older still. The first step
     cannot be put before the call, and is written once a call, so spending the reserve again puts nothing off. No lock: the
     first step asks nothing of the reserve, no signature, and the wait holds only `back`; shares, ends by a claim's key,
     closes and additions go on in it. After a `back` that leaves the reserve called (a part was paid) the time stays.
     What stays: a leg nobody closes in the wait is counted at its floor.
382. **Who reads the field at 130** (the ledger of 381): nothing or not, by the four payers, `KpfResCallPayBilateral`,
     `KpfResSettleBilateral`, `KpfResTakeLeg`, `KpfResTakeOption`, the three applies of a mark, the hand-over and the taking
     of a side behind, the owner's withdrawal, and the four state scripts that show a reserve to a stranger; written by the
     payers (1), `back` (the time, or nothing) and `KpfResCallPayBilateral` (nothing, at the last claim). Eight bytes hold any
     DAA. The model, the builders, the loops and the Indexer compare it with nothing. The time is an argument of `back`,
     so a reader of the chain needs no landing. The owner's loop writes the time once the reserve holds what its claims
     are owed, and brings it back when the wait is over; `reserve back` does the next step of the two.
383. **`key sign` signs an act it can name** (A24F-3, A24F-4): a side handed over or taken, tokens deposited, a merge, a net,
     a close by both. Each asks that the signer's key signs inside one copy of that act's script and nowhere else, futures
     too. One that spends no position is refused. A close by both asks `--price` of futures too; a side behind counts what
     the note brings its reserve.
384. **The depth of `--accept-token` is the token's, not a deposit's** (A24F-5): the loop counts what stands against its keys
     in the folder, a frozen or stated position too, each leg at its cap, and what it signed in the round.
385. **A token leg's committee is the first leg's where a side is bought** (A24F-6): `offer take`, the newcomer's
     `position hand-over`, `key sign` of a newcomer. `--force` does not take it.
386. **The buyer of a side of 249 bytes gives the committee and the market's price, and reads the reserve that answers for the
     other side** (A24F-8): refused where a side stands below its line, or that reserve is called, or holds less free than
     the side has gained. `--force` takes all but the committee. The reserve is held to the position's own registry and
     library: a seller could hand one of the same id under another.
387. **Who made a position is read of one's own too** (A24F-7): always where coins go in (`position deposit` of each form); at a
     bond (a dispute, a freeze, an execution) but where the file lies in a folder `registry sync` or the loop keeps.
388. **The hand-over says the market's price by `--mark`**, for `--price` is what the leaver is paid. It is asked of the newcomer
     that does not hold the leaver's key.
389. **A small payment is filled up to what the whole transaction needs** (A24F-9), out of the sender's coin, by half a cent
     of a KAS at a time to 0.1 KAS at the most, in the two builders that pay a floor beside a claim.

## Decisions 430 to 436 (the fixes of reviews A24H and A24G, 25 December 2026)

`docs/audit/REVIEW-A24H-colluding-sides.md`, "Fixed", holds the bytes, the ledgers and the tests.

430. **The sort's out carries no byte that nobody checked** (A24H-2; `KpfBiOut`). It holds the three push bytes of P's leg it
     passed over, and that neither ask R carries is below nothing: X's, which stands in P, and Y's piece, which stands in Q,
     for either of P and Q may be the liar's. The loop says loudly where it cannot read what became of a position of its own
     key, and what to do.
431. **What a note asks is bounded where it is counted** (A24H-1). A payer counts an ask no higher than its legs could come to:
     once their worth at their markets' limits, or eight times it where a leg carries a holding fee. It cuts the ask and does
     not refuse the note, so a leg never stays in a reserve because of what its end asked. A take holds the sum: what the
     reserve owes or is owed on claims, the greater, and eight times every row's units at their limits, rounded up to a whole
     unit, come to 4 x 10^18 sompi at the most, forty billion KAS, above every coin there will be. The two together keep
     every sum of a payer within 64 bits, whatever is asked, by however many. A bound on the sum alone was turned down: what
     a liar asked first would leave another's claim no room. Eight, because a gain by the price is once the worth at the
     limit, a fee is a 200th of it a day and is counted for 1,000 days (five times), and a net counts one leg's fee to the
     other's clock and both from there: sixteen for two legs. The bound is reached exactly and never passed. What it
     refuses: a reserve whose legs would be worth five billion KAS together at their limits takes no more.
432. **A cut's piece is no more than the notional the last row says, which is above nothing** (A24H-3), in the four scripts that
     lacked it and, so that all six say the same, in the two of options.
433. **`KpfBiStateBehind` takes a form of 122 bytes alone** (A24H-4).
434. **Two leftovers of 386 to 388.** The newcomer of a side of the 183 form (`position hand-over` without the leaver's key) gives
     `--committee` and the market's price, `--mark` or `--feed-log`; `--force` passes the price alone. `reserve deposit` reads the
     library and the registry of one's own reserve, as `position deposit` does.
435. **The root a step or a withdrawal of a token position writes ends with its own token leg** (A24G-1;
     `KpfBiStateTokenWithdraw`): the token row's second chain is computed from the chain before it, the leg shown and the units
     that stay. So no position comes to carry another's token leg, and no vault answers to two.
436. **A step leaves the two margins at a payment's least together** (A24G-2): a pot that no end could pay is not written.
     `docs/audit/REVIEW-A24G-h3-h4.md`, "Fixed".
