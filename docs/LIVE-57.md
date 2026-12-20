# Live run 57: the lie path by the loops alone, after a stop that outlived live run 56 (testnet-10, 20 December 2026)

docs/DESIGN-STAKE-CAP.md 10.5 again with the trial judge of `docs/LIVE-56.md`, on the release build of `3a87d0be`
(decisions 236 to 245, `run/w3/kpf-sc2.exe`) and the operator's own node (rusty-kaspa v2.3.0). Run script
`run/w3/sc57.sh` on live run 56's folder `run/w3/sc` (this run's sends under `run/w3/sc/r57`).

- **What live run 56 left, used again**: the library of 91, the struck committee (members 0, 2 and 3 of 10 KAS; member
  1 emptied), its judge (stakes aged 1,200 DAA, rounds of 1,200 DAA, a charge's bond 1 KAS and 3,000 DAA to contest),
  the market BTCUSDT, A's reserve, and the two positions P183 and P249-1, as the voids gave them back.
- **New**: a judge stake of 12 KAS (`charge stake`, its owner the loop's funder `live30-p1`); member 1 joined again
  (`live3-seat1`, 10 KAS: three liars of four, 30 of 40 KAS); after the first lie, two new positions of the same terms,
  P183b (A long 2 at 46.5, margins 20 and 20) and P249b (A behind its reserve, B with 20).
- **The victim's loop**: `executor run --dir a --keys A --jobs keep,watch,freeze,void,thaw,charge,decide --committee C
  --judge-stake ST --feed-log M=FEED --listen --funder live30-p1`, with no `--out-dir` (decision 241); from the second
  lie with `--resume P183b` as well (finding 1). **Member 3's loop** `member run --answer` (honest: posts its kept price
  where a time is disputed, rolls, retires its tables). B and the three liars by hand, as in live run 56.

## The result

| What ran | Bytes | Compute mass | Storage mass | Fee (KAS) | The end |
|---|---|---|---|---|---|
| `charge stake` 12 KAS | 439 | 3,169 | 0 | 0.003169 | landed; aged before the charge |
| **The loop settles live run 56's two uncontested charges** (members 0 and 2), lapsed (decision 245) | 20,314 | 24,914 | 6,327; 6,891 | 0.040628 each | landed in its rounds 1 and 4 (the second waits for the first's committee output); 1 KAS of bond burned each, the holds ended |
| `member join`, member 1 again | 22,877 | 26,907 | 919 | 0.045754 | landed |
| **`committee roll` by member 3's loop** (to the epoch 654,300,000: four epoch tables, a day table) | 25,055 | 31,835 | 200,177 | 0.200177 | **landed 36 DAA after its send**, no second send (decision 239: in live run 56 0.050284 and 1,144 DAA) |
| The next roll (to the epoch 654,336,000), the committee of three after the slash | 25,055 | 31,835 | 200,373 | 0.200373 | landed 12 DAA after its send |
| six `retire-table` of live run 56's tables by member 3's loop | 3,629 | 5,349 | about 6,215 | 0.007258 each | landed: 6 KAS back; the tables' landing written into their files (decision 244) |
| **The first lie** (DAA 654,302,500 at 41.83, the feed 46.47775) on P183 and P249-1: B's two closes, the three posts, the note | 4,440; 5,440 | 7,740; 9,110 | | 0.00888; 0.01088 | landed; **not disputed: "the position is stopped"** (finding 1); both stand undisputed |
| P183b: two `order place`, `order match` | 2,228; 2,228; 4,006 | 8,698; 8,698; 6,306 | | 0.025408 | landed |
| P249b: two `order place` (A behind its reserve), `order match` behind | 2,394; 1,864; 9,818 | 8,864; 5,334; 13,518 | 110,934 (match) | 0.033834 | landed |
| Two lies on P183b alone (DAA 654,312,000 and 654,317,500): B's close of P249b missed the grid (finding 6) | 4,440 | 7,740 | | 0.00888 each | disputed by the loop (4 KAS) and left unanswered: the loop lapsed both (3,056 bytes, 0.007734), both bonds back |
| **The lie** (DAA 654,320,200 at 41.84, the feed 46.48985): B's two closes | 4,440; 5,440 | 7,740; 9,110 | | 0.00888; 0.01088 | landed; bonds 4 and 1.864 |
| **The loop disputes both** | 3,188; 3,187 | 5,288; 5,287 | | 0.006376; 0.006374 | landed at DAA 654,320,218 |
| The liars' three posts | 453 | 1,813 | | 0.001813 each | landed; member 3's loop posted its 46.48985 itself |
| `price write --from-chain` (41.84 by three members) | 6,667 | 15,437 | 71,647 | 0.015437 | landed; the tables of member 3's roll taken with no `node status --update` (244) |
| B's answers with the note | 7,405; 7,642 | 11,895; 13,492 | | 0.01481; 0.016812 | landed: RIGHT, "the statement stands again" |
| **The loop freezes both** (F 4; F 1.864) | 2,965; 2,964 | 5,065; 5,064 | 7,602; 4,006 | 0.007602; 0.005928 | landed (round at DAA 654,321,652) |
| **Three charges by the loop** (members 0, 2, 1), bond 1 KAS | 19,838 | 25,938 | 40,366 to 42,358 | 0.040366 to 0.042358 | landed at DAA 654,321,659 to 697, members 2 and 1 after refusals of the same committee output (as in live run 56) |
| **The loop's contest** of member 0's charge with the judge stake on NO | 12,246 | 18,916 | 119,710 | 0.11971 | sent at DAA 654,322,278, 600 DAA after the charge's landing (237); landed, no second send (239) |
| **The loop's verdict** a round later (`decide`): refuted | 12,066 | 16,466 | 55,920 | 0.05592 | landed at DAA 654,323,506 |
| **The loop's settle**, the slash writing the record | 20,453 | 25,883 | 46,807 | 0.046807 | sent at DAA 654,324,106, 600 DAA after the verdict's landing (237); landed: member 0 emptied (2 KAS to the author, 8 burned), **the record** of 1 KAS, DAA 654,320,200 to 654,359,506 |
| **The loop's void of P249b** beside the record | 4,165 | 7,815 | 53,154 | 0.00833 | landed in the next round: the position back (21 KAS), B its bond 1.864, F 1.864 to the freezer, the kept 1.764 to A |
| **The loop's void of P183b** beside the record written again | 4,099 | 7,749 | 47,191 | 0.008198 | refused beside the same record in that round, built again beside the new one 150 DAA later and landed: the position back (40 KAS), F 4, the kept 3.9 to A |
| **The loop settles the two uncontested charges** (members 2 and 1), lapsed (245) | 20,314 | 24,914 | 9,043; 8,983 | 0.040628 each | landed at DAA 654,324,695 and 654,324,717 |

No step after the false price was sent by hand: the dispute, the freeze, the charges, the contest, the verdict, the
settle with the record, both voids and the lapsed settles were the loop's, in about 2,800 DAA (under 5 minutes) from the
answers' landing to the second void's. The committee family paid on the mass a block counts where its storage mass is
the larger (the roll, the charges, the contest, the verdict, the settle) and on compute mass where that is (the lapsed
settles); each landed in its round or the next. The loop's files went to its folder and nothing to `kpf-out` (241).
`market risk` before the lie: four members, three the fewest for a quorum with 30 KAS, 12 KAS of aged judge stake,
"aged 1200 DAA (0.0 days)", one record that stands (live run 56's) and two record files passed over (the stuck settle's
and the one a void spent) (decision 243); after: three members, the new record and live run 56's, four files passed
over.

## What the run found

1. **The stop of live run 56 outlived its record.** A position on which a dispute of the loop's was answered right is
   disputed no more until `--resume FILE` (`bwatch.rs`, the state's `stopped`). Live run 56's answers RIGHT (the lie)
   stopped the position id, which is the two keys and the fixed part: P183, P249-1 and every new position of the same
   two keys and terms. The slash, the record and the voids did not lift it. The first lie of this run on both
   positions was "not disputed: the position is stopped"; both statements stood, undisputed, and wait for anyone's
   apply (P183 at 41.83: 10.66 KAS to A, 29.34 to B), the loop saying "not applied: judged WRONG" every round. With
   `--resume P183b` (an argument, no send) the loop cleared the stop in its first round; the answers RIGHT of the lie
   stopped the position again in their round and `--resume` cleared it in the next. Without it, the next lie on these
   positions would stand as the first did. Under the hold the answer RIGHT of a statement WRONG at the feed is what the
   freeze answers: the stop could wait for the judge (set where a charge of that lie is upheld, lifted where a record
   voids the frozen statement). Not built (a choice of the loop's design); written down.
2. `market risk --judge-stake FILE` with the stake the loop's contest spent stops after the quorum: "error: UTXO ...:1
   is not at the node (spent, or not accepted yet)". Without the flag it reads to the end. A spent stake file could be
   counted as none.
3. The loop's three charges in one round spend the same committee output: two were refused 3 and 5 times and landed
   in the next rounds (40 DAA), as in live run 56.
4. Both voids in one round spend the record: the second was refused, and alarmed "no copy of the script KpfStmtHold
   under the id ... is" for the rounds its first waited; it was built again beside the record written again and landed.
5. Between a dispute and its answer the loop runs a round every 20 DAA or so ("a time the loop waits for"): 281 such
   rounds in the run, 8,085 requests to the node by round 320 (getUtxosByAddresses 6,773).
6. The run's script, not the tool: B's close of P249b, behind a reserve that backs two positions now, read for longer
   than the six seconds before the grid time and found "no new reading" in 35 s, twice; fifteen seconds was enough. B's
   coins were too few for the two closes at once; two coins were sent to it.
7. **The thaw cannot be shortened for a trial committee**: `W_MAX` is `int constant W_MAX = 25920000` in
   `KpfStmtHold.sil`, a script of the library of 91, not a term of the committee or of its judge. A thaw on testnet-10
   needs a library of another constant (its own pins). Not run.
8. Not reached: the replacement of decision 238 (every send landed; the loop's line for its waiting settle in round 2
   said "it is replaced from DAA 654300620 where it has not landed", and it landed), and the case of decision 240
   (the rolls landed 36 and 12 DAA after their sends, before the member's next round).

## KAS

The keys used held 2,090.57 KAS and hold 1,994.84. The difference: the two new positions (40 and 21 KAS), B's bonds in
the first lie's two statements that stand (5.868), member 1's stake (10), the judge stake (12, in the judge's pool
after the verdict), the tables of two rolls less the six retired (4), two notes (1 each), the two lapsed bonds burned
(1 each), about 1.5 KAS of fees; the slash of member 0, whose 10 KAS were the committee's already, burned 8 and paid its
author 1 beyond its bond. The loop, the member and the feed were stopped by their own process ids; the node runs.
