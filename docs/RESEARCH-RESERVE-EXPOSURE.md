# Research: a reserve's orders open to the market before they count (7 December 2026)

Status: research on paper by one protocol designer, at branch `review/2026-12-07` (`b991d98`), while the builder's
rebuild D stands uncommitted in the same working tree. Nothing compiled, run or sent to a node; no script or source
changed. `docs/PRINCIPLES.md` holds over this page, and nothing here asks for what `docs/GOAL.md` lists under "Not
goals".

Marks: **(c)** computed here with `node -e`, from the reference terms of `docs/ECONOMICS-AS-BUILT.md` and the numbers
of `docs/DESIGN-RESERVE-SOUND.md` ("the design page"); **(m)** measured, with where; **(e)** estimated. Ten DAA a
second. Byte estimates are given twice: my reading, and four times that. **Plan on the second column**: the last
rebuilds came in three to four times above their papers, and one script of rebuild D came in at twelve times
(`KpfBiCloseBothLegsBehind`: the design page said +200 bytes; the working tree's manifest shows 790 to 3,256, m,
uncommitted).

Words as the design page: side A, side B; R a reserve and B its owner (a participant); a facing side; the floor; `F`;
free coins; C a participant acting with B. New here, to keep R for the reserve:

- **`REST`**: how long a reserve's order must stand unspent, since it landed, before a match may spend it.
- **`OPEN`**: how long such an order must stay takeable after its rest ends.
- **`QUIET`**: how long R's own output must stand unspent before a take may spend it.
- **A taker**: whoever sends the match that spends a reserve's order. Anyone; a match is signed by nobody.

## 0. The answer first

**The founder's idea.** The drain of `ir2_3` needs a price far from the market that only the colluder can take: B
places an order behind R long 10 at 20 while the market is 10, C takes it at once and closes at the true price, and R's
free coins move to C with no lie. If every order of a side behind a reserve must first stand where anyone can trade it,
a bad price becomes a prize for whoever trades first. The owner then loses the coins either way, so the drain stops
paying.

**Does it work?** For its target, yes, with three conditions; it is not enough alone, and it has honest limits.

1. **It works for the off-market entry**, in both worlds (members answering or silent), with no price and no
   committee. In `ir2_3`'s book (P4: one unit at 1,900) the drain pays the owner only where C wins more than **73 %**
   of the races at the rest's end (c). One equal rival that takes the prize holds C to 50 %; two, to 33 %.
2. **Condition 1: the order is takeable by anyone.** Its terms are on chain in the clear when it is placed (today only
   their hash is), its expiry is at least `REST + OPEN` after it landed (the touch-rule lesson), and the counter margin
   it may ask is capped, so that a taker needs no more than about twice the prize.
3. **Condition 2: R is quiet before a take.** Otherwise B spends R just before the rest ends and sends C's match built
   on R's new output: every other taker's match names the old output and fails (**the jam**, section 5.3).
4. **Condition 3: a close signed by both pays nothing out of a reserve.** Found while writing this page: rebuild D's
   close by both asks up to the floor at no price. Two colluders enter at the market and close by both asking the floor,
   three times: C takes 59.31, 25.41 and 11.15 KAS, and A, owed 30 at 13, is paid about 6 (c, section 4). The rest rule
   and step 4 do not touch it. Without this fix the wait leaves A about 6 of 30 in every world.
5. **The reverse hole closes by the same rule**, where the rule reads the reserve's own order: to pay 1,000 for C's
   sell, B's buy must rest at a limit of 1,000, and that limit is then open to every seller (section 3).
6. **What it does not do.** It does not keep the coins in R: whoever wins, R's free coins leave. So an owner moved by
   spite, or one whose reserve will be called anyway (then any chance of winning pays), still leaves A its floor, 5.08
   of 30. A thin pair at the market on a large move (A 14.28 at 30 %) and a market with no other taker are untouched.
   The facing sides' own programs are the natural takers: they lose by a drain, and taking the bad price is their gain.

**Recommended.** `REST` 600 DAA (60 s), `OPEN` 600 DAA, `QUIET` 20 DAA (2 s), the same for every market; a reserve's
order asks a counter margin of at most twice the floor's rate (10 % at the reference terms); a close by both pays
nothing out of a reserve. Build it after rebuild D, **in place of step 4's entry dispute** (they work against each
other, section 8.3, and step 4 costs about twenty-five times the bytes). The cost in everyday words: a participant whose
margin is behind a reserve cannot trade at once; each of its trades waits a minute after its order lands and fills at
its own limit. A participant who wants to cross the spread at once keeps its margin in the position (principle 8).

**The worst case for A** in `ir2_3`'s book (owed 30 at 13; R holds 100; A's floor 5), with conditions 1 to 3:

