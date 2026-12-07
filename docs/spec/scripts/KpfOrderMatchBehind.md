# KpfOrderMatchBehind, KpfOrderMatchBehindFee

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.4, 9.4 item 4, "The holding fee" and "Legs of several markets (as
built)". Layouts: `docs/spec/forms.md` ("A position with a switch a side").

Two crossing orders of tag 32, at least one behind a reserve, matched into a position of 249 bytes of one leg. Nobody
signs: the orders are the owners' signatures. The long's owner is side A and the short's side B. The terms are 201
bytes (`KpfOrderMatch`'s), 210 for the fee twin (the 201 and a signed fee `k`).

**What is held.** Each order's state; two keys; the long's direction 1, 11, 21 or 31, the short's 2, 12, 22 or 32; one
or two reserve ids, not the same; a side in the position takes a side behind, and a side facing a side behind takes
one; the two orders under one id and `2 + nb` inputs of it (`nb` the sides behind); every range of a placement again;
the units, the price, the leg's bound and the periods as `KpfOrderMatch`; a side in the position brings its share of
margin, at least the counter margin the other asked (coins), a side behind no margin and one least; the margin caps.
**For each side behind**, an input of this library pays to `TAKE_SPK` (the take's address, a constant of the match)
and names a reserve of the orders' id; with two, two inputs naming two reserves. The match holds the take's address and
the take holds the order: no cycle (RE-1). The take holds the exposure rule (`KpfResTakeLeg.md`): the match's lock time
is at least each order behind a reserve's landing and 600 DAA and each reserve's landing and 20; the order of a side in
the position waits for nothing. **The copies' quiet** (review IR10-1): the match holds its own copy and each take's to
the reserve's quiet, its lock time at least each one's landing and 20 DAA, so that a copy spent just before a rest's
end gives no match built on the copy written again an edge: it waits with every other, and every other taker sees the
spend land.

**What is written.** The reserves first (by their takes), then the position at the id's output `nb`: the 183 bytes of
a bilateral position with the margins, nothing promised (the sentinels), the count `1 + 1000 m + 2000 f + 10000 kA +
20000 kB` (`m` 1 where both orders carry the mark, `f` the fee twin's flag, `kA`/`kB` where A's/B's order takes a side
behind), then each side's reserve id; it holds the margins and a least a side behind. Then what rests of each order.
The fee twin writes the leg's fee (the price's split product by `k`, never nothing) and its clock, the later of the two
orders' landings; the tool refuses a match more than a day after that (review T40-3).

**The firm end** (`end`; reviews IR9-1, IR10-1 and IR10-2). An order that names a reserve ends here, not in
`KpfOrderCancelBehind`: the order at the first place (of these terms, shown whole, and its nine numbers), its reserve at
the second (shown, of its owner, of a dispute period of nothing and of the order's `sid`, written again as it was, the
id's one output), a copy of the take of the same book at the third (`TAKE_SPK`, its `release`, written again); two
inputs of the id, one output. Its lock time is at least the order's landing and 1,200 DAA, the reserve's, this copy's
and the take's landings and 40 (`either::firm_from`), and the expiry where it is a refund. With the owner's signature
it is a cancel, all the order holds paid to the owner at its index; with none, a refund by anyone from the expiry, the
sender keeping one min fill's share of the tip. Whoever spends every copy of what a take runs, or the reserve, to hold
the takes back holds this end back too, and once it stops every take may land 20 DAA before the end may.

**Sizes and stack.** `KpfOrderMatchBehind` 4,145 bytes since review IR10 (3,178 before), 128 of 244 (it first compiled at 4,244 bytes and ran at 242:
reading each order's numbers once took it down); `KpfOrderMatchBehindFee` 4,284 (3,317 before), 139. Their source is unchanged by
rebuild D and the exposure rule; their artifacts change with the take's address they hold. A match of two sides behind
with both orders resting: 15,722 bytes, transient mass 62,888 of 100,000 (`exposure.rs`; 13,366 bytes before the
floors and the rule).
