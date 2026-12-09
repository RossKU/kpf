# KpfPriceWrite

What `contracts/KpfPriceWrite.sil` holds of the band, moved out of the script's header. Design:
`docs/DESIGN-PRICE-BAND.md` (option B, review IR13-11); as built: its section "As built, build BAND".

## The note

```
state = blake2b(push8(29) + push(committee) + push(market) + push8(t0) + push8(price) + push8(spread) + push8(lo) + push8(hi))
```

`price` is the price the attest claims (`KpfEpochTable.attest`'s `p`): every included price lies within the spread of
it. `lo` and `hi` are the band: the writer's two arguments, which the script holds to contain every price the attest
includes, `lo` not below zero. The tag is 29; a note of the form before the band (tag 9, no band) is of no library of
this build.

## Why the band, and why only "contains"

The writer of a note chooses `p` within the spread of the prices it includes, and whoever answers chooses the note.
An answer that judged at `p` passed a liar up to twice the spread above the members' price and let a griefer's note
make an honest price within the spread wrong. The answers of the live forms (`KpfBiAnswerPrice` and its four twins)
judge by the band: a price is RIGHT where it is right against every included price (its bounds built from the narrow
ends) and WRONG where it is wrong against every one (from the wide ends). Two notes of one time each include a quorum
of one member table, above half its weight, so they share a member and its one price: no price is RIGHT by one and
WRONG by another (the design's 2.3). A price between the narrow and the wide ends is proved neither way: its point
lapses at `P_PRICE`, both bonds back.

The script holds only that the band contains every included price, not that its ends are the least and the most. That
is all the proof needs: a shared member's price lies in both notes' bands. A band wider than the included prices moves
its narrow ends inward and its wide ends outward, so it proves less of every price, both ways: nobody gains by writing
one. The tool writes the least and the most (`Attestation::band`). The loop over the fifteen members asks each included
price within the two ends; finding the least and the most in the script (the design's 4.1) would cost 422 bytes more.

`lo >= 0` keeps every note's band within what an attest can include (an included price is within the spread of
`p >= 0`), so a reader needs no check of its own; `hi` is held by the answers to the market's price limit before it is
multiplied.
