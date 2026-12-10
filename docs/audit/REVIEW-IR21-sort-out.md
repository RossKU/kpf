# Review IR21: the sort's out as built, S1 (10 December 2026)

**Scope.** `contracts/KpfBiOut.sil` as built in `9005858..7da65f2` (branch `par/sorts1`), with its paper
(`docs/DESIGN-SORT-LIVE.md`, sections 2, 3, 7, 12 and "As built, S1"), its model and builder
(`crates/kpf-protocol/src/sort.rs`), its tests (`sort_engine.rs`, `sort_cli.rs`, `indexer_cli.rs`'s reader), the
command `position out` (`crates/kpf-cli/src/sort_cmds.rs`), the loop's job `sort` and the Indexer's reader of an out
(`crates/kpf-cli/src/bwatch.rs`). Read against them: the 183 form (`docs/spec/forms.md`), `KpfObject`, `KpfBiMerge`,
`KpfBiHandOver`, `KpfBiDeposit`, `KpfBiState` (the bond), `KpfBiAnswerWithdraw` (the floor and the ask), `KpfLibCopy`,
the exit tickets' binding and the loop's job `exits`, and review IR18 (`REVIEW-IR18-sort-design.md`). Attacked as K (the
middle, the only signer where both positions carry the mark), as a sender or Executor holding a signed out, and as X
or Y. Each attack was tried at the engine (`kpf_protocol::verify`) where a transaction can be built. No node, no
testnet. `docs/PRINCIPLES.md` holds over this page.

Marks: **(m)** measured at the engine or read from the file named; **(c)** computed here from the reference terms
(maintenance 5 %, tolerance 0.5 %, max delay 100 DAA, dispute period 600 DAA, bond rate 10 %, the least payment
`PAY_MIN` 0.1 KAS); **(e)** estimated. Words as the paper's: **K** the middle, **X** the stayer kept whole (P),
**Y** the stayer struck again or split (Q, the larger), **R** what X and Y hold after, **Q'** the rest of Q.

## What to change

1. **Hold each stayer to its floor at its own entry** (IR21-1, medium; fixed). The asks were compared with the floor a
   withdrawal asks at R's entry, P's, for both stayers. P's entry is X's own, but not Y's, and K chooses it. X's ask is
   carried into R and holds Y's withdrawals and is the least of Y's bond, without bound.
2. **The out waits the middle's side times** (IR21-2, low; fixed). Every other change of a key at a letter waits that
   side's time (T29-2); the out did not.
3. **The loop leaves no signed out standing** (IR21-3, low; built after the review). 12.4's kill of an out that has not
   landed (IR12-7's way) was not in the job `sort`, and "As built" did not say so.
4. **A ticket covers one position** (IR21-4, low; built after the review). After a split, Y's one ticket fits R and Q'
   (twins by descent), and the loop counted both covered.

**What holds** (section "Checked, no finding"): every byte of R and Q' is bound to P, Q or a rule; the pot rule with
`diff` of either sign, every letter of K and the pieces at `k` above 1; no value leaves a stayer beyond the least
payment; P and Q are two positions of one id, one terms, one market and form, under no statement; the copy is paid; the
Indexer can be shown nothing the script did not take. In 4,000 random pairs drawn far wider than the paper's model
(entries within half the price, margins 0 to 30 %, asks 0 to 10 %, sizes to 4 x 10^9 units, K's top-ups), 598 outs
taken and 24,518 checks at 41 prices: X short by at most 0.0944 KAS, Y by 0.0613, K above its lines by 0.0944, each
under the least payment; the engine took exactly what the model took (19 of 64) (m).

## Summary

| | Severity | One line |
|---|---|---|
| IR21-1 | medium | The asks compared Y's burden with the floor at R's entry, which is P's and K's to choose (a match of two keys of its own, or a lie of its own on P nobody disputed). K long 10 at 100 KAS a unit against X asking 55 KAS (the floor there), short 10 at 10 against Y: the engine took the out (m). Y's due at 10 is 10 KAS before and after, but X's ask of 55 KAS now binds it: it could take out 4.5 KAS before and nothing after, and its bond to state on R is 11 KAS, above all it is due, where it was 1.12 (m). Unbounded: the ask may reach the floor at the market's limit. Fixed: Y's floor at Q's entry |
| IR21-2 | low | K's side time, which a statement of its own sets (odd, `t0` and 2,601 DAA at the reference terms), held no out: the engine took an out at the rest (6,600) with K's time at 8,001 (m). Through outs to keys of its own, K hands its letter on without the wait a hand-over keeps (T29-2), and the key that takes it states at once: one participant's hold-ups of a position about twice as often (e). Fixed: the lock time at or after K's side times in P and Q |
| IR21-3 | low | The job `sort` signs an out to send it, but never kills one that did not land: 12.4 says K's loop spends the coin of an out not landed within a round (IR12-7), and nothing does. An out left in a mempool stays K's limit given to whoever rebroadcasts it (IR18-3's option), until P, Q, the copy or K's coin moves. K's own loss, and only where an out stalls |
| IR21-4 | low | After a split Y's one ticket fits R and Q' (BIRTH's rule 5, twins by descent). The job `exits` counts a position covered by any ticket that fits it (`bwatch.rs` 3303), so Y's loop places no second ticket, and an execution takes one twin (3151); the other runs without a stop until Y's loop sees the ticket spent and places one, a few rounds later. "Nothing is paid for a renewal" (As built, decision 4) is wrong for a split: one more ticket |
| IR21-5 | note | At `k` above 1 a piece can be the whole (2^31 of 2^31 + 1 units): Q' would hold nothing. The least refuses it unless Y signs (m); signed, Q' is an output of no coin, which no block takes. Holds |
| IR21-6 | note | Anyone delays an out by an addition of 0.2 KAS to P or Q a minute (it re-lands the position, and the rest starts again), a gift into a margin: 12 KAS an hour to hold a pair unsorted. Said in 2.6 for the stayer; anyone may do it |

---

## IR21-1 (medium): Y held to an ask at P's entry, which K chooses

**Path.** 12.3 compares each stayer's new burden with "the floor a withdrawal asks at R's entry": `a_X <= max(ceil(b_Y
u / n_Q), M)` and `ceil(a_Y u / n_Q) <= max(b_X, M)`, `M` the maintenance and the tolerance of `quoteAt(u, e_P)`. The
script read it once, `fl`, from P's entry (`KpfBiOut.sil` at `7da65f2`, 294-304). An ask is an amount: the counter
margin the other side keeps in a withdrawal (`KpfBiAnswerWithdraw.sil` 310-336: `if (ask > floor) { floor = ask; }`,
then no more than the side's due) and the least of the stater's bond (`KpfBiState.sil` 324-336: twice the greater of
the lesser margin and the counter margin asked of the stater, at the bond rate). X's ask is carried into R unchanged,
so in R it binds Y. P's entry is X's own entry, so the second comparison holds X to its own floor; but it is not Y's,
and nothing ties it to Y's: K chooses it, by a match of two keys of its own at any price up to the limit, or by a
withdrawal of its own on P at a lied price that the other key (its own) does not dispute. IR18-7's bound holds it
only within `(0, lim]`. 12.3's "by at most `M` less what it was held to" is true, and `M` is K's.

**The attack** (m: `ir21_1_y_held_to_its_floor_at_its_own_entry`, and the engine at `7da65f2`'s artifacts). P: K long
10 units at 100 KAS a unit against X (a key of K's), K 55 KAS, X 55 KAS, X's ask 55 KAS (the floor at that entry), K's
ask of X 50. Q: K short 10 at 10 against Y, K 5.6, Y 10, each asking the maintenance, 5 KAS. `diff` is -900 KAS (K's
locked loss): Y's margin in R is 910 (its 10 and K's 900, from K's coin: K's pay -839.4 KAS); (i) 910 >= 55, (ii) 955
>= 5.6; the asks as built: 55 <= max(5, 55) and 5 <= max(50, 55). The engine took it (the fee 997,200 sompi).

| Y, at the price 10 (its own entry) | In Q, before | In R, as built |
|---|---|---|
| its due | 10 KAS | 10 KAS (910 and a loss of 900) |
| the ask that binds it | K's, 5 KAS | X's, 55 KAS |
| the most it withdraws | 4.5 KAS (its floor 5.5) | nothing (its floor 55, held to its due) |
| its bond to state (a close, a liquidation of X, a withdrawal) | 1.12 KAS | 11 KAS, above all it is due |

Y's line is unchanged (the pot rule holds); its exits are not. It may not withdraw, and every statement of its own on R
(its close, or its liquidation of X when X stands below its line) asks a bond ten times its old one and above its due.
A Y that cannot post it does not liquidate X at X's line, and at a large enough move X's loss beyond its margin is
Y's: the guarantee "due no less at every price" is about the ends, and Y's way to an end at its line is what this takes.
The ask can reach the floor of the notional at the market's limit (P's entry at `lim`, IR18-7's bound). K pays for it
in coins locked: about `quoteAt(u, e_P) - quoteAt(u, e_Q)` in Y's margin (K long in P) or in X's (K short in P, (ii)),
eighteen times the ask it imposes (c), and back to K when R ends, which Y now struggles to bring about. Unforced, the same
comes of an old P: P entered at twice Q's price holds Y to twice the ask it agreed to, at every price near its own
entry (c).

**Correction (made).** Each stayer is held to its own floor at its own entry: X's ask (which binds Y) at most K's ask
of Y on the piece or the floor of the piece at Q's entry, `ceil(quoteAt(u, e_Q) (mmr + g) / BPS)`; Y's ask on the piece
(which binds X) at most K's ask of X or the floor at P's entry, as before. `quoteAt(u, e_Q)` was already computed for
`diff`; the script keeps it (`wq`, `KpfBiOut.sil` 277) and reads each floor from its own notional (305-311). The model
says it (`sort::out_floor_y`, `out_of`). Where the entries differ by less than about a tenth, with asks at the
maintenance, nothing changes; where P's entry is more than that above Q's, the out is now refused, as it already was
where Q's is above P's: the rule is the same for both stayers. In 12.6's model and `out_random_at_41_prices` (entries
within 1 %) every out is still taken (7,902 of 10,000, m); in the far sample of this review 658 were taken as built and
598 now (m). Tests: the attack refused at the model and the engine; X's ask at Y's floor at Q's entry taken, a sompi
above refused, with entries one apart (5.511 KAS on 2.1's example) and ten apart (5.5 KAS); the mirror, Y's ask at X's
floor at P's entry, taken and a sompi above refused. Before the fix `ir21_1_y_held_to_its_floor_at_its_own_entry`
failed (the model and the engine took the out); after, it passes.

## IR21-2 (low): the out did not wait the middle's side times

**Path.** A side's time is written when it states (`KpfBiState`: `t0 + 2 (max delay + 2 dispute periods) + 1`, odd),
and is kept whatever becomes of the statement (U2, i). Every change of a key at a letter waits it: a hand-over
(`KpfBiHandOver.sil` 111-122, T29-2: "a key changes by section 2's rule and time") and a merge, which waits all four
(`KpfBiMerge.sil` 241-244). The out changes the key at K's letter in P (to Y) and, for the piece, at K's letter in Q (to
X), and checked neither of K's times: it read the position cooldowns and the rest alone. R takes Y's time from Q, so K's
odd time is gone with K.

**Case** (m: `ir21_2_the_out_waits_the_middles_side_times` at `7da65f2`'s artifacts). K stated on P (its time 8,001);
the out at the rest, lock time 6,600: taken.

**What it gives.** The side time bounds one participant's statements on a position to one in 2,601 DAA at the
reference terms; the economics count each statement a hold of the position, the other side unable to liquidate it
meanwhile ("one hold in two lives", `docs/ECONOMICS-AS-BUILT.md`). Through an out to a key of its own (Q: K against
K2, both its keys) K's letter passes to K2 as soon as P has come back and rested (600 DAA), and K2 states on R at once:
the holds follow each other about twice as often (e), each cycle costing a match of two keys (about 0.06 KAS) and an
out (0.01). K2 holds at least K's margin against X ((i)), so X is no worse at any price; it is the time X's liquidation
waits that is lost. Low: time, not coins, and a class the economics already count; but it reopens a rule every other
change of a key keeps.

**Correction (made).** The lock time is at or after K's side time in P and in Q (`KpfBiOut.sil` 212-213), as a
hand-over waits the side's; the model refuses it and `out_lock` (the tool's and the loop's lock time) includes it
(`sort::out_k_time`). X's and Y's times are carried, not waited: each is that side's own at its next statement. After a
middle's withdrawals first (`--withdraw-first`) its time is odd in both positions, so its outs wait `t0 + 2,601`
rather than the withdrawals' landing and 600: about two minutes more a middle (c). Tests: K's time in P and in Q,
refused at the rest and a DAA before the time, taken at it; the tool's lock time is it; the stayers' times carried.
Before the fix the test failed (the model and the engine took the out at 6,600); after, it passes.

## IR21-3 (low): the loop does not kill a signed out that did not land

**Path.** 12.4: "An out that has not landed within a round (its copy taken by another out) is built again on a free
copy and signed again, and the coin of K's that the lost one spent is spent to K's own key, so no signed out stays
valid (IR12-7's way)." The job `sort` (`bwatch.rs`, `fn sort`) builds and sends one out a round through `position out`;
it keeps nothing of the out it sent, and no round spends its coin. "As built, S1" does not list this as a departure.
An out the node refused for a spent copy is dead. One the node took into its mempool and did not mine (a fee at the
relay floor in a full mempool) stays a valid transaction until P, Q, the copy or K's coin moves; whoever saw it may
send it later, when K's line in one position is past its margin (IR18-3's option: 3.2's book, K paid 20 for lines worth
25). A dry run's signed file is the same, on K's own disk.

**Correction (recommended in the review; made after it).** In the job: remember the funding outpoint of the out sent; at
the next round where P and Q still stand and it has not landed, spend that coin to K's own key first (one plain
transaction), then build again. Bounded by K's own loss, and only where an out stalls.

**As built** (`bwatch.rs`, `fn sort` and `fn outs_kept`; `sort_cmds.rs`, `OutSent`). `position out` with `--no-wait` and
a submission the node took hands the loop what it sent: the transaction, P's and Q's addresses and outputs, the coin of
K's a kill spends (its first input of K's funding) and the rate it paid. The job keeps it in the loop's state
(`watch-state.json`, `outs`) with a deadline, its reading's grid time and the max delay, the bound to which K judged its
lines (IR18-8); each later round asks the node once for P, Q, R and K's coins:

- R stands: it landed, done with. P or Q stands no more: another transaction took it first (or the out landed and R was
  spent on at once), and it never lands: done with.
- K's coin is spent while P and Q stand: dead (its kill landed, or another send of K's spent the coin). Its files (its
  transaction, R, Q', the copy) move from the out-dir to its `dry-run/`, so that a later out never takes an R or Q' that
  never stood for a position, and the pair is sorted again in that round.
- Within its deadline: left to land.
- Past it, P, Q and the coin standing: killed. The coin is spent to K's own key alone, at one sompi a gram above the
  out's rate, as the replacement of the out where the node holds it waiting (`submitTransactionReplacement`), else
  plainly. It is kept until the kill lands (the coin listed no more), then dead as above.

While one is kept the job sends nothing else, no out and no withdrawal: their coins would race it. Measured on the
example of 2.1 split at 25 units: the out 5,211 bytes and 0.010422 KAS, its kill 266 bytes and 0.00164 KAS (compute
mass 1,626) (m: `sort_cli`). Two departures from 12.4's words, each said in "As built": the kill waits the reading's
time and max delay, not "a round" (a loop that listens rounds again within a second, before an out it sent can land, and
a kill then would race the out it means to keep); and nothing is built again until the kill has landed (an out built on
another coin at once would be the second option on K's limit while the first may still land).

## IR21-4 (low): Y's one ticket fits two positions after a split

**Path.** A ticket binds `blake2b(terms + i9(T) + birth(9) + legK[0..84] + legK[93..102] + keepLo + keepHi)`: the leg's
head and direction, not its size or entry. R takes Y's birth and time from Q, and Q' keeps Q's, so Y's ticket on Q fits
both where Y keeps its letter (`out_tickets_follow`, m). The job `exits` places a ticket where none fits a side
(`bwatch.rs` 3303: any ticket that `holds` the position covers it), so Y's loop places none on the second twin; an
execution takes the first position that holds the ticket (3151) and skips it where that one is closing, without trying
the twin. A stop on all of Q closes one piece; the other runs without a stop until Y's loop reads the ticket spent and
places one, and that one lands and fires, a few rounds later. Keeps of units sized for Q (a stop that leaves some units)
fit neither piece as meant. No due is less at any price; the stop is late.

**Correction (recommended in the review; made after it).** In `exits`: a ticket covers one position, the first it is
executed on, so a twin without one of its own gets one (0.0834 KAS and 1 KAS of ticket coins, as 5.1 first counted);
the execution tries the next position that holds the ticket where the first is closing. Strike "nothing is paid for a
renewal" for a split in "As built", decision 4.

**As built** (`bwatch.rs`, `fn exits` and `fn covers`). Each ticket covers one position: in the folder's order, the
first that holds it, is not closing this round, and is not covered for that side and key by a ticket before it; a
ticket that finds none covers nothing (it stands, a second stop of that side). The execution of a ticket takes the
position it covers, or the next that holds it where that one is closing. After the round's executions and closes the
cover is counted again: a side of the loop's keys that no ticket covers gets one at the folder's levels, and the job
says so ("of its own: the side's ticket that fits it covers its twin"). So Y's loop places a ticket on Q' in its first
round after the split, before any stop is crossed, and a reading past the stop executes both twins in one round, each
through its own ticket. So whoever executes the first ticket, the twin already holds its own; where the loop's own
execution spends the one ticket before the twin got one, the twin gets it in that round; where Y's own close takes R
without spending the ticket, that ticket covers Q' from then on.

## IR21-5 (note): a piece that is the whole at `k` above 1

At `n_Q` of 2^31 + 1 units, `k` is 2 and `u` of 2^31 gives `uk = nk = 2^30`: every piece is the whole and Q' (one unit)
would hold no margin of either side. The least refuses it unless Y signs (m: `ir21_what_holds`); signed, the builder
writes Q' with no coin, which no block takes (its storage mass), so it is not sent. `u` of one unit gives pieces of
nothing; Y's margin in R is then K's top-up alone, held to (i) and the least (m). Elsewhere a piece is within
`m / 2^30` of its share (c), far below the least payment. Holds.

## IR21-6 (note): an addition delays an out

An addition re-lands the position (`KpfBiDeposit`), and the rest is counted from the landing: anyone, not only the
stayer (2.6), holds a pair unsorted for 0.2 KAS a minute, given into a margin. Not a loss to anyone but the sender.

## Checked, no finding

- **What K chooses of R and Q'.** Every field is bound: R's fixed part is P's (terms and leg, hashed from the shown
  `terms` and `lp`, both bound to P's state); its keys are Y's (with its push) at K's letter and X's at its own; X's
  margin, ask, birth and time are P's bytes; Y's margin is what R holds beyond X's, held to (i), its piece less `diff`
  and `MARGIN_MAX`; Y's ask is its piece of its ask of K, rounded up; Y's birth and time are Q's bytes; 93..120 are P's
  (equal to Q's); the count is `1 + 1000 m` from the two counts; the position cooldown is computed. Q' is Q's fixed part
  with `n_Q - u` units, Q's keys, both margins and asks less their pieces, Q's 93..120, births, count and times. Both are
  written with their own position's redeem script around the new state (the same library), at the first and second
  outputs of the id, which holds no third (`out_writes_and_copies`: every field a unit off refused; `ir21_what_holds`:
  Q' before R refused).
- **The pot rule, both ways and every letter.** `diff = quoteAt(u, e_Q) - quoteAt(u, e_P)` turned where K is short in
  P, each leg's direction A's and turned at K's letter B; X's margin at `76 - 9 kp`, Y's at `76 - 9 kq`, the asks at
  `130 - 9 k` and `121 + 9 k`, each read at the right letter (`out_diff_both_ways_and_k_pays`: the eight letters and
  both orders of entries). Y's line is moved by exactly `diff` at every price; (i) and (ii) hold the two pots.
- **Rounding.** `k = n_Q / 2^31 + 1`; every product below 2^62; margins down, asks up, the rest the whole less the
  piece, so the sums are whole; K's piece in (ii) rounded up against the out; no margin of Q' below nothing since
  `uk <= nk` (IR21-5 for the edge).
- **Value.** R holds exactly its two margins; Q' at least its two; the copy its fee more (a sompi short refused); P and
  Q each at least their margins; K signs every output, so its change is its own; the coins are kept (asserted in both
  random tests).
- **The least, without Y.** Y's margin in R may be met by K's top-up (K's gift to Y, at least 1 KAS less Y's piece
  less `diff` a piece: peeling costs K the least a piece); Y's margin in Q' may not (no top-up enters it).
- **Signatures.** K's of the whole always, `SIGHASH_ALL`; X's where P lacks the mark; Y's where Q lacks it or to pass a
  piece below the least; a signature of nothing or of another key refused (`out_refusals`).
- **P and Q.** Two inputs (P named twice, or Q's third place another, refused: `ir21_what_holds`), each an object whose
  state is shown (the slot's length off by one refused), under one id with no third object of it spent (Q under
  another id refused); one terms, one leg head, 93..120 equal; one leg of 111 bytes (a fee leg of 129 hashes to no
  shown state; a count with the fee flag refused); a statement's state begins `push8(10)` and is no position; a 249
  position is no 183 state. The same position cannot be both (an outpoint is spent once; two equal positions make X Y,
  refused).
- **Cooldowns and the rest.** The rest is read from each input's landing by `OP_CHECKLOCKTIMEVERIFY` (the sequence
  checked with it); the position cooldowns are passed; R's cooldown is nothing new (the later of the two and two max
  delays after each landing), so a stranger's merge of R waits two max delays after R lands (`out_rest_and_cooldowns`).
  The position cooldowns are bounded by landings (an addition writes its landing and a max delay), so no one sets R's
  far ahead.
- **Tickets, offers, statements, parts, steps, merges.** X's ticket follows R; Y's follows R where its letter is kept,
  and Q' (IR21-4); K's on P die; an offered side binds both keys and dies; a statement, a part or a step on P or Q makes
  it no position, so it races the out and the first to land stands. R and Q' are merged by their keys as any position.
- **The copy and the library.** The copy goes on with its script, its id and its fee (0.002 KAS to whoever the prices
  are from, swept by `KpfFeeSweep` through `release`, which names the copy at a place as every script's does); the
  library's outputs equal its inputs. A position of another library is shown to a script of its own library only
  (`KpfObject.go`).
- **The Indexer.** It rebuilds R and Q' from the two positions spent (both orders) by `out_written` and keeps a candidate
  only where its hash is an output's; Y's margin is read from what R holds. A forged out cannot pass the script, so it
  shows the Indexer nothing. The fixes change no byte written.
- **A lied price.** The script reads none. The loop and the tool judge K's own lines at K's own reading (its feed, no
  older than the max delay) and refuse below K's line (IR18-8); a lie there costs K, not a stayer. A lie in a position's
  past enters only as an entry: R's within its bound (IR18-7), and since IR21-1 no stayer's burden reads the other's.

## Fixes, pins and tests

- `contracts/KpfBiOut.sil`: K's side times waited (212-213); `wq` kept and each floor read at its own stayer's entry
  (277, 305-311). 3,027 bytes to **3,165**; the deepest stack over `sort_engine`'s paths **183** of 244
  (182 before; the budget 230). An out of equal sizes is 5,124 bytes (compute mass 8,524, transient 20,496, storage 5,195; 1,024,800 sompi at the
  relay floor), a split 5,211 (9,081, 20,844, 6,918; 1,042,200 sompi): 138 bytes more each; every mass under 100,000 (m).
- `crates/kpf-protocol/src/sort.rs`: `out_floor_y`, `out_k_time`; `out_of` refuses as the script; `out_lock` includes
  K's side times. `crates/kpf-cli/src/sort_cmds.rs`: the rest's line says them.
- Artifacts regenerated (`kpf-artifacts write`; `check` prints "pinned artifacts match a fresh compile"): the
  bilateral manifest, its `SHA256SUMS`, `KpfBiOut.json`. Pins moved (`either_engine`): the 183 manifest `b491f3ab` to `e25ed848`; the live library's 57 `a7f01376` to
  `cd4086c3` (the first 28 unchanged, `5a99f5bd`); its genesis `9b50a311` to `b72a49fe` (67 outputs, 6,008 bytes, 239,978
  grams at 11 KAS and 439,957 at the least copy of 6 KAS, unchanged); its registry `a249b446` to `4841edc3`. The out's
  bytes in `sort_engine` (`OUT_BYTES`, `OUT_STACK`) and `bilateral_fee` (the nineteenth size).
- Tests (`sort_engine.rs`): `ir21_1_y_held_to_its_floor_at_its_own_entry` and
  `ir21_2_the_out_waits_the_middles_side_times`, each failing before the fix and passing after; `ir21_what_holds` and
  `ir21_random_far_and_extreme`, passing before and after; `out_each_rule_at_its_edge`'s asks at Y's floor at its own
  entry (5.511 KAS on 2.1's example: X's ask there taken, a sompi above refused). Run with
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_engine`.
- Every test binary of the default build run (`--no-fail-fast`, `--test-threads=2`): kpf-protocol 96 binaries and its
  library, 896 tests (892 before, four added); kpf-cli 284 tests, as before; all pass. A run killed for memory was run
  again from the binary it stopped at.
- **After the review: IR21-3 and IR21-4 built** (branch `par/sorts1`, after the review line was merged in). The tool
  alone: `crates/kpf-cli/src/sort_cmds.rs` (`OutSent`, handed to the loop by `position out --no-wait`),
  `crates/kpf-cli/src/bwatch.rs` (`fn sort`, `fn outs_kept`, `fn dry_files`; `fn exits`, `fn covers`; the loop's state
  keeps `outs`), `crates/kpf-cli/src/ocmds.rs` (the kill's line names the rate of what it kills), the help. No script,
  artifact or pin moved by them. Tests (`sort_cli.rs`, 4 now):
  - `ir21_3_the_loop_kills_an_out_that_did_not_land`, five rounds against a node of a script: the out sent and kept to
    its reading's time and max delay; left within it; killed past it as the replacement of the out the node holds, the
    coin to K's key alone; dead once the kill landed, its four files moved to `dry-run/`, and the pair sorted again on
    another coin; nothing kept once that out landed.
  - `ir21_4_one_ticket_a_position_after_a_split`: Y's ticket fits both twins; a quiet round places Q''s own ticket; a
    reading past the line executes both twins, each through its own ticket, in one round; with the one ticket executed
    on R, Q' is given its own in that round. Without the change in `exits` it failed at its first round (no ticket
    placed); with the cover counted but the execution as before, at its second (one twin executed).

  Run with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test sort_cli`. Every test binary of the default build,
  after the merge and these (`--no-fail-fast`, `--test-threads=2`): kpf-protocol 96 binaries and its library, 896
  tests, as after the review; kpf-cli 49 binaries, its library and its binary, 286 tests (284 before, the two above
  added); all pass. `cargo run -p kpf-artifacts -- check` prints "pinned artifacts match a fresh compile".

## Decisions for the founder (each with a recommendation, taken)

1. **Each stayer's floor at its own entry** (IR21-1). Recommended and taken: the rule is then the same for both
   stayers, and Y's burden no longer K's to choose. Cost: an out whose P entered more than about a tenth above Q's,
   with asks at the maintenance, is refused (as one with Q above P already was); K's withdrawals first do not help
   there, since a withdrawal leaves the asks as they were. The other way (keep R's entry and bound P's entry near Q's)
   was weighed and left: it would refuse the same outs and more.
2. **The out waits the middle's side times** (IR21-2). Recommended and taken: the rule every other change of a key
   keeps. Cost: after `--withdraw-first`, about two minutes more a middle before its outs.
3. **The loop's kill of a stalled out** (IR21-3). Recommended: build it in the job before S1's run on testnet-10. Not
   built in the review; built after it, as "IR21-3, As built" says. Three choices made there, each recommended and
   taken:
   - The kill waits the reading's time and max delay, not the next round: a listening loop rounds again within a
     second, and a kill then races an out about to land. At the reference terms that is ten seconds.
   - Nothing is built again until the kill has landed, and the job sends no other out and no withdrawal while one is
     kept: a second out on another coin would be a second option on K's limit while the first may still land.
   - A dead out's files go to `dry-run/`: an R or Q' that never stood is never taken for a position by a later out.
4. **One ticket a position** (IR21-4). Recommended: the job `exits` change above, before stops are kept on positions a
   sort splits. Not built in the review; built after it, as "IR21-4, As built" says. Two choices made there, each
   recommended and taken:
   - A ticket left standing where the side's own close took its twin without spending it covers the other twin from
     then on, and no second ticket is placed for it.
   - A second ticket of a side (one that covers nothing) is left standing, not spent: the loop cannot tell a stop the
     user placed from a spare, and its coins come back when the position ends.
