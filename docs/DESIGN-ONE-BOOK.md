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
   point of the match's price a unit, signed (below zero, what it is paid), 0 to 5,000 in size (50 bp). It is the 9
   bytes more of SWITCHES' (c). **Resting, it is the fee the order asks; crossing, the most it pays.** Like a limit
   price: a resting order is matched at its own number, a crossing order at that number or better for it.
2. **The resting order is the one whose output landed first** (`OpTxInputDaaScore` of the two order inputs); a tie at
   one DAA score goes to the long. The match writes the leg's `k` from the resting order alone: the resting long's
   `fee`, or minus the resting short's. The two orders match where `fee_long + fee_short >= 0` (the crossing order then
   pays no more than its number). Nobody picks the fee: not the sender, not the crossing order.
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
6. **The book is one price axis, price then time.** Asks and bids by price, at one price the older first; each line
   says its fee as its taker would pay it. A line whose fee the taker's number refuses is passed over and said. Two
   lines that cross in price and not in fee are shown "crossed, fees apart".
7. **A default order (no `--fee-bps`) carries 0.** Resting, it asks no fee and its position has none. Crossing, it
   pays nothing and may be paid: it takes lines of no fee and lines that pay it. `buy` and `sell` with no flag take
   both, and say so.
8. **What it costs, estimated** (section 10): the five scripts about 14,200 bytes against 26,828 for the ten (e), each
   stack below 185 (e); the live library 59 to 54 names; its genesis 71 to 64 outputs, its storage mass about 254,500
   to 229,000 grams at 11 KAS a copy (c), the least copy 7 to 6 KAS (c).
9. **What is not given**: section 11. A crossing order's number is also its ask if it comes to rest: a part filled of
   the resting order writes what rests as a new output, which lands later (as the exposure rule's rest restarts,
   IR10-3), so a crossing order placed by hand with a number looser than the level's may pay its own number. The tool
   places every crossing order at the level's price and fee, where that changes nothing.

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
- **Bounds.** `|fee| <= 5,000` (FEE_MAX, as today's `k`). 0 is a number like any other: no fee asked, nothing paid.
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
- **What rests of an order** after a part is written again as a new output, which lands with the match. It is the
  younger of the two against an order that landed before that match: the rule reads outputs, not first placements, as
  the exposure rule's rest does (IR10-3). Section 11 says what this lets a crossing order placed by hand pay; carrying
  the first landing in the order's state would close it for 9 bytes more and is a question for the founder (13, 1).

## 4. What the match writes

| The resting order asks | The leg | The count | Scripts that follow the position |
|---|---|---|---|
| 0 | 111 bytes, as `KpfOrderMatch` and `KpfOrderMatchBehind` write it | no flag | every no-fee script, as today: parts, merges, nets, marks |
| not 0 | 129 bytes: the 111, the unit's fee (`x |k| / 10^6`, split product, rounded down, signed as `k`) and its clock | `+ 2 MARK` (the flag) | the fee twins, as today |

- **The two switches stay.** A position has a fee or has none, and which is decided by the resting order's number, the
  one number the two orders agreed (the crossing order accepted it by its own).
- **A fee that rounds to nothing a unit** at the match's price (`x |k| < 10^6`) is refused, as today (SW-10: never
  raised to 1, never written as a no-fee leg the resting order did not ask). The sender may choose another price within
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

- **Ranking.** Price, then time: asks from the lowest, bids from the highest; at one price the order that landed first
  (the one that would rest), an offered side before an order at one price (as built: one transaction where an order
  and its match are two).
- **The fee on the axis.** It is not folded into the price: a fee is a flow for as long as the position stands, and a
  price is paid once. Each line says its fee as its taker would pay it: "no fee", "you pay 1.00 bp a day", "you are
  paid 1.00 bp a day" (of an ask, the long's view; of a bid, the short's).
- **Lines that cross.** Two lines that cross in price match where their numbers sum to 0 or more; otherwise the book
  shows them "crossed, fees apart: the long pays at most X, the short at most Y".
- **Offered sides and the exit's sale at a limit** stand on the same axis at their effective entry, as built; a side of
  a fee leg carries its leg's fee to its taker, said as its taker would pay it. Nothing of them changes on chain.
- **A reserve's order** stands on it with the others, its reserve named by its file and from when anyone may take it.

## 7. What a default order accepts

A default order (no `--fee-bps`) carries 0. Resting, it asks nothing and the position is a no-fee position. Crossing,
it pays nothing and may be paid: one number cannot say "no fee at all", and being paid is never worse for its owner.
So `buy` and `sell` with no flag take the lines of no fee and the lines that pay the user; a line that asks the user to
pay is passed over and said, with the flag that takes it. A position where the user is paid is a fee position: parts
(183, P1) are not built for one, and a merge of it asks both signatures, as for every fee position (section 13, 2).

## 8. The tool

- **`order place`** (`--reserve FILE` or none; `--fee-bps N`, default 0; `--coins-only` faces a side in the position
  alone, by default an order may face either): one placement, `KpfOrderPlace`; the market file's books are not asked.
  An order with a fee number not 0 gets a day's expiry unless `--expiry` says otherwise (the clock, as built).
- **`order match`**: two orders that name no reserve by `KpfOrderMatch`; else `KpfOrderMatchBehind` with each
  reserve's take. The price is the resting order's limit unless `--price` (as built); the fee is the resting order's,
  said before it is sent, with which order rests and why.
- **`order cancel`, `order refund`**: `KpfOrderCancel`; an order that names a reserve ends in its match's firm end, as
  built.
- **`buy` and `sell`**: every crossing line of the market on one book, best first; at each, an order of the user's at
  that line's price **and fee** (its number exactly what the user pays there), its least fill all of it, and at once
  the match; with `--fee-bps N`, lines whose fee for the user is N or less, else (no flag) 0 or less.
- **`book`**: one book a market; the market file's `fee_book_bps` is read no more, and `book` says once that it is not.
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

1. **Who could pick the fee in its favour.** Nobody at the match: the sender picks which two orders (and, as built,
   the price within both limits: SW-4, unchanged), and the script reads the fee from the resting order alone, by
   landings nobody in the transaction moves. SB-11's "the band is sold to the sender" does not arise: there is no band
   to sell, one end of it is written.
2. **The crossing order's number is a quote too.** An order that fails to match at once becomes a resting order at its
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

1. **Carry the first landing** in the order's state (9 bytes more: placement writes nothing, a match writes the first
   landing into what rests), so that a part never changes which order rests. Recommended: yes, at the next rebuild of
   the order scripts; not in this one, where the tool's crossing orders make it moot.
2. **A default order may be paid.** Recommended: keep (section 7); the alternative, a default that refuses being paid,
   needs a second number.
3. **The price at the resting order's limit**, as the fee is (closes SW-4 on chain). Recommended: yes, in the same
   rebuild as 1.
4. **Two race copies** of each of the match behind and its take. Recommended: keep two, measure on testnet-10.
