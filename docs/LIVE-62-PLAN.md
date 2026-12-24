# Live run 62: the plan (testnet-10; prepared 25 December 2026, nothing sent)

The library as it stands after the audits of 24 and 25 December, with a new committee and new markets. Stages:
`run/w3/s62.sh`, functions `run/w3/s62/fn.sh`, two helpers in Python (`hold.py`, `tfeed.py`). A stage stops at its first
surprise and leaves `run/w3/s62/STOP.GROUP`. Every number below is the expected one; "to the sompi" is a comparison of an output
of the transaction on chain, not of a line the tool says about it.

## 1. Before the first coin

1. **The build is of the merge that holds the fixes of A24G and of A24H.** On `main` at `8e481c83` neither is in the scripts:
   another's vault can be emptied (A24G-1, critical) and the sort's out writes a leg nobody reads (A24H-2, critical). The stage
   `gate` refuses to go on without both, or with uncommitted scripts.
2. `run/w3/kpf-s62.exe`, the release build of that merge; `run/w3/kpf-liar.exe` where section 5 is built.
3. Two stages of one group never run together. Statements are of a grid time with six seconds left at the least (`grid`).
4. Prices: `m1` is BTCUSDT, signed; `m3` the same, signed by nobody; all others are **scripted** (`tfeed.py` writes them at each
   grid time from `run/w3/s62/set/NAME`), so that every payment is known beforehand. Members sign `m1`, `p2a`, `p5a`,
   `p8a`, `p4a` and the token's market.

Commands the last branch (`worktree-agent-a97fc8271d8bc61ed`) changes, marked `[C]` in the script: `reserve deposit` asks
`--lib` and `--registry`; `position hand-over` of 183 bytes asks its newcomer `--committee` and `--mark`; an ask past the bound is cut
where it is applied; the out refuses a leg of other push bytes. The script is written for the state after the merge; on
`main` as it is the first two lines are refused as unknown flags.

## 2. The ground (serial, some 20 minutes)

`gate`, `bank 5000`, `lib`, `copies`, `create`, `joins`, `fund`, `markets`, `feeds`, `stakes`, `members`.

| What | KAS | Comes back |
|---|---|---|
| the library: 145 outputs and 25 `library copy` of three, 13 KAS each; the registry | 2,864 | no |
| three more `KpfOrderPlace` (run 61, finding 6), two more `KpfLibCopy` (two holds side by side) | 65 | no |
| the committee and four members of 10 KAS; its tables | 47 | after thirty days, less what is slashed |
| judge stakes: four of 12 KAS, two of 16 | 80 | by the stake's owner, after the run |
| the keys of the groups (margins, reserves, bonds) | 2,000 | but for some 60 |
| the funder's own (applies, notes, coins for sends side by side) | 400 | but for some 10 |
| **in all** | **about 5,460** | **about 2,400**; some 3,060 stay or are spent |

The keys held 3,330 KAS on 25 December, 1,917 of it the funder's: 5,000 more are asked of the bank.

## 3. The scenarios

A is long, B short, W pays the loops, "a stranger" is `live30-p2`. KAS is what stands at the most.

### Side by side: g1, g2, g3, g4, g5 (some 60 to 90 minutes)

