# KpfOrderPlace, KpfOrderCancel

Design: `docs/DESIGN-ONE-BOOK.md` (one book a market: every order of a market of this one form, the fee its own number);
`docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.3, 9.3, 9.4 items 2 and 3, and "Legs of several markets (as built)";
`docs/RESEARCH-RESERVE-EXPOSURE.md` (the exposure rule, and "As built, the corrections of review IR9": the firm order).
Layouts: `docs/spec/forms.md` ("An order of tag 32").

Every order of a market's one book is of tag 32: the reserve behind its side (`sid`), or 32 zero bytes for a side in
the position, and its fee. Its state is `blake2b(i9(32) + push(tpl) + push(owner) + push(sid) + i9(direction) + i9(left)
+ i9(price) + i9(margin) + i9(tip) + i9(counterMargin) + i9(marginCap) + i9(minFill) + i9(expiry) + i9(fee))`. The owner
signs its placement; where it names a reserve, a take honours it only where that reserve's owner is this key
(`KpfResTakeLeg`). (Until 8 December 2026 an order of a side in the position facing a side in the position alone was of
tag 26, `KpfOrderPlace`'s of nine numbers, and `KpfOrderPlaceBehind` placed this form's: both are this script now.)

**The first landing and the seed.** The state goes on `+ i9(first) + push8(seed)`: `KpfOrderPlace` writes `first` 0
and the owner's `seed`, 8 bytes of its choosing under its signature (the tool draws them at random). A match makes each
side's birth of the seed and the landing of the order's output and writes that birth into what rests of the order as
its seed (`docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH"). `KpfOrderCancel` reads the twelve numbers. Since
build BIRTH `KpfOrderPlace` is 1,018 bytes, 77 of 244, and `KpfOrderCancel` 1,647, 89.

**The fee** (`docs/DESIGN-ONE-BOOK.md`, 2). What the side pays the other a day, in hundredths of a basis point of the
match's price a unit, signed (below zero, what it is paid), at most 50,000 in size (500 bp a day;
`docs/DESIGN-ONE-BOOK.md`, 14); 0 asks no fee. Resting (its output landed first), it is the fee the match writes;
crossing, the most it pays.

**The terms in the clear** (the exposure rule). `place` takes `tpl` as the terms whole (201 bytes) or their hash (32
bytes): anything but 32 bytes is hashed, and the state holds the hash. An order that names a reserve
shows them whole, or the placement is refused: anyone reads at once what it may be matched at (its dispute period, its
bond rate, its market), and so may take it first once it has rested (`KpfResTakeLeg`). An order of a side in the
position may still show the hash alone. About 170 bytes a placement more (0.00025 KAS).

**The direction.** 1 long and 2 short where the other side must be in the position (coins only, RE-3); 21 and 22 where
the other side may be behind (the tool's default); 10 more with the mark, which lets its position be merged across
markets (11, 12, 31, 32). A side in the position brings a margin above nothing, and `KpfOrderMatch` matches it with
another side in the position whatever its direction; a side behind brings no margin, and its margin field holds a
least (`BEHIND_LEAST`, 1 KAS) for each position it may still enter.

**The cancel.** `KpfOrderCancel` ends an order of a side in the position: `cancel`, the owner signs, paid all at
its index; `refund`, anyone after the expiry (or 90 days idle), the sender keeping one min fill's share of the tip. The
order is the one object of its id spent, and none stays. An order that names a reserve is refunded there only once 90
days idle: it ends in `KpfOrderEndBehind` (below).

**The firm order** (review IR9-1; since review IR10 the end runs beside a copy of the match and one of the take, each 40
DAA unspent, and anyone refunds the order there at its expiry on the same terms; since the split in a script of its own,
`KpfOrderEndBehind`: `KpfOrderMatchBehind.md`).
An order that names a reserve is cancelled no sooner than 1,200 DAA (`REST + OPEN`)
after it landed, so that its price stands while anyone may take it: a rival's crossing order shown in the rest is no
signal its owner can act on. The cancel names the order at its first two places and the reserve at the third, shows
the reserve's state (`rshown`: its 32 fixed bytes and its 171; of the order's owner, of a dispute period of nothing, of
the order's `sid`), spends it and writes it again as it was (the id's one output, the same script, no fewer coins), and
asks that the reserve's output stood 40 DAA (`QUIET` twice) unspent: an owner that spends its reserve every 20 DAA
stops every take and this cancel alike, and one that stops lets every take land 20 DAA before it may cancel. Anyone
refunds such an order only once it stood 90 days idle, whatever its expiry. The lock time is the later of the order's
landing and 1,200 and the reserve's and 40 (`either::firm_until`). So no take runs beside a cancel: a take asks the two
orders and the reserves, a cancel one order and its reserve, and the match's position output (RE-1).

