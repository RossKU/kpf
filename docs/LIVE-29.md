# Live run 29: what a note holds for its user, on a node; the tool's least of 5 KAS (testnet-10, 30 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Driven by a subagent from `run/live29/` (not in the repository), with the release build of `929b46c`: a new
library (65 scripts, one copy each at 6 KAS; the scripts' bytes changed), a registry of 8 anchors at the tool's
new 5 KAS, one shard (held 60 KAS, a dispute period of 200 DAA) and one loop, `exec-accounts --do all
--bond-max 10`, on the feed of XAG/KAS. The funder paid 472 KAS: the library 402, the registry 40, a top-up 30.
The numbers are the driver's notes of each transaction (`run/live29/progress.txt`); the author read those notes
and the output values of two transactions' files, and ran nothing again.

**Storage mass, of a block's 500,000** (run 28 beside it where the same transaction was made):

| transaction | bytes | fee, KAS | storage mass | in run 28 |
|---|---|---|---|---|
| the library, 65 scripts | 6,139 | 0.032289 | 446,633 | 446,604 |
| the registry, 8 anchors of 5 KAS | 962 | 0.005282 | 64,003 | 320,000 (of 1 KAS) |
| the shard | 2,975 | 0.008545 | 10,940 | 40,333 |
| an account opened, 30 KAS | 2,430 | 0.008 | 10,205 | 42,209 |
| an entry stated | 7,655 | 0.01531 | 3,664 | 4,252 |
| an entry applied (the loop) | 2,981; 3,153 | 0.005962; 0.007073 | 8,821; 17,633 | 9,936 |
| a leaving stated, its bond 8 KAS | 4,582 | 0.009164 | 2,130 | 3,641 |
| **a leaving applied, its note of 5.2 KAS written** | 3,187 | 0.006374 | **16,651** | **183,465** (a note of 0.23 KAS) |
| the note applied to the shard | 4,514 | 0.009028 | 15,616 | |
| a leaving out of its time, ended | 2,445 | 0.006625 | 21,835 | |
| **an offer, its note 5 KAS** | 4,962 | 0.009924 | **9,965** | **201,557** (a note of 0.2 KAS) |
| the offered account bought | 5,395 | 0.012035 | 30,318 | 14,968 |

A leaving's note and an offer's weigh an eleventh and a twentieth of what they weighed. An opening weighs a
quarter, with the anchor at 5 KAS.

**Where the weight is now: the payer's own small plain outputs.** The buy of this run weighed twice run 28's.
Its transaction's outputs, read from its file: the account 30 KAS and the copy 6.004 under ids; the payment
35.17; the change 21.98; and **three fillers of 1 KAS**, 10,000 each (a filler is the payer's own plain
output, written so that a payment stands at the place its script reads it at; the buyer's coins were several
small ones, and every input more is a filler more). The second entry's application and the late statement's end
were heavy the same way, funded from a wallet of 5 KAS. Built after the run: the fillers and the change share
what is left in equal parts (`OBuilt::set_change`); on no node yet.

**(A) A leaving, to the sompi.** An account of 30 KAS, one unit long from 16.77, left at 16.79.

| | KAS |
|---|---|
| the wallet before the statement | 14.49530286 |
| the statement's change (less the bond of 8, 3 and 5, the fee 0.009164 and 0.002 left in the script's copy) | 6.48413886 |
| the bond of 3 back, at the settlement, 29.6 s after the statement landed | |
| 5 KAS to the user's key, at the note's application, 53.1 s after | |
| the wallet after | 14.48413886 |
| paid in all | 0.011164: the network's fee and the copy's 0.002 |

`acct-show` of the statement: "5 KAS of the bond are what its note holds for its user: paid to the user's key
when the note is applied to the shard, and back to the claimer where the statement is ended late or a point of
it nobody answers". The leg gained 0.02 KAS and nothing was asked of the shard: a leaving alone is asked what it
gained less the row's band, which is more than that.

**(C) An offer.** `acct-offer --unit-price 16.95`, no `--note-coins`: "offered for 30.17 KAS ... (its note holds
5 KAS of its user's, paid back with the price)". Bought: "the price, to the account's user 35.17 KAS"; the
seller's wallet rose by 35.17 exactly.

**(D) A leaving out of its time.** Stated with a time 150 DAA before the chain's (the lateness is 100); it
landed 265 DAA after its time. The loop ended it 25.3 s after it landed: "5 KAS what the statement's note would
have held, back to the claimer", "1.5 KAS half the rest of the bond, to who ended the statement", 1.5 in the
script's copy. The user lost 3.011164: the rule's bond and the fees. A time 5,000 DAA ahead the tool does not
send ("the node would refuse it: usable from DAA ...").

**(E) The tool's refusals**, nothing sent: an account of 3 KAS ("the tool writes none under 5 KAS ... (this one
13333) ... --small writes it all the same"); a bid of 0.4 KAS ("none under 10 KAS ... (this one 100000)").

**Found, of the tool.** An entry asks `--seed`, `--more` and the shard's owner's key (`--key`), and `buy` asks
`--limit`: `kpf help` said none of these. An entry sends a coin of 1 KAS to its own key before it states, and
three such were sent by commands that then failed on an argument.

**Not done.** A mark (the feed moved 0.7 % in the whole hour; a gain of 0.5 % over the entry did not come in ten
minutes). Four offers at one moment, with more copies (the funder's budget of the run was spent by the library
and the registry). A point nobody answers, on a node. The copies picked by what the mempool spends, and the
fillers shared with the change (both built after this run's binary).

**Left open on the chain**: the library, the registry, the shard (61 KAS), one account of 30 KAS of the buyer's.
The funder holds 367.8 KAS.
