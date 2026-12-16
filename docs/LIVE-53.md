# Live run 53: O3b on the node, the writer behind its reserve (testnet-10, 16 December 2026)

The release build of `51ef052` (O3b merged: decisions 92 to 106) and its library of 86 names, written for this run
(nine transactions, 9 KAS a copy). A market of hour 5 (day DAA 650,772,000), its four members on this build; a series
of calls at K 43. B (`live30-b2`) writes 10 calls for a premium of 0.5 behind its own reserve of 50 KAS; A
(`live30-b1`) holds them facing the reserve (`--takes-behind`). Both sides' loops (keep, watch, liquidate, days), one
funder between them; disputes by hand from a third key's funds (`live30-p1`), which no loop takes for its own.

## The result

| What ran | Bytes | Compute mass | Fee (KAS) | The end |
|---|---|---|---|---|
| B's reserve (`reserve open --held 50`), B's order naming it, A's order facing it | | | | landed; the reserve takes the call as it stands, its floors 21.75 KAS after it |
| **The match with the take** (`KpfOrderMatchBehindOption.write`, `KpfResTakeOption`) | **15,278** | **20,118** | 0.030556 | landed (storage 42,539); the premium of 5 KAS into the reserve: 56 KAS, 55 held |
| A's mark by its loop (`KpfBiStateOptionBehind`, the reserve shown) | 6,252 | 10,122 | | 13.3928 KAS at 44.3393, half the floor or more: stood its period (its dispute by hand came late) |
| **The mark applied with the writer's reserve** (`KpfBiApplyWithdrawOptionBehind`) | **8,138** | **11,568** | | the reserve 42.6072 KAS, the leg entered again there |
| The day note of 650,772,000 | 6,268 | 11,568 | 0.012536 | written by A's loop: 43.7008 KAS, 5,868 DAA after the day |
| The close at the day by B's loop (the reserve shown) | 6,294 | 10,164 | 0.012588 | in the money: 7.208 KAS to A, 7.3848 KAS in a note to B's reserve |
| Its point 0 disputed from `live30-p1` (a watcher, at once) | 3,796 | 5,996 | 0.007592 | landed |
| **The answer by the end beside the companion, `KpfBiAnswerCloseOptionBehind`** (A's loop) | **27,274** | **31,264** | **0.054548** | **RIGHT: the statement stands again** (storage 14,465); the model's 27,270 and 31,260 |
| The close applied (`KpfStmtApply`) by B's loop | 2,697 | 5,617 | 0.005617 | the written note's file into the folder |
| **The note into B's reserve, `reserve apply-note`** (`KpfResApplyLeftOptionBilateral`) | **5,720** | **9,220** | 0.011440 | the written call leaves the reserve: 0 KAS more to A, the reserve 49.792 KAS (48.792 held, floors 0) |

The reserve's arithmetic: 55 held after the premium, 13.3928 out at the mark, 7.3848 back by the note less the
applier's 0.2: 48.792 held. A was paid at the close out of what the mark had moved into the position.

## What the run found

1. **Two loops on one funder race for the same duty and the loser reports a refusal.** The day note, the answer and
   the apply were each built by both loops; the transactions are the same, so the second was refused (`already in the
   mempool`, `already accepted by the consensus`, an orphan). Each was an ALARM line in the loser's log while the duty
   had landed. Harmless; a loop could read these three refusals as its duty done (for the last phase).
2. **The close at the day missed its first grid time.** The loop built it at 650,777,900 with less than 50 DAA of its
   delay left; the chain passed 650,778,000 first, the tool refused it as late, and the loop built it again on the next
   grid time. The cost was one round.
3. **The day note 5,868 DAA late**, as LIVE-52's 7,607: the committee had not rolled ahead of the day (decision 39).
4. **A dispute armed after the statement came is late.** The mark's period passed while it was being typed; the
   watcher armed before the close at the day disputed it in the same second. Every size on the node is the model's
   within a few bytes.

Not run here: B's least step or liquidation stated by A's loop, the reserve called by a claim (the note was paid in
full), a writer's order ended firm (decision 103), anyone's close of a called writer's side (`--called`).