**Sizes and stack.** `KpfOrderPlace` 987 bytes since the fee's bound of 500 bp (985 at 50 bp; as `KpfOrderPlaceBehind`: 948, 916 before the
exposure rule, 919 before the mark), 74 of 244; `KpfOrderCancel` 1,513 bytes (as `KpfOrderCancelBehind`: 1,457 since
review IR10, 1,772 with the firm order in it, 1,418 before it), 83; the firm end of a reserve's order is
`KpfOrderEndBehind`'s (`KpfOrderMatchBehind.md`).

## What the script is, and its entries

`KpfOrderPlace` places an order of a market's one book: a side in the position, or a side behind a reserve of its owner,
with a holding fee or without. The order enters a bilateral registry through an anchor, in its owner's name. No price is
read. An order that names a reserve shows its terms whole (201 bytes), so that anyone reads at once what it may be
matched at; another may show their hash alone (`docs/RESEARCH-RESERVE-EXPOSURE.md`). A side behind brings no margin. Its
margin holds a least for each position it may still enter.

The order's state is `blake2b` of the tag 32 and:

- the hash of its terms, its owner's key and the reserve behind its side (32 zero bytes for a side in the position);
- its direction: 1 long and 2 short where the other side is in the position, 21 and 22 the same where the other side
  may be behind; 10 more with the mark, which lets its position be merged across markets;
- left, its limit price, its margin and its tip;
- its counter margin, its margin cap, its min fill and its expiry;
- its fee: what its side pays the other a day, in hundredths of a basis point of the match's price a unit, below zero
  what it is paid. Resting, it is the fee the order asks; crossing, the most it pays;
- its first landing: nothing here, where the order's own output lands first; a match writes into what rests of an order
  the landing of the order it is a part of (`KpfOrderMatch`);
- its seed: the owner's, any 8 bytes. A match makes its side's birth of the seed and the landing of the order it fills,
  and writes that birth into what rests as its seed (`docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH").

Entries:

- `place(who, ageb, slotLen, tpl, owner, sid, direction, left, price, margin, tip, counterMargin, marginCap, minFill,
  expiry, fee, seed, s)`. The owner signs (`s`). The anchor is written again, and the order. `tpl` is the terms whole,
  or their hash (32 bytes) where `sid` is nothing.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

It reads an anchor of a bilateral registry. Layouts: `docs/spec/forms.md`. Design: `docs/DESIGN-ONE-BOOK.md`, 2 and 5;
`docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.3 and 9.

`KpfOrderCancel` is described in its own header. It ends an order of a market's one book (tag 32) of a side in the
position: the owner cancels it at any time, or anyone refunds it after its expiry for a part of its tip. An order that
names a reserve is firm: its cancel and its refund at its expiry run in a copy of `KpfOrderMatchBehind`, beside a copy
of the take and its reserve, each `QUIET` twice unspent, so that a jam of what a take spends ends in neither (review
IR10-1). Here anyone refunds it only once it is `IDLE_DAA` old.
