# Live run 60: decisions 255 to 261 on a new struck committee (testnet-10, 21 December 2026)

Decisions 255 to 261 of `docs/DESIGN-STAKE-CAP.md` ("As built, after live run 59") on the release build of `fb1d4fb0`
(`run/w3/kpf-sc5.exe`) and the operator's own node (rusty-kaspa v2.3.0). Decision 261 changed `KpfCommitteeStruck`, so
the committee of live runs 56 to 59 was wound down with the build it was made by (`run/w3/kpf-sc4.exe`) and a new one
made. Run script `run/w3/sc60.sh` (from `run/w3/sc59.sh`), folder `run/w3/sc60` (the old committee's sends under
`run/w3/sc/r60`).

- **The old committee, wound down (old build)**: `member leave` of members 2 and 3 (10 KAS each; 23,352 bytes, compute
  mass 32,552, 0.046704 KAS each): their stakes are released at DAA 680,508,000, about 30 days on
  (`member withdraw --exit run/w3/sc/r60/x-leave2/5cccc5cf-out1-exit.json`, and `x-leave3/2f7743ee-out1-exit.json`,
  with the old build). The eleven price notes of live runs 56 to 59 reclaimed (`price reclaim`, 861 bytes, about
  0.0056 KAS each: 11 KAS back to B). The three free judge stakes of 12 KAS (run 59's two paid back and run 58's
  second) unbonded and withdrawn 1,200 DAA later (`legacy stake-unbond`, `legacy stake-withdraw`: 36 KAS back to the
  loop's funder `live30-p1`).
- **New**: the library of 91 as it was; `committee create --struck --epoch-daa 36000 --min-member-stake 10 --min-total
  30 --from 654544000` with the trial judge of live runs 56 to 59 (stakes aged 1,200 DAA, rounds of 1,200, unbonding
  1,200, the least stake 10 KAS, a charge's bond 1 KAS, 3,000 DAA to contest; the judge block the same,
  `b83e1f1c...`); four members of 10 KAS (`live3-seat0`, `-1`, `-2`, the liars; `live19-watch`, member 3, its `member
  run --answer`); one judge stake of 12 KAS (`charge stake`, owner `live30-p1`); the market BTCUSDT, lot 0.001;
  **P183a and P183b** (A long 2 at 46.73145, margins 20 and 20) and **P249** (A long 2 behind its reserve of 40 at the
  feed's price then, B short with 20); 50 KAS to B.
- **The victim's loop**: `executor run --dir a --keys A --jobs keep,watch,freeze,void,thaw,charge,decide --committee C
  --judge-stake ST --feed-log M=FEED --listen --funder live30-p1`, no `--out-dir`, started once. B and the liars by
  hand (`sc60.sh quick`: the closes with no `--script`, the posts, the note, the answers).

## The result

| What ran | Bytes | Compute mass | Storage mass | Fee (KAS) | The end |
|---|---|---|---|---|---|
| `committee create --struck`; `charge stake` | 353; 319 | 2,083; 2,049 | 40,000; 833 | 0.04; 0.002049 | landed |
| `member join`, four times | 22,878 | 26,908 | 3,564 (the first) | 0.045756 | landed (live run 59: 22,877 and 26,907) |
| The first roll, by member 3's loop | 25,383 | 34,933 | 262,684 | 0.262684 | **only at the end of the epoch that held the creation**: landed DAA 654,580,050 (finding 9) |
| P183a, P183b: `order place` twice each, `order match`; P249: `reserve open`, two `order place`, `order match` behind | 4,006 (match); 2,231 (reserve); 9,818 (match behind) | 6,306; 8,801; 13,618 | 4,980; 38,154; 110,649 | 0.008012; 0.008801; 0.019636 | landed |
| **Lapse test 1**: B's close of P249 at 42.16 (DAA 654,563,000, the feed 46.8481), nobody answers | 5,440 | 9,110 | | 0.01088 | the loop disputed it (landed 654,563,035); **lapsed in the round at DAA 654,564,835, "usable from DAA 654564835"** (3,055 bytes, 0.01464) |
| **Lapse test 2**: B's closes of P183a and P183b at one grid time (DAA 654,567,100 at 42.21, the feed 46.9049), no `--script` | 4,440 each | 7,740 | 2,504 | 0.00888 each | **two copies of `KpfBiState` (`c742d4d2:1`, `90bee7d4:1`), both landed at 654,567,117**; both disputed; **both lapsed in one round at 654,568,944, usable from 654,568,942** (3,056 bytes, about 0.0084 each) |
| **Lie A** (DAA 654,581,300 at 42.16, the feed 46.84975): B's closes of P183a, P183b and P249 | 4,440; 4,440; 5,440 | | | 0.00888; 0.00888; 0.01088 | the two of 183 on two copies (`560e7e3c`, `477965e5`), landed at 654,581,323; three disputes |
| Posts (members 0, 1, 2 and member 3's loop), the note (42.16, three members), B's three answers | 453 each; 6,667 | 1,813; 15,437 | ; 73,784 | 0.001813; 0.015437 | the answers RIGHT, landed at DAA 654,582,023, 126 and 215 |
| **The loop freezes each in the round that reads its answer** | 2,965 | 5,065 | 2,822 to 8,362 | 0.00593 to 0.008362 | sent at 654,582,028, 131 and 220 (5 DAA after each answer) |
| **One charge** (member 0, the one free stake); members 1 and 2 said | 19,839 | 25,939 | 42,397 | 0.042397 | sent at 654,582,031 ("1 member(s) emptied end the lie") |
| The contest; the decide; the pool pays the receipt back and closes | 12,246; 12,066; 19,887; 9,882 | 18,916; 16,466; 25,587; 10,342 | 119,914; 56,453; 68,631; 0 | 0.119914; 0.056453; 0.068631; 0.019764 | contest at 654,582,638; **decide sent at 654,583,849, "usable from DAA 654583848"**; payback 862, close 874 |
| **The settle, member 0 emptied, the record** | 20,454 | 25,884 | 46,894 | 0.046894 | sent at 654,584,462 (600 DAA after the decide landed): **the record DAA 654,581,300 to 654,615,999** |
| Three voids beside it, in one round | 4,099; 4,165; 4,099 | 7,749; 7,815; 7,749 | 48,997 to 57,871 | about 0.0082 each | sent at 654,584,479, each on the record the one before wrote; landed |
| **Lie B** (DAA 654,613,100 at 42.22, the feed 46.91165), signed by members 0 (emptied in lie A), 1 and 2: B's three closes | 4,440; 4,440; 5,440 | | | | the second close: "1 of the 4 at the node (copy of the script KpfBiState) taken by another command of this machine within 30 s: one of the others is taken (decision 259)"; both of 183 landed at 654,613,121 |
| Posts, the note (42.22, three members of the epoch table of the first roll), B's three answers | 453 each; 6,667 | ; 15,437 | ; 70,486 | ; 0.015437 | RIGHT, landed at 654,614,366, 565 and 804 |
| **Each frozen and voided at once beside lie A's record** (DAA 654,581,300 to 654,615,999 holds 654,613,100) | 2,965; 4,099 | | | | freezes at 654,614,371, 572 and 806; voids 13 to 15 DAA after each |
| **Member 0's key said once**, member 1 charged with the stake lie A's pool paid back, member 2 said | 19,839 | 25,939 | | | "charge: the key d95dc11b86858a83 signed the lie of DAA 654613100 and holds no member now: the record ... (DAA 654581300 to 654615999) holds that time ..." once, a plain line |
| The roll of the second epoch, by member 3's loop | 25,656 | 37,436 | 196,438 | 0.196438 | landed at DAA 654,616,018: after the charge, 187 DAA before the verdict |
| Contest, decide, payback, close | as lie A | | | | **decide sent at 654,616,205, "usable from DAA 654616204"** |
| **The settle, member 1 emptied, the record** | 20,454 | 25,884 | | | sent at 654,616,820: **the record DAA 654,613,100 to 654,651,999**; the committee left with members 2 and 3 (20 KAS) |
| The two notes of this run reclaimed | | | | | 2 KAS back to B |

No hand step after a statement of B's landed, other than the liars' and B's (posts, notes, answers): the disputes, the
lapses, the freezes, the charges, the contests, the verdicts, the paybacks and closes of the pools, the settles with
their records and the voids were the loop's, and the rolls member 3's loop's. Member 3's loop was stopped by its
process id at about DAA 654,616,100 and started again at 654,616,220, after its roll (finding 7). The loop's files went
to its folder and nothing to `kpf-out`.

## What the run found

1. **Decision 255 holds live.** Each of the loop's own sends that landed (9 disputes, 3 lapses, 6 freezes, 6 voids)
   was read from the folder's file of its spender, a plain line ("is spent by the transaction of the folder's file
   ..., which landed (the loop's own send, or a file given): read from that file"; 20 such lines): no alarm of the
   loop's own send.
2. **Decision 256 holds live.** "is spent by the loop's own transaction waiting at the node: no duty builds on it this
   round" 30 times, each the round after a send; nothing was built again on a spent object: no refusal "already spent
   ... in the mempool", no orphan, no "left to it" after a restart (none was made).
3. **Decision 257 holds live.** Both decides were sent a DAA after their lock time had passed (654,583,849 against
   654,583,847; 654,616,205 against 654,616,203); no "the node would refuse it".
4. **Decision 258 holds live.** Member 0, emptied in lie A and still in the epoch tables of the first roll, signed lie
   B: one plain line in the whole run, naming the record that holds the lie's time; no alarm, nothing to charge.
5. **Decision 259 holds live, three times.** The two closes of one key pair at one grid time, given no `--script`,
   took two copies of `KpfBiState` and both landed (lapse test 2, lie A, lie B); in lie B the second said the copy it
   passed over.
6. **Decision 260 holds live.** Three lapses, each sent in the round its lock passed: at the DAA it was usable
   (654,564,835), and two in one round 2 DAA after (654,568,944 against 654,568,942). Live run 59: 31 to 535 DAA.
7. **Decision 261 holds live, with and without a roll after the charge.** Lie A: the last roll before the slash landed
   at 654,580,050 to [654,580,000, 654,616,000); the record ends at 654,615,999, `from + epochDaa - 1` (the rule of
   run 59, the decided charge's landing and an epoch, about 654,619,860). Lie B: the roll of [654,616,000, 654,652,000)
   landed at 654,616,018, after the charge (654,614,384) and before the slash (654,616,820); the record ends at
   654,651,999, the end of that roll's tables (run 59's rule about 654,652,210). Lie B was signed with the first
   roll's tables, in which member 0's signature still counted: its statements fell in lie A's record and were voided at
   once. Not had: a roll after the verdict and before the slash; this roll came 187 DAA before the verdict. Member 3's
   loop was to be stopped before the epoch's end and started again after the decide; it was stopped after its roll,
   too late. The script reads the committee's `from` at the slash alone, so the order of the roll and the verdict does
   not enter it.
8. **Alarms of the other side's landing, one an object.** Where a statement or an answer of B's lands, the round its
   output's change wakes (the landing's DAA) finds the object spent and the chain block not given yet: "... is spent
   ... and its spender is not read yet: N copy or anchor output(s) the node lists were written by transactions no
   chain block gives at their landing yet ...: owed, and read on in a round soon", an alarm; the next round, 5 DAA
   later, reads it and disputes or freezes. 17 alarms on 14 objects, all spent by B's closes and answers
   (`KpfBiState`, `KpfBiStateBehind`, `KpfBiAnswerPrice`, `KpfBiAnswerPriceBehind`). Decision 255 reads the spender
   from the folder's own files only, so these stay; the race is decision 255's, of a transaction the folder has no
   file of. Not changed here.
9. **A new committee has no epoch table until the epoch that holds its creation ends.** `roll_steps` asks `(now -
   from) / epoch >= 1`, so with the default `--from` (the present epoch's start) or one inside the present epoch, the
   first roll waits up to an epoch; member 3's loop said "NOT ROLLED: the committee was rolled to [654544000,
   654580000) and no table of that roll is known to this member" each round until DAA 654,580,000. `committee create`
   says "nobody can sign a price until members hold 30 KAS and someone runs `committee roll`", not when. The run chose
   `--from` for a first table at once and got it an epoch later: lie A moved to the second epoch and the run took an
   hour more. Until the roll the loop alarmed each round that the disputed prices had no epoch table (130 alarms,
   lapse tests 1 and 2), as it should.
10. **"Your dispute ... was answered right ... Nothing is stopped"** is alarmed each round from an answer to the void
    of its statement (96 alarms), as in live run 59.
11. **Live run 57's undisputed lie and live run 58's frozen statements** (the old build's loop, one round, dry): the
    statements of DAA 654,302,500 on P183 (`run/w3/sc/a/b634f75a-...`) and P249-1 (`a/2fb2354b-...`) still stand,
    applied by nobody ("not applied: ... was judged WRONG ..."); the two frozen statements of DAA 654,377,100
    (`a/fa06d8cf-...`, F 4 KAS, holding 51.9 KAS; `a/ffd37bb5-...`, F 1.584 KAS, holding 25.652 KAS) were frozen at DAA
    654,378,501 and 500 and thaw from DAA 680,298,501 and 500. The old committee has no member that signs now; no record
    of it covers 654,377,100.

## KAS

The keys used held 1,812.37 KAS and hold 1,651.11 (1,653.11 with the two notes reclaimed last). The difference, about
159.3: the three positions (140: P183a and P183b 40 each, P249's reserve 40 and B's 20), the new committee (41: four
joins and its 1 KAS; of the two emptied members' 20 KAS, 16 burned, 2 to the author `live30-p1`, 2 in the records),
the judge stake (12, free again in the loop's folder), the two rolls' tables (11, paid back by their retires) and about
4 KAS of fees, less the author's 2, the old notes (11) and the old judge stakes (36). The old committee's 20 KAS are its members'
unbonding stakes until DAA 680,508,000. The loop, the member and the feed were stopped by their own process ids; the
node runs.
