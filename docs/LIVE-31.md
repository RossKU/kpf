# Live run 31: an offer and a bid met by a loop, on a node; a mark and a point nobody answers (testnet-10, 30 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live31/` (not in the repository), with the release build of `613b9f7`: a new
library of 67 scripts (the upper rate on the gross of 17.8f, `KpfTCStep1`, `KpfTMeet`), a registry of 16 anchors,
a shard of 60 KAS (dispute period 200 DAA) on the XAG/KAS market of run 27, a loop of the shard's owner
(`exec-accounts --do settle,late,notes`) and a second loop of a key that is neither a user's nor a bidder's
(`--do meet`). 51 transactions, all accepted; never more than three commands at one moment. The numbers are the
driver's report; the author ran nothing again.

**The library.**

| transaction | bytes | fee, KAS | storage mass | KAS in it |
|---|---|---|---|---|
| the library, 67 scripts, a copy each at the tool's 10 KAS | 6,313 | 0.033203 | 276,001 | 690 |
| the registry, 16 anchors of 5 KAS | 1,658 | 0.008938 | 128,000 | 80 |
| seven more copies of `KpfTOffer`; of `KpfTBid`; of `KpfTMeet` | 5,421; 7,048; 6,272 | 0.0108; 0.0141; 0.0125 | 35,898; 35,892; 35,891 | 70 each |
| the shard | 2,855 | 0.007425 | 9,475 | 61 |

Run 29's library of 65 scripts at 6 KAS a copy weighed 446,633: at 10 KAS a copy 67 weigh 276,001.

**Offers and bids that cross, met with nobody's hand (docs 15.24).** Four users' accounts of 5 KAS, one unit
long each from 17.01 to 17.02; a bidder's two bids for longs at 17.36 and 17.35 (two units and 12 KAS each);
the terms' keeper's fee 0.1 KAS. The second loop read the registry from the chain every 15 s (a round some
19.5 s with its reading).

| user's offer, a unit; its ask | crosses | met | the user paid | the bid after | the sender's gain | bytes; compute; storage mass |
|---|---|---|---|---|---|---|
| 17.18; 5.17 | yes: the bid pays 5.35 | by the loop, 6.18 s after the offer was accepted | 10.17: the ask and the note's 5 | 6.73 = 12 - 5.17 - 0.1 | 0.08422 = 0.1 - 0.002 - the network's 0.01378 | 6,890; 13,100; 4,094 |
| 17.19; 5.17 | yes: 5.34 | by the loop, 18.69 s | 10.17 | 1.46 = 6.73 - 5.17 - 0.1 | 0.083368 | 7,062; 14,632; 22,538 |
| 17.87; 5.85 | no | untouched 333 s; then its user's `hit` | | | | |
| 18.03; 6.01 | no | untouched | | | | |

The loop's key held 25.13155411 KAS before the two meetings and 25.29914211 after: the two gains to the sompi.
The second meeting weighs more by its sender's four small coins (four fillers of 5.06 KAS). Every round between
said "nothing to do" of the two offers that do not cross.

- **`hit`.** The bidder opened a third bid at 17.95, above the third user's ask and below the fourth's. That
  user sent `hit` from a process that stays (`kpf shell`): accepted 6.86 s after the bid. It was paid 10.93 KAS:
  what the bid pays, 5.93, and its note's 5, where it had asked 5.85; no fee; the bid left with 4.07 and no
  unit. 6,784 bytes, compute mass 12,634. The loop's round began 4.5 s after the bid and found the pair spent.
- **A bid and an offer of one key.** The fourth user opened a bid of its own above its own ask. The loop,
  18.7 s later: "leaves whoever sends it 0 KAS, below --meet-min (0.02 KAS): not sent". The user took both off.

**A mark with its 5 KAS (docs 15.21), which no run had.** An account entered at 16.48 where the feed said 16.99
(the shard's owner signed the entry, and its loop did not apply a statement 3 % from the round's price: applied
by hand). The mark stated at 16.99 with a bond of 5.5 KAS, the rule's 0.5 and the 5; applied by the loop 39.4 s
later: the leg entered anew at 16.8201, 0.5 back to the claimer, a note of 5.2 KAS (storage mass 34,497); the
note applied 24.6 s after: the user paid 5.3401 KAS, the 5 and what the leg gained, and the shard 60.6599 where
it held 61.

**A point nobody answers (docs 15.21), which no run had.** A user stated a leaving (bond 5.5); another key
disputed a point (bond 5.5); nobody answered; 41.7 s after the dispute it lapsed. The claimer had its 5 KAS
back and lost the rule's 0.5; the disputer had its bond and 0.25; the script's copy kept 0.25; the account
stands again. The two keys' balances moved by exactly that and their fees.

**Found.**

- `kpf help` said `offer-off --account`, which the command refuses (corrected).
- A mark's statement was shown as "of no kind" (corrected: a split, a mark and the two token kinds are named).
- Docs 15.24 said a meeting needs a sender's coin that landed since the account's time: an account that stood
  a lateness before its offer shows its time by its own output, and both meetings were sent with older coins
  (corrected in 15.24).
- A loop's folder begins at its first round: a bid opened before the loop started is not in it unless its file
  is given. Each round prints "0 objects thought live, 0 templates known" while the folder has accounts, offers
  and bids. Not corrected.
- The tool built and sent an entry 3 % below the feed without a word; what stood between it and the shard was
  the owner's own signature, its loop's reach of 50 basis points and a dispute.
- `lib-create` gives a copy 10 KAS where no value is said: a library of 67 is 690 KAS.

**Not done**: a called shard and `KpfTCStep1`; tokens; options; a meeting that needs a sender's fresh coin; two
meetings in one round; `acct-gather`. **Left on the chain**: the library (90 outputs of 10 KAS), 16 anchors, the
shard, three bids of the bidder's (1.46, 12 and 4.07 KAS), five accounts of 5 KAS. The funder holds 1,922 KAS
(the run took 1,157: 910 in the library, the registry and the copies, the rest in the shard and the keys).

**After the run: what a user holds brought into one account** (docs 15.25; the build of the commit after; two
transactions). The bidder's two accounts of the two meetings, one unit long from 17.01 and from 17.02, by
`acct-gather`: joined (5,164 bytes, compute mass 8,834, storage mass 861) and their legs made one (3,941 bytes,
7,241, 1,537): one account of two units long from 17.015, 16.1 s from the command to its end.
