# Live run 32: a bid met by parts of an offered account, by a loop (testnet-10, 30 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live32/` (not in the repository), with the release build of `d855f23`: a library
of 68 scripts (with `KpfTMeetPart`), a registry of 8 anchors, a shard of 60 KAS on the XAG/KAS market of run 27,
its owner's loop, and a loop of a third key (`exec-accounts --do meet`). 21 transactions; never more than three
commands at one moment. The numbers are the driver's report; the author ran nothing again.

**The library at 6 KAS a copy**: 68 scripts (70 outputs: 420 KAS), 6,400 bytes, fee 0.03366 KAS, **storage mass
466,621 of a block's 500,000**: one transaction still, and near its end (run 31's at 10 KAS a copy weighed
276,001 and held 690 KAS). The registry of 8: storage mass 64,000. The shard: 10,602.

**One account of four units, offered whole; three bids of one, one and two units** (docs 15.24). The user's
account of 20 KAS, four units long from 16.92, offered at 17.07 a unit: 20.6 KAS asked, its note holding 5 KAS.
The bids at the feed's price and 2 % (17.26, 17.25, 17.25); the terms' keeper's fee 0.1 KAS.

| | the first: a part | the second: a part | the third: the whole of what was left |
|---|---|---|---|
| units to the bidder | 1 of 4 | 1 of 3 | 2 of 2 (`KpfTMeet`) |
| met by the loop | 8.06 s after the offer was accepted | 22.45 s after the second bid | 14.83 s after the third bid |
| the user paid | 5.15, a quarter of 20.6 | 5.15, a third of 15.45 | 15.3: the 10.3 left of its ask and its note's 5 |
| the bid after | 4.75 = 10 - 5.15 - 0.1 | 4.75 | 1.6 = 12 - 10.3 - 0.1 |
| the part's coins; the rest's | 5; 15 | 5; 10 | the account of two units, 10 |
| the note after | 15.45 asked, holding 5 | 10.3 asked, holding 5 | none |
| the sender's gain | 0.084363 | 0.085895 | 0.084564 |
| bytes; compute; storage mass | 5,947; 13,637; 18,505 | 5,775; 12,105; 20,165 | 6,718; 11,568; 23,549 |

Each gain is the keeper's fee less the copy's 0.002 and the network's fee; the loop's key held 30.53699011 KAS
before and 30.79181211 after: the three to the sompi. Between a bid and its meeting it was the loop's round
that waited, not the account's time (the bids came more than a lateness after the meeting before). The loop
paid with every coin it held, so its meetings carry fillers and weigh more than one paid with one coin (15.24's
4,457 and 6,004 bytes are of one coin).

**What the bidder holds, brought into one account** (docs 15.25): its three accounts of 1, 1 and 2 units by
`acct-gather`, twice: one account of four units long from 16.92, 20 KAS. The second gathering took 11.7 s for
its join and its merge.

**Found.**

- **A merge that the node accepted was in no block a minute and a half later**, in the first gathering: sent
  3.8 s after its join was in a block; the tool waited 92 s and ended "UTXO ... is not at the node (spent, or
  not accepted yet)"; the join's account still stood, and the same merge by hand was accepted and in a block
  in seconds. Why it was dropped is not known. Corrected after the run: a gathering sends its last step again
  where it is in no block after 20 s (twice at the most), and says what happened where it gives up.
- The loop's reading of the chain prints, of a part meeting, "an object it made was NOT read", and of every
  round "0 objects thought live, 0 templates known", while it writes the files and follows the objects. Lines
  of the position family's reader. Not corrected.
- `acct-enter` sent its payer a coin of 2 KAS first, as before.

**Not done**: a bid opened within a lateness of a meeting of the same account (the wait of the account's
time); a part meeting of an account of many lots. **Left on the chain**: the library (420 KAS), 8 anchors, the
shard, the bidder's account of four units and its three bids with no unit left (4.75, 4.75 and 1.6 KAS). The
funder holds 1,355 KAS (the run took 567).

## After the run: orders, on the same library (the author's own commands, the debug build, 12 transactions)

Docs 15.28. The bidder's account of four units offered at 16.99; a user bought one unit twice (4.9 s and 5.2 s a
command, a part each) and offered its two accounts at 16.95 and 16.97 (4.1 s and 3.6 s).

| | |
|---|---|
| an offer by a key whose coins were older than the account's time | the tool sent the key a coin of its own and ran again: 8.9 s in all |
| `buy --units 2 --at-market` by a third key | "the best row is at 16.95; no row beyond 17.4585 (3 %)"; two rows, two transactions of 5,566 bytes, 5.9 s; 10.08 KAS paid in all |
| `buy --units 1 --at-market --into FILE` | the taking, a join refused once for its lateness (3.5 s short) and taken at the next try, a merge: 27.1 s; one account of two units |

| `acct-gather` of the third key's two accounts of one unit | a join and a merge: 12.3 s |
| `sell --units 2 --at-market --account FILE` against bids of one unit each | the tool's coin, a part handed to the bid at 16.81 (4.89 KAS paid), what was left handed to the bid at 16.8 once it was in a block (4.88 KAS): 14.0 s, one command |

Found on the way and corrected: an order that closes was not sent the coin its account's time asks (the bids
were "passed over" and the command ended with nothing done); what is left of an account was handed on before
its taking was in a block ("UTXO ... is not at the node"). Two bids with a floor of 5 KAS a unit took no account
of 5 KAS a unit once the price was under its entry: a bid's floor is said under the coins a unit it expects.

After review T26 (docs 15.28), with the corrected tool: the user's three accounts of one unit gathered by one
command (`--with` twice: two joins, two merges, 27.5 s); `sell --units 2 --at-market --account FILE` of that
account against two bids of another key, held to the best bid less 3 %: 15.2 s.

On 1 December 2026, with the tool of `95798bb`: two accounts of one unit offered by two keys (16.8 and 16.83 KAS
a unit; one of them sent itself a coin first, 12.9 s), and `buy --units 2 --at-market` of a third key: "no row
beyond 17.304 KAS a unit is taken (3 %)", two rows, two transactions, 9.79 KAS paid in all, 6.4 s. Not run again
after the review: `registry-sync --begin-from` (50 MB of ids asked of the node for three hours of chain, and the
folders to begin from are a day old) and a command whose try sent something and was then refused.

On 2 December 2026, with the release build of `2081ee4` and the feed reading by ticks of 20 DAA (`tools/feed
--tick 20`, listening to `kpf daa --follow`): a leaving stated with `--tick-log` and no `--t0`, no `--prices`
("the feed's tick 637662820: the statement is of that time, at 16.32112771 KAS"), accepted in 4.1 s; the loop
(`exec-accounts --do settle --price-log` on the same log) applied it once its dispute period was over, 7.2 s.
The note it wrote is not applied here.

Left on the chain after it: the bidder's account of one unit, offered at 16.99; the user's bids, which hold the
accounts they were handed. The funder holds 1,325 KAS.
