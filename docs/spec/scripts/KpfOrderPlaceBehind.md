# KpfOrderPlaceBehind, KpfOrderCancelBehind

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.3, 9.3, 9.4 items 2 and 3, and "Legs of several markets (as built)";
`docs/RESEARCH-RESERVE-EXPOSURE.md` (the exposure rule). Layouts: `docs/spec/forms.md` ("An order of tag 32").

An order of tag 32: `KpfOrderPlace`'s order with the reserve behind its side (`sid`), or 32 zero bytes for a side in
the position. Its state is `blake2b(i9(32) + push(tpl) + push(owner) + push(sid) + i9(direction) + i9(left) +
i9(price) + i9(margin) + i9(tip) + i9(counterMargin) + i9(marginCap) + i9(minFill) + i9(expiry))`. The owner signs its
placement; where it names a reserve, a take honours it only where that reserve's owner is this key (`KpfResTakeLeg`).

**The terms in the clear** (the exposure rule). `place` takes `tpl` as the terms whole (201 bytes, 210 of a fee book)
or their hash (32 bytes): anything but 32 bytes is hashed, and the state holds the hash. An order that names a reserve
shows them whole, or the placement is refused: anyone reads at once what it may be matched at (its dispute period, its
bond rate, its market), and so may take it first once it has rested (`KpfResTakeLeg`). An order of a side in the
position may still show the hash alone. About 170 bytes a placement more (0.00025 KAS).

**The direction.** 1 long and 2 short where the other side must be in the position; 21 and 22 where the other side may
be behind (RE-3: an order of tag 26 is coins only, and so is one of 1 or 2 here); 10 more with the mark, which lets its
position be merged across markets (11, 12, 31, 32). A side in the position of tag 32 always takes a side behind
(direction above 20) and brings a margin above nothing; a side behind brings no margin, and its margin field holds a
least (`BEHIND_LEAST`, 1 KAS) for each position it may still enter.

**The cancel.** `cancel`: the owner signs, paid all at its index. `refund`: anyone after the expiry (or 90 days idle),
the sender keeping one min fill's share of the tip. The order is the one object of its id spent, and none stays: the
cancel cannot be used beside a reserve, so where a take sees the side's order spent beside the reserve, the order was
spent by the match (RE-1).

**Sizes and stack.** `KpfOrderPlaceBehind` 948 bytes (916 before the exposure rule, 919 before the mark), 71 of 244;
`KpfOrderCancelBehind` 1,418 bytes, 78.
