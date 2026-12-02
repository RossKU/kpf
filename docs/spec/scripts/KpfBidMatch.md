# KpfBidMatch

Design: `docs/ARCHITECTURE-CLEARING.md`, 15.24. Layouts: `docs/spec/forms.md`.

A position that stands offered (its offer says its user's key, the hash of its state and a price, `ask`) and a
bid that pays at least that for it are matched in one transaction that nobody signs but whoever pays for it.

**Why no signature.** A taking asks the taker's signature and a hit the user's. Here the bid stands for the
first (it is its bidder's leave to pay for any position of its template, handed to the key it names) and the
offer for the second (the user signed it). What is new against a hit is who chooses the bid: whoever
sends. The user agreed to whoever pays `ask`.

**What is held.** Every line of `KpfBidHit.hit` of the position and the bid, every line of `KpfOfferTake.take` of
the offer, `ask <= pay`, and three inputs and two outputs under the position's id: every other script that
spends a position, an offer or a bid asks another count, so none runs beside this one.

**The fee.** Whoever sends has no output of its own: it has what the transaction leaves. The bid's output is
held to what the bid held less `ask` and `fee`, with `fee` the least of the terms' least fee of a keeper
(nothing where that reads below nothing), a note's least, and `pay - ask`; nothing where the bid's key is the
user's. So the sender has `fee` and no more, and what is between the two limits beyond it stays in the bid.

**`hit`.** The same with the user's signature: the user is paid `pay`, the bid is less by `pay`, and there is
no fee. Without it a user whose position stands offered below a bid would cancel its offer first, and be matched
at `ask` between the two.

**The bid is always written again**, with the units less, as a hit writes it: with none left it stands until
its key cancels it.
