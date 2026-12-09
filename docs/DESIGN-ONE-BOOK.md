# Design: one book a market (8 December 2026)

Status: a design by one protocol designer at branch `par/onebook` from `ba21853`, written before it is built (the build
and its numbers follow at the end, "As built"). `docs/PRINCIPLES.md` holds over this page. It answers the founder's
decision of 8 December 2026, 「これは1つにして」: the three order books a market has today, one a holding fee number (no
fee, +k, -k: option (b) of `docs/DESIGN-SWITCHES.md`, "How two orders reach one number", SB-11, SW-5), where only orders
of one fee number match, become **one book a market**: every order of a market, a side in the position or behind a
reserve, with a holding fee or without, on one book, crossing each other.

It takes the alternative SWITCHES already names, (c), "One book: the resting order's fee", and rebases it on what is
built at `ba21853`: the orders of tag 26 and tag 32, their 201- and 210-byte terms, the ten order scripts, the exposure
rule's firm orders and quiet copies (`docs/RESEARCH-RESERVE-EXPOSURE.md`, "As built, the corrections of review IR10"),
the market file's fee books, the exit's sale at a limit and offered sides, and the thirty days a reserve holds of a fee
it pays. SW-1's cost (a new script makes positions on which no fee was agreed) is accepted by the brief: it is reviewed
after this build.

Marks on numbers: **(m)** measured or read, with where; **(c)** computed here; **(e)** estimated. Stacks are of the
engine's 244 against the project's budget of 230. Words: *the resting order* is the one of the two whose output landed
first; *the crossing order* the other; `k` a leg's fee in hundredths of a basis point of the match's price a unit a day,
above zero the long pays the short.

## 0. The answer first

1. **One number on every order.** An order carries `fee`: what this side pays the other a day, in hundredths of a basis
   point of the match's price a unit, signed (below zero, what it is paid), 0 to 50,000 in size (500 bp a day; 50 bp
   in the first build, raised by the founder on 8 December 2026: section 14). It is the 9 bytes more of SWITCHES'
   (c). **Resting, it is the fee the order asks; crossing, the most it pays.** Like a limit price: a resting order is
   matched at its own number, a crossing order at that number or better for it.
2. **The resting order is the one whose output landed first** (`OpTxInputDaaScore` of the two order inputs); a tie at
   one DAA score goes to the long. The match writes the leg's `k` from the resting order alone: the resting long's
   `fee`, or minus the resting short's. The two orders match where `fee_long + fee_short >= 0` (the crossing order then
   pays no more than its number). Nobody picks the fee: not the sender, not the crossing order. As corrected (review
   IR20): an order's landing is its first (what rests of an order after a part carries the landing of the order it is a
   part of), and the price is the resting order's limit too.
3. **A fee of nothing writes a position with no fee.** Where the resting order asks 0, the match writes the leg of 111
   bytes and no flag, as the no-fee scripts do today; where it asks a fee, the leg of 129 bytes and the flag of a
   holding fee, as the fee twins do today. The two switches stay: a position has a fee or has none. Where `k` is not 0
   but the unit's fee rounds to no sompi at the match's price, the match is refused, as today (SW-10).
