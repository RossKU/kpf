# KpfOfferPlaceBilateral

Design: `docs/DESIGN-STEP3-OFFERED.md`, 2.1 and 2.2; `docs/DESIGN-EXIT-ONE.md`, 2.9 (the coins of `replace`).
Layouts: `docs/spec/forms.md` (a note of the offered side, tag 31).

## What the script is, and its entries

`KpfOfferPlaceBilateral` offers a side of a bilateral position for a price. The offer is a note under the registry's
id, placed through an anchor as an order is. It does not spend the position, so nothing done on the position races it.

The note's state is `blake2b` of the tag 31 and:

- `h`, the hash of the position with both margins, the position cooldown and the other side's time written as zeros;
- the leaver's key and its side, 1 for A and 2 for B;
- `base`, the side's margin when offered, the price and the gift;
- `to`, the one key that takes it, or 32 zero bytes for anyone;
- `expiry`, the time from which anyone refunds it, zero for none.

Entries:

- `place(who, ageb, slotLen, h, key, side, base, price, gift, to, expiry, s)`. The leaver signs (`s`). The anchor is
  written again, and the note.
- `cancel(who, ageb, slotLen, h, key, side, base, price, gift, to, expiry, s)`. The leaver signs (`s`). It is paid all
  the note holds.
- `refund(who, ageb, slotLen, h, key, side, base, price, gift, to, expiry, f)`. Anyone sends it. Input `f` landed at or
  after the expiry, or a note of no expiry is `IDLE_DAA` old. The leaver is paid all the note holds less `PAY_MIN`,
  which is the sender's.
- `replace(who, ageb, slotLen, key, olds, news, s)`. The key signs (`s`). One to three notes of the key are spent, note
  `i` at place `i` of `who` (the places after the last name it again), and none to three notes of the key are written
  under the same id, each as `place` writes one. `olds` and `news` are the notes' fields, 104 bytes a note: `h`, side,
  `base`, price, gift, `to` and `expiry`. Where the coins go is the key's, which signs the whole transaction
  (`docs/DESIGN-EXIT-ONE.md`, 2.9).
- `placeMany(who, ageb, slotLen, key, news, s)`. The key signs (`s`). The anchor is written again, the last output of
  its id, after one to nine notes of the key, each as `place` writes one.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

It reads an anchor of a bilateral registry, or the note of an offered side.
