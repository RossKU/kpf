# Live run 55: the fixes after live run 54 on the node, and an object lost to a killed loop (testnet-10, 17 December 2026)

The release build of `4811e8f` (decisions 116 to 119, no script changed: the library of 86 of live runs 53 and 54). The
market, series and folder of live run 54 (`run/w3/o1/c`, the call at K 42, day DAA 651,636,000). B (`live30-b2`)
writes behind its reserve `18700d3d`; A (`live30-b1`) holds, its loop's take job at `--take-budget 8`.

## The result

| What ran | Bytes | Compute mass | Fee (KAS) | The end |
|---|---|---|---|---|
| B's writer's orders 7, 8, 9 of 10 units at 0.5, behind its reserve | 2,908 | 9,478 | 0.009478 | landed |
| A's loop, budget 8, facing order 7 | | | | **said once, a plain line** ("said again where the order, its reserve or what is left of the budget changes"); no ALARM in the rounds after (decision 118) |
| B's loop ends orders 7 and 8 firm | | | | its line now: "below that value now by 13.06 KAS for all its units, so a taker takes it" (decision 119) |
| **`reserve deposit` of 20 KAS into the 249-form reserve, order 9 resting on it** | **1,715** | **4,815** | 0.004815 | landed; twice (decision 116) |
| `buy --series` by A of order 9, **no `--take-script`** | 2,713 | 9,283 | 0.009283 | its order landed; the copy of `KpfResTakeOption` found at the node (decision 117); the match refused: the reserve, 63.1 KAS after the first deposit, does not take a second row of 10 |
| `order match --series ... --reserve R` by hand after the second deposit, no `--take-script` | 15,278 | 20,118 | 0.030556 | landed; both scripts found at the node |

To let A's buy come in, B's loop was stopped for order 9: from its firm time, a minute after the rest's end, it ends
any order a taker would take, and the two commands of a buy by hand (the order, its landing, the match) took longer.

## What the run found

1. **A loop killed between its submit and its files loses the object.** A's loop stated a holder's mark
   (`KpfBiStateOptionBehind`, spending the position and B's reserve; landed at DAA 651,168,782) and was killed by its
   PID, to change the binary, before it wrote the transaction's outputs. The restarted loops see the position and the
   reserve spent by a transaction "not rebuilt from what the transaction shows": the statement, the position and that
   state of the reserve are in no folder, so no one applies or gives back the mark, and the position's close at the
   day cannot run. Given to an agent: files before the submit, the reader rebuilding the statement, a recovery by hand.
2. **`registry sync --catch-up` over 198 minutes fails at the node's limit:** `Message too long: 16928758 > 16777216`
   (one reply of the virtual chain). The folder's cursor file had grown to 39 MB. Given to the same agent.
3. **A statement already applied stays in the folder** and the loop retried its application every round with the
   doubling pause ("the writer's reserve's file is not in the folder"). Moved to `spent/` by hand; given to the agent.
4. Once (of two runs) one test of the command line failed in the debug build and passed on the rerun.
5. Every size is live run 54's or the agent's dry run (the deposit 1,716 and 4,816 there).

## After the fixes of the lost statement (`7fb7820`, decisions 120 to 124)

The release build of `7fb7820`. The loops of folder c stopped; the lost statement read in by hand:

| What ran | The end |
|---|---|
| `registry read-tx --txid ID --store run/w3/o3c-reg/cursor.json` | refused: the registry's store does not hold the transaction (its cursor's blocks were not walked) |
| `registry read-tx --txid ID --block HASH --daa 651168782`, the block from the public testnet-10 explorer | **"it spends 2 object(s)"**: the position and the writer's reserve from `gone/` to `spent/`, the statement and the reserve it shows written at DAA 651,168,782 |
| The loops again | the holder's loop, the statement past its dispute period, **gave the mark back with the writer's reserve** (the reserve does not pay it); the position followed again, its next mark stated |

A loop's sends now leave `DIR/sending/TXID.json` before the node is asked; none was left by these loops.

The registry's folder of live run 54 (`run/w3/o3c-reg`, its reading stopped at DAA 651,052,800), `registry sync
--catch-up` on the same build (decision 122):

| Pass | What it read | The cursor file |
|---|---|---|
| 1 | 64 answers, 119,040,785 bytes, 42,795 chain blocks; three answers over the limit (16,928,757 and 17,363,173 bytes) asked again within windows of 150, 4,800 and 1,200 blue score on a new connection; short of the present | 302,979,222 bytes |
| 2 | to the node's present: walked and pruned | **468,654 bytes** |

What it then holds agrees with folder c where both followed the same objects (the position and reserve `2001a450`);
it does not hold the positions whose lineage began before its first reading (it began from one take of live run 54),
and it holds A's holder's order of the buy of order 8, which rests and which folder c never kept. Three outputs under
the registry are owed as "not rebuilt: whoever holds its file has it" (decision 121: a written note applied to its
reserve does not show the note's value).

Not built: while a catch-up runs, its store keeps every accepted id of its backlog (the 303 MB above).

## After the marks the reserve does not pay (`f99a4e3`, decisions 125 to 127)

Before it, in about 90 minutes on `7fb7820`, A's loop stated the holder's mark on a call written behind B's reserve
`2152623f` 84 times and saw it given back 75 times (the reserve did not pay it): 153 transactions, each with its fee.
On the release build of `f99a4e3`:

| What ran | The end |
|---|---|
| A's loop, the market near 43.93 | **no mark sent**; one line: the mark (9.64 KAS) is not stated, the reserve would give it back (after it 6.19 KAS free, less than the same move asks for its other rows), what stays kept for the holder (its floor of 10.625 KAS, the close at the day) |
| B's `reserve deposit` of 30 KAS (1,836 bytes, compute mass 5,936) | the line said again (the reserve changed): 35.84 KAS free after the mark, still short |
| B's deposit of 40 KAS more (the reserve then 140.5 KAS, its rows asking 92.5) | **the mark stated** in the next rounds, and after its dispute period **applied with the writer's reserve** |

Two refusals of the node as orphans, each once: A's application of a mark B's loop had applied first, and A's void
of a statement whose output was already spent. The race of two loops over one duty, as in live run 53; an orphan is
not one of the refusals `held_already` counts as sent.
