# KpfOrderMatchBehind

Design: `docs/DESIGN-ONE-BOOK.md` (one book a market: the fee the resting order's, the fee twin merged in);
`docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.4, 9.4 item 4, "The holding fee" and "Legs of several markets (as
built)". Layouts: `docs/spec/forms.md` ("A position with a switch a side").

Two crossing orders of tag 32, at least one behind a reserve, matched into a position of 249 bytes of one leg. Nobody
signs: the orders are the owners' signatures. The long's owner is side A and the short's side B. The terms are 201
bytes (`KpfOrderMatch`'s); each order is shown by its owner, its reserve and its ten numbers (90 bytes), its fee the
last. **The fee** is `KpfOrderMatch`'s: the order whose output landed first rests (the long at one DAA score), the
leg's `k` is its number (the short's turned), the two numbers sum to nothing or more; a fee of nothing writes a leg of
no fee, another the leg of 129 bytes and the flag. Each take is shown the fee a unit and its clock (both nothing where
none), and the one position output both check holds them to the match's.

**What is held.** Each order's state; two keys; the long's direction 1, 11, 21 or 31, the short's 2, 12, 22 or 32; one
or two reserve ids, not the same; a side in the position takes a side behind, and a side facing a side behind takes
one; the two orders under one id and `2 + nb` inputs of it (`nb` the sides behind); every range of a placement again;
the units, the price, the leg's bound and the periods as `KpfOrderMatch`; a side in the position brings its share of
margin, at least the counter margin the other asked (coins), a side behind no margin and one least; the margin caps.
**For each side behind**, an input of this library pays to `TAKE_SPK` (the take's address, a constant of the match)
and names a reserve of the orders' id; with two, two inputs naming two reserves. The match finds each take as the
input `ta` (or `tb`) of the library's id (`OpCovInputIdx`), so the take is an input of this library by the engine's own
reading, and holds neither its range nor its id; the reserve it names is held to the orders' id, which the engine
reads only of an input that is there (docs/SIZE-V23.md, decision 142). The match holds the take's address and
the take holds the order: no cycle (RE-1). The take holds the exposure rule (`KpfResTakeLeg.md`): the match's lock time
is at least each order behind a reserve's landing and 600 DAA and each reserve's landing and 20; the order of a side in
the position waits for nothing. **The copies' quiet** (review IR10-1): the match holds its own copy and each take's to
the reserve's quiet, its lock time at least each one's landing and 20 DAA, so that a copy spent just before a rest's
end gives no match built on the copy written again an edge: it waits with every other, and every other taker sees the
spend land.

**What is written.** The reserves first (by their takes), then the position at the id's output `nb`: the 183 bytes of
a bilateral position with the margins, each side's birth of its order's seed and landing (as `KpfOrderMatch`; a side behind is born of its own order, no reserve read), the count `1 + 1000 m + 2000 f + 10000 kA +
20000 kB` (`m` 1 where both orders carry the mark, `f` 1 where the leg has a fee, `kA`/`kB` where A's/B's order takes a side
behind), then each side's reserve id; it holds the margins and a least a side behind. Then what rests of each order.
A leg with a fee carries it (the price's split product by `k`, never nothing and the market's
limit over 200 at the most) and its clock, the later of the two orders'
landings; the tool refuses such a match more than a day after that (review T40-3).

**The firm end** (reviews IR9-1, IR10-1 and IR10-2; since the split, `docs/DESIGN-SPLIT.md`, decision 268, a script of its
own, `KpfOrderEndBehind.end`, beside a copy of this script, which runs `stand` and is written again). An order that names
a reserve ends there, not in `KpfOrderCancel`: the order at the first place (of these terms, shown whole, and its ten numbers), its reserve at
the second (shown, of its owner, of a dispute period of nothing and of the order's `sid`, written again as it was, the
id's one output), a copy of the take at the third (`TAKE_SPK`, its `release`, written again); two
inputs of the id, one output. Its lock time is at least the order's landing and 1,200 DAA, the reserve's, its own
copy's, the match's copy's and the take's landings and 40 (`either::firm_from`), and the expiry where it is a refund. With the owner's signature
it is a cancel, all the order holds paid to the owner at its index; with none, a refund by anyone from the expiry, the
sender keeping one min fill's share of the tip. Whoever spends every copy of what a take runs, or the reserve, to hold
the takes back holds this end back too, and once it stops every take may land 20 DAA before the end may.

**Sizes and stack.** `KpfOrderMatchBehind` 3,720 bytes since the library compiled for size and the take found by
`OpCovInputIdx` (docs/SIZE-V23.md); 4,594 bytes and 119 of 244 since build BIRTH (the orders of twelve numbers and
each side's birth in place of the sentinels: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"); 4,530 since the corrections of review IR20; 4,394 bytes since the fee's bound of 500 bp (4,371 at 50 bp; 4,173 before, its fee twin 4,312;
4,145 since review IR10, 3,178 before), 115 of 244 (it first compiled at 4,244 bytes and ran at 242: reading each order's
numbers once took it down; the ranges' block one book added took it from 129); the firm end 47. Their source is unchanged by
rebuild D and the exposure rule; their artifacts change with the take's address they hold. A match of two sides behind
with both orders resting: 15,722 bytes, transient mass 62,888 of 100,000 (`exposure.rs`; 13,366 bytes before the
floors and the rule).

## What the script is, and its entries

`KpfOrderMatchBehind` matches two crossing orders of a market's one book (tag 32) into a position of one futures leg in
which a side, or both, is behind a reserve, with a holding fee or without. Nobody signs. The long order's owner is A and
the short's B. A side in the position brings its share of margin, at least the counter margin the other asked. A side
behind brings no margin and one least. For each side behind, the reserve that backs it takes the leg in this
transaction, by a copy of `KpfResTakeLeg` that checks the reserve's gate and the order's leave. The orders' terms are 201
bytes, as for `KpfOrderMatch`.

**The fee and the price** are `KpfOrderMatch`'s. The order that landed first rests, the long at one DAA score, by each
order's first landing (what rests of an order carries the landing of the order it is a part of). The leg's fee is the one
it asks and the price its limit; the other's number is the most it pays. A fee of nothing writes a leg of no fee. Another
writes the leg of 129 bytes (its fee a unit a day, the price times the fee over a million rounded down and never
nothing, counted from the later of the two orders' own landings), on a market whose limit is `PRICE_CAP` or below, and
the count carries the flag 2 MARK.

**The births.** Each side is born of its own order, as `KpfOrderMatch` writes it: its birth, A's at 138 to 147 of the
moving part and B's at 147 to 156, is the first 8 bytes of the hash of that order's seed and the landing of that
order's own output, and what rests of the order carries it as its seed. A side behind is born of its order alike, and no
reserve is read for it (`docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH").

**The quiet of the copies.** This copy and each take's stood `QUIET` unspent, as the reserve did. Whoever spends a copy
just before the rest ends, and builds its own match on the copy written again, waits `QUIET` with every other taker, who
sees that spend land. And an order behind a reserve is firm: its owner's cancel and anyone's refund at its
expiry run beside a copy of this script, a copy of the take and its reserve, each `QUIET` twice unspent, so that
whoever spends every copy of what a take runs, to hold the takes back, holds this end back too, and once it stops every
take may land `QUIET` before the end may (`docs/RESEARCH-RESERVE-EXPOSURE.md`, its last section, "As built, the
corrections of review IR10"). `stand`, the entry that end runs beside, asks the same 40 DAA of the copy it spends: spent at
any age, it kept a copy from ever standing 20 for its fee alone (review SP-1, `docs/DESIGN-SPLIT.md`, decision 276).

Entries:

- `match(who, ageb, slotLen, tpl, lk, lsid, lf, sk, ssid, sf, n, x, ta, tb)`. Anyone sends it. The long order is at
  `who[0]` and the short one at `who[1]`. `lk` and `lsid` are the long's owner and reserve, and `lf` its twelve numbers
  after the reserve, pushes of 8 bytes. The same for the short. Units `n` are matched at the price `x`, the resting
  order's limit. `ta` and `tb` are the inputs of the takes for A and for B, read where that side is behind.
- `stand(nothing)`. The copy stands beside the firm end of an order (`KpfOrderEndBehind`), which reads when it landed. It
  names no object (its signature script begins with a number, so no object of any id opens for it), and it goes on as it
  is, the fee more.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

It reads two orders of tag 32. It writes the reserves first, by their takes, then the position, its moving part of 249
bytes, then what rests of each order. Layouts: `docs/spec/forms.md`. Design: `docs/DESIGN-ONE-BOOK.md`, 3 to 5;
`docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.4 and 9.
