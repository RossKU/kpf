# Live run 47: the day note by the loop with the committee followed (testnet-10, 13 December 2026)

This run used the release build of `762fe74`, which follows the committee every round through its rolls (decisions 45 to 48, after live run 46's finding 1).

- **Market:** hour 14 on BTCUSDT's feed (variant 67), with day DAA 647,640,000.
- **Members:** four, run without `--day-notes`.
- **P10:** a call of 2 units at 46, premium 2.2. The holder (`live30-b1`) had nothing beside its premium; the writer (`live30-p2`) had a margin of 13 KAS.
- **Loops:** both sides ran `keep,watch,days`.

## The result

| what ran | the end |
|---|---|
| The day note by the loop (decision 40) | Before the members' roll into D's epoch landed, the loops said no day table of D stood. They then found it "where its roll wrote it". Once the members' posts reached the quorum, B's loop wrote the note: 47.7864 KAS, at 0.012568 KAS and 6,268 bytes. A's loop found the day table spent for this market's note and did not write a second one. B's loop confirmed the note's file at the node. |
| The close at the day | A's loop closed at the note: one close landed and the other was refused. The apply gave A 3.5728 KAS (2 x 1.7864) and B 13.8272 KAS. |

## What the run found

1. **A loop started from an old committee file waits long on its first round.** The first start was given the run script's newest file, a roll about 35 rolls back. Neither loop finished its first round in more than five minutes. They used no CPU, so they were waiting on the node while reading the rolls back. Copying the members' follow record (`committee-<id>.json`, the record of decision 45) into the folder let a restart begin at the present. Open: the run script should hand the loop the newest record, and the loop could say what it is reading.
2. **Coins before D - T (decision 38) cannot be started by hand.**
   - The tool refuses to put a holder with nothing beside its premium on the exercised line: it says "its end would answer it wrong". It keeps a floor of 3.7074 KAS at the line's rate on the exercised line.
   - The state decision 38 serves is a holder on the exercised line whose due falls short only once the credit lapses at D - T. That state arises only after a move of the price, and the duty's test writes it directly. It has not been run on the node.
3. The roll in D's epoch (decision 39) did not run, since the members roll every epoch. This time no false "passed unrolled" was said.