4. **Ten scripts become five.** `KpfOrderPlace` places every order (tag 32, the reserve's id or nothing, and the fee);
   `KpfOrderCancel` cancels and refunds every order that names no reserve (an order that names one ends, as built, in
   the firm end of its match); `KpfOrderMatch` matches two sides in the position (a 183-byte position, a fee or none);
   `KpfOrderMatchBehind` matches where a side or both are behind (a 249-byte position, a fee or none, and the firm end);
   `KpfResTakeLeg` takes a leg into a reserve (a fee or none). Retired: `KpfOrderPlaceBehind`, `KpfOrderCancelBehind`,
   `KpfOrderMatchHoldingFee`, `KpfOrderMatchBehindFee`, `KpfResTakeLegFee`. Every position script is untouched: the
   positions written are byte for byte the forms written today.
5. **One template a market.** Every order hashes the 201-byte terms; the 210-byte terms of a fee book are gone, and
   the market file names no fee books (`fee_book_bps` is read no more; a market's id never hashed it).
6. **The book is one price axis, ranked by price alone** (at one price the older first); each line says its fee as its
   taker would pay it, and the taker filters by fee: `book --fee-bps N` (0 by default, a default order's bound; the
   same meaning as an order's number: the most it pays a day, below zero the least it is paid) shows the lines whose
   fee it would pay is N or less (the founder's word of 8 December 2026; a slider in a later UI). Prices may invert
   between fee levels: accepted. Two lines that cross in price and not in fee are shown "crossed, fees apart".
7. **A default order (no `--fee-bps`) carries 0 and pays nothing.** Resting, it asks no fee and its position has none.
   Crossing, its bound is 0: it may be paid, never charged: it takes lines of no fee and lines that pay it. `buy` and `sell` with no flag take
   both, and say so.
8. **What it costs, estimated** (section 10): the five scripts about 14,200 bytes against 26,828 for the ten (e), each
   stack below 185 (e); the live library 59 to 54 names; its genesis 71 to 64 outputs, its storage mass about 254,500
   to 229,000 grams at 11 KAS a copy (c), the least copy 7 to 6 KAS (c).
9. **What is not given**: section 11. A crossing order's number is also its ask if it comes to rest. (The first build
   let a part filled of the resting order, or a match split in two, write what rests as a younger output, so that a
   crossing order placed by hand could pay its own number and limit: closed by the corrections of review IR20, each rest
   carrying its order's first landing.)

## 1. What is built today (read at `ba21853`)

| What | As built | Where |
|---|---|---|
| A bilateral order (tag 26) | `blake2b(i9(26) + push(tpl) + push(owner) + nine numbers)`: direction 1 or 2 (11, 12 marked), left, price, margin, tip, counter margin, margin cap, min fill, expiry; a side in the position, facing a side in the position alone (RE-3) | `KpfOrderPlace.sil`, `docs/spec/forms.md` |
| An order of tag 32 | `blake2b(i9(32) + push(tpl) + push(owner) + push(sid) + the nine numbers)`; `sid` the reserve behind its side or nothing; direction 1 or 2 (faces a side in the position), 21 or 22 (may face a side behind), 10 more marked; a side in the position of tag 32 is always 21 or 22 | `KpfOrderPlaceBehind.sil` |
| The terms | 201 bytes (the book of no fee); 210 of a fee book (the 201 and `k`) | `bilateral.rs` (`FeeTerms`) |
| The books | three a market: 0, +k and -k, `k` the market file's `fee_book_bps` (1 bp); an order of another number refused unless `--force` | `bilateral_cmds.rs` (`market_books`), SWITCHES B.2 |
| The scripts | `KpfOrderPlace` 854 bytes (stack 66), `KpfOrderCancel` 1,370, `KpfOrderMatch` 3,089 (119, 25 arguments), `KpfOrderMatchHoldingFee` 3,248; `KpfOrderPlaceBehind` 948 (71), `KpfOrderCancelBehind` 1,457, `KpfOrderMatchBehind` 4,173 (129), `KpfOrderMatchBehindFee` 4,312, `KpfResTakeLeg` 3,612 (167), `KpfResTakeLegFee` 3,765 (174): 26,828 bytes | the pinned manifests (m); stacks of the docs named (m) |
| The exposure rule | an order that names a reserve shows its terms whole, rests 600 DAA before a take, is firm 1,200 DAA, asks the maintenance and no more; the reserve's output and every copy a take runs stood 20 DAA unspent; the firm end (cancel, refund at the expiry) runs in a copy of its book's match beside a copy of its book's take and its reserve, each 40 DAA unspent | `KpfResTakeLeg`, `KpfOrderMatchBehind.end`; EXPOSURE, IR9 and IR10 |
| The race copies | two copies at the genesis of each of the match of a side behind and its take, of both books (four scripts) | `bilateral_build::RACE_COPIES` |
| The fee a reserve pays | thirty days of it from the leg's clock held in the reserve's basis and the leg's floor, asked by the gate | `KpfResTakeLegFee`; `either::bound_of` |
| The clock | a fee leg counts from the later of the two orders' landings; the tool matches no fee order a day after it landed and gives a fee order a day's expiry | the fee twins; `either_cmds::FEE_CLOCK_AGE_MAX` |
| The exit's sale at a limit and offered sides | a side offered (`KpfOfferPlaceBilateral`, the exit's tickets) is taken by `buy`/`sell` at its effective entry; a fee leg's side carries its fee to its taker, which `buy` compares with its `--fee-bps` | `bilateral_cmds::trade_cmd`, `docs/DESIGN-EXIT-ONE.md` |
| The live library | 59 names; its genesis 71 outputs, 6,356 bytes, 254,523 grams at 11 KAS a copy; the least copy 7 KAS | `docs/DESIGN-RESERVE-SOUND.md`, "As built, the live library without the 171 family" |

So today a market has six books, not three: each fee number twice, once for orders of tag 26 (both sides in the
position) and once for orders of tag 32 (a side behind). An order of tag 26 never meets one of tag 32.

## 2. The number each order carries

`fee`, the tenth number of the order's state, after its expiry:

    blake2b(i9(32) + push(tpl) + push(owner) + push(sid) + i9(direction) + i9(left) + i9(price) + i9(margin) +
            i9(tip) + i9(counterMargin) + i9(marginCap) + i9(minFill) + i9(expiry) + i9(fee))

- **What it means.** What this side pays the other a day, in hundredths of a basis point of the match's price, a
  unit; below zero, what it is paid. A long's `fee` is the leg's `k`; a short's is `-k`. The tool's `--fee-bps N` is
  `fee = 100 N` (two places).
- **Resting**, it is the fee the order asks, exactly; **crossing**, the most it pays. One number is enough: a resting
  order trades at its own number as it trades at its own limit, and a crossing order at its number or better for it.
- **Bounds.** `|fee| <= 50,000` (FEE_MAX: 500 bp a day; 5,000 in the first build, section 14), and the unit's fee a
  match writes at most the market's limit over 200, as every script that reads a fee leg holds it. 0 is a number like
  any other: no fee asked, nothing paid.
- **Where it sits.** At the end, so that the nine numbers keep their offsets (direction 1, left 10, price 19, margin 28,
  tip 37, counter margin 46, margin cap 55, min fill 64, expiry 73) and the match and the take read the ten as one
  argument of 90 bytes (81 today). The tag stays 32: a library is new at every script change, and an order file of a
  library written before says no `fee` (section 9).

## 3. Which order rests

**The one whose output landed first**, read by the match: `OpTxInputDaaScore(j1)` of the long order and
`OpTxInputDaaScore(j2)` of the short one; at one DAA score, the long. Both are reads the match already makes (each
side's time and the fee's clock are the later of the two). Nothing in the transaction moves them: the two orders stood
before the match was built.

- **The fee written**: `k = fee_long` where the long rests, `k = -fee_short` where the short rests.
- **The condition**: `fee_long + fee_short >= 0`. Then the crossing order pays no more than its number (where the long
  rests, the short pays `-k = -fee_long <= fee_short`; the other way the same), and the resting order pays exactly its
  own.
- **The fee's clock** stays the later landing, which is the crossing order's.
- **What rests of an order** after a part is written again as a new output, which lands with the match. (As corrected
  by review IR20 it carries the first landing of the order it is a part of, an eleventh number, and the matches read
  that: the rest of this bullet is the first build's.) It is the
  younger of the two against an order that landed before that match: the rule reads outputs, not first placements, as
  the exposure rule's rest does (IR10-3). Section 11 says what this lets a crossing order placed by hand pay; carrying
  the first landing in the order's state would close it for 9 bytes more and is a question for the founder (13, 1).
- **The twelfth number, the seed** (build BIRTH: `docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH"). After `first`,
  `push8(seed)`: 8 bytes the owner chooses at its placement, under its signature (the tool draws them at random). A
  match makes each side's birth of that side's order's seed and the landing of the order's output, and writes the birth
  into what rests of the order as its seed, so two fills of one order are born apart. An order is 108 bytes of numbers
  where it was 99; an order of eleven numbers (a library written before) is refused with a sentence.

## 4. What the match writes

| The resting order asks | The leg | The count | Scripts that follow the position |
|---|---|---|---|
| 0 | 111 bytes, as `KpfOrderMatch` and `KpfOrderMatchBehind` write it | no flag | every no-fee script, as today: parts, merges, nets, marks |
| not 0 | 129 bytes: the 111, the unit's fee (`x |k| / 10^6`, split product, rounded down, signed as `k`) and its clock | `+ 2 MARK` (the flag) | the fee twins, as today |

- **The two switches stay.** A position has a fee or has none, and which is decided by the resting order's number, the
  one number the two orders agreed (the crossing order accepted it by its own).
- **A fee that rounds to nothing a unit** at the match's price (`x |k| < 10^6`) is refused, as today (SW-10: never
  raised to 1, never written as a no-fee leg the resting order did not ask). (As corrected by review IR20 the price is the
  resting order's limit: the pair is not matched. The first build:) The sender may choose another price within
  both limits, as it may today; the tool says the line cannot be matched at its limit.
- **A leg with a fee is an eighth of a leg's bound**, as today; a no-fee leg keeps the whole bound.
- **The prices promised** (183) and each side's time are as today.

## 5. The scripts: ten into five

| Script | From | What it does | Arguments | Bytes (e) | Stack (e) |
|---|---|---|---|---|---|
| `KpfOrderPlace` | `KpfOrderPlaceBehind` | places every order of tag 32 through a bilateral anchor; `sid` nothing or a reserve (the terms whole, 201 bytes, where it names one); a side in the position may be of direction 1 or 2 (it faces a side in the position alone, as an order of tag 26 did) or 21 or 22 (it may face a side behind); a side behind brings its leasts; `fee` within 5,000 in size | 17 | 980 | 72 |
| `KpfOrderCancel` | `KpfOrderCancelBehind` | its owner cancels an order that names no reserve; anyone refunds one from its expiry (a coin landed at or after it) or any after ninety days idle | 17 | 1,480 | 55 |
| `KpfOrderMatch` | `KpfOrderMatch` and `KpfOrderMatchHoldingFee` | two orders of tag 32 that name no reserve, each shown as its owner and its ten numbers (90 bytes), of one 201-byte template; the resting order by the two landings; `fee_long + fee_short >= 0`; the 183-byte position with the leg of 111 or 129 bytes and the flag where `k` is not 0 | 10 | 3,500 | 120 |
| `KpfOrderMatchBehind` | `KpfOrderMatchBehind` and `KpfOrderMatchBehindFee` | as built (a side or both behind, each reserve's take, the quiet copies, the firm end `end`), the order's ten numbers, the resting order and its fee, the leg of 111 or 129 bytes and the flag | 14 (`match`), 9 (`end`) | 4,450 | 140 |
| `KpfResTakeLeg` | `KpfResTakeLeg` and `KpfResTakeLegFee` | as built, the order shown by its ten numbers; the leg with the fee and its clock the match writes, or without where the fee is 0; thirty days of the fee held in the basis and the floor where the side it backs pays | 19 | 3,800 | 178 |

- **Retired**: `KpfOrderPlaceBehind`, `KpfOrderCancelBehind`, `KpfOrderMatchHoldingFee`, `KpfOrderMatchBehindFee`,
  `KpfResTakeLegFee`, their sources and artifacts deleted ("a rule that is replaced is deleted"). Tag 26 is retired:
  no script writes or opens it.
- **Why two matches and not one.** A match of a side behind runs the exposure rule's quiet on its copy (20 DAA unspent)
  and the firm end; the matches of two sides in the position, nine in ten by the founder's estimate, would hold every
  copy busy and starve the matches of a side behind. Two scripts keep two queues. Both read one order form.
- **How the take and the match still know each other** (RE-1): unchanged. The match holds the take's address; the
  take holds the order (tag 32, the reserve's owner, the reserve's id), which only `KpfOrderMatchBehind` (a side behind)
  and its firm end open: `KpfOrderMatch` opens no order that names a reserve (it hashes `push(32 zero bytes)` for both),
  and `KpfOrderCancel` cancels none.
- **`KpfOrderMatch` reads the orders as the match behind does**: an owner and 90 bytes each, numbers by slices, 10
  arguments where it has 25 today. Its stack should fall, not rise.

## 6. The book: one price axis

- **Ranking.** Price alone: asks from the lowest, bids from the highest; at one price the order that landed first (the
  one that would rest), an offered side before an order at one price in `buy` (as built: one transaction where an
  order and its match are two). The fee never enters the rank.
- **The fee beside the price, and the taker's filter.** A fee is a flow for as long as the position stands, and a price
  is paid once: the fee is not folded into the price, nor into the rank. Each line says its fee as its taker would pay
  it: "no fee", "you pay 1.00 bp a day", "you are paid 1.00 bp a day" (of an ask, the long's view; of a bid, the
  short's). **The taker filters by fee** (the founder's word of 8 December 2026, in place of an effective price over a
  holding period, which mixes the order): `book --fee-bps N` shows only the lines whose fee this side would pay is N
  basis points a day or less, N read as an order's number (below zero: only the lines that pay it at least that much;
  `--fee-max` is the network fee's cap of the commands that send); the default is 0, the same as a default order's
  bound (section 7), so a line that pays its taker shows, and how many lines are not shown is said. A slider in a later UI. Prices may then invert
  between fee levels (a lower price that asks a fee below a higher one of no fee): accepted.
- **Lines that cross.** Two lines that cross in price match where their numbers sum to 0 or more; otherwise the book
  shows them "crossed, fees apart: the long pays at most X, the short at most Y".
- **Offered sides and the exit's sale at a limit** stand on the same axis at their effective entry, as built; a side of
  a fee leg carries its leg's fee to its taker, said as its taker would pay it. Nothing of them changes on chain.
- **A reserve's order** stands on it with the others, its reserve named by its file and from when anyone may take it.

## 7. What a default order accepts

A default order (no `--fee-bps`) carries 0, and **pays nothing** (the coordinator's point of 8 December 2026, adopted:
it is this design). Resting, it asks nothing and the position is a no-fee position. Crossing, its bound is 0: it may
take a resting order that pays it, never one that charges it, so no participant pays a fee it did not ask for; one
it is paid comes only from a resting order that offered it. One number cannot say "no fee at all", and being paid is
never worse for its owner. (As corrected by review IR20-4, `buy` and `sell` with no flag take the lines of no fee
alone, and with `--fee-bps N` those within N either way: a line that pays the user makes a fee position. The first
build:) So `buy` and `sell` with no flag take the lines of no fee and the lines that pay the
user; a line that asks the user to pay is passed over and said, with the flag that takes it. A position where the user is paid is a fee position: parts
(183, P1) are not built for one, and a merge of it asks both signatures, as for every fee position (section 13, 2).

## 8. The tool

- **`order place`** (`--reserve FILE` or none; `--fee-bps N`, default 0; `--coins-only` faces a side in the position
  alone, by default an order may face either): one placement, `KpfOrderPlace`; the market file's books are not asked.
  An order with a fee number not 0 gets a day's expiry unless `--expiry` says otherwise (the clock, as built).
- **`order match`**: two orders that name no reserve by `KpfOrderMatch`; else `KpfOrderMatchBehind` with each
  reserve's take. The price is the resting order's limit (as corrected by review IR20, `--price` other than it is refused:
  no script writes another); the fee is the resting order's,
  said before it is sent, with which order rests and why.
- **`order cancel`, `order refund`**: `KpfOrderCancel`; an order that names a reserve ends in its match's firm end, as
  built.
- **`buy` and `sell`**: every crossing line of the market on one book, best first; at each, an order of the user's at
  that line's price **and fee** (its number exactly what the user pays there), its least fill all of it, and at once
  the match; with `--fee-bps N`, lines whose fee for the user is N or less either way, else (no flag) of no fee alone
  (review IR20-4); an order behind a reserve too, from its rest's end (review IR20-6).
- **`book`**: one book a market, ranked by price alone; `--fee-bps N` (0 by default) shows the lines whose fee the taker
  would pay is N or less; the market file's `fee_book_bps` is read no more, and `book` says
  once that it is not.
- **The loop's `take` job** (the exposure rule's taker): its crossing order carries minus the reserve order's number,
  so that the reserve's order rests and its own fee is written; one match and one take, two copies of each.
- **The Indexer** (`registry sync`): an order placed shows its ten numbers; a match is rebuilt from both orders'
  numbers and landings (the resting order and the clock); a trade line says the fee written.

## 9. What changes for what was written before

- **Positions**: nothing. The forms are byte for byte today's; every script that follows a position is unchanged.
- **Orders**: an order of tag 26, and one of tag 32 of nine numbers, stand in a library written before; this build
  compiles none of the order scripts that open them. Their files say no `fee`: the tool reads them as of a library
  written before and says so, and sends nothing for them; they are cancelled with the tool of their build, or refunded
  by anyone after their expiry (or ninety days) with it.
- **Libraries**: a new library (54 names). One written before is read as before (its names, `bilateral_lib_check`);
  its positions are served where their scripts are this build's (they are), its orders are not.
- **Market files**: unchanged; `fee_book_bps`, where a file has it, is not read (the id never hashed it).
- **Folders**: the terms files of fee books (210 bytes) are passed over.

## 10. The budget

| | Today | One book (e/c) |
|---|---|---|
| Order scripts | ten, 26,828 bytes (m) | five, about 14,200 (e) |
| Deepest stack | 174 (`KpfResTakeLegFee`, m) | about 178 (`KpfResTakeLeg`, e), of 230 |
| Live library names | 59 | 54 |
| Genesis outputs (the change; one copy each; a second `KpfPriceCite`; second copies of the race scripts; three more of each of the two of `FOUR_COPIES`) | 71 (m) | 64: 54 + 1 + 2 + 6, and the change (c) |
| Storage mass at 11 KAS a copy, of 500,000 | 254,523 (m) | about 229,000: 63 copies at 3,636 grams (c: `4 x 10^12 / 1.1 x 10^9`) |
| The least copy (`bilateral_lib_copy_least`: outputs by its rule `x 4 x 10^12 / 450,000`, up to a KAS) | 7 KAS (71: 6.31) | 6 KAS (64: 5.69) (c) |
| KAS locked by the genesis at the least copy | 70 x 7 = 490 | 63 x 6 = 378 (c) |
| A match of two sides in the position | 4,577 bytes (m, `bilateral_step1`) | about the same: 15 arguments fewer, 180 bytes of two orders' numbers more (e) |

The race copies: two of `KpfOrderMatchBehind` and two of `KpfResTakeLeg` where today two of each of four serve two
books apart. Every match of a side behind now queues on the same two copies of each; `library copy` writes more.

## 11. Safety

1. **Who could pick the fee in its favour.** Nobody at the match (as corrected by review IR20, nor the price: the
   resting order's limit, by first landings): the sender picks which two orders (and, in the first build,
   the price within both limits: SW-4, unchanged), and the script reads the fee from the resting order alone, by
   landings nobody in the transaction moves. SB-11's "the band is sold to the sender" does not arise: there is no band
   to sell, one end of it is written.
2. **The crossing order's number is a quote too.** (The part of this point after its first sentence is of the first
   build, closed by review IR20: a rest carries its order's first landing.) An order that fails to match at once becomes a resting order at its
   own number. And a part filled of the resting order, between a crossing order's landing and its match, writes what
   rests as a new, younger output: against it the crossing order rests, and its own number is written. A crossing
   order whose number equals the level's pays the same either way; one placed by hand with a looser number may pay
   that number, to the resting order's owner (who may have filled the part itself). The tool places every crossing
   order (`buy`, `sell`, the loop's `take`) at the level's price and fee; `order place` says that a number is what the
   order pays if it rests. The same holds of the price today, and wider (SW-4: the sender picks any price within both
   limits). Closed by carrying the first landing (13, 1).
3. **Races between two crossing orders.** The first match to land takes the resting order and writes its fee; the
   other is a double spend, built again against what rests, where 2 applies.
4. **A tie.** Two orders that land at one DAA score: the long rests. An order placed after seeing another in the
   mempool and landing beside it in one block takes the tie only where it is the long; it still meets the other's
   number as a bound.
5. **The exposure rule.** Unchanged in every rule: an order that names a reserve shows its terms whole (now 201 bytes
   always) and its number in its placement's arguments, rests 600 DAA, is firm 1,200, asks the maintenance; the copies
   and the reserve stand quiet. Anyone who takes it places an order that lands later, so the reserve's order rests and
   its own number is written: a reserve cannot be drained through a fee any more than through a price, and its owner's
   friend meets the same number as anyone. Where the reserve's order crosses an older order, it pays that order's
   number, which is within its own.
6. **The thirty days held.** The take holds them where the side it backs pays, as `KpfResTakeLegFee` does: the fee
   and its clock are the match's, held to by the one position output both check.
7. **SW-1.** The merged scripts write no-fee positions through new code: accepted, to be reviewed.
8. **Two orders crossed and apart.** Two orders that cross in price and whose numbers sum below 0 stand until one is
   cancelled; neither is harmed, and the book says it.

## 12. Tests planned

- `crates/kpf-protocol/tests/auditOB_one_book.rs` (engine): a resting no-fee order taken by a fee-willing crossing
  order, and the reverse; a resting fee order refused by a crossing order whose bound is short by one; the fee written
  is the resting order's, never the sender's choice; the landing decides who rests, a tie to the long; each cell (both
  in the position, one behind, both behind) matched across fee numbers; a zero fee writing a no-fee position; every
  line a sompi off refused; sizes and stacks.
- `crates/kpf-cli/tests/one_book_cli.rs`: `order place --fee-bps`, `book` as one book, `buy`/`sell` across fee numbers,
  the market file's books not read.
- Every test that assumed three books or a fee template, turned to the one book.

## 13. For the founder

1. **Carry the first landing** (built: As built, the corrections of review IR20) in the order's state (9 bytes more: placement writes nothing, a match writes the first
   landing into what rests), so that a part never changes which order rests. Recommended: yes, at the next rebuild of
   the order scripts; not in this one, where the tool's crossing orders make it moot.
2. **A default order may be paid.** Recommended: keep (section 7); the alternative, a default that refuses being paid,
   needs a second number.
3. **The price at the resting order's limit** (built with 1), as the fee is (closes SW-4 on chain). Recommended: yes, in the same
   rebuild as 1.
4. **Two race copies** of each of the match behind and its take. Recommended: keep two, measure on testnet-10.

## 14. The fee's bound raised (the founder's word of 8 December 2026)

A thin market may have to pay for liquidity: the most an order's number says goes from 5,000 (50 bp a day) to 50,000
(500 bp a day, a twentieth of the price a unit; 1,825 % of it a year, simple).

- **Where it is held.** `KpfOrderPlace`, `KpfOrderMatch` and `KpfOrderMatchBehind` (FEE_MAX 50,000), the model
  (`bilateral::FEE_K_MAX`) and the tool (`--fee-bps` up to 500). The reserve-backed commands (`bid place`, the backed
  `buy` and `sell`) keep 50 bp: their form is not the one book's.
- **No position script moves.** Every script that reads a fee leg (`KpfBiAnswerRowHoldingFee`, `KpfBiNetHoldingFee` and
  their twins, the marks' apply and its companion, the closes, the liquidations, the settle job's) holds the unit's
  fee to the market's limit over 200 and the leg's size to an eighth of a leg's bound, `(MARGIN_MAX / limit - 1) / 8`
  units of the scale. A leg of `n / scale <= B` units, `B = (MARGIN_MAX / limit - 1) / 8`, has up to `(B + 1) scale - 1`
  base units (review IR20-5), so its fee a day is at most `(B + 1) limit / 200 <= (MARGIN_MAX + 7 limit) / 1,600`. Both
  matches write a fee leg only on a market whose limit is `PRICE_CAP` (10^14 sompi, a million KAS a unit, the most the
  tool writes) or below, so every leg with a fee, merged or netted later, is of such a market: its fee a day is within
  0.061 % of `MARGIN_MAX / 1,600` (1.00061 times it at `PRICE_CAP`), 1,000 days of it at most 0.6254 `MARGIN_MAX`
  (`2^60 - 1`), and every sum it enters (six legs, 3.753 `MARGIN_MAX`; a fee beside a margin; thirty days beside a basis)
  stays below `8 MARGIN_MAX`, `i64::MAX`. (Above a ninth of `MARGIN_MAX` the size bound alone allowed up to eight times
  `MARGIN_MAX / 1,600` a day, and two such legs passed `i64::MAX` after 800 days unpaid: refused now.) A unit's fee up to the limit over 20 would take each bound tenfold: the size bound would
  have to be an eightieth in some ten scripts and every sum proved again. Not done.
- **So each match holds the unit's fee to the limit over 200** (one `require`; in the model `unit_fee_held`): 500 bp a
  day is written at a price at most a tenth of the market's limit; above it, the most a match writes is the limit over
  200 a unit (`max_fee_at`; at the limit itself 50 bp, as before). On the reference market (a limit of 10^14 sompi,
  a million KAS a unit) that is every price to 100,000 KAS. A pair whose resting number does not fit at the match's
  price is refused by the model and by the script; `order place` warns where the number cannot be written at the
  order's own limit.
- **Overflow at the extremes** (|fee| 50,000, the price at the market's limit, the most units, 1,000 days), checked:
  the split product `(x / 10^6) k + ((x % 10^6) k) / 10^6` is at most `MARGIN_MAX / 20`, its second part below
  `2^36`; the unit's fee is then held as above, so every later product and sum is what it was at 50 bp. The model
  multiplies in i128 where a product could pass i64.
- **The thirty days held where a reserve pays.** `KpfResTakeLeg` adds thirty days of the fee to the reserve's basis
  where the side it backs pays, and the gate asks them beyond the leg's floor: 15 % of the leg's notional at 50 bp,
  150 % at 500. A reserve backs a side that pays the most only with about 1.6 times the leg's notional; at the bound
  (thirty days of `MARGIN_MAX / 1,600`) the sum stays within `MARGIN_MAX`. Kept as built; a shorter hold is the
  founder's (As built, "For the founder", 5).
- **The payer is told the year.** Above 10 bp a day, before it signs, the tool says the fee also as a simple share of
  the price a year (a day's times 365: 36.5 % at 10 bp, 1,825 % at 500): `order place`'s HOLDING FEE line and the one
  book's note on `order place`, `buy` and `sell`.

## As built (8 December 2026)

Built at branch `par/onebook` from `c965403` (this page's design), with no node; section 14 (the fee's bound raised to
500 bp a day, the payer told the year, `book --fee-bps`) in the same pass. `docs/PRINCIPLES.md` holds over this
section. Marks: **(m)** measured by the tests named; **(c)** computed here.

### What was built

| Script | Before (bytes, deepest stack of 244) | After (m) | What changed |
|---|---|---|---|
| `KpfOrderPlace` | 854, 66 (tag 26); `KpfOrderPlaceBehind` 948, 71 | 987, 74 (985 at 50 bp) | the one placement: tag 32, `sid` or nothing, ten numbers, the fee within 50,000 in size (5,000 before the raise, section 14); a side in the position may be 1 or 2 (it faces a side in the position alone) or 21 or 22 |
| `KpfOrderCancel` | 1,370 (tag 26); `KpfOrderCancelBehind` 1,457 | 1,513, 83 | the one cancel and refund of an order that names no reserve, the fee in its state |
| `KpfOrderMatch` | 3,089, 119 (25 arguments); `KpfOrderMatchHoldingFee` 3,248 | 2,887, 91 (10 arguments; 2,864 at 50 bp) | two orders of tag 32 that name no reserve; the resting order by the two landings; its fee written, a leg of 111 bytes where it is 0 and of 129 with the flag where not |
| `KpfOrderMatchBehind` | 4,173, 129; `KpfOrderMatchBehindFee` 4,312 | 4,394, 115 (4,371 at 50 bp); its firm end 47 | the same rule on the 249 form; one take; the ranges in a block; both matches hold the unit's fee to the limit over 200 (section 14) |
| `KpfResTakeLeg` | 3,612, 167; `KpfResTakeLegFee` 3,765, 174 | 3,771, 166 | the fee and its clock always shown (nothing and nothing of a leg of no fee); thirty days held where the side it backs pays |
| In all | ten scripts, 26,828 bytes | five scripts, 13,552 bytes (m, `auditOB_one_book::ob_8_sizes_and_stacks`; 13,504 at 50 bp) | |

`KpfOrderPlaceBehind`, `KpfOrderCancelBehind`, `KpfOrderMatchHoldingFee`, `KpfOrderMatchBehindFee` and
`KpfResTakeLegFee` are deleted with their artifacts; `contracts/artifacts/bilateral/` holds eighteen scripts,
`contracts/artifacts/either/` twenty-six. Every script that follows a position is byte for byte as it was.

**The model** (`bilateral.rs`, `either.rs`): `BilateralOrder` and `EitherOrder` carry `fee`, the tenth number; an order of
a side in the position hashes as tag 32 with a reserve of nothing (`BilateralOrder::hash` is `EitherOrder::of_side`'s),
so the two Rust types are two views of one state (`EitherOrder::in_position`). `fee_written` (the resting order's
number, refused where the two sum below nothing), `long_rests`, `unit_fee` and `fee_k_of` replace `FeeTerms`;
`bilateral_match_at` and `either_match_at` take the two landings (`bilateral_match` and `either_match` without them take
one DAA score: the long rests). `BilateralOrder::way_facing` writes 21 or 22. The file of an order of a library written
before (nine numbers) is refused with a sentence that says so.

**The builders**: `bilateral_place` places through `KpfOrderPlace` (an order of a side in the position, its terms'
hash shown); `bilateral_match` reads the two landings from the orders' `OLive`; `match_behind` and `match_behind_adding`
take the fee from the orders (`match_behind_fee` and `match_behind_fee_adding` are gone); `eb::MATCH_BEHIND` names the
match and the take of every firm end; `RACE_COPIES` is the match and the take, two of each.

**The tool**: `order place` writes the order's number (`--fee-bps`, 0 by default) and faces either by default (31 or 32
marked; `--coins-only` 11 or 12), says the one book's sentence before it signs, gives an order with a number a day's
expiry unless told otherwise, and reads no fee book (`fee_book_bps` of a market file is said to be read no more);
`order match` reads either file of an order, sends two sides in the position to `KpfOrderMatch` and the rest to
`KpfOrderMatchBehind`, takes the resting order's limit as the price (the long's at one DAA score, where it refused
before) and says the fee written and why (`fee_said`); `buy` and `sell` rank every crossing order of the market by price
then landing, take with no `--fee-bps` the lines of no fee and those that pay the user, and place each crossing order at
the level's price and fee; `book` ranks price then time, says each order's number and its fee as its taker pays it,
says two orders that cross in price and not in fee (`CROSSED, FEES APART`), and shows only the lines whose fee their
taker would pay is at most `--fee-bps` (0 by default, so a line that pays its taker shows; below zero only the lines
that pay it at least that much; how many are not shown is said: the founder's word, section 6). The loop's `take` job places its
crossing order with the reserve order's number turned (the reserve's order rests: its fee is written) and runs one match
and one take. The Indexer reads every placement of `KpfOrderPlace` (an order of a side in the position a bilateral
order's file, one that names a reserve this form's), rebuilds a match of two sides in the position at its two orders'
landings (each order resting in turn where one landing is searched for) and a match of a side behind at the fee and
clock its takes show, and writes each trade's fee (`"fee"`, the unit's fee a day, signed) where it wrote the book's `k`.

### Departures from the design, and why

- **`KpfOrderMatch` reads each number inline.** Its first writing through a helper (`iAt`) at the entry's top asked
  241 of the 244 places where both orders rest a part: a helper's arguments stay on the stack until the block that
  called it ends. Read inline, and each helper's call in a block of its own, it asks 91 (119 as built before, with 25
  arguments) and is 2,864 bytes, not the 3,500 estimated; `KpfOrderMatchBehind`'s ranges in a block took it from 129
  to 115.
- **The take is always shown the fee and its clock**, both nothing for a leg of no fee (two arguments where the
  no-fee take had none): one take, one argument list.
- **`order place` faces either by default** (31 or 32 marked), so that every order of a side in the position meets
  every other order of the book; `--coins-only` keeps 11 or 12. `--takes-behind` still writes the 249 form's file of
  such an order; both files are read wherever an order is.
- **At one DAA score `order match` takes the long's limit** and the long's fee, where it refused before.
- **The book filters by fee** (`--fee-bps`, the founder's word of 8 December 2026; section 6): no effective price is
  shown. It was `--fee-max` in the first build; that name is the network fee's cap on every command that sends, so the
  filter takes an order's name and meaning. A default order pays nothing (section 7; the coordinator's point, which is this design).
- **The Indexer's trade line says `"fee"`**, the unit's fee a day written (signed), where it said the book's `k`.

### Pins, old to new (m)

These numbers are after the merges with the integration head (`push/clean` at `0fb2650`: marks with both sides behind
and their companion `KpfResSettleBilateral`, the corrections of reviews IR16 and IR17; then at `293b0cf`: parts on the
249 form) and the fee's bound raised to 500 bp a day (section 14); "Before" is that head's. The ids at 50 bp, after the
merges: the 183 manifest `5f1d52f8`, the 249 `824d3b19`, all 55 `ce2ab17e`, the genesis `ed9f7462`, the registry
`f0a7c3fd`; of the list written before all 119 `9ccf6e55`, its genesis `69d404f7`, its registry `e900d5b5`.

| What | Before | After | Where |
|---|---|---|---|
| The 183 manifest | `d159e22c` | `e787a2b8` | `bilateral_step1`, `bilateral_step2`, `bilateral_legs`, `bilateral_fee`, `bilateral_offer` |
| The 249 manifest | `8aa0108b` | `6a654763` | `either_engine` |
| The default and 171 manifests | `a240b3ef`, `c13cce4d` | unchanged | |
| The live library's names | 60 | 55 (the five order scripts out, the companion in) | the tests above, `auditT39_either` |
| The live library: first scripts, all | first 29 `3bc45c9c`, all 60 `bfe23f9d` | first 28 `69e6ba0b`, all 55 `4ef22869` | `either_engine` |
| The genesis at 11 KAS a copy | `c0fcfbd9`: 72 outputs, 6,443 bytes, 258,159 grams | `28e299f3`: 65 outputs, 5,834 bytes, 232,706 grams | `either_engine` |
| The registry of four anchors | `6dd6160c` | `f8e6ee79` | `either_engine` |
| The least copy, and the genesis at it | 7 KAS, 405,695 grams | 6 KAS, 426,625 grams | `either_engine`, `bilateral_fee`, `bilateral_offer`, `bilateral_legs` |
| A library written before (the list `bilateral_lib_names_before`, without the companion) | 124 names: first 94 `a73f26a5`, all `dbd024ef`; genesis `7bbabae2` (12,011 bytes, 490,874 grams), registry `56619350` | 119: first 93 `a1d71d78`, all `51c8bf9d`; genesis `c181b0ba` (11,402 bytes, 465,419 grams), registry `5eefe808` | `either_engine` |
| A placement of an order of a side in the position | 1,904 bytes | 2,069 (the script 131 bytes more; the reserve and the fee among its arguments) | `bilateral_step1` |
| A match of two sides in the position | 4,577 bytes | 4,487 | `bilateral_step1` |
| A match of two sides behind, both resting a part | 16,707 bytes (review IR10) | 17,301 | `auditOB_one_book` |
| The five scripts' bytes and stacks | above | above | `auditOB_one_book::ob_8_sizes_and_stacks` |

The genesis: 65 outputs, the change and 64 copies (55 names, a second `KpfPriceCite`, a second copy of each of the
match of a side behind and its take, three more of each of `KpfStmtDisputePoint` and `KpfBiState`); 232,706 grams of a
block's 500,000 at 11 KAS a copy (c: 64 x 3,636, less the inputs'); the tool's least copy 6 KAS (65 outputs by its
rule: 5.78, up to a KAS), 64 x 6 = 384 KAS locked by the genesis at it (71 x 7 = 497 on the head). On `par/onebook`
alone, before the merge: 54 names, 64 outputs, 5,747 bytes, 229,070 grams, the genesis `8acb7067`. `cargo run -p kpf-artifacts --
check` says "pinned artifacts match a fresh compile".

### Tests

- `crates/kpf-protocol/tests/auditOB_one_book.rs`, 9 tests: `ob_1` a resting order of no fee taken by one willing to
  pay 3 bp (no fee written: a 111-byte leg, no flag) and a resting order that pays 1 bp taken by one of no fee (its fee
  written, 129 bytes, the flag); `ob_2` a resting short asking 1 bp refused by a crossing long whose bound is 0.99, by
  the model and by `KpfOrderMatch` and `KpfOrderMatchBehind` where the sender forges it, taken at 1.00; `ob_3` the
  sender's fees forged within the band, the crossing order's number and no fee at all, each refused, the resting
  order's taken, behind a reserve too (the take refuses the forgery with the match); `ob_4` the same two orders at
  three landings: the long first, the short first, a tie (the long rests), each position refused at the other's;
  `ob_5` each cell across fee numbers: both in the position, A behind (the reserve pays: its basis takes thirty days of
  the fee), B behind (the reserve is paid: nothing held), both behind; `ob_6` a resting 0 writes a position of no fee
  in both forms, and a fee that rounds to no sompi a unit is refused, also where the sender writes it as no fee; `ob_7`
  every line of `KpfOrderMatch` a sompi off (the margins, the counter margins, the prices promised, the fee, its clock,
  the count, a side's time, the rests' margin, fee and units) and the fee, its clock and the count of
  `KpfOrderMatchBehind` and its take, each refused, and a take shown no fee beside a match of a fee; `ob_8` the sizes
  and the deepest stacks, pinned; `ob_9` the bound (section 14) on a market whose limit is 100 KAS a unit: 50,000
  either way placed, 50,001 refused by the model and by `KpfOrderPlace`; at 10 KAS (a tenth of the limit) 500 bp
  matched by both matches, the unit's fee the limit over 200 exactly, a reserve paying it holding 150 KAS of thirty
  days on 100 KAS of notional; at 11 KAS 500 bp refused by the model and by both matches where the sender forges it,
  45,454 (the most that fits) matched.
- `crates/kpf-cli/tests/one_book_cli.rs`, 4 tests: orders of every fee number crossing (`order place --fee-bps`, its
  sentence, its expiry of a day, direction 31; `order match` saying which order rests and the fee written; two that sum
  below nothing refused; `show`); `book` as one book (ranked by price alone, at one price the one that landed first;
  `--fee-bps` 0 hides the line that asks its taker 1 bp and says so, `--fee-bps 1` shows it; a line that pays its
  taker shows at 0, and `--fee-bps -1` shows only the lines that pay at least 1 bp; `--fee-max` refused; `CROSSED,
  FEES APART`; a market file's `fee_book_bps` read no more); `buy` with no `--fee-bps` taking a line that pays it and
  passing over one that charges it, its crossing order at the level's fee; `order place --fee-bps 500` placed and its
  payer told 1825 % a year before it signs, 500.01 and -500.01 refused, 10 bp told no year and 10.01 told 36.5365 %, a
  side that is paid told none.
- Turned (kpf-protocol, by its tests only, no source changed by them): the fee books to fees on orders in `exposure`,
  `auditIR10_ir9`, `auditIR15_fee_mark`, `auditIR7_rebuildD`, `auditM2_fee_mark`, `either_engine`, `auditIR16_part`,
  `bilateral_fee`, `auditT38_bifee` (its "201 and 210 never meet" is now "an order of no fee and one of a fee meet on
  one book"), `bilateral_fee_model` (the fee the order's tenth number); what is now true in `either_engine`
  (`forms_apart`, `fee_forms_apart`), `either_model` (`refusals`), `bilateral_legs` (no `g`: an order shown with its
  mark turned is refused); the arguments' places in `bilateral_step1`, `auditT28_bilateral`, `bilateral_legs`; `fee: 0`
  on every order literal; the retired names everywhere. kpf-cli: the library's line (54 scripts, 6 KAS) in every test
  that writes one; `fee_cli`, `either_cli`, `indexer_cli` (the market's 201 bytes, each order's number on `book`, the
  trade's `"fee"`), `auditIR9_exposure_cli`, `auditIR10_cli` (one pair of race copies, 6 KAS), `bilateral_cli` (a tie:
  the long rests), `bilateral3_cli` (direction 31 by default), `either_watch_cli` (the in-position order read from the
  chain is a bilateral order's file).
- Turned at the merges with the integration head: `auditM3_both_behind`, `auditIR17_both_behind`,
  `auditP2_part_behind` and the command line's `auditM3_both_behind_cli`, `auditIR17_cli` and `parts_behind_cli` (the
  fee on each order, the long `k` and the short `-k`; `KpfOrderPlace`; one match and one take, two copies), and the
  loop's two unit tests of marks with both sides behind (an order's fee, 0); `bilateral_step1`, `bilateral_fee`,
  `bilateral_fee_model` at the raised bound (50,000 taken, 50,001 refused).
- Counts (m), each binary run alone, after the merges and the fee's bound: kpf-protocol, 87 test binaries, 794 tests
  (765 on this branch alone, 8 of them `auditOB_one_book`'s, now 9), and its library's 10; kpf-cli, 42 test binaries,
  179 tests (169 on this branch alone, 3 of them `one_book_cli`'s, now 4), and its library's 77; all pass. The
  binaries that ask the feature `legacy` (40 of kpf-protocol, 15 of kpf-cli) are not built without it, as before.
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditOB_one_book` and `CARGO_BUILD_JOBS=2 cargo test
  --jobs 2 -p kpf-cli --test one_book_cli`.

### What is not built

- (Built since, by the corrections of review IR20 below: the first landing carried in what rests of an order (13, 1),
  and the price fixed at the resting order's limit on chain (13, 3).)
- Orders of a library written before 8 December 2026 (tag 26, or tag 32 of nine numbers): their files are refused with
  a sentence; they are cancelled with the tool of their build. A fee book's 210-byte terms are refused likewise.
- `order refund` at the command line of an order of the 249 form's file (the loop's crossing orders): `KpfOrderCancel`
  serves it, and its owner cancels it; `order refund` refunds an order `order place` wrote.
- No node run: nothing of this was sent to testnet-10.
- SW-1: the merged scripts write positions of no fee through new code; to be reviewed.

### For the founder (each with a recommendation)

1. **Carry the first landing in what rests of an order**: built (As built, the corrections of review IR20).
2. **The price at the resting order's limit on chain**: built with 1 (the same).
3. **Two race copies** of the match of a side behind and of its take, where before two of each of four served two books
   apart: every match of a side behind now queues on the same two of each. Recommended: keep two at the genesis on
   testnet-10 and measure there (`library copy` writes more).
4. **Settled (8 December 2026)**: `book` filters by `--fee-bps N`, the same name and meaning as `buy`'s, `sell`'s and
   an order's; `--fee-max` stays the network fee's cap in KAS on every command that sends.
5. **The thirty days held at 500 bp a day** (section 14): a reserve that backs a side paying the most holds 150 % of the
   leg's notional beyond its floor. Recommended: keep thirty days now; at the loop's settle job's next rebuild, hold the
   lesser of thirty days and the days that make 15 % of the notional (three days at 500 bp, thirty at 50 bp or less),
   with the job paying the fee out at least that often. A new rule: not built.

## As built, the corrections of review IR20 (9 December 2026)

Built at branch `par/ir20` from `0459273` (review IR20, `docs/audit/REVIEW-IR20-one-book.md`), with no node. The
founder's direction stands: one book a market, any fee number up to 500 bp a day either way, the resting order sets the
fee, `book --fee-bps` filters. Decisions 1 and 2 of "For the founder" are built together; decision 5 (the thirty days
held) is weighed and not built. `docs/PRINCIPLES.md` holds over this section. Marks: **(m)** measured by the tests
named; **(c)** computed here.

### Each finding and how it was closed

| Finding | Closed by | Numbers |
|---|---|---|
| IR20-1 (medium): a match in parts, or a self-fill of a resting order from a second key, moved which order rests, so the crossing order's number and limit were written | Decision 1 on chain: an order carries an eleventh number, `first`, its first landing. `KpfOrderPlace` writes 0 (the order's own output lands first); a match writes into what rests of each order the landing of the order it is a part of (its `first` where above zero, else its input's `OpTxInputDaaScore`). Both matches compare first landings (the long at one DAA score), so the two rests of a match, which land at one DAA score, keep the order of their orders. The fee's clock and each side's time stay the later of the two outputs' own landings; the exposure rule's rest of 600 DAA stays the output's own (IR10-3: a part waits again). The tool's `order match` takes its default price and its fee by first landings and refuses another `--price` | (m) ten units, a short resting at 10 asking 1 bp, a long crossing at 10.10 paying at most 3: split (one unit, then nine), the nine are written at 10 KAS and 1 bp, 0.009 KAS a day, as one match of the ten (before: 10.10 and 0.02727 KAS a day); the long's number and limit refused on the nine by the model and, forged, by `KpfOrderMatch`. A self-fill of a resting long from a second key: what rests of it carries its first landing, it still rests, and the crossing short pays the long's 1 bp, not its own 3 |
| IR20-3 (low), with SW-4: the sender picked the price within both limits, and the unit's fee followed it | Decision 2 on chain: both matches hold `x` to the resting order's limit (`require(x == rp)`); the crossing order's limit is only the worst it takes. The model refuses any other (`match_price`) | (m) a short resting at 10 asking 500 bp, a long crossing at 10.10: 10 KAS written (0.5 KAS a unit a day); 10.10 refused by the model and, forged, by `KpfOrderMatch`. The sender picks the units alone |
| IR20-2 (medium): the exposure rule's taker judged a reserve's order by its price alone, and `buy` and `sell` took none | The loop's take job judges an order behind a reserve by its price and its fee together (`off_market`, `worth_of`): what a unit is worth to its taker is the price's gain at the market and one day of the fee (`TAKE_FEE_DAYS`), what the reserve's side pays the taker a day or less what the taker pays it, against the tolerance and `--margin-bps`. It takes one worth more, at its limit (the price every match of it writes), sized to `--take-budget`; it says every round each order of a reserve it faces that it passes over, and why. A take whose fee the taker is paid is held a day (`TAKE_HOLD_DAA`, the day its worth counted, collected) before the loop closes it at the next time of the grid; any other is closed at the next time of the grid as before. No trade at the market's price and no take short of the limit is placed any more (decision 2 writes no such price). `buy` and `sell` take an order behind a reserve as any line within the user's price and fee bounds, from its rest's end (600 DAA after it landed), its reserve's file in `--dir` and the copies of `KpfOrderMatchBehind` and `KpfResTakeLeg` in `--scripts`: an order of the user's at its price and fee, its least fill all of it, then the match of a side behind with the reserve's take; before its rest's end, or where the take asks coins brought into the reserve, it is passed over and said | (m) A faces B's reserve R (300 KAS); the market at 10. B's long 10 at 10 paying 500 bp a day: worth 5.00 % a unit over a day, beyond the band (the tolerance and 16 bp): A's crossing order short 10 at 10 placed, matched at the rest's end, and held a day (5 KAS a day). B's long 10 at 10.30 charging its taker 500 bp: 3 % of price against 5.15 % of fee, worth -2.15 %: passed over, said. B's long 10 at 10, no fee: worth 0.00 %, passed over, said |
| IR20-4 (low): a default `buy` or `sell` became a fee position by taking a line that paid it a hundredth of a basis point | `trade_takes`: with no `--fee-bps`, only lines of no fee; with `--fee-bps N` (N not below zero), lines whose fee is N or less either way; below zero, as an order's number, lines that pay at least that much. Passed lines are said with the flag that takes them (`trade_fee_passed`); the help says it. The chain is unchanged (one number cannot say "no fee at all"): an order placed by hand may still be crossed into a fee position | (m) a short at 10 paying 0.01 bp: a default `buy` passes it over ("it pays you 0.01 bp a day, which makes your position a fee position ... `--fee-bps 0.01` takes it"); `buy --fee-bps 0.01` takes it; a line asking 0.02 bp is beyond `--fee-bps 0.01` either way |
| IR20-5 (low): section 14's proof ignored that a leg reaches a scale less one above the size bound, so at limits above a ninth of `MARGIN_MAX` a leg's fee a day reached eight times the proof's | Both matches write a fee leg only where the market's limit is `PRICE_CAP` (10^14 sompi, the most the tool writes) or below (`require(pm <= PRICE_CAP)` beside the size bound, where `k` is not 0); the model refuses it (`fee_cap_refused`). Every fee leg is then of such a market, merged and netted later too. Section 14's proof corrected in place | (c, m) at a limit of `PRICE_CAP` a leg's fee a day is at most `(MARGIN_MAX + 7 PRICE_CAP) / 1,600`, 1.00061 times `MARGIN_MAX / 1,600`; 1,000 days of it 0.6254 `MARGIN_MAX`, six legs 3.753; a fee leg at a limit of `MARGIN_MAX` refused by the model and, forged, by `KpfOrderMatch`, the same market's leg of no fee matched |
| IR20-6 (low): `buy` passed over a reserve's order without a word, which `book` ranked first | `buy` and `sell` take it (IR20-2) or say why not; `book` marks every line `buy` or `sell` at the same `--fee-bps` would not take, `NOT TAKEN`, with why: its fee (`trade_takes`), or an order behind a reserve before its rest's end (from `--daa` or `--now`) or whose reserve's file is not in the folder | (m) R's short 4 at 9.25 (landed 30,200) and C's short 4 at 10: `book --daa 30500` marks R's line "taken from DAA 30800"; `buy` at 30,500 passes it over, said, and buys C's at 10; at 30,900 it buys R's 4 at 9.25, a position of 249 bytes |
| IR20-7 (low): what the tests did not show | The tie made by real matches (two orders landed at one DAA score, then their rests, which carry one first landing: the long rests both times); a split and a self-fill; the take job with fee orders; `buy` and `book` with a reserve's order; the take's stack pinned on every path run | (m) the take's deepest stack: 166 reading no other row, 169 reading one, two or three other rows (with a fee the reserve pays, both orders resting a part), 166 with both sides behind |

The model (`bilateral.rs`, `either.rs`): `BilateralOrder` and `EitherOrder` carry `first`, the eleventh number;
`first_landing`, `match_price` and `fee_cap_refused` are new; `bilateral_match_at` and `either_match_at` take the two
outputs' landings and decide by first landings, refuse any price but the resting order's limit and any fee leg above
`PRICE_CAP`, and write each rest's first landing. An order's file of ten numbers (a library written before) is refused
with a sentence. The builders show `KpfOrderCancel` the first landing; a placement with one is refused. The watch and the
Indexer rebuild a match of two sides in the position at its two orders' landings (`match_found`: both known; one known,
the other at it, before it or searched a day after it; both known and fitting nothing, from a day before the later,
each order in turn), and a match of a side behind at the landings known, else by the limit the price is and the fee
the takes show; of what they make, only what fits an output of the transaction is kept.

### Bytes and stacks (m)

| Script | Before (bytes, deepest stack of 244) | After (m) | What changed |
|---|---|---|---|
| `KpfOrderPlace` | 987, 74 | 1,000, 76 | writes the first landing, nothing (`i9(0)` at the state's end) |
| `KpfOrderCancel` | 1,513, 83 | 1,603, 87 | is shown the first landing (an argument more) and hashes it |
| `KpfOrderMatch` | 2,887, 91 | 3,029, 93 | the orders of eleven numbers (99 bytes); each one's first landing read (not below zero) and carried into its rest; the resting order by first landings, its fee and its limit written (`x` held to that limit; `x > 0` follows from the limits); a fee leg only where the market's limit is `PRICE_CAP` or below |
| `KpfOrderMatchBehind` | 4,394, 115 | 4,530, 117; its firm end 47 | the same on the 249 form; the firm end opens the order of eleven numbers |
| `KpfResTakeLeg` | 3,771, 166 (169 reading other rows) | 3,771; 166 reading no other row or with both sides behind, 169 reading one to three other rows | the order shown in 99 bytes; the rest of 600 DAA stays its output's own |
| In all | 13,552 | 13,933 | |

The deepest stack over every path run is the take's 169, 61 below the budget of 230. A placement of an order of a side in
the position is 2,084 bytes (2,071), a match of two sides in the position 4,670 (4,510), a match of two sides behind,
both resting a part, 17,496 (17,301). `cargo run -p kpf-artifacts -- check` says "pinned artifacts match a fresh
compile".

### Pins, old to new (m)

| What | Before | After | Where |
|---|---|---|---|
| The 183 manifest | `e787a2b8` | `2c48d6f2` | `either_engine` |
| The 249 manifest | `6a654763` | `bed9728c` | `either_engine` |
| The default and 171 manifests | `a240b3ef`, `c13cce4d` | unchanged | |
| The live library (55 names): first 28, all 55 | `69e6ba0b`, `4ef22869` | `efdc5d42`, `3c8a6bd6` | `either_engine` |
| Its genesis at 11 KAS a copy | `28e299f3`: 65 outputs, 5,834 bytes, 232,706 grams | `593e36de`: 65 outputs, 5,834 bytes, 232,706 grams | `either_engine` |
| Its registry of four anchors | `f8e6ee79` | `122e67e6` | `either_engine` |
| The least copy, and the genesis at it | 6 KAS, 426,625 grams | unchanged: 6 KAS, 426,625 grams | `either_engine` |
| A library written before (the list of 119) | first 93 `a1d71d78`, all `51c8bf9d`; genesis `c181b0ba` (11,402 bytes, 465,419 grams), registry `5eefe808` | first 93 `8d3d0bfb`, all `576a1a32`; genesis `cdf2207c` (11,402 bytes, 465,419 grams), registry `b0b6c086` | `either_engine` |
| The five scripts' bytes | 987, 1,513, 2,887, 4,394, 3,771 | 1,000, 1,603, 3,029, 4,530, 3,771 | `auditOB_one_book`, `bilateral_step1`, `bilateral_fee`, `bilateral_legs`, `either_engine`, `exposure` |
| Their deepest stacks | 74, 83, 91, 115, 166 | 76, 87, 93, 117, 166 (169 on deeper paths, pinned) | `auditOB_one_book`, `auditIR20_one_book` |
| A placement, a match of two sides in the position | 2,071, 4,510 bytes | 2,084, 4,670 | `bilateral_step1` |

The genesis's size and storage mass do not move (its outputs hold the scripts' hashes), so the least copy stays 6 KAS
(65 outputs by its rule: 5.78, up to a KAS), 64 x 6 = 384 KAS locked by the genesis at it.

After the merge with the integration head (`push/clean` at `2188012`, the corrections of review IR19), from the merged
compile (m): the 183 manifest `37d4a1a9`, the 249 manifest `b6626945`; the live library of 55: first 28 `1439d972`, all
55 `26618ea4`, genesis `f80daec7` (65 outputs, 5,834 bytes, 232,706 grams at 11 KAS; 426,625 at the least copy of 6
KAS), registry `ee9f56ac`; the list written before of 119: first 93 `b86dc19e`, all 119 `735fb354`, genesis `9505198e`
(11,402 bytes, 465,419 grams), registry `686dfe46`. The five order scripts' bytes and stacks are as above; pinned
artifacts match a fresh compile. Totals: every test binary run alone (`--test-threads=2`): kpf-protocol 89 binaries,
811 tests, and its library's 10; kpf-cli 43 binaries, 182 tests, and its library's 77; all pass (the binaries that
ask the feature `legacy`, 40 of kpf-protocol and 15 of kpf-cli, are not built without it).

### Tests

- `crates/kpf-protocol/tests/auditIR20_one_book.rs`, its AS BUILT tests turned to the corrected behaviour, 8 tests:
  `ir20_1_a_split_match_keeps_the_resting_shorts_number_and_limit` (a split: the rests carry 6,000 and 6,100, their
  outputs tie at 6,200, the short still rests; the long's number and limit refused by the model and, forged, by
  `KpfOrderMatch`), `ir20_1b_a_self_fill_from_a_second_key_changes_nothing`, `ir20_7_a_tie_through_real_matches` (two
  placements landed at one DAA score, then their rests carrying one first landing: the long rests both times, the
  short's number and limit refused), `ir20_3_the_price_is_the_resting_orders_limit`,
  `ir20_4_on_chain_an_order_of_no_fee_may_still_be_crossed_into_a_fee_position` (by design; the tool's correction is
  `auditIR20_cli`'s), `ir20_5_a_fee_leg_is_written_only_within_price_cap` (the bound at four limits up to `PRICE_CAP`,
  within 0.061 %; above it refused by the model and, forged, by `KpfOrderMatch`, a leg of no fee there matched),
  `ir20_checked_the_fee_at_its_extremes_through_both_matches_and_the_take` and `ir20_checked_stacks_on_deeper_paths`
  (the take's stack pinned on each path: 166, 169, 169, 169, 166; the match behind 117).
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR20_one_book`.
- `crates/kpf-cli/tests/auditIR20_cli.rs`, turned, 3 tests: `ir20_2_the_take_job_judges_a_reserves_order_by_its_price_and_its_fee`
  (at the market's price paying 500 bp: taken, matched at the rest's end, held a day; 3 % off charging 500 bp: passed
  over and said; at the market, no fee: passed over and said), `ir20_4_a_default_buy_takes_no_line_that_pays_it` (and
  `book` marks it; `--fee-bps 0.01` takes it; 0.02 bp is beyond `--fee-bps 0.01` either way) and
  `ir20_6_buy_takes_a_reserves_order_from_its_rests_end` (`book` marks it until DAA 30,800; `buy` before passes it over,
  said; after, a position of 249 bytes at 9.25).
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR20_cli`.
- Turned (kpf-protocol): `auditOB_one_book` (the sizes and stacks pinned), `auditT28_bilateral` (the random matches at
  the resting long's limit, now and then another refused by both; what rests carries its first landing; the cancel
  shown eleven numbers), `bilateral_fee` and `bilateral_fee_model` (a fee leg above `PRICE_CAP` refused; the eighth at
  `PRICE_CAP`, 1,441 units at a scale of 10^6; an order's 99 bytes, the first landing at 91; the random matches at both
  orders' landings), `bilateral_legs` (the period's match at the orders' landings; the sizes), `bilateral_step1` (the
  cancel's signature at 17; the price at the resting order's limit, the sender's pick and a limit above the market's
  refused; 600 random pairs; the sizes of a placement and a match), `either_engine` (the pins, the match behind's size),
  `exposure` (no trade at the market's price: refused at 10, written at B's 20; the sizes). kpf-cli: `exposure_cli` (a
  budget that covers no take at its limit places nothing; a day of the fee in the take's gain), `auditIR9_exposure_cli`
  (no take short of the limit: the whole-only order at 200 and P4 at 1,900 not taken within the default budget, said; a
  crossing order cancelled where the order is no longer worth taking), `bilateral_cli` (the price said with which order
  rests), `fee_cli` (beyond `--fee-bps` either way), `one_book_cli` (`book` marks the line that pays; `buy` with no
  `--fee-bps` takes neither the line that pays nor the one that asks, `--fee-bps 1` the one that pays 1 bp).
- Counts (m), each binary run alone: of the merged tree, in the line after the pins above.

### Decision 5: the thirty days held, weighed after IR20-2 (not built)

A reserve that backs a side paying a fee holds thirty days of it beyond the leg's floor (`KpfResTakeLeg`, `FEE_DAYS`).
DESIGN-ONE-BOOK's recommendation was the lesser of thirty days and the days that make 15 % of the notional (three at 500
bp a day, fifteen at 100, thirty at 50 or less); the reviewer's, only after IR20-2. Weighed now (c; F a reserve's free
coins, a leg's floor 5 % of its notional and the gate's requirement about 8.6 % of it, a fee of 500 bp a day):

| | Thirty days held | The lesser of thirty days and 15 % (three days at 500 bp) |
|---|---|---|
| Notional a reserve backs on a side paying 500 bp | F / (0.086 + 1.5) = 0.63 F | F / (0.086 + 0.15) = 4.2 F |
| What it can pay out through such fees a day | 3.2 % of F | 21 % of F |
| Half its free coins paid out to a friend through a fee it set (review IR20, with the reserve's own test holding some back) | about 31 days | about 4 days |
| How often the side paid must be marked to stay within what is held | within thirty days (the settle job marks at a clock of 25 days now) | within three days: about every two days, each a transaction of that side's |

After IR20-2 the participants a reserve faces take a fee order at the market's price at its rest's end, so its owner's
friend no longer has it by default; but it can still win that race, and the thirty days are also what bounds how fast a
reserve's free coins, which its owner may not withdraw, leave through a fee its owner set. **Recommended: keep thirty
days.** Take the shorter hold only together with a settle job that marks a fee the reserve pays at least every two days
at 500 bp (the job of review IR19, corrected beside this build, is not touched here), and with the drain bound then
said; until then the shorter hold would leave a paid side's fee beyond three days unheld.

### What is not built

- The thirty days held stay thirty (decision 5, above).
- No node run: nothing of this was sent to testnet-10.
- `buy` and `sell` do not bring coins into a reserve for its take (`order match --add-max` does); such an order is
  passed over and said. A reserve's order whose rest ends later is not waited for: `buy` again then.
- The loop's take job counts one day of a fee; a take held for its fee is closed after that day (close it by hand
  sooner, or take again).
- Orders of a library written before this correction (ten numbers, no first landing): their files are refused with a
  sentence; they are cancelled with the tool of their build.

### For the founder (each with a recommendation)

1. **The thirty days held at 500 bp** (decision 5): recommended, keep thirty days now (above).
2. **The day a take job counts and holds a fee** (`TAKE_FEE_DAYS`, one): a longer count would take fee orders that pay
   less a day and hold them longer at the market's risk. Recommended: one day, measured on testnet-10 first.
3. **`buy` and `sell --fee-bps N` take within N either way**: a user who wants every line that pays, however much,
   gives `--fee-bps` its size. Recommended: keep (review IR20-4: being paid makes a fee position, which has no part on
   the 183 form and merges by both keys).
4. **The fee leg's market limit held to `PRICE_CAP` on chain** (IR20-5), where the tool already refused more.
   Recommended: keep; markets above a million KAS a unit trade with no fee.
