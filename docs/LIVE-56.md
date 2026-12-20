# Live run 56: a lie held, its member struck and the record voiding it (testnet-10, 20 December 2026)

docs/DESIGN-STAKE-CAP.md 10.5 with a trial judge, on the release build of `f877188f` (`run/w3/kpf-sc1.exe`) and the
operator's own node (rusty-kaspa v2.3.0, `--utxoindex --covenant-index`, JSON wRPC on 127.0.0.1). Run script
`run/w3/sc.sh` (folder `run/w3/sc`).

- **The library of 91** made new by `library create --form bilateral` (`library check`: "the 91 scripts").
- **The committee**: `committee create --struck --epoch-daa 36000 --min-member-stake 10 --min-total 30`, four members
  of 10 KAS (`live3-seat0`, `-1`, `-2`, the liars; `live19-watch`, member 3, honest, its `member run --answer` posting
  its kept price and rolling). **The trial judge**: stakes aged 1,200 DAA, rounds of 1,200 DAA, unbonding 1,200 DAA,
  the least stake 10 KAS (the judge's bounds ask an age at least the round, so not 600 against 1,200); a charge's bond
  1 KAS and 3,000 DAA to contest. One judge stake of 12 KAS (`charge stake`), its owner the victim's loop funder.
- **The market** BTCUSDT, lot 0.001 (index 46.50; tolerance 0.5 %). **P183**: A (`live30-b1`) long 2 at 46.5, margins
  20 and 20. **P249-1**: A long 2 at 46.5 behind its reserve of 40 KAS, B (`live30-b2`) in the position with 20.
- **The victim's loop**: `executor run --dir a --keys A --jobs keep,watch,freeze,void,thaw,charge,decide --committee
  C --judge-stake ST --feed-log M=FEED --listen --funder live30-p1 --out-dir a` (out-dir the folder: finding 6). B,
  the liar, by hand.

## The result

| What ran | Bytes | Compute mass | Storage mass | Fee (KAS) | The end |
|---|---|---|---|---|---|
| The library's genesis (101 outputs at 9 KAS) | 9,086 | 48,446 | 444,391 | 0.444391 | landed |
| `committee create --struck` | 353 | 2,083 | 40,000 | 0.002083 | landed |
| `charge stake` 12 KAS | 319 | 2,049 | 833 | 0.002049 | landed; aged before the charge |
| `member join`, four times | 22,877 | 26,907 | 922 to 3,582 | 0.045754 | landed |
| `committee roll` by member 3's loop (four epoch tables, two day tables) | 25,142 | 32,692 | 240,218 | 0.050284 | **landed 1,144 DAA after the node took it** (finding 3) |
| P183: two `order place`, `order match` | 2,228; 1,988; 4,006 | 8,698; 6,458; 6,306 | | 0.023168 | landed |
| P249-1: `reserve open`, two `order place`, `order match` behind | 2,231; 2,394; 1,864; 9,818 | 8,801; 8,864; 5,334; 13,618 | 110,958 (match) | 0.042635 | landed |
| **B's close of P183 at 41.89** (the feed 46.5485 at DAA 654,205,700): `--next-grid` on a log at 0.9 of the feed | 4,440 | 7,740 | 3,065 | 0.00888 | landed; 0.14 s from the reading to the node; bond 4 |
| **B's close of P249-1 at 41.89**, showing A's reserve (the note asks 9.22) | 5,440 | 9,110 | 5,016 | 0.01088 | landed; bond 1.844 |
| A's loop disputes the price of each | 3,188; 3,187 | 5,288; 5,287 | | 0.006376 each | landed; 2.9 s from the statement's landing |
| The liars' three posts (`price post`) | 453 | 1,813 | | 0.001813 | landed; member 3 posted its 46.5485 itself |
| `price write --from-chain` (41.89 by three members, band nothing) | 6,667 | 15,437 | 75,100 | 0.015437 | landed |
| **B's answers with the note**: P183; P249-1 | 7,480; 7,717 | 13,230; 14,827 | | 0.01496; 0.015434 | landed: RIGHT, "the statement stands again" |
| **A's loop freezes both** (F 4; F 1.844) and marks the lie seen | 2,965; 2,964 | 5,065; 5,064 | 2,872; 3,960 | 0.00593 each | landed |
| **Three charges** by A's loop (members 0, 1, 2), bond 1 KAS | 19,838 | 25,938 | about 40,070 | 0.039676 each | landed after refusals of the same committee output |
| **The contest** of member 1's charge with the judge stake on NO | 12,246 | 18,916 | 118,933 | 0.024492 | landed |
| **The verdict** a round later (`decide`): refuted | 12,066 | 16,466 | 56,183 | 0.024132 | landed at DAA 654,208,044 |
| The settle by A's loop, writing the record | 20,453 | 25,883 | 46,675 | 0.040906 | **taken by the node, never in a block** (finding 2) |
| **The same settle by hand** (`charge settle --fee-rate 400`, sent as a replacement) | 20,917 | 30,067 | 41,868 | 0.167336 | landed: member 1 emptied (2 KAS to the author, 8 burned), **the record** of 1 KAS, DAA 654,205,700 to 654,244,044 |
| **The void of P183** beside the record (`statement void-struck`, by hand: finding 1) | 4,615 | 12,345 | 47,203 | 0.012345 | landed: the position back (40 KAS), B its bond 4, F 4 to the freezer, the kept 3.9 to A |
| **The void of P249-1** beside the record written again | 4,681 | 12,411 | 53,729 | 0.012411 | landed: the position back (21 KAS) |

At the engine (`auditSC_struck.rs`) a charge is 19,838 bytes and 25,938 grams and the slash with the record 20,453 and
25,883, the same here; a freeze 2,962 and 5,062 (here 2,965 and 5,065); a void 4,093 and 7,743 with one coin (here
four coins and their fillers). `market risk` before the lie: four members, the fewest for a quorum three with 30 KAS,
the judge's block, 12 KAS of aged stake, "3 liar(s): 1 to empty"; after: three members, the records. The thaw was
not run (30 days; the engine's).

## What the run found

1. **The loop does not read its own freeze.** From the round after both freezes landed it alarms each round that the
   statement "is spent and its spender was not found, neither waiting at the node nor in the walk of the library's
   copies from the loop's place". The frozen statements' files (written at the send) never get their landing, and
   `voids_and_thaws` passes over an entry with no DAA without a word (`bwatch_hold.rs`, `let Some(landed) =
   en.l.f.daa else { continue }`): with the record in its folder for 40 minutes the loop voided nothing, and it would
   not thaw either. Both voids were sent by hand.
2. **The loop's settle, sent in the round after its decide, bound the charge's landing one DAA late**: its record
   ended at 654,244,045, the decided charge landed at 654,208,044 (and an epoch: 654,244,044). The node took it and
   no block took it in 27,000 DAA; it held the committee and the charge, and each round the loop built the settle
   again with the right end and the node refused it as a double spend of the waiting one. Neither the loop (`sent_c`
   sends no replacement) nor `charge settle` (no `--replace`) can replace it; it was replaced by hand through the
   node's `submitTransactionReplacement`. The loop should settle only a charge read in a chain block.
3. **The committee family pays its fee on compute mass alone** (`FeeMode::Relay`): the roll 21 sompi a gram of its
   storage mass, the contest 21. The roll waited 1,144 DAA for a block; meanwhile member 3's loop followed the
   committee back to the output its own waiting roll spends and sent the same roll 25 times more, each refused. The
   contest, the decide and the voids (26 sompi a gram) landed in seconds.
4. **A price point answered in its 1,800 DAA**: the first two lies were lapsed by A's loop (both bonds back, B's time
   written) because the hand steps (the posts, the note) came after 1,800 DAA; the third, scripted (the posts at once,
   the note from posts waiting at the node, the answers on the dispute's appearance), was answered in about 40 s. The
   epoch tables a member's roll writes carry no DAA in their files: `price write --from-chain` refuses them until
   `node status --update`.
5. A loop's charge is sent for every liar at once: two of the three stayed uncontested (one judge stake), lapse at DAA
   654,209,8xx with their bonds, and hold members 0 and 2 until someone settles them; nobody did. The judge stake's
   12 KAS stays in the judge's pool (its file after the verdict holds 0.5 KAS).
6. By reading, not run: the committee family's sends of the loop (charge, contest, decide, settle) write their files to
   `--out-dir` only, and its jobs read `--dir` and `--sync-dir` (`cobjs`, `records`). The runbook's loop names no
   out-dir (`kpf-out/`): there the charge would be neither contested, decided nor settled by the loop.
7. Thirty minutes after the lie the loop says the feed "has no reading at the grid time 654205700", which the log holds
   (line 424 of 772): it reads the log's recent lines only.
8. `market risk` lists the folder's records without asking the node: one that never stood (end 654,244,045) and one a
   void spent. Its words "aged a week" stand beside a judge of 1,200 DAA.

## KAS

The keys used held 3,354.79 KAS and hold 2,090.55. The difference: the library of 91 (121 copies at 9 KAS: 1,089) and its
registry, the committee's 31 KAS and its tables, the two positions (40 and 21 KAS) and the reserve (40), the judge
stake (12), three notes and the record (1 each), two pending charges (1 each); 8 KAS burned by the slash, about 1.7
KAS of fees. The loop, the member and the feed were stopped by their own process ids; the node runs.