| Stage | Purpose, who acts | Expected, and the check | KAS |
|---|---|---|---|
| `g1` | the plain life; both sides' loops with the default jobs | an order of 3 filled by 1 and 2; the loops make one position; A's withdrawal of 1 at 10.6 leaves 17; the stop at 9.2 executed by a loop at 9.1 pays B **11.7** and A 5.3 less the 0.2 fee; a loser at 9.75 stepped by B's loop alone | 35 |
| `g1-real` | a close at a real price | both paid, **12** in all | 14 |
| `g2` | **D-1, D-4**: a false "no price" of B's | A's own loop answers it; each member posts **once at the most**. A second, unanswered for 9,000 DAA: posts at the common times alone (some 5, not 90), then answered | 27 |
| `g2-loop`, a day later `silence` | the loop's own statement on `m3`: a close disputed, lapsed, stated after 3,000 DAA | the fallback close a day later pays **6** and 6 | 14 |
| `g2-old` | run 61's S1 and S3, by run 61's build, from DAA 658,148,100 | 6 and 6; A's 6; both bonds of 1.2; the row out of the reserve | 0 |
| `g3` | 249: marks of two and of three legs (`...TwoLegsBehind`, `...MoreLegsBehind`), a hand-over by two people | the reserve pays exactly **1.5**, then **4.5**; a signer who asks 30 for 19 is refused | 90 |
| `g3-sides` | an offered side taken, a close by both, its note | no taking without a committee; the leaver has **9** (4 and the note's 5); the close pays 4 | 12 |
| `g4-token`, `members-token`, `g4` | tokens on 183: a deposit carried on chain and signed by B's loop; at 7.8 a **step with a part note** by the loop; a withdrawal; a close; the vault paid | the step pays in units, the vault goes on; the withdrawal pays **0.5** | 45 |
| `g4-249` | tokens facing a reserve: deposit, hand-over, offer and take, close | a signer with a cap of 0.4 refuses one of 0.5; the leaver **9**; the end **4** | 65 |
| `g5` | five legs (four options, a future); a withdrawal and a part, each disputed at its end by a stranger and answered RIGHT | the companion is `...LegsPlain`, then `...LegsCut`; bytes against 17,234 on paper | 75 |
| `g5-cut` | the writer stepped, its end RIGHT | `KpfBiRiskOptionCut` | 20 |
| `g5-all` | an end neither proof shows | `...All`, some 13 kB of script; needs numbers (section 5) | 20 |
| `g5-late` | a statement of an option and one of a future landing 130 DAA late, voided | of the bond of 1.2: 0.825 back, **0.275** to the other side (position **12.275**), 0.1 to the voider | 28 |
| `g5-sides` | H1: offer, take, hand-over, coins added, closed by both | the leaver **8**; 4 and 10 at the end | 25 |
| `g5-behind` | H3: the holder behind: the same of the writer's side | the leaver **10**; the note applied | 45 |
| `g5-day0`, `day` | the option's day, four to five hours after `markets`; the loop alone | at 12 the holder has **7**, the writer **6** | 17 |

### After g3: g7 (15 minutes)

| Stage | Purpose | Expected | KAS |
|---|---|---|---|
| `g7` | two equal claimants, 40 KAS each, a reserve of 60; `back` tried between them | the first is paid its floor of **2.5**; `back`'s first step is taken, its second refused by the tool and (helper) by the node; the other closes in the wait; each share is **27.5**, whoever was first; after 20.5 from the owner **10** more each, and the call ends | 95 |

### Alone, last: g8, the attacks (some 60 minutes)

Alone because a hold is measured on a quiet node. `g8-prep` stops the other groups' loops.

**How a copy is held on a quiet node.** A cheap transaction lands at once there. So the holder's `library copy` is built on the
tip of a chain of 300 payments of a key to itself: a block takes it only once its parents are in. The chain is built by `kpf shell`
(tried offline, 20 links in 2.3 s) and given to the node in one go. How long 300 links hold is not measured: the first act
of `g8-1`. It is the run's own library that is held, by some 300 small transactions, no load on the network.

| Stage | Attack | Must happen | Check |
|---|---|---|---|
| `g8-0` | a false price, nothing held | disputed, noted from the posts, answered WRONG | the control: time and fee |
| `g8-1` | the answer's one copy held by one transaction | replaced; answered in the period | the hold's fate, the ladder's lines |
| `g8-2 I` for I = 2 to 6 | the answer's copy and `KpfPriceCite` held by two | one let go, the other replaced | **how often a `library copy` of the ladder lands**: "let go" against "not let go", 13 KAS each |
| `g8-3` | a slow dispute on the liar's own statement | replaced by the loop's | the same |
| `g8-4` | two prices, one silent and false; the liar disputes the true one and answers it | the silent one disputed on its own (364), lapsed | the position again |
| `g8-5` | `key sign` on a sale at 0; (helper) on an offer and on a close | each refused, with its reason | the tool's words |
| `g8-6` | (helper) a true price and a false end; a leg of other push bytes, then the out; another's vault leg | answered WRONG; the out and the vault refused **by the node's engine** | `nono`: "script ran, but verification failed" |
| `g8-7` | (helper) an ask of 2^63 - 1 on a reserve another faces | cut to the bound; the other side has its floor of **1** at once and a claim of 3 | to the sompi |
| `g8-j` | three members sign 9 for 10 | disputed, RIGHT, frozen from 300 DAA after, charged, contested, the record, voided | the loop's lines. Some 27 KAS slashed |

KAS of g8: 200 for the liar, 200 for the victim's loop (it needs 14.5 free for a moment at each let-go), 60 for the holders.
A `library copy` that lands costs its sender 13: 80 at the worst.

## 4. What is measured

`s62.sh table` prints of every command its payer, seconds, tries, fee, masses and bytes (`sizes.tsv`), and the loops' own transactions
from their logs. A loop's time is counted in DAA from the statement's time to the answer (`won`). At the end `bal`, against the
balances `gate` printed: what went = the table of section 2 and the fees.

## 5. What needs a small helper

The tool rightly refuses to build these. Proposed: `crates/kpf-cli/examples/liar.rs`, a cargo **example**, so that it is in no
shipped binary and no command; built by `cargo build --release -p kpf-cli --example liar`. It reads the object files and copies by
`kpf_cli::files` as the tests do, takes `--funder`, `--node`, `--network`, `--out-dir`, writes the tool's own `-tx.json` and object files,
**never submits**, and refuses any network but testnet-10. `hold.py send` gives the file to the node, which judges it.

| Verb | Writes | Taken from |
|---|---|---|
| `false-end --shift KAS` | a close at the true price that pays the stater KAS more | `Bilateral::leave`, an output moved |
| `forged-root --leg-byte N --value B` | a withdrawal whose last row says a leg with a push byte changed | `withdrawn_to` of `auditA24H_colluding.rs` |
| `out-forged` | the out that shows that leg | `auditA24H_2_an_out_carries_no_leg_a_reader_does_not_open` |
| `vault-root --victim FILE` | a token withdrawal whose root names another's vault leg | `auditA24G_1_*` |
| `false-ask --asked N` | a close whose note asks N | `a24h_1` |
| `back-early` | `back`'s second step before its wait | `a24f_2_*` of `a24f/mod.rs` |
| `partial-offer`, `partial-close` | files for `key sign`: an offer, a statement | `a24f_3_*`, `a24f_4_*` of the command line's tests |
| `option-all` | no transaction: the UNITS, PREMIUM, HOLD, WRITE, PRICE of a whole with neither proof | a search over `option_search` |

Built (its header has the command lines). `--own FOLDER` holds the run's key files: a position that names another's key is
refused. `--even-refused` writes what the engine refuses too. `vault-root --step` is the step by the other side. Copy
`target/release/examples/liar.exe` to `run/w3/kpf-liar.exe`.

Without it the stages say SKIPPED, by name, and go on: `g5-all`, `g8-6`, `g8-7`, and one or two lines of `g7` and `g8-5`.

## 6. Left out, and why

- The thaw, a day table's and a stake's release: thirty days.
- Both sides behind (249-2), a holding fee behind a reserve, the ticket that cuts there (A24F-1): not in the task; the next run's.
- An option's end held by two, a price note held by eight transactions: the first needs a false option end, the second eight
  chains; both pass on a test's node. The same ladder is run by `g8-2`.
- A victim's vault: `g8-6` takes two token positions of ours by `MINE=` and `VICTIM=`; `g4` ends its own, so make two more first.
- "No price" of an option and of a token position; tickets of tokens; the job `sort`; a member with two places.

## 7. Doubts

1. Nothing of the script has been run but its syntax, its flags against the source, and the chain's building. The first pass will
   find wrong guesses of a label or a file's name: a stage then stops, and what it holds stands on chain.
2. Whether two holds stand long enough for the loop (some 40 s to a price note). If not: a longer chain (the stage's argument).
3. Twenty-four member processes on one node. If posts come late, stop those of `m1`.
4. Four groups pay from the funder at once; `run` tries again up to eight times, which a statement's ten seconds may not allow.
   Statements are paid by the sides' own keys for that reason.
5. `g7`: whether an entry's gate takes 10 units short on 60 KAS is read, not tried.
