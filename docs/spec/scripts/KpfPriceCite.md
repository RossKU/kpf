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
cite(block, rid, mkt, t0b, priceb, spreadb, owner, rest, nIn, payloadDigest, mergeIdx, actPath, actBits, actLen,
     parentRef, laneKey, ctx, blueScore, smtPath, smtBits, smtLen, inactivity, payloadCtx, parentSeq)
```

A script of an operation spent beside it reads, at the head of this input's signature script, what was held: the
chain block, the committee, the market, the time, the price and the spread (six pushes of fixed length), and holds
this input to this script by its hash and to this entry by that head (the other entry, `release`, begins with a
number).
