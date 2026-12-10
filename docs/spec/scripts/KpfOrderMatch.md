# KpfOrderMatch

Design: `docs/DESIGN-ONE-BOOK.md` (one book a market, which holds over what follows where they differ), and
`docs/DESIGN-BILATERAL-STEP1.md`, 3, and its sections 10 to 12. Layouts: `docs/spec/forms.md` (an order of a market's
one book, a bilateral position).

Two crossing orders of one template, a long and a short of two keys, both of a side in the position, become a bilateral
position of one futures leg, A long `n` units at `x`, with a holding fee or without. Nobody signs: whoever sends it
pays the fee and has the two tips' shares.

**One book a market** (8 December 2026). The orders are of tag 32 with a reserve of nothing (`KpfOrderPlace`'s),
each shown as its owner and its ten numbers (90 bytes): `match(who, ageb, slotLen, tpl, lk, lf, sk, sf, n, x)`, ten
arguments where the bilateral order of tag 26 took 25. The long's direction is 1, 11, 21 or 31 and the short's 2, 12,
22 or 32; the mark is `(direction / 10) % 2` of each. **The fee**: the order whose output landed first rests
(`OpTxInputDaaScore` of the two; the long at one DAA score) and the leg's fee `k` is the one it asks, the long's
number or the short's turned; the two numbers sum to nothing or more. Where `k` is 0 the leg is 111 bytes and the count
has no flag; else the leg is 129 bytes (its fee a unit a day, the split product `x |k| / 10^6` rounded down, never
nothing and the market's limit over 200 at the most, and its clock, the later landing), an eighth of a leg's bound, and the count carries the flag `2 MARK`. It is
`KpfOrderMatchHoldingFee` merged in (that twin is retired). Each number is read inline, never through a helper, and
each helper's call sits in a block: it asked 241 of the 244 places through `iAt` calls at the entry's top, 91 so.
**Sizes**: 2,887 bytes (2,864 at the bound of 50 bp; 3,089 before, the fee twin 3,248), 91 of 244.

What follows is of the match of tag 26 as built before, its rules kept but where one book changed them.

**What is held.** Both orders' states are of the template shown (201 bytes), the long of way 1 at
`who[0]` and the short of way 2 at `who[1]`, which `who[2]` names again. They are of two keys: a
position of one owner is no bilateral position (`KpfBidMatch` matches one key with itself instead). They are
under one id, which has these two inputs and no other. `n` is within what both have left and each
order's min fill, or all it has left. `x` is within both limits and the market's. The leg is
within its bound, so that its worth at any price of the market is computed without overflow. The
template's maintenance rate is above zero and at most 10,000; its max delay is the terms', the
dispute period 1 to 864,000 and the bond rate 1 to 10,000.

**Every range again** (review S2). A statement nobody disputed writes under an object's id any state
it says, so an order can stand under the registry with no `KpfOrderPlace` behind it. The match asks of
both orders every range a placement asks (but the way, which it reads from the state), and reads
what each holds from its input.

**The counter margins and keep.** Each order asks its ask of the worth of `n` at `x`, or the maintenance
rate where that is more, rounded up; each side's margin is at least what the other asked. No
tolerance: a position entered at the maintenance is not liquidated at its own entry's price. An order
says the most counter margin its owner is held to (`keep`, review S4): the other's ask, or the maintenance,
is at most its keep, or the maintenance where that is more.

**The births** (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"). Each side's is the first 8 bytes of `blake2b(push8(seed) + push8(landing))` of that side's
order: `seed` its twelfth number (`l[99..108]`, the owner's, or the birth that left it) and `landing` its input's
`OpTxInputDaaScore`. A's is written at 138..147 and B's at 147..156, each after its push, and what rests of each order
carries its side's birth as its seed (`i9(e1) + push8(birth)` after the first landing). Only the owner chose what goes
into the hash first, and a landing is consensus's, one an output, so nobody else steers a side's birth; the chain keeps
two fills of one order apart where both land at one DAA score (the mergeset case). Two positions of one stamp (review
IR14-2) are told apart by a ticket's `h` and an offered side's note. The prices promised they replace (`x` moved by
what each counter margin covers) were read by no script.

**What rests.** An order with units left is written again with `left - n`, `margin - am`,
`tip - lf` and the rest as it was, holding what it held less its shares, a note's least or more. A
used-up order pays what it held beyond its shares to its owner at its own index from 0.1 KAS; below
that it is the sender's. The places are below the count of inputs: no script that pays at
`outputs.length - 1 - 4 * j` beside it asks the same output (question 6).

**The price is the sender's**, within both limits, as the frozen `KpfTMatch`'s (3.4; question 5: right
for step 1). A third party that sends can sell the band between two limits. The tool sends at the
limit of the order whose output landed first, and picks none where it does not know which.

**The stack.** The entry has 24 arguments. It first asked 245 of the 244 places of a script's stack,
and was written again (each block keeps what its helpers use to itself) with no check dropped. No
place is left for a check more.

**Sizes.** 2,996 bytes compiled; a match is 4,483 bytes with one order's rest written. At the
scripts' least (0.2 KAS) a match that writes a position and two rests is refused for storage mass:
a position needs 0.41 KAS at the least. The tool writes 5 KAS (docs 15.21).

**What review T28 found** (at the engine; nothing critical, high or medium in the five):

- T28-3: units above what an order has left were refused in the tests by another row (`sv >= 0`);
  the row `n <= sl` works, and the test now gives the order a surplus.
- T28-4: only the long's keep was varied; the short's is tested too.
- T28-5: the match reads the template's numbers at their places and never its push bytes. A
  template with a wrong push is matched where the tool refuses it (`BilateralTerms::from_bytes`). Only
  owners that hashed such bytes meet so. A template's form is the tool's; a script of step 2 does
  not trust a fixed part's push bytes.
- T28-7: this page, and the two forms in `forms.md`.

## Several legs (docs/DESIGN-STEP2-LEGS.md 3.1 and its last section)

**The mark.** An order's way is 1 or 2, or 11 or 12 with the mark (the review's L8: 3 and 4 are a leg's option codes).
A 25th argument `g` (0 to 3: 1 the long's mark, 2 the short's) says which: the long's state is hashed at way `1 + 10
(g % 2)`, the short's at `2 + 10 (g / 2)`, so a `g` that is not the orders' opens neither state. Each rest is
written with its own way. The position's count is `1 + 1000 (g / 3)`: marked only where both orders are. The leg's
own way stays 1 (A long).

**The least dispute period.** A template's dispute period is 600 DAA at the least (the design's decision 3), 864,000
at the most.

**The stack.** With 25 arguments it compiled at its first writing (the compiler refuses past 244); a run asked 119
places at the most. 3,061 bytes compiled (2,996 before); a match of two marked orders with one rest is 4,636 bytes. Since
build BIRTH 3,022 bytes (3,029 before it) and 93 of 244: the orders of twelve numbers and each side's birth in place of
the prices promised (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").

## What the script is, and its entries

`KpfOrderMatch` matches two crossing orders of a market's one book, both of a side in the position, into a bilateral
position of one futures leg, with a holding fee or without. Nobody signs. The long order's owner is A and the short's B.
Each order brings its share of margin, and each side's margin is at least the counter margin the other asked. What is
left of an order is written again. An order of direction 11 or 12, or 31 or 32, carries the mark, and the position is
marked where both orders are: it may be merged with others of the two across markets. The orders' terms are 201 bytes:
the ten terms, then the leg's market, committee, scale and price limit, then the max delay, the dispute period and the
bond rate of the position.

**The fee and the price.** Each order says what its side pays a day. The order that landed first rests, the long at one
DAA score: its number is the fee it asks, and the leg's fee is that, and its limit is the price. The other's number is
the most it pays (the two sum to nothing or more), and its limit the worst price it takes. An order's landing is its
first: what rests of an order after a match carries the landing of the order it is a part of, so a match in parts, or a
part filled by anyone, changes neither which order rests nor its fee nor its price. A fee of nothing writes a leg of no
fee. Another writes a leg of 129 bytes, the 111 of a leg, its fee a unit a day and the time it is counted from, the
later of the two orders' own landings, and the count carries the flag 2 MARK. A leg with a fee is written only on a
market whose limit is `PRICE_CAP` or below, so that every sum its fee enters stays within 64 bits
(`docs/DESIGN-ONE-BOOK.md`, 14).

**The births.** Each side is born of its own order: its birth, A's at 138 to 147 of the moving part and B's at 147 to
156, each a number with its push, is the first 8 bytes of the hash of that order's seed and the landing of that order's
own output. What rests of an order carries its side's birth as its seed, so no two fills of one order are born alike, at
one landing or not, and only the owner chooses what goes into the hash first (`docs/DESIGN-LAYOUT-W3.md`, "As built,
build BIRTH").

Entries:

- `match(who, ageb, slotLen, tpl, lk, lf, sk, sf, n, x)`. Anyone sends it. The long order is at `who[0]` and the short
  one at `who[1]`. `lk` is the long's owner and `lf` its twelve numbers after its reserve of nothing, pushes of 8 bytes;
  `sk` and `sf` the short's. Units `n` are matched at the price `x`, the resting order's limit. The tips' shares are the
  sender's.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

It reads two orders of tag 32 that name no reserve, and writes a bilateral position, its moving part of 183 bytes, and
what rests of each order. Layouts: `docs/spec/forms.md`. Design: `docs/DESIGN-ONE-BOOK.md`, 3 to 5, and
`docs/DESIGN-BILATERAL-STEP1.md`, 3 and 10.
