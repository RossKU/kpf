# Live run 58: an answer right stops no dispute, live (testnet-10, 20 December 2026)

Decisions 246 to 249 of `docs/DESIGN-STAKE-CAP.md` ("As built, after live run 57") on the release build of `a7d3f1e5`
(`run/w3/kpf-sc3.exe`) and the operator's own node (rusty-kaspa v2.3.0). Run script `run/w3/sc58.sh` (from
`run/w3/sc57.sh`) on live runs 56 and 57's folder `run/w3/sc` (this run's sends under `run/w3/sc/r58`); a small monitor,
`run/w3/sc/loadmon.py`, wrote the loop's `node-load.txt` line each time it changed (`r58/load-log*.txt`).

- **What live run 57 left, used again**: the library of 91, the struck committee (members 1, 2 and 3 of 10 KAS; member
  0 emptied), its judge, the market BTCUSDT, A's reserve, P183b and P249b as their voids gave them back, and the two
  statements of live run 57's first lie, undisputed, on P183 and P249-1.
- **New**: member 0 joined again (10 KAS) before the epoch 654,372,000, which member 3's loop rolled: four members, three
  liars 30 of 40 KAS (a price needs 26.8); P183c (A long 2 at 46.5, margins 20 and 20: P183b's keys and terms); 40 KAS
  each to B and to the loop's funder `live30-p1`; later a judge stake of 12 KAS (finding 2).
- **The victim's loop**: `executor run --dir a --keys A --jobs keep,watch,freeze,void,thaw,charge,decide --committee C
  --judge-stake ST --feed-log M=FEED --listen --funder live30-p1`, no `--out-dir`, **no `--resume`**, started three
  times (below). The loop names one position id, 8c853fd2bfb7e653, for P183, P183b, P183c, P249-1 and P249b: the two
  keys and the terms. **Member 3's loop** `member run --answer` (honest). B and the three liars by hand.

## The result

| What ran | Bytes | Compute mass | Storage mass | Fee (KAS) | The end |
|---|---|---|---|---|---|
| `member join`, member 0 again | 22,877 | 26,907 | 916 | 0.045754 | landed |
| `committee roll` by member 3's loop (to the epoch 654,372,000: four epoch tables, a day table) | 25,055 | 31,835 | 201,518 | 0.201518 | sent at DAA 654,372,237, landed 654,372,307; four `retire-table` of live run 57's tables (3,629 bytes, 0.007258 each): 4 KAS back |
| **The loop on a state that held live run 57's stop** (second start) | | | | | "the loop's state held 1 position(s) stopped by an answer right, as before decision 246 ...: dropped. Nothing is stopped now", once; the key `stopped` gone from `watch-state.json` (finding 1) |
| P183c: two `order place`, `order match` | 2,228; 2,228; 4,006 | 8,698; 8,698; 6,306 | | 0.025408 | landed |
| **The first lie** (DAA 654,377,100 at 42.54, the feed 47.2704) on P183c and P249b: B's two closes | 4,440; 5,440 | 7,740; 9,110 | | 0.00888; 0.01088 | landed at DAA 654,377,122; bonds 4 and 1.584 |
| The loop disputes both | 3,188; 3,187 | 5,288; 5,287 | | 0.006376; 0.006374 | landed at DAA 654,377,142 |
| The posts: member 3's loop (47.2704), the three liars (453 bytes, 0.001813 each) | | | | | landed at DAA 654,377,162; 654,377,702 to 759 |
| `price write --from-chain` (42.54 by three members) | 6,667 | 15,437 | 75,761 | 0.015437 | landed |
| B's answers with the note | 7,299; 7,536 | 10,429; 12,026 | | 0.01562; 0.015072 | landed at DAA 654,378,288 and 654,378,471: RIGHT, "the statement stands again"; **the loop marks each by its statement** (2cb6b2e2..., 8b7ec235...) on the position 8c853fd2bfb7e653: "Nothing is stopped ... Said until the statement leaves the folder, a verdict of its lie, or DAA 655242296" |
| The loop freezes both (F 4; F 1.584) | 2,965; 2,964 | 5,065; 5,064 | | 0.00593; 0.005928 | sent in the round that read the second answer (DAA 654,378,477), landed |
| Three charges by the loop (members 0, 1, 2), bond 1 KAS | 19,838 | 25,938 | 41,254 to 42,358 | 0.041254 to 0.042358 | landed at DAA 654,378,483 to 525, two after a refusal (finding 6) |
| **No contest**: "no --judge-stake FILE is free" | | | | | the one file given was live run 57's contest receipt (finding 2); the three charges lapsed and the loop settled them (20,314 bytes, 0.040628 each, DAA 654,381,522 to 566): 3 KAS of bonds burned |
| **The second lie** (DAA 654,379,300 at 42.48, the feed 47.1985) on P183b, while both marks were said: B's close | 4,440 | 7,740 | | 0.00888 | landed at DAA 654,379,331 |
| **The loop disputes it** (no `--resume`) | 3,188 | 5,288 | 2,864 | 0.006376 | sent 6 DAA after the statement's landing, landed at DAA 654,379,359 |
| The second lie left unanswered: member 3's loop posted (47.1985), the liars did not | | | | | the loop waited at the pace of decision 248 to the deadline (DAA 654,381,159) and lapsed it (3,056 bytes, 0.00803, landed 654,381,694): P183b back, both bonds back |
| `charge stake` 12 KAS (owner `live30-p1`); the loop started a third time with it | 319 | 2,049 | 833 | 0.002049 | landed at DAA 654,384,98x; aged before the third lie's charges |
| **The third lie** (DAA 654,387,900 at 42.5, the feed 47.2238) on P183b: B's close; the loop's dispute | 4,440; 3,188 | 7,740; 5,288 | | 0.00888; 0.006376 | landed at DAA 654,387,912 and 654,387,936 |
| The posts (member 3's loop; the three liars), the note, B's answer | 453 each; 6,667; 7,104 | ; 15,437; 10,134 | | 0.001813 each; 0.015437; 0.014208 | posts landed at DAA 654,387,954 and 654,388,471 to 531; the answer RIGHT at 654,389,138 |
| **The loop freezes it** (F 4) | 2,965 | 5,065 | 2,750 | 0.00593 | sent 2 DAA after the answer's landing |
| **Three charges by the loop** (members 0, 2, 1) | 19,838 | 25,938 | 40,041 to 43,056 | 0.040041 to 0.043056 | landed at DAA 654,389,143 to 373, two after refusals (finding 6) |
| **The loop's contest** of member 0's charge with the new stake on NO | 12,246 | 18,916 | 118,467 | 0.118467 | sent at DAA 654,389,767, 600 DAA after the charge's landing (237); landed |
| **The loop's verdict** (`decide`): refuted | 12,066 | 16,466 | 65,950 | 0.06595 | sent at DAA 654,390,984, landed |
| **The loop's settle**, the slash writing the record | 20,453 | 25,883 | 45,630 | 0.04563 | sent at DAA 654,391,612: member 0 emptied (2 KAS to the author, 8 burned), **the record** of 1 KAS, DAA 654,387,900 to 654,427,011 |
| **The loop's void of P183b** beside the record | 4,099 | 7,749 | 47,858 | 0.008198 | sent at DAA 654,391,632, landed at 654,391,650: the position back (40 KAS), F 4 to the freezer, the kept bond to A |
| The loop settles the two uncontested charges (members 2 and 1), lapsed | 20,314 | 24,914 | 9,043; 7,821 | 0.040628 each | landed at DAA 654,392,373 and 654,392,392 |
| By hand: two `legacy settle-pool` (live run 57's receipt; this run's) | 20,247 | 28,947 | 68,066; 69,420 | 0.040494 each | landed: each a free judge stake of 12 KAS again (status 4), the pools keep 0.5 (finding 3) |

No step after the third lie's answer was sent by hand: the freeze, the charges, the contest, the verdict, the settle
with the record, the void and the lapsed settles were the loop's, in about 2,500 DAA (about 4 minutes) from the answer's
landing to the void's (live run 57: 2,800). The loop's files went to its folder and nothing to `kpf-out`.

## What the run found

1. **Decision 246 holds live.** (a) The state as live run 57 left it held no stop (its own `--resume` had cleared the
   last one, `loop57.txt` 4117), so the first start said nothing of it; with live run 57's stop of its round at line
   4109 written back into `watch-state.json` by hand (`"stopped": [{"position": "8c853fd2bfb7e653", ...}]`), the second
   start said its one line and dropped the key. (b) The second lie, on P183b, a position of the same keys and terms
   (the id 8c853fd2bfb7e653) while the first lie's two marks were said each round, was disputed in the round that read
   it, with no `--resume`; so was the third. (c) The marks ended as written: the first lie's two at the loop's settle of
   its lapsed charges (said last at DAA 654,381,522), while their statements stay frozen; the third lie's at the settle
   with the record (DAA 654,391,612). The statements that stood again were not disputed again (215).
2. **`market risk` counts a receipt as aged judge stake; the loop does not (a defect).** Given live run 57's contest
   receipt (`a/843bdf66-out1-judge-stake.json`, status 6, a receipt), `market risk --judge-stake` said "aged judge stake
   now ...: 12 KAS" (`risk_cmds.rs` adds any stake file of the judge's block, aged, of a key that is not a member,
   whatever its status); the loop's job charge takes a free stake alone (status 4) and said "no --judge-stake FILE is
   free" each round. So the first lie's three charges lapsed uncontested (3 KAS of bonds burned), no record covers DAA
   654,377,100, and its two frozen statements (P183c, `a/fa06d8cf-...`; P249b, `a/ffd37bb5-...`) wait their thaw in
   thirty days (`W_MAX`): the positions' 40 and 21 KAS and about 17 of bonds and freezes. The risk should count a free
   stake alone and say a receipt as one; the
   loop could say at its start that a `--judge-stake` file is not free.
3. **A contest's stake leaves its receipt only by `legacy settle-pool`.** The verdict resolves the pool; the stake stays
   a receipt (status 6, "committed stake leaves only through its pool's settlement") until `kpf legacy settle-pool
   --pool P --receipt R` (one transaction, 20,247 bytes, 0.040494 KAS), which writes it back as a free stake of 12 KAS.
   No job of the loop sends it and no command of the live family names it, and decision 247's line ("a contest holds it
   in the charge's dispute until the verdict gives it back") says more than is built. Run by hand for both receipts.
4. **The wait for an owed answer (248, 249)**, from `node-load.txt` at each round:

   | Between | Rounds | DAA | Requests | getUtxosByAddresses |
   |---|---|---|---|---|
   | live run 57: each of its two disputes left unanswered (round headers of `loop57.txt`) | 93; 94 | 1,800 | about 25 a round (8,085 by round 320) | 6,773 by round 320 |
   | the first lie: the disputes' landing to the answers' | 15; 19 | 1,160; 1,343 | 179; 225 | 83; 101 |
   | the second lie, left unanswered: the dispute's landing to its deadline | 25 | 1,816 | 485 | 295 |
   | the third lie: the dispute's landing to the answer's (rounds 10 to 21) | 12 | 995 | 130 | 70 |
   | quiet rounds after the second lapse | 21 | 3,823 | 102 | 82 |

   The second lie's wait was paced as written: two rounds of member 3's post, slow rounds every 200 DAA, and the times
   of a quarter of what was left before the answer's room (DAA 654,380,461, 778, 849, 927, 960, 985), then every 20 DAA
   to the deadline 654,381,159: 25 rounds, a quarter of live run 57's.
   Such a round still asked 18 to 21 requests (getUtxosByAddresses 12, getMempoolEntriesByAddresses 6) while the first
   lie's three charges and its posts were read too; a quiet round 5. In all, 211 rounds and 2,052 requests
   (getUtxosByAddresses 1,199) over about 25,000 DAA in the two counted starts.
5. **A member's post wakes the loop (248).** Each post woke a round, "an output of a watched object changed", within 4
   DAA of its landing, between the paced rounds: the first lie's (DAA 654,377,162; 702; 755; 759: rounds at 161, 702,
   757, 763), the second's (member 3's at 654,379,447: rounds at 448 and 457, where 0 posts became 1), the third's
   (654,387,954; 388,471; 490; 531: rounds at 953, 470, 490, 530).
6. Live run 57's findings 3 and 4 again: the charges of one round spend one committee output (the first lie: two
   refused once; the third: members 2 and 1 refused three and four times, sent 214 and 230 DAA after the first); the
   void alarmed
   "no copy of the script KpfStmtHold under the id ..." for the two rounds its own send waited (18 DAA).
7. P183c's freeze was sent in the round that read P249b's answer, 189 DAA after its own answer's landing (the rounds
   between said its mark alone); the third lie's freeze came 2 DAA after its answer. Not looked into further.
8. The run's pace, not the tool: the second lie was left unanswered while the first lie's stake was looked into (the
   liars' signatures were never posted); it gave live run 57's case of finding 5, a wait whose posts never come.

**Live run 57's undisputed lie** (DAA 654,302,500 at 41.83): the statements on P183 (`a/b634f75a-...`: 10.66 KAS to A,
29.34 to B) and P249-1 (`a/2fb2354b-...`) still stand at DAA 654,398,480, the loop's last round, applied by nobody. The
loop says each round "not applied: ... was judged WRONG ...; not disputed: the last time to dispute it ... is past"; the
freeze cannot take them (never answered right: 202), so anyone may apply them; B has not.

**`market risk --judge-stake`** with the stake live run 57's contest spent (`r57/x-stake/ea7787ab-...`): "is not at the
node: spent ...: counted as none", and the command read on to the end (rc 0), before and after (decision 247); so with
this run's stake once its contest spent it.

## KAS

The keys used held 1,994.84 KAS (member 0's join added back) and hold 1,907.48. The difference, about 87.4: P183c
(40) and the first lie's two frozen statements' bonds, freezes and kept bonds (about 17), the judge stake (12, free again
at the judge), member 0's stake (8 burned, 2 to the author `live30-p1`), five lapsed charges' bonds (5, burned), two notes
(1 each, `price reclaim`), the roll's day table (1), a pool (0.5) and 1.26 KAS of fees. The loop, the member, the feed
and the monitor were stopped by their own process ids; the node runs.