| The owner wants | No other taker | Takers that only trade it at the market | Takers that take the price with their own coins (C's edge at most 2) |
|---|---|---|---|
| profit | 5.08 | 5.08 (B tries again until C wins) | **30**; 14.28 on a 30 % move through a thin pair at the market |
| spite, or R will be called anyway | 5.08 | 5.08 | 5.08; at least 30 where A's own program wins the race |

---

## 1. What this is measured against

- **As built** (`ir2_3`, m): R holds 100 KAS; A long 10 at 10 in the position; B short behind R. B's order behind R
  long 10 at 20; C takes it at once and closes at 10, the committee's price; R pays C 100; at 13 A is paid 1.6 of 30.
- **Rebuild D** (the design page, section 4; being built now): each leg keeps a floor (5 % of its entry notional, the
  maintenance where higher); a call shares by floor weight; a close by both asks at most the floor. Worst for A: 5.08
  in one transaction (P4: one unit at 1,900, floor 95).
- **Step 4** (the design page, section 5; on paper, waits for members seen answering): an entry beyond the band of two
  grid prices is moved back, where a watcher disputes within 2 minutes and members answer within 10.

**Facts checked in the scripts** (by reading):

| Fact | Where |
|---|---|
| A match is sent by anyone, and the sender picks the price `x` within both orders' limits | `KpfOrderMatchBehind.sil` 13-18, 234-240 |
| The take reads the side's own order (input `jo`, its nine numbers `of`), and the leg's price is within that order's limit; no time is read | `KpfResTakeLeg.sil` 133-160 |
| An order of tag 32 holds the hash of its terms, not the terms: a placement pushes 32 bytes | `KpfOrderPlaceBehind.sil` 108, 169 |
| An order's expiry is a DAA score; anyone refunds it once a coin of the refund landed at or after it, or 90 days idle with none | `KpfOrderCancelBehind.sil` 127-145 |
| The scripts already read an order's landing: a fee leg's time is the later of the two orders' `OpTxInputDaaScore` | `KpfOrderMatchBehindFee.sil` 360-361 |
| A transaction's DAA lower bound is available as `tx.daa` (a lock time), and an input's landing as `OpTxInputDaaScore` | `contracts/probes/Z2Daa.sil` |
| An offer names the one key that may take it (`to`) | `KpfOfferPlaceBilateral.sil` 11 |
| The close by both asks at most the leg's floor; no price, no age | working tree `KpfBiCloseBothBehind.sil` 138-150 (uncommitted) |
| The legacy pair applied the same idea with its evidence: rested `minRestDaa`, fillable for the whole rest (expiry, kill and idle limit after its end), and for an evidence life after it | `contracts/legacy/KpfPair.sil` 41-47, 95-99; `docs/audit/REVIEW-2.md` F2 |

---

## 2. The rule (brief, item 1)

**The rule.** A side behind a reserve enters a position only by a match that spends its own order of tag 32, and the
take for that side (`KpfResTakeLeg`, `KpfResTakeLegFee`) asks:

```
landed = OpTxInputDaaScore(jo)                 // when this exact order output landed
tx.daa >= landed + REST                        // it stood unspent for REST (lock time, as the legacy pair did)
tx.daa >= OpTxInputDaaScore(k) + QUIET         // R's own output stood QUIET unspent (section 5.3)
expiry == 0 || expiry >= landed + REST + OPEN  // takeable for the whole rest and OPEN after it
counterMargin <= 2 x max(maintenance, 500)     // a taker needs little money (section 6)
```

`REST`, `OPEN` and `QUIET` are numbers of the library, not of the order or the market: the pair under attack must not
set them (review IR7-4's lesson). An order output that was spent and written again is a new output with a new landing,
so "not cancelled or changed in between" needs no state of its own.

**The cases the brief names.**

| Case | What happens | Why it is right |
|---|---|---|
| Partial fill | The rest of the order is a new output, so its rest starts again from the fill's landing | A part taken by anyone gives the rest a new race; the colluder cannot take a part and then the rest at once. Cost: an honest order waits again after each part. The other way, keeping the first landing in the order, changes the order's form in every reader (place, cancel, both matches, both takes, the tool); not now |
| Re-pricing | A cancel and a new order: a new output, a new rest | The new price is open for `REST` like the old |
| Cancellation | The owner cancels at any time, before or after the rest | A cancelled order gave nothing. The owner may place a bad price and cancel it when it sees takers get ready; that costs it fees and harms nobody |
| Expiry | Refused where the expiry falls before `landed + REST + OPEN` | Tools hide or refund an expired order. Without this, B sets the expiry at the rest's end: the order is shown while nobody may take it and hidden once anyone may, and C, who knows, takes it (the touch-rule lesson: `REVIEW-2.md` F2). Tools must show an order for as long as a match can spend it |
| An order or offer that names a taker | No path lets a side behind enter by one. The 249 form's entries are the match of two orders of tag 32, which names no one, and the hand-over and the offer's take, whose newcomer behind rebuild D refuses (the offer's `to` names one key). Any future entry of a side behind (a bid hit, an offer to a key) must go through a resting order of tag 32 or hold the same test and name no one | A named taker is a colluder by construction |
| Terms in the clear | An order naming a reserve is placed with its 201 bytes of terms, which the place hashes; other orders still push the hash | Today a stranger sees only the hash. B can pick a dispute period no tool uses (any of 863,401) and every other tool passes the order over (the CLI says "orders of other terms ... are passed over", `DESIGN-RESERVE-EITHER-SIDE.md` 1408-1413). Cost: about 170 bytes a placement, 0.00025 KAS (e) |
| A market others can price | Not checked by any script I read: a leg's market id is any 32 bytes, and a new one opens a new row (`KpfResTakeLeg.sil` 171-188) | An order on a market nobody prices is open to all and to nobody: no taker can tell a bad price. Recorded as a gap; a reserve's legs only on the committee's markets is the fix, not costed here |
| A side in the position, facing a reserve | Its order needs no rest | A bad price of a side in the position is a gain of the reserve, which harms no facing side |
| Both sides behind | Each take reads its own order: both rest | |
| A leaver behind, by hand-over or offer | Unchanged: allowed only where R holds what its owner's withdrawal keeps (`KpfBiHandOverBehind.sil` 26-32) | It moves no more than a withdrawal could |

---

## 3. The reverse hole (brief, item 2)

**The path.** C rests a sell at 1,000 while the market is 100; R's side takes it. Nobody else wants a sell at 1,000, so
the exposure of C's order does nothing.

**It closes by the rule of section 2**, because the rule reads the reserve's own order, not "the older of the two". A
match's price is within both limits and the take holds it within the reserve's order's limit (`KpfResTakeLeg.sil`
153-158). To pay 1,000, B's buy must have a limit of 1,000 or more, and that buy then stands for `REST` where anyone can
see it. After the rest, any seller matches it at 1,000, since the sender of a match picks `x` within both limits. C's
resting sell is one of many; the race is the race of section 5.

**The options weighed.**

| Option | Closes the hole? | Cost |
|---|---|---|
| (a) **A reserve's side enters only through its own order that rested** (section 2) | Yes: the price R pays is bounded by its own limit, which was open | A reserve's side never crosses at once. Each trade waits `REST`, then fills at its own limit, since the other side's sender picks the price best for it |
| (b) A reserve may take only an order not worse than its own resting order of the same market | Only if that resting order rested; then it is (a) with a second input | The reserve's other order shown in the transaction, about 300 to 1,200 bytes (e), and a reserve with no resting order in that market can take nothing |
| (c) A price check at the take | Yes where members answer | The committee at every take: ruled out by the founder's constraint (a price reaches the chain only when a dispute asks) |

**Chosen: (a).** Usability, plainly:

- A reserve's buy at once becomes "rest a minute at my limit". `buy`/`sell --reserve MINE --dir BOOK` waits `REST`
  and tells the participant so; the resting order it aimed at may be gone by then.
- The owner's hedges wait too; a hedge that must be at once is a position with its margin in it.
- In a moving market the owner's new prices go live a minute late. At 5 % a day the price moves 13 bp in 60 s at one
  standard deviation (c): the owner quotes wider or is traded at stale prices after the rest. During the rest nobody
  can trade the order, so the owner can cancel it free of any race.

---

## 4. A third hole, found here: the floor a round

**The path.** Rebuild D's close by both asks a reserve up to the floor of the legs it ends, at no price and at any age
(working tree `KpfBiCloseBothBehind.sil` 138-150; the design page 4.3). B and C enter at the market, nothing off, and at
once close by both asking C's floor. The payer pays the floor at once (the design page 4.2). Nothing judges it: there
is no statement to dispute and no price to compare.

**Numbers** (c; `ir2_3`'s book; each round's leg as large as the gate and the floor test allow, R long against C in
A's market; 0.8 KAS of each position comes into R at its note):

| Round | Units at 10 | What binds | C paid | R holds after | Free coins after |
|---|---|---|---|---|---|
| 1 | 118.62 | the gate | 59.31 | 41.49 | 36.49 |
| 2 | 50.82 | the gate | 25.41 | 16.88 | 11.88 |
| 3 | 22.30 | the gate | 11.15 | 6.53 | 1.53 |
| 4 | 3.05 | the floor test | 1.53 | 5.80 | 0.80 |

At 13, A is paid its floor and about what is left: **about 6 of 30**, the band-round figure of the design page (5.8),
reached in four rounds.

**Pace.** In rebuild D: a match and a close by both, seconds a round. With step 4: a round each 2-minute window, about 6
minutes for three rounds, not the design page's "half in about 34 minutes" (its section 2 table and 5.7 list three
ways with no off-market price; this is a fourth, and review IR7-8 did not find it either). With the rest rule: a round
each minute, 3 to 4 minutes.

**What it changes.** Rebuild D alone: little, since P4 already gives 5.08 in one transaction. With the rest rule or with
step 4: it becomes the drain, since it needs no bad price.

**Fixes.**

- **(F1) A close by both pays nothing out of a reserve** (`asked == 0` where its note asks a reserve). A gain from a
  reserve closes by a statement, whose price anyone may dispute. A close by both still serves where the reserve's side
  wins or nothing moves: the two signatures send the side in the position's coins where they agree. Bytes fall: the
  floor's code leaves both scripts (working tree 1,119 and 3,256 bytes; before rebuild D 776 and 790, m). Cost to an
  honest winner: about 75 s and a bond of a fifth of what it asks, back when applied (E2), in place of a close at once.
- (F2) Later, a close by both at a price the reserve's side showed: it spends an order of that side at that price,
  rested `REST`, for the leg's units. Any stranger could have traded that order first. This takes the founder's idea
  to exits, at about +600 to +2,400 bytes a close script (e). Not now.

**Recommended: F1, now, in rebuild D**, whatever is decided about the rest. Under silence the statement that replaces
it is held by any watcher's dispute; under an answering committee a lie in it loses its bond.

---

## 5. The race when the rest ends (brief, item 3)

### 5.1 What every watcher sees and can do

During the rest the order is on chain and its terms are in the clear. A watcher that judges it off the market can:

- **take it**: place its own crossing order at the reserve's limit (no one can match that order at a worse price for
  it), and at the rest's end send the match at the reserve's limit. It needs the counter margin the order asks at that
  price, and later its close's bond.
- **trade it at the market** ("spoil" it): place a crossing order at its own feed's price and, at the rest's end, send
  the match at that price. R enters at the market and nobody gets the prize. It needs the counter margin at the market
  price only: 0.50 KAS for P4's one unit, 5 KAS for P1's ten (c).

B sees both kinds of orders placed and may cancel: then nothing is given, which is the aim.

### 5.2 How Kaspa picks the winner

Every match that spends the order also spends R: one of them lands. By reading `docs/RESEARCH-KASPA-PLATFORM.md` 1.5
and 5.1 (e, not measured):

- **Latency first.** With a lock time of the rest's end, every taker's match becomes valid at the same DAA score and is
  sent at once. A node keeps the first of two double spends it sees; miners build from their own pools. At ten blocks a
  second, the match that reaches most miners first is in most of the next blocks.
- **Then the DAG's order.** Two matches in parallel blocks: the order of those blocks in the DAG decides, which no
  taker controls.
- **Fees.** A replacement with a higher fee per gram replaces a first-seen double spend and is relayed by peers. There
  is about a tenth of a second to do it. Where takers bid, the prize moves toward fees. Either way B loses it.

### 5.3 The colluder's edges, and what removes each

| Edge | Size (e) | What removes it |
|---|---|---|
| C knows the order before it lands | none once the rest exceeds a watcher's reaction (a loop disputed a lie in 4.9 s, LIVE-36) | `REST` of 600 DAA |
| Terms or a market no tool reads | total: nobody else can match | the terms in the clear at placement; a market others can price (gap) |
| An expiry at the rest's end | total: the order is hidden when it becomes takeable | `expiry >= landed + REST + OPEN` |
| A high counter margin, or the whole order at once | keeps out takers with less money; C is lent B's | the counter margin capped (section 6); taking in parts (optional, section 6) |
| **The jam**: B spends R (its own addition, or applying a note of R) so that the spend lands just before the rest ends, and C's match, built on R's new output, waits in the miners' orphan pool | one block or more, which decides a race of tenths of a second | **`QUIET`**: a take spends R only where R's output stood 20 DAA unspent. After a jam everyone waits 2 s and builds on the same output; a jam renewed every 2 s stops C too |
| C mines | its share of blocks, `h`: at `h` 0.2 and one rival, C wins 60 % | none; small for small `h` |
| Better connections | e about 1 to 2 | none: anyone can do the same |
| C sends first because it planned it | none after the rest: the lock time starts everyone together | |

The cost of `QUIET`: a reserve takes at most one leg every 2 s (its single output already allows at most one spend a
block). B can stall its own reserve by spending it every 2 s, which also stops C.

### 5.4 Does the drain still pay the owner?

Let `s` be C's chance to win the race, `G` what the winner is paid, and `W0` what the owner keeps if it does nothing
and pays what it owes. With `k` rival takers each as good as C, and C `e` times as good as one of them, `s = e / (e +
k)`. The owner's coalition gains `s G` against `W0`. So **the drain pays only where `s > s* = W0 / G`**.

C's share `s` (c):

| C's edge `e` \ rivals `k` | 0 | 1 | 2 | 4 | 9 |
|---|---|---|---|---|---|
| 1 | 1.00 | 0.50 | 0.33 | 0.20 | 0.10 |
| 2 | 1.00 | 0.67 | 0.50 | 0.33 | 0.18 |
| 4 | 1.00 | 0.80 | 0.67 | 0.50 | 0.31 |
| 10 | 1.00 | 0.91 | 0.83 | 0.71 | 0.53 |

The threshold `s*` (c):

| Book | `G` | `W0` | `s*` | So |
|---|---|---|---|---|
| `ir2_3`, P4 (one unit at 1,900), the market then at 13 | 96.52 | 70.8 (R pays A 30) | **0.73** | pays only where C's edge beats one rival by more than about 2.8 to 1: with one equal rival C expects 48.3, less than 70.8 |
| `ir2_3`, P1 (10 at 20) | 71.6 | 70.8 | 0.99 | never pays under the rule (and under rebuild D, P1 already pays A 30) |
| Ten facing sides, R at its gate, a 10 % move | 36.3 (its free coins) | 0 (R is called; every coin goes to the ten) | **0** | **pays at any `s`**: the end-game (5.5) |

**Takers that only spoil do not deter.** A spoiled try costs B fees and leaves R an at-market leg; B tries again. With
spoilers alone C wins in the end. What deters is a rival that takes the prize: then a lost race costs B `G`. With
spoilers and takers, C's chance to win in the end is `s / (s + p)`, `p` the takers' chance a race; spoilers only slow
it. With a fee war, the winner pays up to `G` in fees, and the drain pays at no `s`.

### 5.5 What remains: spite and the end-game

- **Spite.** An owner who wants A to lose, not C to gain, sends its free coins to anyone. A is left its floor: 5.08.
- **The end-game.** Where R will be called anyway (the ten sides above), the owner keeps nothing whether it drains or
  not, so any chance of winning pays. The rule cuts C's expected take from 36.3 to `s` times it: 18.15 against one
  equal rival, 7.26 against four, 3.30 against ten (c). Where the rivals are the facing sides' own programs, they take
  the rest: on average each of the ten is then paid 7.62, 8.70 and 9.10 of the 9.43 it would get with no attack (c).
  R pays out the same 94.3 in all; the rule decides who gets its free coins.

---

## 6. Thin markets (brief, item 4)

**With no other taker the rule gives nothing.** On testnet-10 and early mainnet, C takes after the rest; A gets 5.08,
as in rebuild D. The rule needs, at the rest's end, at least one rival that:

1. reads R's orders as they land, judges them against a price, and places its crossing order within the rest;
2. holds the money to take the prize (deterrence), not only to spoil it (delay);
3. is up. A loop that is down for the minute is no rival. B cannot see when a loop is down except by trying, and a
   try that a loop takes costs B the prize.

**The facing sides' own programs are the natural rivals.** Each facing side's loop already follows the reserve it
faces (rebuild D's tool, the design page 4.8). It loses when R is drained, and taking B's bad price is its gain, so its
interest and the facing sides' are the same. Proposed tool work (no bytes): the loop also reads every order naming R;
where its price is beyond the feed by more than the spread and its own costs, it places a crossing order at R's limit
sized to a budget its participant sets, and a spoiling order at the feed for the rest; at the rest's end it sends the
taking match first. A reserve facing many sides is watched by many.

**Money a rival needs** (c, at a counter margin of 5 %; the bond of a close is a fifth of what its note asks, counted
up to what R holds, as E2):

| Order | To take the prize | Prize | To spoil it |
|---|---|---|---|
| P4: one unit at 1,900 | 95 counter margin + 20 bond = **115 KAS** | 96.52 | 0.50 KAS |
| P1: ten units at 20 | 10 + 20 = **30 KAS** | 71.6 | 5 KAS |

So a rival must hold about as many coins as the prize, which is at most R's free coins. **Exposure protects a reserve
where the takers who watch it hold, between them, about as much as it holds free.** That is why the counter margin a
reserve's order asks is capped: at 100 % P4's take would need 1,920 KAS. At the recommended cap, twice the floor's rate,
the money a taker needs is at most about twice the prize. An honest owner that wants more margin from the other side
keeps a larger floor of its own instead.

**Taking in parts (optional).** B can keep out takers with less money by an order that must be taken whole: its min
fill all of it, or margin for one position's least only (a part must leave the next position's least,
`KpfOrderMatchBehind.sil` 357). A rule that a reserve's order be takeable in parts (min fill at most a tenth of what is
left, margin for two positions at least) would let small rivals take part. Recommended: not now; the cap does most of
it; measure on testnet-10 whether whole-only orders are used to keep rivals out.

