# Live run 59: the charges a stake contests, the pool paid back, live (testnet-10, 21 December 2026)

Decisions 250 to 254 of `docs/DESIGN-STAKE-CAP.md` ("As built, after live run 58") on the release build of `024e2a79`
(`run/w3/kpf-sc4.exe`) and the operator's own node (rusty-kaspa v2.3.0). Run script `run/w3/sc59.sh` (from
`run/w3/sc58.sh`) on the folder `run/w3/sc` of live runs 56 to 58 (this run's sends under `run/w3/sc/r59`).

- **What live run 58 left, used again**: the library of 91, the struck committee (members 1, 2 and 3 of 10 KAS; member
  0 emptied; its epoch ended at DAA 654,408,000), its judge, the market BTCUSDT, P183b as its void gave it back, the
  two free judge stakes of 12 KAS that run 58's two `legacy settle-pool` wrote (owner `live30-p1`), and the statements
  of live runs 57 and 58 that still stand or are frozen.
- **New**: member 0 joined again (DAA 654,453,692); member 3's loop rolled by two epochs to [654,444,000, 654,480,000)
  (landed 654,454,163: four members, 40 KAS, a price needs 26.8); P183d (A long 2 at 46.32035, margins 20 and 20: the
  keys and terms of P183b); 40 KAS each to B and to the loop's funder `live30-p1`. Later member 0 joined twice more,
  members 1 and 2 once each, and member 3's loop rolled to [654,480,000, 654,516,000) (landed 654,480,089).
- **The victim's loop**: `executor run --dir a --keys A --jobs keep,watch,freeze,void,thaw,charge,decide --committee C
  --judge-stake ST --feed-log M=FEED --listen --funder live30-p1`, no `--out-dir`, no `--resume`. **Member 3's loop**
  `member run --answer` (honest). B and the three liars (members 0, 1, 2) by hand.

## The result

| What ran | Bytes | Compute mass | Storage mass | Fee (KAS) | The end |
|---|---|---|---|---|---|
| The loop's first round, given both free stakes | | | | | it found in its folder live run 56's contest pool (`a/3a391cd5-out0`, DAA 654,208,044), whose 12 KAS receipt no run had paid: paid back as a free stake (settle, 19,887; 25,587; 76,323; 0.076323) and the pool closed the next round (9,882; 10,342; 0; 0.019764; 0.480236 back) |
| The loop started again with one `--judge-stake` (finding 2) | | | | | "judge stakes the loop contests with": run 58's first (12 KAS) and the one paid back (12 KAS): two stakes for three liars |
| `market risk` before the lie, given both free stakes and run 58's spent one | | | | | "aged judge stake now ...: 24 KAS"; the spent one "is not at the node: spent ... counted as none" |
| **Lie 1** (DAA 654,456,700 at 41.75, the feed 46.3935) on P183b: B's close | 4,440 | 7,740 | 3,557 | 0.00888 | landed at DAA 654,456,711; the close of P183d at once was not sent (the run's funding file) |
| The loop disputes it | 3,188 | 5,288 | 2,861 | 0.006376 | sent at DAA 654,456,713 |
| Posts (member 3's loop; the three liars by hand), the note, B's answer | 453 each; 6,307; 6,948 | ; 12,077; 9,978 | | 0.001813 each; 0.012614; 0.013896 | posts landed at 654,456,785 and 654,457,855 to 960; the answer RIGHT at 654,458,444 |
| **The loop freezes it** | 2,965 | 5,065 | 2,824 | 0.00593 | sent in the round that read the answer (DAA 654,458,444), landed 654,458,456 |
| **Two charges** (members 0 and 1), member 2 said | 19,838 each | 25,938 | 40,139; 40,131 | 0.040139; 0.040131 | sent in one round (654,458,452), landed at 654,458,458 and 463, the second on the committee the first wrote |
| `market risk` with the two receipts, run 58's other free stake, a spent stake and a dispute | | | | | "aged judge stake now ...: 12 KAS"; "receipts of contests (not free, counted as none above): 24 KAS"; each receipt said; the dispute "is a charge's dispute, not a stake: counted as none" |
| Two contests, each with its held stake | 12,246 each | 18,916 | 120,092; 120,585 | 0.120092; 0.120585 | sent at DAA 654,459,058 and 066 |
| Two decides: refuted | 12,066 each | 16,466 | 112,700; 114,182 | 0.1127; 0.114182 | sent at DAA 654,460,284 (one built at 279, a DAA early: finding 3 (c)) |
| **The pools pay the receipts back** (`charge settle-pool`, the job decide) | 19,887 each | 25,587 | 75,434; 76,286 | 0.075434; 0.076286 | sent at DAA 654,460,295: each a free stake of 12 KAS again |
| **The paid pools closed** | 9,882 each | 10,342 | 0 | 0.019764 each | sent at DAA 654,460,304: 0.480236 back each |
| **Two settles**, each slash writing a record | 20,453 each | 25,883 | 44,442; 44,912 | 0.044442; 0.044912 | sent in one round (654,460,896), the second on the first's committee (41, 31, 21 KAS): members 0 and 1 emptied, each 8 burned, 2 to the author, 1 the record; the record DAA 654,456,700 to 654,496,295 |
| The loop's void of P183b | 4,099 | 7,749 | 48,417 | 0.008198 | sent at DAA 654,460,910, landed 654,460,926: 2,482 DAA after the answer's landing (run 58: 2,500) |
| **Lies 2 and 3** (DAA 654,463,500 at 41.72; 654,470,400 at 41.83), each on P183b and P183d: B's two closes, the loop's two disputes | 4,440; 3,188 | | | | landed; the liars' posts and the note too late (finding 7): the loop lapsed all four disputes (3,056 bytes, about 0.008 KAS each), the positions and both bonds back |
| **Lie 4** (DAA 654,475,200 at 41.8, the feed 46.4431): B's close of P183b; the loop's dispute | 4,440; 3,188 | | | | landed at 654,475,218 and 240; the close of P183d at once took the same script copy and was not sent (finding 6) |
| Posts, note, B's answer | 453 each; 6,667; 7,104 | ; 15,437; 10,134 | | ; 0.015437; 0.014208 | the answer RIGHT at DAA 654,476,484 |
| The loop freezes it; **two charges (members 0 and 2) with the two stakes lie 1's pools paid back**; member 1, emptied in lie 1, said | 2,965; 19,838 each | | | 0.00593; 0.042099 each | freeze sent at 654,476,483 (landed 507); charges in one round (654,476,496) |
| The loop's void of it, beside lie 1's record | 4,099 | 7,749 | 48,060 | 0.008198 | sent at DAA 654,476,509, 2 DAA after the freeze landed |
| Contests, decides, paybacks, closes, settles (members 0 and 2 emptied) | as lie 1 | | | | contests at 654,477,114 and 124 with those stakes; decides 336 and 341; paybacks 351 and 359; closes 367 and 376; settles in one round at 654,478,956; the record DAA 654,475,200 to 654,514,353 |
| Members 1, 0 and 2 joined again; member 3's roll | 22,877 each; 25,175 | 26,907; 32,955 | ; 203,579 | 0.045754 each; 0.203579 | joins landed before DAA 654,480,000; the roll at 654,480,089: four members, 40 KAS |
| **Lie 5** (DAA 654,481,500 at 41.87, the feed 46.5237) on P183d and P183b, each close given its own script copy (`--script`) | 4,440 each | 7,740 | | 0.00888 each | both landed at DAA 654,481,519; the loop disputed both in one round (654,481,522) |
| Posts, note, B's first answer | 453 each; 6,547; 7,052 | ; 14,317; 10,082 | | ; 0.014317; 0.014104 | the answer RIGHT at DAA 654,482,592 |
| **The loop freezes it while it reads the members' posts for the other dispute** | 2,965 | 5,065 | 2,949 | 0.00593 | sent in round 225 (DAA 654,482,595), which read "4 of the 4 member(s) ... posted" of 654,481,500 for the dispute still unanswered; landed 654,482,614, 22 DAA after the answer |
| Two charges (members 0 and 1) with the stakes lie 4's pools paid back; member 2 said | 19,838 each | | | 0.042358 each | one round (654,482,607) |
| Void beside lie 4's record | 4,099 | 7,749 | 47,874 | 0.008198 | sent at 654,482,618, landed 638 |
| B's second answer; the loop freezes it; its void | 7,396; 2,965; 4,099 | 13,146; 5,065; 7,749 | | 0.014792; 0.00593; 0.008198 | answer at DAA 654,482,976, frozen in that round, voided at 654,482,995 (landed 654,483,014) |
| Contests, decides, paybacks, closes, settles (members 0 and 1 emptied) | as lie 1 | | | | contests at 654,483,228 and 239; decides 654,484,449 and 461; paybacks and closes 471 to 507; settles at 654,485,065 and 087 (finding 3) |

No hand step after a lie's statement landed, other than the liars' (posts, the note, the answers): the disputes, the
freezes, the charges, the contests, the verdicts, the paybacks and closes of the pools, the settles with the records and
the voids were the loop's. The loop's files went to its folder and nothing to `kpf-out`.

## What the run found

1. **Decision 252 holds live.** Lie 1: three liars of 10 KAS, two free aged stakes: members 0 and 1 charged (equal
   weights, by index), each stake held for its charge and taken by its contest; member 2 said, an alarm once ("... 1
   member(s) emptied end the lie (5.8), 2 charged this round ...") and a plain line each round after, until the settles
   ended the mark. No charge lapsed and no bond burned (run 58: 3 KAS). The same in lies 4 and 5.
2. **Decision 251 holds live.** Each verdict's pools paid the loop's receipts back the round after the decides (11 to 22
   DAA) and closed the round after (9 to 29 DAA), 0.480236 of each 0.5 base back; the stakes, aged again, contested the
   next lie: lie 4's charges took the two stakes lie 1's pools paid back, lie 5's the two lie 4's paid back. The job also
   paid back live run 56's receipt, left a receipt since 20 December, and closed its pool in its first two rounds. Given
   that and both `--judge-stake` files the loop held three stakes for three liars, so it was started again with one.
3. **Decision 253, in part.** The charges of a round went one on another and landed together (lie 1: 654,458,458 and
   463); so did the settles of lies 1 and 4. Lie 5's two decides were sent 12 DAA apart, so its settles came due a round
   apart and the second found the committee spent by the first, still waiting: said in a plain line ("waits for the
   loop's own transaction"), sent the next round (22 DAA later), as "Not built, still" has it. Two voids beside one record
   in one round were not exercised (finding 5). Alarms of the loop's own sends are left: (a) "... is spent (its output
   ...) and its spender is not read yet: 1 copy or anchor output(s) the node lists were written by transactions no chain
   block gives at their landing yet", in the round after its own freeze or void landed (lie 1's freeze and void, lie 5's
   second freeze); (b) **a lapse is built again while its own waits**: each of the four lapses was refused twice in the
   next rounds ("already spent by transaction ... in the mempool", then "an orphan where orphan is disallowed"), two
   alarms each; decision 253 covers the freeze, the void and the thaw, not the lapse; (c) a decide built a DAA before its
   lock time: "the verdict ... was not delivered: not submitted, the node would refuse it: usable from DAA 654460280 (now
   654460279)", sent the next round.
4. **Decision 254 holds live, with the two disputes of one time.** Lie 5: the first answer landed at DAA 654,482,592;
   the round of 654,482,595 read the four posts of 654,481,500 for the second dispute, still unanswered, and froze the
   answered statement in that round (landed 22 DAA after the answer; run 58: 189 DAA). The second was frozen in the
   round that read its answer. Lies 1 and 4, one dispute each: frozen in the answer's round (landed 12 and 23 DAA after).
5. **A record spans an epoch past its verdict, so a later lie's freeze is voided at once.** The record's end is the
   decided charge's landing plus the committee's epoch (36,000 DAA: DAA 654,496,295 for lie 1, 654,514,353 for lie 4),
   as the table of the record in `docs/DESIGN-STAKE-CAP.md` has it. Lie 4's statement fell in lie 1's record and lie 5's in lie 4's (lie 5 by
   members joined again after their emptying, in the next epoch): each statement was voided 2 to 4 DAA after its freeze
   landed, before its own charges were contested; its charges still went to their verdicts and emptied the liars.
6. **Two closes of one key pair at one grid time take the same script copy** unless each is given one: lie 4's second
   close was refused for the first's waiting copy, then waited for the next grid reading of the log and gave up after
   35 s (no statement). In lie 5 `--script` named two of the three copies at the node, and both landed. The close could
   keep its grid time on such a retry while the max delay allows.
7. **The run's pace, not the tool: lies 2 and 3 lapsed.** Another process loaded the machine: a DAA read took 6 s, each
   command 10 to 18 s. The liars' posts landed 1,080 and 760 DAA after the lie, the notes 2,100 and 1,530, and the
   answers would have come after the 1,800 DAA of the disputes (lie 3: the run's script found one of the two disputes'
   files). The loop lapsed the four disputes: the positions and both bonds back. Lie 2's lapses came 347 and 535 DAA
   after they were usable (the rounds at the lock time, 654,465,333 and 340, sent nothing); lie 3's 31. Not looked into.
8. **An emptied member that signs a lie in its epoch is alarmed each round with a hand step that does not apply**: lie
   4, member 1 (emptied in lie 1, still in the epoch's table): "the key 744d8dd264591e4f signed a lie of DAA 654475200
   and holds no member now: charge its exit by hand (`charge create --exit FILE --signed-price FILE`)", every round while
   the lie was marked (an emptied member has no exit; once joined again it was "member 1 (10 KAS) not charged", once).
9. **Live run 57's undisputed lie** (DAA 654,302,500 at 41.83): the statements on P183 (`a/b634f75a-...`) and P249-1
   (`a/2fb2354b-...`) still stand at DAA 654,486,000, applied by nobody; the loop says each round "not applied: ... was
   judged WRONG ...; not disputed: the last time to dispute it ... is past". Live run 58's two frozen statements
   (`a/fa06d8cf-...`, `a/ffd37bb5-...`) wait their thaw.
10. The committee is left with members 2 and 3 (20 KAS), below the 30 KAS an epoch table needs: no roll at DAA
    654,516,000 until 10 KAS more join.

## KAS

The keys used held 1,907.48 KAS and hold 1,812.37. The difference, about 95.1: five joins (50: of the six emptied
members' 60 KAS, 48 burned, 6 to the author `live30-p1`, 6 in the records), P183d (40, open), five notes (5, `price
reclaim`), member 3's tables (11 written, 8 retired: 3) and about 3 KAS of fees, less the authors' 6 and live run 56's
pool base (0.48). The free judge stakes: three of 12 KAS (the two the last verdict paid back, in the folder, and run
58's second, unused). The loop, the member and the feed were stopped by their own process ids; the node runs.
