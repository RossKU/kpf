# Live run 49: O2 on the node, a covered call and a protective put (testnet-10, 14 December 2026)

The release build of `361022b` ran the migration and O2 (decisions 56 to 66) with a new library of 78 names, the library and its bilateral registry written by one `library create` (78 copies at 8 KAS and the registry's 8 anchors; the funder went from 1,420.6 to 632.9 KAS over the library and the run). A market of hour 22 on BTCUSDT's feed (variant 22, day DAA 647,928,000), its four members with `--day-notes`. Each pair: an option position and a futures position of the same two keys on that market, merged by `position merge` (`KpfBiMergeOption`), then both sides' loops on the merged file.

| | the option | the futures | the loops |
|---|---|---|---|
| Covered call | `live30-p2` writes `live30-b1` 2 calls at 49 (premium 0.4) | `live30-p2` long 2 against `live30-b1` at 47.795 | P: `keep,watch,liquidate,days --withdraw-surplus`; Q: `keep,watch,liquidate,days` |
| Protective put | `live30-p1` holds `live30-b2`'s 2 puts at 46 (premium 0.3) | `live30-p1` long 2 against `live30-b2` | P: `keep,watch,days`; Q: `keep,watch,liquidate,days` |

## The result

The day note: 47.89915 KAS (both options ended out of the money).

| what ran | the end |
|---|---|
| The merges | Both landed: 7,749 bytes, compute mass 10,249, fee 0.015498 KAS each |
| P's surplus on the covered call (decision 36 on two legs) | 9.4718 KAS withdrawn by P's loop (6,108 bytes) |
| **The end of two legs, on the node** | The withdrawal disputed at point 0 by hand (Q's key, 3,796 bytes); P's loop answered by the several-leg end: **RIGHT, 78,911 bytes, compute mass 84,301, storage 56,029, transient 157,822; accepted**, at 100 sompi a gram of the transient mass: **0.157822 KAS**. Applied: A 5.2530, B 6.0752 KAS |
| **The roll in D's epoch (decision 39), on the node** | No day table of D stood by the epoch's middle; P's covered-call loop rolled the committee, writing D's day table (24,714 bytes, fee 0.049428 KAS, paid by the funder whose key the tables name). Two other loops' rolls were refused at the node at no cost |
| The day note | Written by Q's covered-call loop (6,268 bytes); the others found it |
| Settling at the day (decision 59's first half) | Each pair's ended option settled by a withdrawal of no amount at the note's price, the futures leg at the grid reading (6,066 bytes, 0.012132 KAS), applied: covered call A 5.6406, B 5.6877; protective put A 6.2949, B 12.3051 KAS |
| **The drop** (decision 59) | The covered call's ended option dropped by P's loop (7,529 bytes, 0.015058 KAS): one leg, the futures, goes on. The protective put's drop: refused 84 times (finding 1), then landed; one leg goes on |

## What the run found

1. **A drop writes the day note again, and nobody else's folder follows it.** The drop spends the note and writes it again (decision 59). The covered call's loop wrote the new note's file only to its out-dir, not its folder, and the protective put's folder still held the original note: both its loops built their drops on the spent note, refused 84 times as orphans (the pause up to 40 DAA), until the new note's file was copied in by hand and the old moved to `spent/`. Decision 43's orphan check did not move the note aside. Being fixed: the drop writes the new note into the folder, and a spent note is followed to its re-writing.
2. **The end of two legs is relayed at 0.158 KAS.** Its transient mass (157,822 normalized) sets the fee, about three times the O1 end (0.0578) and twenty-seven times a statement. Under the standard limit (compute 84,301 of 100,000). For the last phase, with LIVE-44's finding 5.
3. **The roll by the loop**: the members of the market's hour had not rolled into D's epoch by its middle (they were started that hour); the loops did, at 0.049 KAS, and the other two loops' rolls were refused at no cost.
4. The writer's guard, the step of several legs (decision 61) and the holder's line with a hedge (37 with O2) did not fire: the price did not move far enough. Not run here: a liquidation of a merged position, `market create --from` (the migration) on the node.