**What `REST` must cover.** A loop's reaction (about 5 s), a placement landing (1 to 2 s), and short outages (tens of
seconds). 600 DAA covers these with room, and it is the dispute period every watcher must already meet: a loop that can
dispute a statement in time can answer an order in time.

---

## 7. The leak below the takers' threshold (brief, item 5)

A price only a little off the market is not worth a taker's costs, so C takes it. Each such round gives at most the
takers' threshold `t`.

**A taker's costs** (e, from the measured neighbours): its order placed about 0.01 KAS; the match of a side behind
about 0.023 and two copies' 0.004; the close's statement about 0.01; its note applied about 0.0125. **About 0.06 KAS.**
The colluding pair pays the same and B's order too: about 0.07 a round. (The side behind's least of 1 KAS a position
comes back: 0.8 into R at the note, 0.2 to whoever applies it, which C can be.)

| Takers' threshold `t` | Leak a round, of 85.8 KAS free | The pair nets a round | Rounds to give half |
|---|---|---|---|
| 0.06 KAS (loops that take any prize above their costs) | 0.07 % | **-0.01** | 715 |
| 0.5 KAS | 0.58 % | 0.43 | 86 |
| 2 KAS | 2.33 % | 1.93 | 22 |

**Against the band leaks** (c, a round): IR6's band at the spread (12 bp) 2.4 % of free coins, 2.06 KAS; step 4's band
(20 bp) 4 %, 3.43 KAS; IR6's band at `g` (50 bp) 10 %, 8.58 KAS. Those leaks grow with the free coins; this one does
not, and where loops take any prize above their costs, the pair pays as much in fees as it moves.

**Pace.** Rounds need not wait for one another: each leg's floor binds free coins until it closes, and `QUIET` allows
one take every 2 s. At a gift of 10 bp and `t` 0.5, a leg is 500 KAS of notional with a floor of 25, so three at once
on 85.8 free; at 100 bp, 34 at once. So where takers ignore half a KAS, half the free coins can go in minutes to an
hour. The leak is set by the takers, not by the rule.

---

## 8. With the floor and the entry dispute (brief, item 6)

### 8.1 Which protection covers which case

| Case | The floor (rebuild D) | F1 | The rest rule | Step 4 (members answer within 10 min) |
|---|---|---|---|---|
| Off-market entry for profit (P1, P4, P6) | floor only | | **stops paying** where a rival takes | moved back |
| Off-market entry from spite or in the end-game | floor only | | coins to the fastest | moved back |
| The floor a round (close by both) | | **closed** | | |
| A band a round | | | cut to the takers' threshold | 4 % a round |
| A holding fee at the cap that R pays | | | a fee order rests too: open to anyone who can hedge | |
| A thin pair at the market, a large move | | | | |
| A lie in a statement | | | | loses its bond; under silence held where disputed |
| A market nobody prices | | | (gap) | (silent there) |
| Gains that accrue after a gift | | | | |

The floor and the side's own margin are the one promise in every world. The rest rule works with members silent;
step 4 needs them.

### 8.2 The worst case for A in `ir2_3`'s book

Owed 30 at 13; R holds 100. With `QUIET` and the takeable conditions; C's edge at most 2. "A watcher" is a rival that
takes, for the rest rule, and a disputer within 2 minutes, for step 4.

