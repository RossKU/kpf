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
