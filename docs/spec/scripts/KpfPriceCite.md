# KpfPriceCite

What `contracts/KpfPriceCite.sil` recomputes, moved out of the script's header as it stood.

## The hashes

Every H is BLAKE3 keyed with the hasher's name:

```
the transaction's id  = H_v1id(payload digest, H_rest(rest))   rest: the transaction without payload and
                                                                signature scripts; its first output is the price note
its activity leaf     = H_leaf(id, version, merge index)
the lane's activity   = a Merkle root over the leaves of the lane's transactions the block accepted
the lane's tip        = H_tip(parent ref, lane key, activity, context)
the lane's leaf       = H_collapsed(lane key, H_active(tip, blue score)), under the lanes' sparse tree
the commitment        = H(parent commitment, H(H_activity(inactivity shortcut, lanes' root), payload and context))
```

## The entry

```
cite(block, rid, mkt, t0b, priceb, spreadb, owner, lob, hib, rest, nIn, payloadDigest, mergeIdx, actPath, actBits,
     actLen, parentRef, laneKey, ctx, blueScore, smtPath, smtBits, smtLen, inactivity, payloadCtx, parentSeq, l, k)
```

The answer that uses it is the input l of the library, whose signature script names this copy at its place k, 1 or 2
(from nothing): the copy is spent beside no other (`docs/DESIGN-SPLIT.md`, decision 281).

A script of an operation spent beside it reads, at the head of this input's signature script, what was held, nine
pushes of fixed length (177 bytes), and holds this input to this script by its hash and to this entry by that head
(the other entry, `release`, begins with a number):

| Bytes | What |
|---|---|
| 0..33 | the chain block |
| 33..66 | the committee |
| 66..99 | the market |
| 99..108 | the time `t0` |
| 108..117 | the price the note's attest claims (`p`) |
| 117..126 | the committee's spread |
| 126..159 | the note's owner |
| 159..168 | the band's least `lo` |
| 168..177 | the band's most `hi` |

Each is a push: the byte 0x20 and 32 bytes, or 0x08 and a number of 8 bytes. The band follows the owner (review
IR13-11, `docs/DESIGN-PRICE-BAND.md`), so a reader of the first 127 bytes (the three legacy readers, which judge at
`p`) reads them where it did. The note's hash is `KpfPriceWrite`'s (`docs/spec/scripts/KpfPriceWrite.md`), tag 29.
The answers of the live forms read the spread and the band and not `p` (`docs/spec/scripts/KpfBiAnswerPrice.md`).

**Size.** 3,422 bytes (3,391 before the band: two arguments and two pushes more in the note's hash); its deepest stack
51 of 244 (49 before).