| World | No watcher | A watcher |
|---|---|---|
| Rebuild D alone (today's build) | 5.08 (P4 at once); about 6 by the floor a round | the same: nothing waits, nothing is open |
| Rebuild D, F1 and the rest rule, owner for profit | 5.08 | **30**; 14.28 on a 30 % move by a thin pair |
| Rebuild D, F1 and the rest rule, owner from spite | 5.08 | 5.08; 30 or more where A's own loop wins |
| Rebuild D and the rest rule without F1 | about 6 (four rounds, about 4 minutes) | about 6 |
| Step 4 with F1, members answer | 5.08 | 30 on the entry paths, whatever the owner wants; 5.8 by band rounds after hours; 14.28 by a thin pair |
| Step 4 without F1, members answer | about 6 | about 6 by the floor a round, in about 6 minutes |
| Step 4, members silent | 5.08 | 5.08 |

Under silence one more condition holds the 30: A's loop must keep disputing C's lies at its exit (a lie lapses with both
bonds back, and C may try again every 2,601 DAA), at about twice the liar's fees (`ECONOMICS-AS-BUILT.md` D, item 14).
That is not the rest rule's to fix.

### 8.3 The rest rule and step 4 work against each other

Step 4 judges an entry beyond the band "off", moves it back, and takes from the side that took it as much again, up to
its margin (the design page 5.4). Those are exactly the takers the rest rule needs. With both built, a rival that takes
B's bad price loses whenever members answer, and cannot know beforehand whether they will. So rivals stay away, and
the rule's deterrence is gone. Choose one for entries:

| | The rest rule | Step 4 |
|---|---|---|
| Needs members answering | no | yes, within 10 minutes, and a watcher within 2 |
| The prize goes to | the fastest taker | back to R |
| Stops a drain for profit | where a rival takes (section 5.4) | where answered |
| Stops a drain from spite | no | where answered |
| Honest cost | each trade of a side behind waits a minute and fills at its own limit | no exit in the first 2 minutes; a take 30 s late at 10 % a day judged off 9 % of the time |
| Bytes, four times (section 9) | about +1,100, and F1 saves about 2,800 | about +29,000; every 249 script grows; the merges to about 200 to 235 of 244 stack |

**Recommended: the rest rule, in place of step 4's entry dispute.** Step 4 stays on paper, to weigh again if members
are seen answering and spite proves a problem.

---

## 9. Scripts, bytes and tests (brief, item 7)

### 9.1 Scripts

Bytes as measured in the working tree (m, uncommitted; may change as the builder goes on), growth (e) at my reading and
at four times. Stacks of 244.

| Script | Bytes now | What changes | + my reading | + four times | Stack, mine / four times |
|---|---|---|---|---|---|
| `KpfResTakeLeg` | 3,499 | the rest (`tx.daa` against `OpTxInputDaaScore(jo)`), `QUIET` (`OpTxInputDaaScore(k)`), the expiry, the counter margin cap | +120 | +480 | +3 / +10: about 164 / 183 (the design page's 161 / 173 with the floor) |
| `KpfResTakeLegFee` | 3,656 | the same | +120 | +480 | about 172 / 194 |
| `KpfOrderPlaceBehind` | 916 | where the order names a reserve, the terms whole (201 bytes), hashed | +40 | +160 | small |
| `KpfBiCloseBothBehind` (F1) | 1,119 | `asked` nothing where its note asks a reserve; the floor's code goes | about -330 | about -300 | less |
| `KpfBiCloseBothLegsBehind` (F1) | 3,256 | the same | about -2,450 | about -2,400 | less |
| `KpfOrderMatchBehind`, `...Fee` | 3,178; 3,317 | no code: their artifacts change because the take's address does | 0 | 0 | |

**The library**: about +280 and -2,780 at my reading; about +1,120 and -2,700 at four times. Smaller in both.

**Transactions**: a reserve's order placed, about +170 bytes (about 0.00025 KAS, e). A match, nothing more where the
rest is proven by the lock time (one more input of about 120 bytes if proven by a coin's landing, as the 249 form's
other time tests are). Nothing else.

**Not changed**: the payers, the call, the withdrawal, statements, answers, merges, nets. The 171 family's orders are
not changed: it retires (`PRINCIPLES.md`, gaps).

**The tool** (no bytes): `order place` of a reserve's order pushes the terms; `buy`/`sell --reserve --dir` rests and
waits `REST`, then matches if the price still crosses, and says so; the facing loop reads R's orders, takes or spoils
(section 6); `show` prints, for each order of a reserve, when it becomes takeable; tools show an order as long as a
match can spend it; the told line (section 10).

### 9.2 Tests

Engine tests in a new `crates/kpf-protocol/tests/exposure_engine.rs`; each asserts the verdict, the outputs and the
model's equal result, and prints the deepest stack.

1. `x_rest_refused_before_taken_at`: B's order matched at `landed + REST - 1` refused; at `landed + REST` taken.
2. `x_reverse_hole`: C's sell at 1,000 resting a day; B's fresh buy at 1,000 matched at once: refused. After the rest a
   stranger's fresh sell matches B's buy at 1,000: taken. C's match then refused (the order is spent).
3. `x_partial_fill_starts_the_rest_again`: a part taken; the rest refused before `REST` from the fill's landing, taken
   at it.
4. `x_expiry_inside_rest_and_open_refused`: an expiry at `landed + REST + OPEN - 1` refused; at `+ OPEN` taken; none
   taken.
5. `x_quiet_reserve`: B adds to R at T; a take at `T + QUIET - 1` refused, at `T + QUIET` taken; C's match chained on
   B's addition refused.
6. `x_counter_margin_cap`: a reserve's order asking one basis point above the cap refused at the take; at the cap
   taken.
7. `x_terms_in_the_clear`: an order naming a reserve placed with the terms' hash only refused; with the 201 bytes
   taken; an order of a side in the position still placed with the hash.
8. `x_close_by_both_asks_no_reserve` (F1): a close by both whose note asks R one sompi refused; nothing taken; A's gain
   then closed by a statement and paid.
9. `x_floor_rounds_refused` (F1): section 4's three rounds (59.31, 25.41, 11.15) refused; A paid 30 at 13.
10. `x_ir2_3_p4_taken_by_a_stranger`: after the rest a stranger takes P4: the stranger 96.52, C nothing, A 5.08 (the
    coins still leave R: printed as the honest limit).
11. `x_ir2_3_p4_taken_by_a_facing_side`: A's second order takes it: A paid 96.52 on it and 5.08 on its first position.
12. `x_ir2_3_p4_spoiled`: A matches B's order at 10 with its own sell: R keeps its free coins; A paid 30 at 13.
13. `x_fee_order_rests`: a fee order at the cap matched before the rest refused (`KpfResTakeLegFee`).
14. `x_newcomer_behind_refused`: rebuild D's refusal of the hand-over and the offer to a newcomer behind, run again.
15. `x_sizes_and_stacks`: every changed script's bytes and deepest stack; each below 230; each against 9.1's four-times
    column, any above it reported with its cause.

Model tests in `either_model.rs`: `x_floor_rounds` (section 4's table to the sompi), `x_race_threshold` (section 5.4's
`s*`: 0.734 and 0.989).

Tool tests: the facing loop places its crossing order within 10 s of a bad order landing and sends its match at the
rest's end; `buy --reserve --dir` waits and says so.

**On testnet-10**: seconds from a reserve's order landing to a facing loop's crossing order; at the rest's end two
loops on two machines racing, over 100 tries, each one's share of wins; the same with a jam on a test library without
`QUIET`, to size the edge it removes; how often whole-only orders appear.

---

## 10. The rest recommended (brief, item 8)

**`REST` = 600 DAA (60 seconds). `OPEN` = 600 DAA. `QUIET` = 20 DAA (2 seconds).** The same for every market, numbers
of the library.

| `REST` | Stale price at one standard deviation, 3 / 5 / 10 % a day (c) | A watcher's reaction covered | Note |
|---|---|---|---|
| 300 DAA (30 s) | 5.6 / 9.3 / 18.6 bp | yes, short outages no | |
| **600 DAA (60 s)** | **7.9 / 13.2 / 26.4 bp** | yes, and outages under a minute | the dispute period watchers already meet; the founder's 30 to 60 s for a challenge window |
| 1,200 DAA (2 min) | 11.2 / 18.6 / 37.3 bp | yes | step 4's window |
| 3,000 DAA (5 min) | 17.7 / 29.5 / 58.9 bp | yes | quotes far too stale |

**The trade-off in everyday words.** A reserve lets one pile of coins back many trades. In exchange, every price it
offers must be seen by everyone for a minute before anyone can trade it. A fair price is traded as usual after the
minute. A bad price becomes a prize for whoever is fastest, so handing coins to a friend through a bad price stops
paying. Someone who needs to trade at once keeps their margin in the position instead.

**The line told** (the design page, section 10), changed:

- At `order place`, `buy` and `sell` with a reserve: "Your order can be traded one minute after it lands, and then by
  anyone, at its own limit. A price far from the market is a gift to whoever trades first."
- To a facing side, in place of "nothing checks the price of a trade the reserve takes": "every price the reserve
  trades at was open to anyone for a minute before it counted. That sends a bad price to whoever trades first, not to
  the owner's friend; but the coins still leave the reserve, and its owner can still give them away out of spite. A
  close both sides sign pays nothing out of a reserve."

---

## 11. What is left, said plainly

- **The floor is still the one promise.** The rule removes a motive, not a means. Spite, and an owner whose reserve
  will be called anyway, still leave A its floor: 5.08 of 30.
- **No rival, no protection.** On a thin market C takes after the minute. Deterrence needs rivals who hold about what
  R holds free. Spoilers only slow the owner down.
- **The race is decided by connections and the DAG's order**, not by the rule. A colluding miner wins its share of
  blocks. Not measured.
- **The leak below the threshold** is as small as the takers make it: about 0.06 KAS a round where loops take any
  prize above their costs, half a KAS where they ignore less.
- **A thin pair at the market on a large move** (A 14.28 at 30 %), **gains that accrue after a gift**, and **a market
  nobody prices** are untouched.
- **Under silence, exits** still rest on disputes: a lie at C's exit is held only while A's loop disputes it, at about
  twice the liar's fees.
- **Honest costs**: a reserve's side never crosses at once; each trade waits a minute and fills at its own limit; a part
  filled waits again; the owner's prices go live a minute late (about 13 bp at 5 % a day); a reserve takes at most one
  leg every 2 seconds; every winning close facing a reserve is a statement (about 75 s and a bond), not a close by both.
- **Principles.** Three parties; a reserve is where a side keeps its margin; no new switch (the rest is a rule of the
  reserve switch, the same for every reserve); nobody paid for a role (a taker is paid by the price it was offered,
  and anyone may take); no fund shared by everyone; no word of the table used.

## 12. Questions for the founder

Each says what changes and what it costs. The recommendation is what is built if you say nothing.

1. **Should a reserve's orders wait before anyone can trade them, and how long?** Recommended: **yes, one minute, the
   same for every market.** A bad price is then a prize for the fastest trader, not for the owner's friend. Cost: a
   participant trading through a reserve cannot trade at once and fills at its own limit; its prices go live a minute
   late; a reserve takes at most one trade every 2 seconds.
2. **May a close that both sides sign pay out of a reserve?** Recommended: **no.** Otherwise two friends enter at the
   market and sign a close that pays the kept-aside part, three times in a row, and the wait protects nothing. Cost: a
   winner facing a reserve closes by a statement, about 75 seconds and a bond it gets back.
3. **Should the wait replace the committee's check of entry prices (step 4)?** Recommended: **yes, for now.** The wait
   works when members are silent and costs about a twenty-fifth of the bytes; the two together would scare off the very
   traders the wait relies on. Cost: an owner moved by spite can still give its free coins away; step 4 would have
   moved them back where members answer.
4. **How much margin may a reserve's order ask of the other side?** Recommended: **at most twice the kept-aside part
   (10 % here).** Then a stranger needs little money to take a bad price. Cost: an owner who wants more protection
   keeps more coins in its reserve instead.
5. **Should the facing sides' programs take a bad order of the reserve they face, with their own money?** Recommended:
   **yes, on by default, within a budget the participant sets**; with no budget left, they trade it at the market
   price instead, which only slows the owner down. Cost: coins set aside and a few fees when a bad price appears.
6. **After part of a reserve's order is traded, should the rest wait again?** Recommended: **yes, for now.** It is
   simple and gives everyone another race. Cost: an honest order filled in parts waits a minute between parts.

## 13. Not known

1. How takes race at the rest's end on testnet-10 and mainnet: connections, parallel blocks, replacements. Nothing
   measured.
2. How many rivals with coins will watch a reserve early on, and their threshold.
3. Whether a child transaction can land in the same block as its parent (the jam's edge without `QUIET`).
4. Every size of section 9: nothing compiled.
5. Whether any script or tool reads an order's terms in a way the change of the place breaks, beyond those named.
6. Whether a list of markets a reserve may take legs in can be checked at a take at a cost worth paying.

## The founder's word (7 December 2026)

"板をみる人がいないなら、そもそも箱になるだろうし、流動性がないなら取引しないし、アービトラージボットが黙っちゃいないでしょう。"
A market nobody watches has no trades to protect; where there is trading, takers that live on off-market prices are
there. The thin-market case is therefore not a reason to hold the rule back. The exposure rule is the reserve's main
protection of its surplus, the floor its backstop; it is built after rebuild D, in place of the entry dispute. The
tool's own loop takes an off-market order of a reserve it faces, so every participant that runs the tool is such a
taker from the first day.

---

## As built, the exposure rule (7 December 2026)

Corrected by review IR9 (below, "As built, the corrections of review IR9"): a reserve's order asks the maintenance of
counter margin and no more, not twice the floor's rate; it is firm, cancelled no sooner than 1,200 DAA after it lands;
and the loop's take is sized, timed, judged and closed as said there.

Built at branch `review/2026-12-07` from `362f527` (rebuild D), in the working tree; not committed, not sent to a node.
The founder's defaults of section 12 are taken: a rest of one minute for every market, a close by both that pays
nothing out of a reserve (built in rebuild D), the rule in place of step 4's entry dispute (step 4 is not built), a
counter margin of at most twice the floor's rate, the loop of a facing side on by default within a budget, and a part
that waits again. Marks as above; **(m)** measured by the tests named.

### What was built, script by script

Bytes are `contracts/artifacts/either/manifest.json`'s before (`362f527`) and after; stacks the deepest the tests
measured (`exposure.rs` prints them), of 244.

| Script | Rule | Bytes | Stack | 9.1's four-times column |
|---|---|---|---|---|
| `KpfResTakeLeg` | the lock time at least the side's order's landing and 600 DAA (`tx.daa >= OpTxInputDaaScore(jo) + REST`) and the reserve's landing and 20 (`QUIET`); the order's expiry nothing or at least its landing and 1,200 (`REST + OPEN`); its counter margin at most twice the floor's rate (`2 x max(maintenance, 500)`). `REST`, `OPEN` and `QUIET` are constants of the library | 3,499 to 3,603 | 166 to 167 | +104 of +480 |
| `KpfResTakeLegFee` | the same | 3,656 to 3,756 | 170 to 174 | +100 of +480 |
| `KpfOrderPlaceBehind` | `tpl` of any length: anything but 32 bytes is hashed into the state; an order that names a reserve shows its terms whole (201 bytes, 210 of a fee book), or it is refused | 916 to 948 | 70 to 71 | +32 of +160 |
| `KpfOrderMatchBehind`, `KpfOrderMatchBehindFee` | source unchanged; their artifacts change with the take's address they hold | 3,178, 3,317 | 128, 139 | |

The family is 28 scripts, 78,736 to 78,972 bytes; the library of a bilateral registry is unchanged in names (122) and
outputs (125), and its genesis's storage mass too (436,627 at 12 KAS a copy: the outputs' values set it, not the
scripts' sizes). A match of two sides behind, both orders resting: 15,722 bytes, transient mass 62,888 of 100,000
(15,514 and 62,056 before). A reserve's placement with its terms whole: 2,198 bytes, against 2,028 with the hash alone
(m, `x_terms_in_the_clear`): the paper's +170.

The model (`either.rs`): `REST_DAA`, `OPEN_DAA`, `QUIET_DAA`, `counter_margin_cap`, `takeable_from` and
`EitherOrder::exposed`. The builders: `place_behind` takes the terms and shows them whole where the order names a
reserve (`place_behind_shown` shows what it is given: a test's forgery); `match_built` sets the lock time to each side
behind's `takeable_from`; `match_behind`, `match_behind_fee` and `match_behind_adding` refuse an order the rule refuses.

The tool: `order place --reserve` tells the wait before it signs (`TOLD_WAIT`: "your order can be traded one minute
(600 DAA) after it lands, and then by anyone, at its own limit. A price far from the market is a gift to whoever trades
first"), and refuses a counter margin above the cap and, where the present is known (`--daa`, `--node`), an expiry
before it and 1,300 DAA; `show` of an order behind a reserve says from when anyone may take it; `order match` says its
lock time, and with `--daa` before it refuses; `buy`/`sell --reserve MINE --dir BOOK` place their order at the aimed
order's limit and say it rests: without a node they say how and when to match it; with `--submit --node` they wait for
its landing and its rest (two minutes at the most) and then match it with the aimed order, if that still stands. The
told floor line (`TOLD_FLOOR`) now says that every price the reserve trades at was open to anyone for a minute, which
sends a bad price to whoever trades first, not to the owner's friend, and that the coins still leave the reserve. The
Indexer learns the terms a reserve's placement shows. The loop of the participant's own keys (`executor run --keys`)
has the job `take`, on by default, refused to a delegate (it holds no key): see choice 5.

### Choices where the paper did not fit

1. **The rest is proven by the lock time**, not by a coin's landing: no input more, and every taker's match becomes
   valid at the same DAA score, as section 5.2 assumes. A take whose order landed in the block that accepts it cannot
   pass: its lock time would stand 600 above that block's score.
2. **One entry for the terms in the clear.** `tpl` is of any length, and anything but 32 bytes is hashed: 32 bytes of
   script, not a second entry. An order of a side in the position may show the hash or the terms.
3. **The counter margin's cap is held at the take**, where section 2 puts it, not at the placement: an order above the
   cap lands and no take accepts it. The tool refuses it before it is signed.
4. **The expiry is held at the take against the order's landing.** The tool does not know the landing at the placement:
   it refuses an expiry before the present and 1,300 DAA (100 of room for the landing) where it knows the present, and
   says the rule where it does not.
5. **The loop's take** (section 6; question 5). An order behind a reserve that a key of the loop faces (the reserve
   backs the other side of a position of that key, and is not the participant's own), judged against the newest grid
   reading of the loop's feed of its market (the committee's price note of that time where the folder holds one), is
   taken where it is off by more than the tolerance and `--margin-bps`, and its gain at its own limit is above 0.1 KAS
   (the takers' costs, section 7, with room). The loop places a crossing order of that key, a side in the position, at
   the reserve's limit, with the counter margin the order asks and a margin cap that accepts it, within the rest; at the
   rest's end it sends the match at its own order's limit and says what it took. **The budget** (`--take-budget KAS`,
   100 unless said, 0 for none) counts the counter margin at the order's limit and the bond of the close that brings
   the gain in (twice the gain at the bond rate, E2). Where it covers no take of the whole order, and the order may be
   taken in part (no min fill above it, and a least left for its rest), the largest part within it is taken (m: 1.67 of
   10 units at a budget of 5 KAS), where its gain is still above 0.1 KAS; else the loop trades the order at the market's
   price (the paper's spoiling) within the same budget. The loop matches only the crossing order it placed for that
   order, whole, and never one order twice in a round; one whose aim is gone (spent, cancelled, or written again by a
   part another took) is cancelled. A fee book's order is said, not taken by the loop (by hand it is).
6. **`buy` and `sell` with a reserve keep their price at the aimed order's limit**, now resting there: the paper's "rest
   at my limit" would give away up to the limit to the first taker; the aimed order's limit is never worse for the
   participant. To trade at once a participant keeps its margin in the position (principle 8).
7. **The 171 family is not changed** (9.1): its side behind enters by `KpfBackedOpenLeg`, a statement both sides sign
   and anyone may dispute at the committee's price; it retires, and no new 171-byte position is made where the 249 form
   serves (`PRINCIPLES.md`, gaps).
8. **A market others can price is not checked** (section 2's gap, kept): a reserve's legs only on the committee's
   markets is still the fix.

### `ir2_3` at the engine

| Book | Rebuild D (m) | The exposure rule (m) |
|---|---|---|
| P1: the owner's order long 10 at 20 behind R, the market 10 | A 30, C (the owner's friend) 71.6 | taken only from 600 DAA after it landed; a stranger D's crossing order, placed in the rest, lands first and C's match is a double spend: **D 71.6, C nothing, A 30** (`x_ir2_3_drain_goes_to_the_first_taker`) |
| P4: one unit at 1,900 (floor 95) | A 5.08, C 96.52 | **D 96.52, C nothing, A 5.08**: the coins still leave R (the same test) |
| the facing side's own loop takes it | | A 30 and 71.6, 101.6 in all (`x_ir2_3_taken_by_the_facing_side_or_traded_at_the_market`) |
| the facing side trades it at the market | | R keeps its free coins but the new leg's floor; A is paid its 30 at once (the same test) |
| the share of the races C must win for the drain to pay the owner, `s* = W0 / G` | | P1 0.989, P4 0.734 (the paper's 0.99 and 0.73) |

`auditIR2_econ::ir2_3` runs as before: it is the history where C's match lands first, a minute after the owner's order
landed (the builder's lock time).

### Tests

- New: `crates/kpf-protocol/tests/exposure.rs`, 13 tests at the engine: the model's numbers; a take before the rest
  refused (7,599 refused, 7,600 taken); `ir2_3`'s drain to the first taker (P1 and P4, the race on a ledger of the
  registry's outputs); the facing side taking it or trading it at the market; the reverse hole refused (the owner's
  fresh buy at 1,000 matched at once with a sell resting since long before: refused; after the rest a stranger's
  fresh sell takes it first, at the owner's own limit); a new price and what rests of a part waiting again; the jam
  refused (an addition to R 5 DAA before the rest's end: 7,600 and 7,614 refused, 7,615 taken); the counter margin's
  cap (1,001 refused, 1,000 taken) and the expiry (1,199 after the landing refused, 1,200 and none taken); the terms in
  the clear (the hash alone refused for a reserve's order, the 201 and 210 bytes taken, a side in the position's hash
  taken); a fee order resting (`KpfResTakeLegFee`); a named taker refused for a side behind (an offer to a key, a
  hand-over); the honest paths (a stranger's fresh order waits for nothing; two sides behind land at the later rest's
  end, the younger take refusing the earlier); the sizes and stacks (each below 230).
- New: `crates/kpf-cli/tests/exposure_cli.rs`, 2 tests: the wait told and held at the command line (`order place`,
  `show`, `order match --daa`, a `buy` that rests and its match a minute on); the loop taking an off-market order of a
  reserve it faces (placed within the rest, waiting, the match at the rest's end and what it took said; a part within
  a budget of 5 KAS; a whole-only order traded at the market; a budget of 0; a delegate refused).
- Turned: `either_engine::sizes_and_masses` (the three sizes), `either_cli::an_addition_a_close_by_both_and_a_buy_that_matches`
  (the buy rests; its match a minute on), `either_cli::the_tools_corrections_at_the_command_line` (the told line); the
  test files that place a reserve's order show its terms whole (`known`, `shown`).
- Counts: the whole default workspace suite, 1,509 tests in 151 binaries, all pass (1,494 in 149 before: 13 in
  `exposure`, 2 in `exposure_cli`). `cargo run -p kpf-artifacts -- check`: the pinned artifacts match a fresh compile.

### What is left, said plainly

Section 11 stands. The floor is still the one promise: an owner moved by spite, or with nobody else watching, still
gives its free coins to whoever is first (5.08 of 30 in `ir2_3`'s book). No race was measured: the testnet-10 work of
9.2 (two loops racing, the jam's edge without `QUIET`, how often whole-only orders appear) waits for a node. Under
silence, exits still rest on disputes.

---

## As built, the corrections of review IR9 (7 December 2026)

Corrected by review IR10 (below, "As built, the corrections of review IR10"): the firm order's end runs in a copy of
its book's match beside a copy of the take, each 40 DAA unspent, and anyone refunds the order there at its expiry; a
match spends copies that stood 20 DAA unspent; the coins a take brings beyond the new leg's floor are the reserve's.

Built at branch `par/ir9` from `68559d9` (review IR9, `docs/audit/REVIEW-IR9-exposure.md`), with no node. Marks as
above; **(m)** measured by the tests named. `docs/PRINCIPLES.md` holds over this section. No 171-byte script is changed.

### What was built

| Finding | The correction | Where | Bytes (m) |
|---|---|---|---|
| IR9-1 | **The firm order.** An order that names a reserve is cancelled no sooner than `REST + OPEN` (1,200 DAA) after it landed, so its price stands while anyone may take it. The cancel shows the reserve the order names (its 203 bytes of state: of the order's owner, of a dispute period of nothing, of the order's `sid`), spends it and writes it again as it was, and asks that the reserve's output stood `QUIET` twice (40 DAA) unspent. Anyone refunds such an order only once it stood `IDLE_DAA` (ninety days), whatever its expiry. An order of a side in the position is cancelled at any time, as before | `KpfOrderCancelBehind` | 1,418 to 1,772 |
| IR9-1 | **The counter margin.** A reserve's order asks the other side the maintenance and no more (it was twice the floor's rate). Every order accepts the maintenance unless it says otherwise (its margin cap nothing), so every order standing on the book that can be matched at all can take a reserve's order | `KpfResTakeLeg`, `KpfResTakeLegFee` | 3,603 to 3,612; 3,756 to 3,765 |
| IR9-1 | The match's two, by the take's address they hold | `KpfOrderMatchBehind`, `KpfOrderMatchBehindFee` | 3,178, 3,317 (unchanged) |
| IR9-2 | The loop takes the four kinds it passed over (below) | `bwatch_either.rs` (`takes`, `plan`, `plan_at`) | tool |
| IR9-3 | The tool brings what a take lacks (below) | `either::take_shortfall`; `either_build::match_behind_fee_adding`; `order match --add-max`; the loop | tool |
| IR9-4 | The loop's crossing order stands seconds and is taken off once the price moves through (below) | `bwatch_either.rs` (`TAKE_LEAD`, `cancel_mine`) | tool |
| IR9-5 | No reading older than 150 DAA is the market (below) | `bwatch_either.rs` (`present_price`, `TAKE_STALE_DAA`) | tool |
| IR9-6 | The resend, one budget, the disputes' coins kept, what the loop took closed (below) | `bwatch_either.rs`, `bwatch.rs` (`State::took`) | tool |

The family is 28 scripts, 79,025 to 79,397 bytes. The model: `counter_margin_cap` is the maintenance; `firm_until`, the
first DAA a cancel of such an order may land at (the later of its landing and 1,200, and its reserve's landing and
40); `take_shortfall`, the least a take needs brought into its reserve. The builders: `cancel_behind` takes the reserve
and sets the lock time to `firm_until` (`cancel_behind_as` builds a test's forgeries); `match_behind_fee_adding` is
`match_behind_adding` of a fee book.

### IR9-1: the owner no longer chooses when the race happens

**The firm order.** Once B's order lands, it stands for two minutes whatever B sees. D's crossing order shown in the
rest is no signal B can act on: B's cancel is refused before 8,200 (m: 7,599 and 8,199 refused, 8,200 taken), and D's
match lands at 7,600. `ir2_3`'s book (m, `ir9_1_the_owner_cannot_cancel_while_its_order_is_open`):

| | B's order | D's crossing order | B's cancel | D's match | C | A | D |
|---|---|---|---|---|---|---|---|
| P1 | long 10 at 20, landed 7,000 | landed 7,300 | refused until 8,200 | lands 7,600 | 0 | 30 | 71.6 |
| P4 | long 1 at 1,900 | the same | the same | the same | 0 | 5.08 | 96.52 |

The coins still leave R in P4 (the honest limit of section 11): to the stranger who was ready, not to the owner's
friend. So a try that a rival is ready for costs the owner `G`, which is what section 5.4's deterrence assumes; its
tables hold for the firm order. Section 5.3's "C sends first because it planned it: none after the rest" holds too: C's
crossing order may stand an hour, and so may D's, and both race at the rest's end.

**The jam does not end in a cancel.** The review's second slower veto was the owner's additions to R
(`KpfBackedDeposit`, a 171-byte script this correction does not change): each stops every take for `QUIET`. With the
cancel asking R's output 40 DAA unspent, a jam that stops leaves 20 DAA in which every take may land before the cancel
may (m, `ir9_1_a_jam_of_the_reserve_does_not_end_in_a_cancel`: the last addition lands at 8,190; D's match valid from
8,210, B's cancel from 8,230; D's lands first). A jam that never stops is an addition of a note's least (0.2 KAS) into R
every 2 s, and a fee each, for as long as the order stands: the owner's coins put behind the facing sides, and the order
still takeable when it ends. The review's other veto, a withdrawal so that R holds less than the new leg's floor, is the
taker's cost now (IR9-3), not a veto.

**The standing book takes it** (m, `ir9_1_the_standing_book_takes_any_reserves_order`). B's order asking 501 basis
points is refused by the builder and, shown to the scripts, at the take. Asking the maintenance (0 or 500), it is taken
by D's sell that stood since 6,000, long before B's order, and by a plain new order. So a rival need not show its hand
within the rest at all. This narrows the founder's question 4 ("at most twice the kept-aside part") to the maintenance,
which the founder's own reason favours (a stranger needs little money to take a bad price). Its cost is the one that
answer names: an owner who wants more protection from the other side keeps a larger floor of its own.

**What it costs an honest owner.** A quote cannot be pulled for two minutes after it lands: at 5 % a day the price moves
about 18.6 basis points in two minutes at one standard deviation (section 10's table), so the owner quotes wider. A
cancel shows the reserve and waits for its output to stand 4 s: its transaction is 3,289 bytes and 13,607 of priority
mass (the review's cancel: 2,376 and 13,400), its deepest stack 98 of 244.

### IR9-2: the four kinds the loop passed over

Measured at the command line (`ir9_2_the_loop_takes_the_four_kinds`), A's loop facing R (300 KAS), its defaults:

| Order behind R | Before | As corrected |
|---|---|---|
| long 10 at 20 in the fee book of 1 bp a day | said, not taken | taken: a crossing order of the same book, the match of the fee book (`KpfOrderMatchBehindFee`, `KpfResTakeLegFee`) at the rest's end |
| long 10 at 20 on a second market, no feed of it | "not judged" | the loop names, every round, each market of each reserve it faces that it holds no feed of (from the reserve's rows and its orders' terms), and says what that leaves: an order there is taken by no loop of the participant's until it gives `--feed-log M=FILE`; the loops of those who hold a feed of that market take it; the participant's own floor is kept. It places nothing at a price it cannot read. Given the feed, it takes it |
| long 12 at 200 on a book at 100, whole only | nothing placed (240 KAS of counter margin at the old cap) | taken whole at 112.5, short of its limit: 67.5 KAS of counter margin, 30 of bond, 97.5 of the budget, a gain of 150 |
| P4, long 1 at 1,900 | only traded at the market | taken at 305.3125: its gain is all R holds free (295 KAS), for 74.3 KAS of the budget |

**How the loop sizes a take** (`plan`). Of 64 prices from the reserve's limit toward the market, and at each the most
units within what is left of the budget (a part where the order allows one; all of it where it is taken whole only),
the loop takes the one whose gain beyond what it brings into the reserve is the most, the cheaper of two that bring in
the same. The gain counts no more than the reserve holds beyond its other legs' floors and what it owes, and the bond is
twice that at the bond rate (E2). A fee it pays counts a day. Where no take brings in more than 0.1 KAS, the loop trades
the whole order at the market within the budget, which only slows its owner down (a part would only start its rest
again), and closes that position too (IR9-6).

**Not done: a reserve's legs only on markets its opening names** (the paper's fix, section 2). It changes the opening
and every payer that empties a row. It stays a gap, now said by every facing loop.

### IR9-3: the shortfall, brought by the tool

**Chosen: the tool builds the match that brings the shortfall; the rule stands.** Rebuild D counts coins a match brings
into the reserve so that an owner's hedge brings its own floor (4.1). A rule that counted none would end that; one that
counted only the owner's would hand the order to the owner's friend. So the tool brings them:

- `take_shortfall` is the least the take needs: the gate's and the floors' ask beyond what the reserve holds less what
  it owes (m: one sompi in `ir2_3`'s book with B's order at 1,900 KAS and 20 sompi).
- `order match` refuses with the amount, and brings it with `--add-max KAS` from the funder (m,
  `ir9_3_the_shortfall_is_brought_or_needed_not`: refused, then built, R holding the sompi more).
- The loop weighs it in every price it plans: it brings coins only where its gain beyond them is above 0.1 KAS and
  within the budget, and else takes at a price whose floor the reserve holds, so nothing is brought (m: the same order
  taken short of its limit).

The coins brought go into R up to the new leg's floor and come back with that floor when the leg ends, unless R is
called first; then they are a claim's part like any floor. At the engine a stranger brings the sompi and lands first;
the owner's friend's match is a double spend (m, `ir9_3_a_stranger_brings_the_shortfall_and_takes_it`: D about 96.5, A
about 5.1, C nothing).

### IR9-4: the crossing order, placed late and taken off

The loop places its crossing order `TAKE_LEAD` (100 DAA, ten seconds) before the rest's end, not at its first round, and
says from when. Every round it judges the reserve's order again against a present reading; where the order is no longer
off by the band, or the reading is too old, it cancels its crossing order, as it does where the aim is gone. After the
rest's end its order is matched or cancelled, never left up. Measured (`ir9_4_*`): placed at 31,500; the feed moves to
25 at 31,550; at 31,560 the loop cancels it, all it holds back to A; it places none again while the market stands there.

**Reconciled with the firm order.** The firm time binds an order that names a reserve: its price is the prize. The
loop's crossing order names none, so it is cancelled at any moment; its cancel takes nothing from anyone. What is left:
a move through the limit in the seconds between two rounds, before the loop's cancel lands, can still fill it at the
old limit. That is a market risk of seconds, not of a minute.

### IR9-5: a reading of the present

The take job judges only against its feed's newest reading no older than `TAKE_STALE_DAA` (150 DAA: a grid interval and
a half, so that a feed that reads at each time of the grid always has one), at the round that places the crossing order
and again at every round to the match, and says its age where it refuses (m, `ir9_5_a_stale_reading_is_refused`: a
reading 30,500 DAA old refused, nothing placed; one of 31,400 judged). The committee's price note of that time is taken
where the folder holds it, as before.

### IR9-6: the loop's other numbers

- **The resend.** A match the loop sent is sent again `TAKE_WAIT` after it, the reserve's quiet (20 DAA), not 100 (m:
  not at 31,610, again at 31,620).
- **One budget.** `--take-budget` (100 KAS unless said) counts every crossing order of the loop's that stands and every
  position it took and has not closed, each at what it asks: its counter margin, the bond of its close, what it brought
  into the reserve, a day of a fee it pays (m: two takes of 30 KAS each at a budget of 30: the first placed, the second
  "not taken", 0 KAS left). A position's ask is counted until 2,400 DAA after its file left the folder.
- **The disputes' coins kept.** The take uses no more than the funder holds beyond the bonds and fees a lie on each
  watched position may ask, `--bond-max` and its fees at the least (m: a funder of 120 KAS and `--bond-max 100` takes
  with 19.97).
- **What the loop took is closed.** At the next time of the grid after it lands, the position a take or a trade at the
  market made is closed by the participant's own statement at its prices, its gain brought in and the trade at the
  market undone (m: closed at DAA 31,700). Where it cannot be closed, an alarm says its gain is at the market's risk
  until closed by hand.

### Tests

- `crates/kpf-protocol/tests/auditIR9_exposure.rs`, 5 tests: the three of the review turned to show the attacks refused
  (`ir9_1_the_owner_cannot_cancel_while_its_order_is_open`, `ir9_1_the_standing_book_takes_any_reserves_order`,
  `ir9_3_a_stranger_brings_the_shortfall_and_takes_it`), and two more
  (`ir9_1_a_jam_of_the_reserve_does_not_end_in_a_cancel`; the honest path,
  `ir9_honest_the_firm_order_is_cancelled_once_firm`: a cancel at 8,200 with R written again as it was, at 8,210 where R
  landed at 8,170, another reserve refused, a side in the position's order cancelled at once).
- `crates/kpf-cli/tests/auditIR9_exposure_cli.rs`, 6 tests: the three of the review turned (`ir9_2_*`, `ir9_4_*`,
  `ir9_5_*`), and three more (`ir9_1_the_order_is_firm_at_the_command_line`,
  `ir9_3_the_shortfall_is_brought_or_needed_not`, `ir9_6_one_budget_the_resend_and_the_close`).
- Turned: `exposure.rs` (the cap 501 and 500, `firm_until`, a new price placed after the firm cancel, the sizes),
  `exposure_cli.rs` (the cap; the loop's crossing order 100 DAA before the rest's end, a fresh reading each round),
  `either_engine.rs` (the cancel shows its reserve; the sizes).
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR9_exposure`, and `-p kpf-cli --test
  auditIR9_exposure_cli`. Counts: the whole default workspace suite, 1,525 tests in 154 binaries, all pass (five more
  than before: two in `auditIR9_exposure`, three in `auditIR9_exposure_cli`). `cargo run -p kpf-artifacts -- check`: the
  pinned artifacts match a fresh compile.

### What is left, said plainly

Section 11 stands: the floor is still the one promise, and an owner moved by spite, or with no rival watching, still
gives its free coins to whoever is first. With these corrections that is whoever is ready, standing order or loop, and
not whom the owner picks. A reserve's legs on a market nobody with a feed watches stay a gap, now named by every facing
loop. No race was measured on testnet-10.

---

## As built, the corrections of review IR10 (7 December 2026)

Built at branch `par/ir10` from `acd9bca` (review IR10, `docs/audit/REVIEW-IR10-ir9-and-legacy.md`), with no node. Marks
as above; **(m)** measured by the tests named, **(c)** computed here. `docs/PRINCIPLES.md` holds over this section.

### What was built

| Finding | The correction | Where | Bytes (m) |
|---|---|---|---|
| IR10-1 | **The copies' quiet.** A match of a side behind spends its own copy and each take's only where that copy stood `QUIET` (20 DAA) unspent, as the reserve: its lock time is at least each copy's landing and 20 | `KpfOrderMatchBehind`, `KpfOrderMatchBehindFee` | see the next row |
| IR10-1 | **The firm end through the copies.** An order that names a reserve ends in a copy of its book's match (entry `end`), beside a copy of its book's take and its reserve, each 40 DAA (`QUIET` twice) unspent: its owner's cancel, or anyone's refund at its expiry. `KpfOrderCancelBehind` keeps the orders of a side in the position, and the ninety days' refund of any | the two matches; `KpfOrderCancelBehind` | 3,178 to 4,145; 3,317 to 4,284; 1,772 to 1,457 |
| IR10-1 | **Two copies of each** of the four scripts a match of a side behind runs at a genesis of one copy each (`RACE_COPIES`); `library copy` writes more (IR10-7) | `bilateral_build.rs` | the genesis 11,663 to 11,837 bytes, storage mass 476,328 to 483,601 at 11 KAS a copy; still 12 KAS a copy at the tool's least |
| IR10-1 | The loop builds each match on copies that stood their quiet, at random among those free, and on a refused input builds it again at once on others | `bwatch.rs` (`quiet_copy`, `refused_input`), `bwatch_either.rs` | tool |
| IR10-2 | **The expiry ends the order again**: anyone refunds an order behind a reserve from its expiry, on the firm end's terms; the facing loop keeps an expired order in view, takes it where it is off the market and refunds it where it is not | the firm end; `either_build::refund_behind`; `bwatch_either.rs` (`refund_expired`) | above |
| IR10-3 | Kept, and said (below) | `TOLD_WAIT` | tool |
| IR10-4 | The coins brought beyond the new leg's floor are said to be given to the reserve | the loop's `took` line, `order match`; this section | tool |
| IR10-6 | `TOLD_FIRM`, `TOLD_WAIT`, `show` and `order place --expiry` say what the expiry and a part do | `either_cmds.rs` | tool |
| IR10-7 | `library copy`, `library check` and `library status` serve the library of the live forms; the loop's alarms name the command whole, and a new one names a script a match of a side behind runs with one copy at the node | `bilateral_cmds.rs`, `lib.rs`, `bwatch.rs` | tool |
| IR10-8 | The library of the live forms writes the same 122 scripts with the feature `legacy`; `thin_model` widened; the tests of the families behind the feature that did not build or did not pass mended | `bilateral_build.rs` (`bilateral_lib_names`), nine test files (below) | tests |
| IR10-9 | The committee's line counts the reserves and positions of the 249 form, not the 171 family's; a file read as of the family only where it is one of its; the generator compiles the families after the default library's with this compile's `KpfPriceCite` and fee pool | `bilateral_cmds.rs`, `lib.rs`, `kpf-artifacts` | tool |
| IR10-10 | The documents the review names | `docs/README.md`, `docs/spec/scripts/README.md`, `docs/GLOSSARY.md`, `docs/DESIGN-STEP3-OFFERED.md` | docs |

The family is 28 scripts, 79,397 to 81,016 bytes. `KpfResTakeLeg` and `KpfResTakeLegFee` are byte for byte as they were,
and so is the take's address the matches hold. The model: `copies_quiet_from`, `firm_from` (`firm_until` with the two
copies' landings and 40), `refundable_from`. The builders: `match_built` sets the lock time to the copies' quiet too;
`Firm` (a reserve, a copy of the take, the order's terms whole) and `book_scripts`; `cancel_behind` and `refund_behind`
build the firm end in a copy of the book's match where the order names a reserve, `KpfOrderCancelBehind` where not.
IR10-5 (the 57 at the live library's genesis) is not done: it is the founder's (below).

### IR10-1: the race open to every taker, and why this fix

**What the jam was.** Every take of a reserve's order spends, beside the order and the reserve, a copy of the match and a
copy of the take, outputs of the library that anyone may spend (`KpfLibCopy.copy` asks no key). A copy spent just before
the rest's end, and a match built on the copy as that spend writes it again, chained, lands at the rest's end while every
match prepared on the copy as it stood is a double spend (`ir2_3`: C 71.6, P4 96.52; review IR10).

**Three candidates, weighed.**

1. **More copies, chosen at random, no quiet.** A jam must then spend, in the block before the rest's end, every copy a
   rival may build on: all of one script's copies. Its cheapest spend is a match of the jammer's own orders (m,
   `ir10_1_a_copy_spent_before_the_rest_ends_gives_no_edge`: a match of a side behind costs its sender 0.0224 KAS of fee
   and 0.004 of oracle fees, about 0.026 KAS, with one order of its own behind a quiet reserve of its own per copy); by
   `KpfLibCopy` it is 0.0117 KAS of fee and a copy more of 12 KAS put away (11 in the test's library), 5,863 bytes. The
   prize the jam takes is what the drain pays beyond doing nothing, `G - W0`: 25.72 KAS in `ir2_3`'s P4, 0.8 in P1, and
   up to a reserve's free coins in general (c). At 0.026 KAS a spend the jam passes P4's prize only at about 990 copies,
   11,870 KAS put away at 12 KAS a copy; a reserve of 10,000 KAS free asks some 385,000 copies (c). The copies' price is
   fixed while the prize grows with the reserve, and a rival that builds again on the jam's outputs still loses by its
   own latency: no number of copies is a rule. Not built as the fix; two copies of each are written, for what follows.
2. **The match not depending on a shared copy.** Kaspa has no reference inputs, and every operation of the library runs
   from a copy of its script that the transaction spends; an object's script accepts any input under the library's id
   as a script of it. An order that carried the match's code would be an object that is also a script of the library:
   every reader of orders changes (the placement, the end, both matches, both takes, the Indexer, the tool), and the one
   trust `KpfObject` rests on (an output under the library's id is a script of the library) would need a second kind of
   input. Far beyond IR10, and the next candidate closes the edge for about a thousand bytes. Not built.
3. **A quiet on the copies** (built). A match that spends a copy written less than 20 DAA before its lock time is
   refused, so a jam's spend must land 20 DAA before any match may build on what it wrote, and every taker sees it land
   (m: C's KpfLibCopy of the first copy of the match at 7,599; C's match on the copy written again refused at 7,600 and
   7,618, valid from 7,619; D's prepared match a double spend, as before, and built again at once on the second copy,
   quiet since the genesis, it lands at 7,600: D 71.6 KAS, P4 96.52, A 30 (5.08), C nothing. The take's copy spent
   instead: the same. Every copy of the match spent at 7,599: no match before 7,619, then C's and D's alike). The jam
   gives no edge at any number of copies; a spend of a copy just before the rest's end is a delay of 2 s for every
   taker, the jammer's friend among them.

**Does the quiet just move the jam?** It moves it to the copies, where it gives nobody an edge; what is left there is a
**veto**: an owner that sees a rival ready keeps every copy of the match (or of the take) busy from the rest's end, so that
no take lands, until it may cancel. With the cancel in its own script that costs a spend of each copy every 20 DAA for
the 600 DAA of the open time, 60 spends with two copies, about 1.6 KAS at 0.026 a spend (c): a cheap way back to the
owner choosing when the race happens, which IR9-1 closed for the reserve. So the firm end runs where a take runs: in a
copy of the order's book's match, beside a copy of its take and its reserve, each 40 DAA unspent. A jam of the copies, as
one of the reserve, stops the takes and the end alike, and once it stops every take may land 20 DAA before the end (m,
`ir10_1_a_jam_of_the_copies_ends_in_no_cancel`: both copies of the match spent through 8,190; D's match valid from
8,210, B's cancel from 8,230; in a ledger D's lands and B's is a double spend; a cancel beside a take's copy written at
8,190 waits as long, and beside copies quiet since the genesis it waits for the firm time alone, 8,200). The end's three
places name the order, the reserve and the take's copy; the copy it runs in is its own input.

**What it costs.**

- **Bytes.** Each match of a side behind carries 967 bytes more of script (about 0.001 KAS of fee at the relay floor):
  a match of two sides behind, both orders resting, 15,722 to 16,707 bytes and a transient mass of 62,888 to 66,828 of
  100,000 (m, `exposure.rs`). The firm end is a transaction of 9,656 bytes and 19,312 priority mass, 0.0193 KAS of
  fee (IR9's cancel: 3,289 bytes and 13,607), its deepest stack 47 of 244; a refund 9,591 bytes.
- **Throughput.** A copy serves one match each 20 DAA: with two copies of each script, two matches of a side behind of
  each book each 2 s across the registry; and an order's firm end waits for a copy of each that stood 40 DAA, so in a
  registry whose copies are seldom that quiet an owner's cancel waits too. `library copy` writes more, 12 KAS a copy at
  the tool's least, put away for good.
- **Holding every match back.** Anyone may stop every match of a side behind by spending every copy of one script every
  20 DAA: with two copies, 3,600 spends an hour, about 94 KAS an hour by its own matches (each an order rested and a
  reserve quiet), and it gains nobody anything: every match waits with every other, and no end may land while it lasts.
  By `KpfLibCopy` each spend writes a copy more that must be spent too, so it cannot be kept up. By the match's `stand`
  (since the firm end is its own script) a copy is spent only once it stood 40 DAA (review SP-1, decision 276 of
  `docs/DESIGN-SPLIT.md`), which leaves every match 20. The loop alarms where
  the node lists one copy of such a script.
- **The genesis.** Two outputs more, 24 KAS at 12 KAS a copy.

**The loop.** It builds each match on a copy of each script that stood 20 DAA unspent at the present, chosen at random
among those no send of its own and no transaction waiting at the node spends, and where the node refuses the match for
an input another transaction spent, it builds it again at once on other copies (four tries a round), not a quiet later.
Its refund of an expired order takes copies that stood 40 DAA.

**The other single-copy scripts a reserve's race depends on.** `KpfResTakeLeg` and `KpfResTakeLegFee`: their copies are
held by the match (`takeAt`), and they run only beside a match. `KpfOrderMatchBehindFee`: as the match (m: a fee book's
match on a copy of its match, or of its take, written at 7,599 refused at 7,600 and valid from 7,619). `KpfOfferTakeBehind`
and `KpfBiHandOverBehind`: no race; the offer names the one key that takes it, a hand-over is signed by the sides, and a
newcomer behind a reserve enters by a match. `KpfOrderCancelBehind`: no longer in the race; the end of an order behind a
reserve is the match's.

### IR10-2: an expired order ends again

No script can refuse a match after a time: a lock time and an input's landing bound the present from below only. So the
expiry ends the order for whoever refunds it, and anyone may from the expiry: on the firm end's terms (its reserve shown
and written again as it was, the reserve and the two copies 40 DAA unspent, no sooner than the firm time; the take holds
the expiry 1,200 DAA after the landing at the least), so a refund ends no jam either (m,
`ir10_2_an_expired_order_behind_a_reserve_is_refunded_at_its_expiry`: refused at 8,199, landed at 8,200, B paid all its
order held, R written again; C's match at 40,000 a double spend; R spent at 8,190, a take valid from 8,210 and the
refund from 8,230; a fee book's order expiring a day on refunded then, and the match two days on a double spend, so no
leg is born with days of its fee due; an order of a side in the position refunded as before with a coin that landed at
or after its expiry, 7,999 refused). The facing loop keeps an order behind the reserve it faces in view after its expiry:
where it is off the market it takes it, as any; where it is not (or no price is read), it refunds it, once a while
(m, `auditIR10_cli::ir10_2_*`: at 32,300 after the expiry, the market at 10, its crossing order placed; at the market,
refunded, and not again at 32,320). The tool's `order match` keeps its day's limit for a fee book.

### IR10-3: a part restarts the firm time, kept

A part filled writes what rests of the order as a new output, which waits its own rest and is firm 1,200 DAA from its own
landing. Kept, because the other way opens the race it protects: what rests of a part taken at 7,600 landed at 7,610 is
takeable from 8,210, and a firm time counted from the first landing (8,200) would let the owner cancel it before anyone
may take it, so a part its friend took at the rest's end would end the exposure of all the rest (m,
`ir10_3_each_part_starts_the_firm_time_again_by_design`: what rests firm until 8,810 and takeable from 8,210, 600 DAA
open; a second part, firm until 9,420). The owner who does not want its quote held longer places it whole (one
position, `buy`/`sell --reserve`'s default) or with a min fill. `TOLD_WAIT` says it.

### IR10-4: what a take brings

`take_shortfall` asks what the gate over every row and the floors ask beyond what the reserve holds less what it owes.
Up to the new leg's floor the coins brought come back with that floor when the leg ends; what is beyond the floor, where
the gate binds, stays in the reserve as its owner's free coins; and where the reserve is called first, all of them are
shared as its coins. The sentence of "As built, the corrections of review IR9" ("the coins brought go into R up to the
new leg's floor and come back with that floor") holds only where the floors bind; the loop says which (its `took` line
counts what is beyond the floor as given and spent), and so does `order match --add-max`.

### IR10-7, IR10-8, IR10-9, IR10-10

- **`library copy --lib GENESIS-tx.json --copy NAME [--count K] [--scripts DIR]`** writes 1 to 8 more copies of a script of
  the live library (not the two that collect), each holding what the copy it is made from holds, the copies found at the
  node or in the folder `library create` wrote; `library check` reads the genesis and a registry; `library status` lists
  the live copies at the node and says a script a match runs with one copy. Given the default library's genesis, each
  answers the 171 family's one line. The loop's alarm of one copy of the dispute names `library copy --lib GENESIS-tx.json
  --copy KpfStmtDisputePoint --node URL`, and a new alarm the four scripts a match of a side behind runs.
- **The feature `legacy`** put the thin position family's twenty-six into `SCRIPTS`, and the library of the live forms
  wrote them too: 148 scripts, a genesis above a block's storage mass at 11 KAS a copy, so every engine test of the live
  forms failed with the feature, not only the two counts the review names. The library of the live forms now writes
  the last 75 of `SCRIPTS`, the same 122 in both builds (its pins hold with the feature); `thin_model` takes the thin
  family's scripts as of neither the shared nor the moved; `auditT1_builders` and `auditT18_option_entry` did not build
  with the feature (a method and a builder renamed by the naming audit) and are mended. Run with the feature
  (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --features legacy -p kpf-protocol`): 1,311 tests in 114 binaries, all pass
  (the first run 1,298 and 13 failing in seven binaries that did not read the family's sources where they moved, funded
  a default library of 101 scripts with 1,000 KAS, or asserted a dispute period of 50 that the fixtures no longer had:
  mended, and the seven run again). `kpf-cli` builds with the feature, but its fifteen test files of the family run
  commands the tool refuses since 7 December 2026 (`library create` with no form first) and fail at the refusal, as the
  move means (for the founder, below).
- **The tool still read the family**: the committee's line now counts the pots of the positions of both live forms and
  the gross of the reserves of the 249 form in `--dir` at 6.92 %, and none of the 171 family's (whose reader is removed);
  a file is read as of the family only where its state stands under `backed` or `thin`, and a market's or a key's file
  is answered by the command it was given to; the generator compiles the bilateral, 249 and 171 families with this
  compile's `KpfPriceCite` and fee pool, so one `write` after a change of either leaves nothing stale.
- **Documents**: `docs/README.md` says `ARCHITECTURE.md` is the 171 family's design and names where the live forms' are;
  the family is "`KpfRes*` but those of a switch a side" in both READMEs; the glossary marks the family's flags and words
  "(legacy)"; `DESIGN-STEP3-OFFERED.md` points the reserve-backed line here; `PRINCIPLES.md`'s gap lines say what is
  built.

### Tests

- `crates/kpf-protocol/tests/auditIR10_ir9.rs`, 5 tests: the review's three turned
  (`ir10_1_a_copy_spent_before_the_rest_ends_gives_no_edge`,
  `ir10_2_an_expired_order_behind_a_reserve_is_refunded_at_its_expiry`,
  `ir10_3_each_part_starts_the_firm_time_again_by_design`), one more (`ir10_1_a_jam_of_the_copies_ends_in_no_cancel`),
  and the review's check (`ir10_4_*`).
- `crates/kpf-cli/tests/auditIR10_cli.rs`, 2 tests: `ir10_2_the_loop_keeps_an_expired_order_in_view_and_refunds_it` (the
  review's, turned) and `ir10_7_library_copy_serves_the_live_library`.
- Turned: `auditIR9_exposure.rs`, `exposure.rs`, `either_engine.rs` (the firm end through the copies; the sizes; the
  pins), `auditIR9_exposure_cli.rs` (the cancel's `--script` is the match's copy, `--take` the take's), `either_cli.rs`
  (the library's line), `indexer_cli.rs` (133 copies), `help_cli.rs` (29 refused commands), `thin_model.rs`; with the
  feature `legacy`, `auditT1_builders.rs`, `auditT18_option_entry.rs`, `auditT24_match.rs`, `auditT25_matchpart.rs`,
  `auditT3_legtime.rs`, `bilateral_step1.rs`, `stmt_void_refund.rs`, `thin_builders.rs` and `thin_proof.rs`.
- The pins that move: the 249 manifest `dbd7d9d7` to `7693b2fd`; all 122, `c067902c` to `d6e478a6`; the genesis
  `71293c39` to `8d427664` (11,663 to 11,837 bytes, storage mass 476,328 to 483,601); the registry `481e2747` to
  `b34af074`; the first 94 (`f85c4f86`) and the 183 manifest unchanged.
- `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR10_ir9`, and `-p kpf-cli --test auditIR10_cli`.
  Counts: the whole default workspace suite, 1,010 tests in 128 binaries, all pass (1,008 before: one more in each of
  `auditIR10_ir9` and `auditIR10_cli`). `cargo run -p kpf-artifacts -- check`: the pinned artifacts match a fresh compile.

### What is left, said plainly

Section 11 stands: the floor is still the one promise, and an owner moved by spite, or with no rival watching, still
gives its free coins to whoever is first. The race at the rest's end is now open to every taker through every output a
take spends: the order, the reserve and the copies, each quiet, and the end held behind all of them. What a jam can still
do is hold every match back for as long as it pays for it, which helps nobody. The race itself (latency, parallel
blocks, replacements) was not measured on testnet-10, nor how many copies a busy registry wants.

### For the founder

1. **How many copies of the scripts a match of a side behind runs should a library's genesis write?** Built: two of each
   (24 KAS more a genesis). More copies make holding the matches back dearer and let more matches through a block; each
   is 12 KAS put away for good, and anyone may add them with `library copy`. Recommended: two at the genesis on
   testnet-10, and measure there how busy they get before choosing a number for mainnet.
2. **The fifty-seven of the 171 family at the live library's genesis** (IR10-5: about 1,059 KAS of a mainnet genesis that
   no command uses). These corrections change three scripts of the 249 form, so the next library is a new one anyway.
   Recommended: write the next library without the fifty-seven, once the founder agrees that a library without them is
   the live one. Built on 8 December 2026 (docs/DESIGN-RESERVE-SOUND.md, "As built, the live library without the 171
   family").
3. **The fifteen command-line test files of the 171 family behind the feature `legacy`** run commands the tool refuses,
   so `--features legacy` does not pass for `kpf-cli`. Recommended: move them under a feature of their own that nothing
   turns on (they are records of the family's tool, read again when it is ported to the 249 form), so that the feature
   `legacy` passes as a whole; or delete them with the family's commands.
