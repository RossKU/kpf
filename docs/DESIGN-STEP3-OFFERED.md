# Step 3 of the whole design: the offered side and the watch's loop (on paper)

Status: step 3 of `DESIGN-WHOLE.md` (WHOLE) as its sections "The last reading" and "Decided" hold (3 December 2026),
and only it. On paper; read by one reviewer against the code (review T33, the last section, which holds over the
rest where they differ; its corrections are made in the text); nothing built or run; feature `bilateral`,
testnet-10 alone. REST is `DESIGN-BILATERAL-REST.md` (its review R1 to R12 holds over it), LEGS is
`DESIGN-STEP2-LEGS.md` (its last sections hold), STEP2 is `DESIGN-BILATERAL-STEP2.md`. **CHOSEN HERE** marks a choice
with its reason. Scripts are named by their files on disk today (`KpfBiHandOver.sil`); those names change with batch 2
of `NAMING-AUDIT.md` (5.3). Numbers are marked (m) measured, (c) computed from the scripts or from measured
numbers, (a) assumed.

## 0. What step 3 gives, and what stays unsafe

**Given.** (1) A participant leaves a bilateral position without its counterparty's signature: it signs once a
note offering its side for a price; whoever pays it takes the side by its own signature, at once, with no price read
and no committee asked; the counterparty's position goes on with a new key facing it. (2) A loop that watches its
keys' positions, disputes a wrong statement within the period, answers disputes, applies what stood, liquidates
with the participant's own key, and alarms without ever stopping. (3) That watch delegated to an Executor given the
participant's public keys and its folder, and no key: it can take nothing. (4) Before each signature: the
committee's fewest members of a quorum and its stake against what stands under it, the period against the loop's
measured latency, step 2's warnings. This lifts "no bilateral position with a stranger before the offered side".

**Not given, said first.**
1. A lie nobody disputes within 600 DAA (60 s) takes the other side's margin in that position (T29-9). After a
   set-off its bond can be 0.20 KAS against a pot of 44.84 (m, T32-5): it pays unless caught 99.55 % of the time
   (c); a delegated participant cannot take that surplus out. A watch's uptime of 0.99 is (a). Step 4's bond.
2. The loop judges prices by its own feed (the committee signs only where a statement is disputed): a lie within
   its margin of 16 basis points beyond the tolerance passes (0.32 KAS at a notional of 200, where it closes, (c));
   where the committee's price and its feed part by more, it loses one bond (4 KAS at 20/20, (c)) and stops on
   that position until told, its margin exposed meanwhile.
3. A quorum that lies (11 of 15 equal members, (c)) takes the pot of any position whose other side is its
   accomplice, at any size; bounded by nothing on chain. Nobody liquidates for a sleeping winner (step 7).
4. T29-8 is narrowed, not closed: the counterparty ends any note once per 2,700 DAA for about 0.02 KAS (c). A
   leaver whose loop places it again is takable about 70 % of the time (c); one offline has no exit by offer.
5. A broken position (T32-7), an inherited odd side (T32-8), a position whose history was not kept: the tool alone.

## 1. What this rests on

| Rule | Where | Used in |
|---|---|---|
| A hand-over waits for the side's own cooldown and writes it, the parity kept (T29-2; L1) | `KpfBiHandOver.sil` 111-123 | 2.3: the taking is held to exactly the same |
| An addition changes the two margins and the position cooldown and nothing else | `KpfBiDeposit.sil` 99-114 | 2.1: what the note's hash leaves out |
| Every statement writes its stater's side cooldown, odd, into every end (U2 i) | `KpfBiState.sil` 228-234 | 2.4, 2.5 |
| Only the other side states a liquidation (U2 iii); its `t0` is held to the stater's cooldown alone | `KpfBiState.sil` 173-184 | 2.3's `delta`; 3.4: no delegate liquidates |
| A merge or net by nobody or one side: never stated on, held two max delays (R2, T32-2, T32-3, T32-9) | `KpfBiMerge`, `KpfBiNet` | 2.4 |
| The committee signs a grid time where a statement of it is disputed; nothing is published in ordinary running | the decision of 22 November | 3.3 |
| A dispute until `t0 + max delay + period`; an answer a full period after the dispute lands | `KpfStmtDisputePoint.sil` 142, 166, 248 | 3.2, 4.2 |
| A dispute period of 600 DAA at the least, held by `KpfOrderMatch` | `KpfOrderMatch.sil` 52, 212 | 4.2 |
| An output under an id holds about 5 KAS where it can (the founder, 30 November) | `ARCHITECTURE.md` 15.21 | 2.2 |
| One library of the 75 and the bilateral scripts, the testnet's expedient (L4) | `bilateral_build.rs` 49-53 | 2.6 |

## 2. The offered side

### 2.1 The note

A note stands under the bilateral registry's id beside the position it names. It is placed through an anchor of tag
28 as an order is, so **it does not spend the position**: the stayer's statements, additions and merges never race
it. Its state is

`blake2b(i9(31) + push(h) + push(key) + i9(side) + i9(base) + i9(price) + i9(gift) + push(to) + i9(expiry))`

where `i9` is `0x08` and 8 bytes. No `.sil` begins a state with `i9(31)`.

| Field | What | Why |
|---|---|---|
| `h` | `blake2b(push(fixed) + m)`, `m` the 183 bytes with A's margin (67), B's margin (76), the position cooldown (85) and **the other side's cooldown** (175 where the side is A, 166 where B) written as zeros, push bytes kept | an addition changes only the first three (`KpfBiDeposit` 113), so the note outlives every addition; the other side's cooldown is left out so that the stayer's statements that end wrong, lapse or are voided leave the note standing (**CHOSEN HERE**: nothing of the leaver's side depends on it, and the taker reads it when it signs) |
| `key`, `side` | the leaver's key, 1 (A) or 2 (B) | the taking pays `key`; `cancel` asks its signature; the taking reads the key at the side's place, so a note of a key that is not that side's is of no position |
| `base` | the side's margin when offered | a floor (the taking is refused below it) and the base of the payment |
| `price`, `gift` | what the taker pays the leaver; what the taker keeps of the note's coins | a losing side given away with coins (REST 2), with no signature of the leaver at the taking |
| `to` | a key, or 32 zero bytes for anyone | a hand-over agreed with one newcomer |
| `expiry` | the DAA from which anyone refunds it; 0: none, and 90 days unchanged | as an order (`KpfOrderCancel`): soft, the taking is not refused after it; the tool writes one hour by default |

**No floor on the other side's margin** (**CHOSEN HERE**, review T33's Q7): the taker's signature covers the
position's input it read, and a withdrawal by the stayer at prices equal to every entry lowers the stayer's margin
and keeps `h`; a floor would leave such a note untakable until somebody paid into the stayer's side.

**The leaver is paid `price + (side's margin - base) + (note's coins - gift)`** (**CHOSEN HERE**: margin the leaver
or its auto top-up adds after the offer goes back to it coin for coin). The note holds `gift + NOTE_MIN` at the
least, so the payment is 0.2 KAS or more.

### 2.2 `KpfOfferPlaceBilateral`: placed, cancelled, refunded

Entries (named now as they stay; entry names enter the bytes): `place`, `cancel`, `refund`, `release`.

`place(who, ageb, slotLen, h, key, side, base, price, gift, to, expiry, s)`; the anchor at `who`:
1. The version is 1; the age shown is not below zero.
2. The three places of `who` name one input, its slot's redeem script the last `slotLen` bytes of its signature
   script, paying to its hash; its state is `blake2b(i9(28))`, an anchor.
3. `key` signs the whole transaction (65 bytes, the last `SIGHASH_ALL`).
4. `side` is 1 or 2.
5. `base`, `price`, `gift` are each 0 to `MARGIN_MAX`.
6. `expiry` is 0, or a time below `LOCK_TIME_THRESHOLD`.
7. The anchor's id has one input and two outputs: the first (`OpCovOutputIdx(id, 0)`, as `enters` writes an
   order: `KpfOrderPlace.sil` 99-105) is the note, the slot's script with the note's state, holding at least the SUM
   `gift + NOTE_MIN` (not `KpfOrderPlace.sil` 154's greater of the two, which would let a gift pay the leaver dust);
   the second is the anchor again, its own script, holding no less.
8. The copy goes on (its script and id, its fee of 0.002 KAS more, as many outputs of the library as inputs).
Not read: `h` (a note of no position is taken by nobody, at its maker's cost) and `to`.

`cancel(who, ageb, slotLen, h, key, side, base, price, gift, to, expiry, s)`; the note at `who`:
1. Version and age as above. 2. One object: the note, its state built from the fields shown with tag 31.
3. `key` signs the whole. 4. The note's id has one input and no output; `key` is paid all the note holds, at the
note's index. 5. The copy goes on.

`refund(the same fields, f)`: anyone sends it.
1. Version, age, one object, the note's state as `cancel`'s.
2. With an `expiry`, input `f` landed at or after it; with none, the note's age is `IDLE_DAA` (90 days) or more.
3. The note holds `NOTE_MIN` at the least.
4. No output under the id; `key` is paid at the note's index all it holds less `PAY_MIN` (0.1 KAS), the sender's.
5. The copy goes on.

**Estimate**: about 1,700 to 1,900 bytes (`KpfOrderPlace`'s entry at 854 and `KpfOrderCancel`'s two at 1,370; each of the
three entries builds the note's hash); a placement about 2.75 to 2.95 kB (1,904 less 854, and the script), a cancel
or refund about 2.6 to 2.8 kB; the stack within `KpfOrderPlace`'s 66 of 244. **The carrier** (**CHOSEN HERE**): the
script's least is `NOTE_MIN`, as `KpfOfferPlace`'s; the tool puts 5 KAS (15.21), back to the leaver at the taking or a
cancel. A note of 0.2 KAS weighs 200,000 of a block's storage mass (m, `KpfOfferPlace` in live run 28: 201,557); of 5
KAS, 8,000 (c), so a placement weighs about 46,000 with anchors of 1 KAS (as an order's 45,754, (m)) and about
16,000 with anchors of 5 KAS (c).

### 2.3 `KpfOfferTakeBilateral`: the side taken

`take(who, ageb, slotLen, fixed, moving, side, base, price, gift, to, expiry, delta, n, f, t)`, fifteen arguments:
the newcomer `n` signs the whole; the position at `who[0]`, the note at `who[1]`, `who[2]` the same as `who[1]`.
1. Version 1; the age not below zero.
2. Two objects: `who[0]` and `who[1]` are different inputs, each a slot of the library as above.
3. The position's state is `blake2b(push(fixed) + moving)`, `moving` 183 bytes by its type.
4. The note is under the position's id; its state is built from `h` (computed here from `fixed` and `moving` as
   2.1 says), the key at the side's place in `moving` (1..33 for A, 34..66 for B), and the fields shown.
5. `side` is 1 or 2.
6. `to` is 32 zero bytes or `n`.
7. `n` is neither key of the position (the other side's would make a position of one owner, the leaver's own moves
   only its time: `KpfBiHandOver` 102-106).
8. The side's margin is `base` or more. The other side's margin is not read.
9. `delta`, what the newcomer adds to the side's margin, is 0 to `MARGIN_MAX`, and the side's margin with it is
   `MARGIN_MAX` at the most (**CHOSEN HERE**, review T33's Q8: the stayer may liquidate the newcomer at a grid
   time up to a max delay before the taking, and an addition after it waits the position cooldown; `delta` lets a
   newcomer cure a side near its maintenance in the taking itself, about 40 bytes).
10. The position's input holds at least its two margins.
11. Input `f` landed at or after the side's cooldown. The cooldown written is the later of it and the position's
    input landing and the max delay, one DAA more where that would change its parity (`KpfBiHandOver` 117-123).
12. `n` signs the whole transaction (`signedBy`).
13. The id has two inputs, the position and the note, and one output: the slot with the position's state in which
    `n` stands at the side's key, the side's margin is raised by `delta` and its cooldown is that of 11, nothing
    else changed, holding at least what the position's input held and `delta`.
14. The output `outputs.length - 1 - 4 j` (`j` the position's input), past the inputs' count, pays P2PK of the
    side's key at least `price + (side's margin - base) + (note's coins - gift)`, the margin read before `delta`
    (each part within `MARGIN_MAX`: no sum passes 64 bits).
15. The copy goes on.
Not read: the legs (a chain that does not open: T32-7), any price, the meaning of the parity it keeps, the terms
and periods (carried; 600 DAA or more from the match). The gift is wherever the taker's signed transaction puts it.

**Estimate**: about 1,300 bytes (`KpfBiHandOver`'s 701; a second slot and the note's hash, about 250; `h` with four
places zeroed, about 120; the payment, the floor and `delta`, about 220); a taking about 3.2 kB (2,281 on a node for
a hand-over (m, LIVE-34), less 701 and one signature, with the script, the note's slot and fields), above the
measure's 3 kB. The stack about 70 of 244 (`KpfBiHandOver` asked 41 with ten arguments). Its storage mass is small: no
output under the id holds less than the position's pot.

### 2.4 How it meets the legs step

| Of step 2 | What the taking does |
|---|---|
| Up to six legs | Nothing of legs: the fixed part (terms and the root of every leg) is in `h` as a hash. A side of n legs is taken whole, both summed counter margins with it |
| The mark (`count = n + 1000 m`) | Carried in `h` and in the output. The newcomer inherits the leaver's consent: its position is merged across markets with its other marked positions with the same counterparty. Shown before it signs |
| The position cooldown (85) | Left out of `h`, not read, not written: no addition holds a taking, and a taking holds no merge. A taken position that nothing ever added to, merged or netted carries no cooldown and joins a merge at once (T32-9, unreviewed: its reader reads this line with it) |
| A side's cooldown and its parity | The leaver's is waited for and written again, odd stays odd (rule 11). A side whose holder ever stated is taken odd: the newcomer's key alone never merges or nets it (T32-8, inherited); the stayer's may. A liar cannot clear its parity by offering to a key of its own |
| The other side's cooldown | Left out of `h` (2.1); carried in the output as it is |
| The prices promised, or the sentinel of several legs | Carried; nothing reads them in this step |
| One margin a counterparty (merges) | Positions merge between the same two KEYS: after the taking the position is the newcomer's and the stayer's, merged with their others; the leaver's other positions with the stayer are no longer merged with it |

### 2.5 What ends a note, what holds it, and what is left

| Change to the position | The note |
|---|---|
| An addition to either side | stands, takable at once after it (the taking is not held by the position cooldown) |
| A statement of either side, while it stands | not takable: the position is then a statement's object |
| A statement that stood its period and is left unapplied | not takable for as long as nobody applies it (only `KpfStmtApply` ends it); anyone may apply, and the loop applies every statement that stood on its positions (3.2, 5) |
| The stayer's statement ended wrong, lapsed or void | stands (its cooldown is out of `h`) |
| The stayer's withdrawal applied | dead where any leg's price at its `t0` is not its entry: the root is struck again (`KpfBiState.sil` 256); where every price is its entry the root is the same and the note stands, the stayer's margin perhaps lower |
| The leaver's own statement, however it ends | dead: the leaver's cooldown is in `h` (its own choice) |
| A close or liquidation applied | dead with the position |
| A merge, a net, a hand-over, another taking | dead: the root, the count, a counter margin or a key changes |

**The stayer ends a note cheaply, so T29-8 is narrowed, not closed.** It adds 0.2 KAS to its own margin, withdraws
0.1 at its next grid time and applies it: about 0.02 KAS of fees (c), the coins its own; once per its cooldown,
2,601 DAA after its statement's time (c; 2,700 at the engine, (m) T32-6). It may also merge alone two positions the
leaver could not merge alone (the leaver's own time odd: T32-8), or one made by filling the leaver's resting orders.
**The answer in step 3**: the leaver's loop places the note again as soon as the stayer's withdrawal is applied
(`--reoffer`, at the participant's own price, opt-in); from then to the stayer's next statement is about 1,900 of
every 2,700 DAA (c), so the note is takable about 70 % of the time against a stayer that does only this. A `--to`
hand-over dies with each re-strike and is placed again the same way. The tool keeps no resting order from an
offering key, merges before it offers (R10), and says when the stayer can next end the note (4.3, 8). **Left
over**: a leaver whose loop is offline has no exit by offer until it returns (a close alone, about two minutes,
remains). No decided step closes it (open question 3).

Two positions with one `h` (two fills of the same orders at one price, R10) share a note: the taker takes either;
the floor and the leaver's payment of margin added keep both whole.

### 2.6 Sizes, and the library

| | Scripts | Copies in the genesis | Storage mass at 8 KAS a copy (of 500,000) | The tool's least (`bilateral_lib_copy_least`) | Locked |
|---|---|---|---|---|---|
| Today | 75 + 12 = 87 | 88 (and the second `KpfPriceCite`) | 440,023 (m, LEGS) | 8 KAS | 704 KAS |
| After step 3 | 75 + 14 = **89** | 90 | 450,023 (c: 5,000 a copy) | **9 KAS** ((89 + 2) x 4 x 10^12 / 450,000 = 8.09) | 810 KAS at 9; 720 at 8 |

It fits a block at 8 KAS with 10 % to spare (9 % with a fee pool beside it: 455,023); at 7 KAS it does not (90 x
5,714 = 514,286 (c)). From 89 scripts the tool's least asks 9 KAS a copy; `--carrier 8` overrides it. With
`KpfOfferPlaceBilateral` alone (88) the least is exactly 8.00. New script bytes: about 3,000 to 3,200. No built script changes.

## 3. The watch's loop and its delegate

### 3.1 Reading the chain

Two readers, in two workers of one process.
- **The fast listing**, every `S` seconds (2 by default, (a)): one call for the outputs of the watched objects (its
  positions, the statements on them, its own disputes) and one for the copies of `KpfBiState` and `KpfStmtDisputePoint`. A
  copy's new output names the transaction that spent it (a statement, a dispute), walked back to the last one seen;
  a transaction is fetched and kept only where it touches a watched object. A lie is a statement, so it is seen
  here; flooding these two copies costs bonds and positions, not fees alone. It does not walk the rest of the
  library's traffic, as `follow` does (`xcmds.rs` 379-441).
- **`registry sync`** for the bilateral registry (anchors of tag 28 under its genesis), in its own worker: new
  positions, merges, nets, takings, notes. **CHOSEN HERE: objects are rebuilt from the arguments of the operation
  that wrote them**, each held to its output's script hash (`hash_spk`), and not published in the payload as the
  reserve-backed form does ("KPFA1": 300 to 950 bytes more a transaction). **The price of that choice, said**: a
  merge shows its first position by its last leg and the chain before it (`KpfBiMerge.sil` 14-21), and a
  withdrawal applied strikes the old legs again at its rows' prices, which a statement shows as rows and not legs:
  a position is rebuilt only from its whole history, and the node keeps about a day and a half (`xcmds.rs`
  474-475). **So the folder is kept on disk from each position's birth**: the participant's tool writes it as it
  acts; a delegate is given it (`registry sync --begin-from DIR`) and reads on with no gap longer than the node
  keeps. A position of a watched key that the loop cannot rebuild is listed by its outpoint and alarms every round.
- **What it cannot rebuild it does not dispute** (WHOLE 2.6's line is for a reserve's registry): a blind dispute of
  a right statement loses its bond, and a counterparty can make right withdrawals once per its cooldown, 320 a side
  a day (c), 64 KAS a day to the loop at the least bond and half of it to the stater (c): not affordable against
  margins of tens of KAS.

### 3.2 One round, in order

**A round** is one fast listing and the work it starts. **The latency `D`** is from a statement's landing to its
dispute's landing: estimated in ordinary running from every statement seen (its landing against the moment it was
seen) and every transaction the loop sends (sent to landed). **`C`** is from a dispute's landing to its
citation's landing, measured on every price answered (members sign a disputed grid time on demand).

| | Duty | Rule | Never missed because |
|---|---|---|---|
| 1 | Dispute a wrong statement of the other side | judged as 3.3; each dispute its own transaction on its own coin (`--coins N`, each of `--bond-max` and fees), sent before anything else | a dispute lands by `t0 + max delay + period` (`KpfStmtDisputePoint.sil` 248): 600 DAA from landing at the least |
| 2 | Counter a shield | where the stater disputed its own statement at a right point, answer that point at once, then dispute the wrong one (Z7) | a shield answered at its deadline applies the lie at once; the model's watch that answers it wins 1.00 and 0.95 (WHOLE Z7) |
| 3 | Answer the dispute it sent | chained on its unconfirmed dispute where the node takes it, else at the next listing: rows and ends by `KpfStmtAnswerRow`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose` | as built half the liar's bond goes to whoever answers (`KpfBiAnswerWithdraw.sil` 114-130): a liar answers its own lie unless the watch is first |
| 4 | Answer disputes of its own keys' statements | rows and ends at once; a price in the citation worker: the members' signatures of `t0` once they sign it, a price note, the citation | X14's shape: on kinds 2 to 4 a lapse gives both bonds back but ends the statement and writes the stater's cooldown |
| 5 | Apply every statement on its positions that stood, its own and the other side's; void a late one; lapse a point nobody answered; dismiss a late dispute | anyone's acts | a statement that stood and is left unapplied freezes the position without end (2.5) |
| 6 | Liquidate | the other side below its maintenance at the grid time, its own cooldown passed; `--keys` only (no key with `--watch-for`) | X11's shape: answer the loser's disputes of it at once, state again at the next time |
| 7 | Merge, net, withdraw the surplus after a set-off | `--keys`: as built (`watch_dir`), with T32-8's warning; `--watch-for`: merges and same-way nets by nobody's signature, never a set-off | T32-5: a set-off the delegated participant cannot follow by a withdrawal |
| 8 | Offers | its own notes cancelled at their expiry and where of no position; with `--reoffer`, a note the stayer's withdrawal ended placed again at once at the participant's price (`--keys` only) | 2.5 |
| 9 | Measure and alarm | alarm every round where one and a half of `max(D, C)` passes the shortest period watched, a position is unread (3.1), a bond passes `--bond-max`, or a dispute was answered right (3.3). **It never exits** | WHOLE 2.4's third, of the latency and not of a pass |
| 10 | A broken position or a lie applied undisputed | "move to a new key"; nothing more placed from that key; `position close --both` offered | T29-9, T32-7 |

Citations and price notes run in a worker of their own, so no dispute waits for one.

**One reading of the feed a statement.** `tick_pick` (`reserve_cmds.rs` 2649-2670) and `grid_tick_pick`
(2737-2774) keep their first answer in a `static OnceLock` for the life of the process, and `stated_t0`
(2790-2796) states through them: under `--loop` the second liquidation or surplus withdrawal would be of the first
round's `t0`, land past its max delay and be voided by anyone for half its bond (`KpfStmtVoid.sil` 110); a first
refusal (a feed older than 8 s) would be kept too. Both take a cache their caller holds: a one-shot command holds
one, the loop one a statement; `stated_t0` takes the pick it is given.

What a bilateral watch need not do, unlike a reserve's: watch the whole registry. A false statement on a bilateral
position reaches its own pot and nothing else (WHOLE, "What holds").

### 3.3 Judging a price, where the committee signs only when disputed

Members sign a grid time where a statement of it is disputed; in ordinary running nothing is published (`member
run` as built signs each grid time into a folder of its own, `ccmds.rs` 834-838, which nobody is assumed to read).
So the loop judges a stated price against **its own reading of the feed the market names** (the members' own
definition), **one log a market** (`--feed-log MARKET=FILE`, repeated), at the line of the statement's `t0` (T29-10)
or the two either side, the line held to the leg's limit as the script holds the committee's price
(`KpfBiAnswerPrice.sil` 244). It disputes a price only beyond the position's tolerance `g` plus **a margin `m`**
(`--margin-bps`, default 16: the most two readers of one feed differed over the logs, 15.54 basis points (m);
refused below it unless forced). Rows and ends are judged exactly.
- A dispute answered right (a bond lost) stops nothing: it alarms until its statement leaves the folder, a verdict of
  its lie or a day, and the loop disputes every later statement it judges wrong (decision 246 of
  `DESIGN-STAKE-CAP.md`, live run 57: the stop that stood here, of the position's id until `--resume`, held every new
  position of the same keys and terms, and a lie on it stood undisputed; under the hold a lie is frozen and voided only
  where it was disputed).
- A bond above `--bond-max` is not posted; it alarms every round.

**What stays exposed.** (i) A price lie within `g + m` passes: `m` beyond the tolerance, which the stater keeps where
the position then closes, 0.32 KAS at a notional of 200 KAS (c). (ii) Where the committee's price and the loop's
line part by more than `m`, one bond each statement the loop disputes (4 KAS at margins of 20 and 20 at 1,000 basis
points, (c); one a position under the stop decision 246 of `DESIGN-STAKE-CAP.md` removed), half of it to a stater that
answers itself; since nothing is published, a stater must guess a gap beyond the most measured. (iii) While its bond
is above `--bond-max`, any lie on a position: that position's margin.

### 3.4 The delegate

| | Given | Can | Cannot | Costs | Asleep |
|---|---|---|---|---|---|
| a | the side's key | everything: withdraw, close, hand the side to itself (a note at 0 to its own key, or `KpfBiHandOver`) | nothing is held back | trust in full | as b |
| **b** | **no key**: the participant's public keys (`--watch-for`), **its folder** (3.1) and the feeds it judges by | 3.2's 1 to 5, 7 (merges and same-way nets alone) and 9; half a liar's bond where it answers first | state anything (withdraw, close, liquidate), hand over, offer, set off | its bonds are its own coins; it is paid off chain; nothing on chain | a lie stands after 600 DAA |
| c | a delegation object (REST 4.2: `KpfTDelegate2`, `KpfTChangeBy2`) | b and a liquidation in the side's name, its outputs held to the end's payments, its bond from the delegation | anything else | two scripts, about 4,100 bytes; library 91 | as b; and nobody liquidates |

**CHOSEN HERE: b in step 3, c in step 7 as WHOLE Part 5 orders it**, because the stranger's rule is lifted by
the dispute, which needs no leave (`KpfStmtDisputePoint` takes any key's bond), while a liquidation is how a winner is paid,
not how it is robbed; and c's stack is unmeasured. What b learns is which positions are the participant's and their
legs (given with the folder): said. A delegated participant cannot take its surplus after anybody's set-off (a
stranger's, the loser's): its pot stays at T32-5's break-even of 0.9955 for as long as it sleeps; b itself never
sets off. A malicious b that disputes the participant's right statements loses its bond where they are answered (a
quarter to the participant), and under a committee's silence holds them for fees, as any key can.

**What it costs.** A dispute posts the stater's bond: 4 KAS at margins of 20 and 20 at the tool's rate of 1,000
basis points (c), 0.2 KAS at the least. A price answered: a price note (5,769 bytes, (m)) and a citation of 8.0 to
8.6 kB (m). A right dispute that its disputer also answers nets 0.081 KAS at the least bond (m, STEP2 14) and
1.98 KAS at margins of 20 and 20 (c, REST 5.2): **a deterrent, not an income**. **Asleep for one period**: the lie
is applied and the participant loses that position's margin, which is all that the two keys hold together where
merges made it one. Two watches up 0.9 each, independently, catch 0.99 (a).

## 4. What the tool shows before a signature

Before `order place`, `offer place`, `offer take`, `buy`, `sell`, and in `market risk` and `book`.

### 4.1 The committee (`DESIGN-COMMITTEE-STAKE.md`, Decided 1 and 5; `RESEARCH-ORACLE-FAILURES.md` M1, M8)

| Shown | How |
|---|---|
| The fewest members that make a quorum | weights of the current epoch table, largest first, summed until 67 % of the total, rounded up (`quorum_of`): 11 of 15 equal; 4 of 5, 5 of 7, 7 of 9 |
| The least stake of a quorum | the smallest sum of stakes of members whose weights make a quorum (2^15 sets at the most); with weight equal to stake, the quorum's weight |
| The judge block's aged stake held by keys that are not members | from the judge block the committee names |
| What stands under the committee | the pots of the synced registry's bilateral positions whose legs name it; the reserve-backed gross (legacy; the reserves of the 249 form since review IR10-9); the user's own margins under it |
| Its measured answer time | `C` (3.2): a dispute's landing to its citation's, the members signing on demand |
| The sentence | "on a bilateral position a quorum that lies takes your margin wherever your counterparty is its accomplice, at any size; its stake is lost only after a charge is decided, thirteen hours at the least" |

**The line**: the bilateral pots under the committee and its reserve-backed line (its gross at 6.92 %: STAKE 1.5; the
171-byte family's reserves, legacy since 7 December 2026: the tool counts the reserves of the 249 form and the pots of
both live forms since review IR10-9, `docs/RESEARCH-RESERVE-EXPOSURE.md`, "As built, the corrections of review IR10")
together pass half the least stake of a quorum. Below it `order place`, `buy` and `sell` refuse unless forced;
**`offer take` refuses, and `book` does not rank the offer, with no way to force it** (review T33's Q10): a leaver and
a stayer whose legs name a committee of their own could else bait the first row of the book with a price that a
"right" citation of a lie then takes back.

### 4.2 The least dispute period that the measured loop supports

`KpfOrderMatch` refuses a template below 600 DAA (and above 864,000); every bilateral position is written by a match
or carries 93..120 from one, so every position of the registry has 600 or more. A loop needs `D` for a dispute and
`C` for a price answered, each within a period from its own start (`KpfStmtDisputePoint`: a dispute until `t0 + max delay +
period`, an answer a full period after the dispute lands). `D` is about 9 s with the fast listing at 2 s, a fetch
of 1 s and landings of 3.3 to 5.2 s (m, live run 34), about 14 s with the shield's second landing (a: no fast loop
has run); `C` about 40 s (m once, live run 26, before members signed on demand: (a) of it). By WHOLE 2.4's third
(a period of at least one and a half of what it waits for) the dispute path supports about 210 DAA and the citation
path 600: **600 DAA is what the measured loop supports, and the citation sets it.** The loop as built (one pass,
one transaction: `2R + S + 5.2` s, 75 s at a pass of 35 s) supports none, and 3.2 replaces it.

The tool refuses unless forced: a period below 600, below six max delays, or below one and a half of the larger of
`D` and `C` as the loop last measured them (40 s where no `C` is measured); **a max delay below 50 DAA** (at 0 no
statement lands in time, `KpfStmtVoid.sil` 110, and additions respend every block); `book` does not list such
terms. It shows the honest wait: a withdrawal's life of about two minutes, then 2,700 DAA before the side states
again.

### 4.3 The warnings (T32, at the testnet's max delay of 100 and period of 600)

1. After the counterparty's withdrawal your key alone merges that position only after the counterparty's
   cooldown (2,601 DAA after its time); until then it may liquidate your hedge in another position (0.51 KAS at
   the engine, (m), T32-2).
2. After your own withdrawal your key alone never merges that position again (T32-8): where you will hedge it
   later, close it and open anew instead of withdrawing.
3. After your own statement you neither withdraw, liquidate nor hand over, by a note or by both, for 2,700 DAA
   (about 270 s; T32-6).
4. Anyone respends your position once in two max delays by a merge or a net (200 DAA) and every half max delay
   by an addition: a statement, a hand-over or a taking lands between, or the tool signs it again.
5. After a set-off withdraw your surplus at once: until then a loser's false close stakes as little as 0.2 KAS
   against the whole pot (T32-5). A delegate cannot do it for you.
6. A position of two markets asks both committees at one grid time: the weaker holds statements on every leg (L6).
7. A position whose count and chain disagree (T32-7) ends only by a close by both.
8. Your counterparty can end your offer once every 2,700 DAA for about 0.02 KAS, next from DAA X; with `--reoffer`
   your loop places it again (takable about 70 % of the time); offline, it stays ended.
9. A side near its maintenance can be liquidated at a grid time up to a max delay before you take it: take it with
   `--delta` (2.3, 9).

**Of an offered side, before `offer take`**: its legs at their entries, both margins, both counter margins (what is
asked of the side becomes the newcomer's withdrawal floor), the prices promised or the sentinel; its equity at
the feed's price against the price asked; its mark (consent inherited); its parity (odd: warning 2 inherited);
the side's cooldown and the stayer's; the period, max delay and bond rate; the committee of each market (4.1);
"your watch starts before you sign". **Refused**: a broken position; a max delay below 50 DAA; a committee below
the line; and, unless forced, a side that with its `delta` stands below its maintenance and the tolerance at any
grid time of the last max delay or at the feed's present.

## 5. A holding fee on bilateral positions, judged

The candidate: a switch "fee yes or no" a position, a fee a unit a day as the reserve-backed leg has it (15.19),
paid from one side to the other in every statement's rows.

| What it needs | Bytes (estimates) |
|---|---|
| A place for the rate and a clock: the 183 bytes are full (a byte more is a new form, STEP1 1.2), and a bilateral leg's 33..66 hold its committee where the reserve-backed leg keeps its fee and its time | a leg of more than 111 bytes, in every script that shows legs (the merge, the net, a row's answer, a statement's chain), or a longer moving part in all fourteen; every fixture moves |
| The fee in each row: `KpfStmtAnswerRow` is shared with the reserve-backed library, so a twin | `KpfTStepRow2`, about 3,000; a 90th script |
| The clock written again at a withdrawal, a match | about 40 each in `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfOrderMatch` (whose stack is at 119) |
| Two clocks made one at a merge and a net (`KpfBackedNet`'s rule) | about 200 each in `KpfBiMerge` and `KpfBiNet` |

**New ways to cheat.** A stater picks `t0` within its max delay (under one tick of 864 DAA: small). A merge by
nobody rounds the merged clock, a sompi a merge, toward one side chosen by the script. A payer that never states
lets the fee stand as a loss unpaid; the payee pays a bond to collect it. Every undisputed lie (T29-9) can now
write the clock wrong too: a new T32-7. Positions of fee and of no fee are of different terms and never merge
(N8), which splits one counterparty's margin in two. A taker inherits fees accrued unpaid.

**Recommended: out of step 3**, because it lifts no part of the stranger's rule, it is the largest change to the
family since step 1, and a maker bounds its carry without it (its limit, its counter margin, a close alone within
the tolerance). **It is a decision of its own, with the rates (matter H)**; where it is taken, its clock goes where a
leg's time is, in the legs of the fixed part (as the reserve-backed leg says its time, 17.9), not in the 183 bytes.

## 6. The model, the builders, the commands

### 6.1 `crates/kpf-protocol/src/bilateral.rs`

- `OFFER_TAG: i64 = 31`; `BilateralOffer { h, key, side, base, price, gift, to, expiry }` with `hash()`, `check()`
  (place's ranges), and `BilateralObj::Offer(BilateralOffer)` in `encode`/`decode` (kind 31), its word "offered side".
- `Bilateral::offer_hash(&self, side) -> Result<[u8; 32]>` (2.1); `Bilateral::offered(&self, side, price, gift,
  to, expiry) -> BilateralOffer` (`base` the side's margin now).
- `Bilateral::taken(&self, o, n, delta, landed, f_landed, held, note_held) -> Result<(Bilateral, i64)>`: the position
  after and the least the leaver is paid; it reuses `passed` for rules 7, 10, 11, then raises the margin by `delta`.
- `offer_take_refusal(x: &Shown, o: &BilateralOffer, note_held, n, delta, f_landed) -> Option<&'static str>`, in the
  script's order, each string as follows: "the note is not of this position: its hash leaves out the two margins,
  the position cooldown and the other side's cooldown, and nothing else"; "a side is 1 (A) or 2 (B)"; "the note
  names another taker"; "a side is handed to neither key of the position"; "the side's margin is below what the
  note read"; "the margin the taker adds is below nothing or takes the side's margin past MARGIN_MAX"; "the
  position holds less than its two margins: it is handed to nobody"; "the side is taken no earlier than its
  cooldown, DAA {t}: show an input that landed at or after it"; "the leaver is paid less than the price, the margin
  added since the offer and the note's coins less the gift".
- `offer_place_refusal` ("a price, a gift and the margin read are 0 to MARGIN_MAX"; "an expiry is a time below the
  lock-time threshold, or 0"; "a note holds its gift and a note's least, the two together, at the least") and
  `offer_refund_refusal` ("the note is refunded from its expiry, or after 90 days unchanged where it has none").

### 6.2 Builders, artifacts, the reading of the feed

- `bilateral_build.rs`: `bilateral_offer_place(lib, anchor, o, p)`, `bilateral_offer_cancel(lib, note, p)`,
  `bilateral_offer_refund(lib, note, f, p)`, `bilateral_offer_take(lib, x, note, n, delta, p) -> (OBuilt,
  Bilateral)` and `bilateral_offer_take_as` (any outputs, for refusals); `offers_of(folder, key)`.
- `BILATERAL` grows from 12 to 14 in `bilateral_artifacts.rs` and in `kpf-artifacts/src/lib.rs`; `TEXTS` takes the
  two; `bilateral_lib_names()` is 89; `bilateral_lib_check` with them. The default library of 75 does not change.
- `registry sync` (`xcmds.rs` `sync_of`, `follow`): a bilateral registry, rebuilt from arguments (3.1), behind the
  feature; `--begin-from DIR` for a delegate's folder.
- `reserve_cmds.rs`: `tick_pick`, `grid_tick_pick` without their `static OnceLock`, each taking its caller's cache;
  `stated_t0` taking the pick it is given (3.2).

### 6.3 Commands (`bilateral_cmds.rs`; the form read from the file, as `executor run` is dispatched)

```
offer place  --position FILE --price KAS [--to KEY] [--gift KAS] [--expiry DAA | --days N] [--offer-coins KAS]
offer take   --offer FILE --position FILE [--delta KAS] [--key K]     the newcomer signs
offer cancel --offer FILE
offer refund --offer FILE                                  anyone, after its expiry (a new verb, as order refund)
book         [--form bilateral|reserve-backed|any]         offered sides with orders, each expiry marked "soft"
executor run --registry FILE --dir DIR (--keys K[,K] | --watch-for KEY[,KEY]) --jobs keep,watch,liquidate,
             merge,net,offers --feed-log MARKET=FILE [...] --bond-max KAS [--coins N] [--margin-bps M]
             [--reoffer] [--resume FILE] [--loop SECONDS] [--rounds N]
```

`keep` is apply, void, lapse, dismiss; `watch` is dispute, answer (with 3.2's 2 and 3); `liquidate`, `--reoffer` and
set-offs are refused with `--watch-for`. `offer place` writes an expiry of one hour unless told, merges and nets
first (R10), refuses while the side's own cooldown has not passed (it says when), refuses a broken position, warns
of the parity, and refuses where the key has a resting order (unless forced). `offer take` opens every leg to the
root and the count before it signs, refuses as 4.3 says, and writes the position into its loop's folder before it
sends. One-leg offers show in the book at an effective entry `e + (price - gift - base) / units` (a long; mirrored
for a short); several legs show equity against price.

## 7. Tests

Model and engine, `crates/kpf-protocol/tests/bilateral_offer.rs`; every refusal at its edge, a sompi or a DAA
either side, by the model and by the engine:
- `offer_place` (a note a sompi below `gift + NOTE_MIN` refused; the note at the first output under the id),
  `offer_cancel`, `offer_refund` (expiry a DAA early, ninety days less one, the share to the sender).
- `offer_survives_additions` (additions to either side at each earliest time, then the taking: T29-8 narrowed).
- `offer_survives_stayer_statement` (the stayer's statement answered wrong, lapsed, void; and its withdrawal
  applied at prices equal to every entry, its margin lower: then taken).
- `offer_dies` (the leaver's statement; a withdrawal applied by either at a price off an entry; the stayer's add,
  withdraw and apply of 0.02 KAS of fees; a merge; a net; a hand-over; a taking).
- `offer_take` (the key, the cooldown and `delta` alone change; the leaver paid to the sompi, the margin added
  since and the gift included, `delta` not paid); `offer_take_refused` (each rule of 2.3 broken alone, a third
  input under the id, unsigned); `offer_take_delta` (a side liquidated at a grid time before the taking without
  `delta`, answered wrong with it).
- `offer_parity_kept` (odd stays odd; then the newcomer's gather alone refused); `offer_twice_then_late`.
- `offer_legs` (one to six legs, marked and not); `offer_same_h` (R10: either position taken, nobody short).
- `offer_stayer_unchanged` (2,000 prices: the stayer's due, counter margin and price as before).
- `offer_random` (1,000 notes and positions: the engine takes what the model takes; each one taken, a byte off,
  refused).
- `two3_forms_apart` extended: the 89 stop on a note shown as a position, an order or an anchor, and the two new on
  every other object; `two3_library`: 89 at 8 KAS within a block, refused at 7; the tool's least 9 KAS.
Command line, `crates/kpf-cli/tests/bilateral4_cli.rs`, offline with `--daa`: (a) A offers, B adds three times, C
takes, A is paid; (b) a note named `--to` refused to another key; (c) cancel and refund; (d) `book` lists it,
"soft", at `e + (price - gift - base) / units`; (e) `offer take` refuses a position of count 2 and chain 1, a max
delay of 40, a committee below the line even with `--force`; (f) `executor run --watch-for` disputes a false close
at its market's `t0` line where the last line would not, answers its own dispute, refuses `liquidate`, never sets
off; (g) a shield answered then disputed; (h) a slow round alarms and the loop goes on; (i) two statements of one
`--loop` process 300 DAA apart, each of its own `t0` (Q2); (j) a dispute answered right stops the position and
alarms; a bond above `--bond-max` alarms; (k) the counterparty's withdrawal that stood applied by the loop; (l)
`registry sync` rebuilds a folder equal to the commands' files, and a folder begun after a merge lists the merged
position unread and alarms; (m) own notes cancelled at their expiry. The help test (`help_cli.rs`) takes
`offer refund`. A replay of the feed logs counts the grid times where two readers part beyond 16 basis points.

## 8. Attacks

Break-even as `ACCEPTANCE-BREAK-EVEN.md`: a lie pays where it is caught less often than `p* = gain / (gain +
stake)`.

| # | Who | Does | Gains | Stakes | Answer | Numbers |
|---|---|---|---|---|---|---|
| 1 | The stayer | adds 0.2 KAS, withdraws 0.1, applies: the note's root struck again | the leaver kept in | about 0.02 KAS of fees (c) | `--reoffer`; takable about 70 % of the time | once per 2,700 DAA (c) |
| 2 | The stayer | leaves its statement that stood unapplied | the position frozen, no end | 0.1 KAS parked | the loop applies every statement that stood | |
| 3 | The stayer | a false statement, or one it lets lapse | time: a statement life and an answer | its bond where answered wrong | the note stands after it (2.1); the watch disputes | at most 1,300 DAA (c) |
| 4 | Anyone | additions every half max delay | delay of the taking | 98 KAS a day of fees, 3,456 parked (c, T29-8) | the note survives; the taker re-signs in each 5 s window | |
| 5 | The stayer | merges alone positions the leaver could not merge, or made by filling its orders | the note ends | a real position | no resting order from an offering key; `--reoffer` | |
| 6 | The stayer | liquidates the newcomer at a grid time up to a max delay before the taking | the side near maintenance | its bond | `delta` in the taking; the tool's refusal | one max delay, 10 s (c) |
| 7 | The stayer | a false close right after the taking | the newcomer's margin | its bond | the taker's loop holds the position before it signs | p* 0.83 at 20/20 and 1,000 bp; 0.9955 after a set-off (c from m) |
| 8 | The leaver | offers a broken position (T32-7) | the price | nothing | the taker's tool opens every leg and refuses | |
| 9 | The leaver | offers to a key of its own to clear its parity or cooldown | nothing | | the taking keeps both (rule 11) | |
| 10 | A taker | takes a stale note after the price moved | the move | nothing | an expiry of one hour by default; the loop cancels its own notes at it | |
| 11 | A leaver and a stayer with a committee of their own | bait the first row of the book | the taker's payment, by a "right" citation of a lie | nothing | `offer take` and `book` refuse below the line, no force (4.1) | |
| 12 | Either side | self-hand-overs every half max delay to hold the other's liquidation | time | fees, about those of row 4 (a) | bounded in coins; the stater re-signs | |
| 13 | The stater | shields its lie (Z7) | the lie applied at once | half its own dispute bond | 3.2, 2 | the model's 1.00 and 0.95 (c) |
| 14 | The stater | answers its own lie after a watcher's dispute | half its bond back | | 3.2, 3; step 4 gives the half to the disputer | 0.081 KAS net to the watch at the least bond (m) |
| 15 | A stater | states where the committee's price and the loop's line part by more than `m` | half the loop's bond, once | nothing | the stop after one lost bond (3.3) | 2 KAS at 20/20 (c) |
| 16 | A stater | lies within `g + m` | `m` of the notional, kept at a close | nothing | the margin's size; a narrower `m` costs more lost bonds | 0.32 KAS at a notional of 200 (c) |
| 17 | The counterparty of an unread position | a lie of sums | the margin | its bond | the folder from the birth; the alarm | |
| 18 | Any key | disputes right statements at their price under a silence | a hold of the stater | fees (both bonds back on kinds 2 to 4) | the citation worker | `C` about 40 s (m once) |
| 19 | The delegate (no key) | sleeps, or disputes right statements | nothing; loses its bond where answered | its bond | two watches, the participant's own loop | uptime 0.99 (a) |
| 20 | A quorum and a side its accomplice | false prices | the pot, at any size | 11 x the cap, only after a decided charge | shown and refused (4.1); bounded by nothing on chain | 22,000 KAS at a cap of 2,000 (a) |

## 9. Known findings, and how step 3 touches each

| Finding | Step 3 |
|---|---|
| T29-9, T32-7: a lie nobody disputes is applied; a broken position | the loop's duties 1 to 5 and 10; `offer place` and `offer take` refuse a broken position. Not closed: the period is the only clock |
| T32-5: after a set-off a loser's false close stakes 0.20 KAS | the loop with `--keys` withdraws the surplus (as built; **corrected 10 December 2026: it does not**, the one pass `--jobs merge,net` alone takes `--withdraw-surplus`, and the loop accepts the flag and does not pass it on; the loop's default net therefore sets off nothing that leaves a surplus, and where `net` is named it says the surplus as an alarm: `DESIGN-SORT-LIVE.md`, "As built, the merge by default"); a delegate never sets off, and a delegated participant stays exposed while it sleeps. Not closed: step 4's bond |
| T32-6: 2,700 DAA after one's own statement | the taking waits for it too: warning 3 |
| T32-8: a stated side's key alone never merges | inherited by a taker (2.4); shown before `offer take`; the stayer may merge alone and end a note (2.5) |
| T32-9 (unreviewed): the hold only where a position cooldown is carried | the taking carries the cooldown and writes none; its reviewer reads T32-9 and 2.4 together |
| T29-8 | **narrowed, not closed**: additions no longer end a note, the stayer's re-strike does (2.5) |
| T29-10 | the loop judges at its market's `t0` line (3.3), one reading a statement (3.2) |
| X11 to X15 (reserve-backed findings) | their bilateral shapes are 3.2's last column; X15's (a period of nothing) cannot be written by the registry, and the loop reports a watched position below 600 |

## 10. Open questions, each with a recommendation

1. **Names.** Batch 2 is done (`NAMING-AUDIT.md` 10): the two new scripts are `KpfOfferPlaceBilateral` and
   `KpfOfferTakeBilateral`, by the pattern `Kpf<Scope><Verb>[Qualifier]` (an offer's scope, its form spelled out:
   `KpfOfferPlace` and `KpfOfferTake` are the reserve-backed position's). Their entries are named finally here.
2. **The library's carrier.** 9 KAS a copy (the tool's least, 810 KAS) rather than `--carrier 8` (720): the
   tenth of margin is what change outputs and fillers take.
3. **A note that outlives the stayer's re-strike** (2.5). Not designed: it would need the legs shown at the taking
   and the realised gain told apart from additions in the margin, which no field records. Recommended: accept the
   narrowing for step 3 (`--reoffer`, 70 %), and give it a paper of its own after step 4.
4. **Publishing grid signatures** so that the loop judges against the committee's own price (3.3). Recommended: no,
   as decided on 22 November; the margin and the stop bound what it costs, and testnet runs measure the gap
   between a loop's feed and the prices cited, which sets `--margin-bps` again.
5. **The note's default expiry**: one hour, so that a stale note is an option of an hour at most.
6. **A delegate that liquidates** (3.4 c): step 7, as ordered.
7. **`KpfTFill2`** (WHOLE Part 5 put it in step 3; the decided order does not): a step of its own after this one.
   It is convenience, not safety, and its 24 arguments sit at `KpfOrderMatch`'s stack edge.
8. **A part of an offered side**: later. It divides the stayer's position by nobody's signature (REST 3.4).
9. **A hard expiry**: no; soft, as orders and KOB's (no script proves "before").
10. **`KpfBiState` refusing a period below 600**: not in step 3 (no position of the registry has less).
11. **The holding fee**: its own decision, with the rates (section 5).

## 11. The order of building, each piece leaving the tests green

| | Piece | Moves |
|---|---|---|
| 1 | `registry sync` for a bilateral registry, rebuilt from arguments, `--begin-from` | no script; test (l) |
| 2 | The loop of 3.1 to 3.3: the fast listing, the order of duties, disputes on their own coins, the citation worker, `D` and `C`, the alarm that never exits; `tick_pick`, `grid_tick_pick`, `stated_t0` read once a statement | no script; tests (f) to (k), (m) |
| 3 | The model: `BilateralOffer`, `offer_hash`, `taken` with `delta`, the refusals | model tests only |
| 4 | `KpfOfferPlaceBilateral` compiled and pinned; `BILATERAL` 13, library 88 (the tool's least exactly 8 KAS) | in the same commit, every pin of the count: `bilateral_legs.rs` 1847 (and its messages 1849-1858), `bilateral_step1.rs` 1471, `bilateral_step2.rs` 1598, `bilateral_cli.rs` 218, `bilateral2_cli.rs` 228, `bilateral3_cli.rs` 260 (which asserts names too); the strings of `bilateral_cmds.rs` 55 (the help), 159, 170 and 346 (the count and the twelve's names) |
| 5 | `KpfOfferTakeBilateral`; `BILATERAL` 14, library 89 (9 KAS) | the same pins and strings again; the engine tests of section 7 |
| 6 | The commands of 6.3 and `book` | tests (a) to (e), the help test |
| 7 | The showings of section 4 | |
| 8 | A review at the engine, then testnet-10: an offer taken between a stayer's additions and after its re-strike; a delegate disputing a lie; a price answered by the loop's citation; a loop over one position while another key sends N library transactions a round, `D` measured against N | |

## 12. Not in step 3

`KpfTFill2` and `buy`/`sell` over both forms; a part of an offered side; a delegate that liquidates, `KpfTStepOn2`,
`KpfTOut2` (step 7); the disputer's half and the bond of a fifth (step 4); the holding fee; `two-positions`.

## Found in the documents while writing this

| Where | Says | The code |
|---|---|---|
| `ACCEPTANCE-BREAK-EVEN.md` 26 | the bilateral bond is "of the lesser margin and the lesser counter margin" | the counter margin asked of the stater (`KpfBiState.sil` 220-226; T29-12, built in step 2) |
| `DESIGN-WHOLE.md` 440 and 139-141 | `KpfOrderMatch` refuses a bond rate below 1,000 | 1 to `BPS` (`KpfOrderMatch.sil` 214-215); Z11 took it to the founder, the table was not amended |
| `DESIGN-WHOLE.md` 486-494 | "DECIDED HERE: two libraries", the bilateral one of 31 at 3 KAS | one library of 87 (`bilateral_build.rs` 49-53), LEGS L4's expedient |
| `GLOSSARY.md` 111 | `--jobs keep` is apply, void, lapse, dismiss, notes, expire | for a bilateral position `keep` is apply alone and void, lapse, dismiss are refused (`bilateral_cmds.rs` 1232-1238) |
| `DESIGN-BILATERAL-REST.md` 334 | an offer's note holds its gift and 0.2 KAS | the founder's 5 KAS of 30 November (`ARCHITECTURE.md` 2796) for outputs under an id |
| `ACCEPTANCE-BREAK-EVEN.md` 57-60; `DESIGN-COMMITTEE-STAKE.md` 506-507 | members publish every grid time, so a citation exists before anyone disputes | the decision of 22 November is to sign where a statement is disputed; `member run` signs every grid time into a folder of its own (`ccmds.rs` 834-838): the code can serve either, the documents assume publication |

## Read against the code (review T33; 3 December 2026; one reviewer)

**Where this section and the sections above differ, this section holds; each correction below is made above.**
Verdict: the offered side may be built once Q5, Q7, Q8 and Q11 to Q13 are in the paper; the watch's loop as first
written may not, since its alarm stopped it at the paper's own measured worst round (Q1) and a loop in one process
stated at a stale time (Q2). Nothing found takes or locks another's coins through the note, its taking, its cancel
or its refund, alone or with what exists. With the corrections above it goes to the engine and its review there.

**Found sound** (each read at the lines named). A note cannot be forged: no `.sil` begins a state with `i9(31)`,
every writer of an object's state hashes a fixed tag or a `0x20` push first, `place` asks `key`'s `SIGHASH_ALL`
signature, and the taking reads the key from the side's place in `moving`, so only the side's present key's note
takes it. A taking cannot be paired with another operation on the registry: it asks two inputs and one output under
the id, cancel and refund one and none, `KpfTAdd2`, `KpfTPass2` and `KpfTChange2` one and one, `KpfTBoth2` one and
none, a gather two and one with both held to a position's hash; `KpfSlot.sil` 35-47 lets an object go only where a
copy names it. What `h` leaves out moves the leaver's side only upward or is the stayer's; the leaver's own
statements and hand-overs write its cooldown, which is in `h`; so a note sells nothing the leaver did not offer,
margin added after it is repaid coin for coin, and the payment's parts stay within 64 bits. Rule 11 is `KpfTPass2`
117-123 and `passed` (`bilateral.rs` 1356-1378). `KpfTPoint` gives an answer a full period after the dispute lands
and a dispute until `t0 + max delay + period`. The table of documents found was right at every line opened. The
library's numbers (5,000 a copy, 450,023, 9 KAS, 514,286 at 7, 810 and 720 KAS), the notes' masses, p* 0.833 and
0.9955, 26 %, the additions' 17,280 a day and 3,456 KAS parked were recomputed and right.

| | | What happens | To do | Here |
|---|---|---|---|---|
| **Q1** | **high** | The loop exited where one and a half rounds passed the period: at 51 s that is 76 > 60, so the only defence stopped itself; "round" undefined; as built a lie waits `2R + S + 5.2` s for its dispute (75 s at R = 35); a citation sat inside a round; `registry sync` reads the whole library's traffic | never exit; measure landing to dispute; disputes, shield answers and the answer first, each on its own coin, the answer chained; citations in their own worker | corrected in 3.1 (the fast listing), 3.2 (round, `D`, `C`, the order, duty 9) and 4.2 (600 DAA set by the citation; 210 by disputes alone) |
| Q2 | medium | `tick_pick`, `grid_tick_pick` cache one pick a process; under `--loop` a second statement is of the first `t0` and voided | a pick a statement; a test of two statements 300 DAA apart | corrected in 3.2, 6.2 and test (i) |
| Q3 | medium | the loop judged at its line plus 16 bp where the script judges against the committee's price; a stater that knows that price farms the loop's bonds; one feed log for several markets; a bond above `--bond-max` passed over silently | judge against the members' signatures where published; stop after one lost bond; a log a market; an alarm | corrected in 3.3, with the premise changed: members sign only where a statement is disputed, so nothing is published to judge against or to farm by; the loop judges by its market's feed with `m` of 16 (m), stops after one lost bond, alarms; exposure said (0.32 KAS, one bond, a stopped position's margin) |
| Q4 | medium | a position is rebuilt only from its whole history (a merge's first position by its last leg; a withdrawal's old legs); the node keeps a day and a half; a delegate given keys alone cannot read older positions | say it; give the delegate the folder; alarm on an unread position | corrected in 3.1 and 3.4; no blind dispute (64 KAS a day a side at the least bond) |
| Q5 | medium | the stayer ends any note for about 0.02 KAS once per 2,700 DAA by a re-strike; T29-8 is narrowed; the stayer merges alone what the leaver could not | say "narrowed"; place again after the stayer's statement; warn | corrected in 0, 2.5, 4.3 (8), 9 and open question 3: `--reoffer`, about 70 % (c); an offline leaver has no exit by offer |
| Q6 | low to medium | the loop applied only its own statements; the counterparty's unapplied withdrawal freezes the position without end | apply every statement that stood | corrected in 2.5 and 3.2 (5); test (k) |
| Q7 | low | a withdrawal at every entry's price keeps the root: the note stands, and its floor on the stayer's margin made it untakable | say so; test it | corrected in 2.1 (the floor on the other margin removed: the taker's signature covers what it read), 2.5 and the tests |
| Q8 | low | the newcomer is liquidated at a grid time up to a max delay before the taking and cannot top up in it | a refusal, or a `delta` in the taking | corrected in 2.3 (rule 9, `delta`, about 40 bytes), 4.3 (9) and the refusal of 4.3 |
| Q9 | low | a stale note is a free option: the expiry is soft, and the loop cancelled only notes of no position | cancel own notes at expiry; an expiry by default | corrected in 2.1, 3.2 (8) and 6.3 (one hour) |
| Q10 | low | a committee of the two's own bait-prices the book's first row | the line's refusal unconditional at `offer take` and in `book`'s ranking | corrected in 4.1 and row 11 of section 8 |
| Q11 | low | a placement about 2.75 kB, a cancel 2.6; fifteen arguments to `take`; 9 % with a fee pool; the effective entry omits the gift | correct the numbers | corrected in 2.2, 2.3, 2.6 and 6.3 (`e + (price - gift - base) / units`) |
| Q12 | low | section 11 left pins of "87 scripts" red or false, and the strings that print 87 and the twelve's names | list them | corrected in section 11, rows 4 and 5 (with `bilateral_cli.rs` 218, the protocol tests and `bilateral_cmds.rs` 159 besides those named) |
| Q13 | low | rule 7 copied from `KpfTPlace2.sil` 154 (a greater, not a sum) would let a gift pay the leaver dust; which output is the note | say `gift + NOTE_MIN`; the note's place | stands in substance (the rule said "gift and NOTE_MIN at the least"); made explicit in 2.2 rule 7 with the note at the first output, and a test a sompi below |
| Q14 | low | `KpfTMatch2.sil` 210 takes a max delay of 0: nothing lands in time, additions every block | a floor of 50 DAA at `offer take` and `book` | corrected in 4.2 and 4.3 |
| Q15 | low | "the next change of the moving part's length" named two changes that do not change it | its own decision, with the rates | corrected in section 5: a decision of its own (matter H), its clock in the legs |
| Q16 | low | a delegated participant cannot take its surplus after anybody's set-off, and the delegate's own nets could make one | say it; the delegate never sets off | corrected in 0, 3.2 (7), 3.4 and 4.3 (5) |

**What stays open after this reading**: the note that outlives a re-strike (open question 3); the gap between a
loop's feed and the committee's cited prices, which no run has measured; `D` and `C` of a fast loop, which no node
has run; the stack of both new scripts; T32-9's reading with 2.4.

## As built, part A (3 December 2026)

Built: the offered side alone, section 11's rows 3 to 6 and, of row 7, an offer's refusals and warnings. The watch's
loop and its delegate, `--reoffer`, the fast listing, `registry sync` of a bilateral registry, the fee estimate and
`tick_pick` are part B and were not touched. No existing script changed (`KpfBiHandOver` among them), and the default
build's 75 scripts' artifacts are byte for byte as they were. Where something was built otherwise than the sections
above say, it is below with why; no claim of sections 0 to 9 about what a note can take or lock is changed by it.

**The scripts** (`contracts/KpfOfferPlaceBilateral.sil`, `contracts/KpfOfferTakeBilateral.sil`; pinned in
`contracts/artifacts/bilateral/`, the bilateral manifest's format unchanged):

| | Bytes (m) | The estimate (2.2, 2.3) | Entries, their arguments | Stack, the most items of 244 (m) |
|---|---|---|---|---|
| `KpfOfferPlaceBilateral` | 1,789 | 1,700 to 1,900 | `place` 12, `cancel` 12, `refund` 12, `release` 2 | `place` 60 (within `KpfOrderPlace`'s 66), `cancel` 71, `refund` 69 |
| `KpfOfferTakeBilateral` | 1,196 | about 1,300 | `take` 15, `release` 2 | `take` 74 (about 70) |

Every `require` of 2.2 and 2.3 is in the scripts in that order, each paragraph's comment in the paper's words. The
taking takes `delta` and reads no other margin (Q7, Q8); the placement holds the note, at the first output under the
anchor's id, to the sum `gift + NOTE_MIN` (Q13: a sompi below is refused by the model and the engine). The taking's
inputs are the position at 0, the copy at 1 and the note at 2 (`who` = 0, 2, 2), as `KpfOfferTake`'s; the leaver is
paid at the last output, fillers of 1 KAS to the taker before it where the outputs are fewer than the inputs.

**The transactions** (m: `crates/kpf-protocol/tests/bilateral_offer.rs`, `offer_sizes_and_stack`, the engine's mass
calculator; copies of 10 KAS):

| | Bytes | Storage mass | The paper's |
|---|---|---|---|
| A placement, a note of 5 KAS, an anchor of 1 KAS | 2,862 | 51,764 | 2.75 to 2.95 kB; about 46,000 |
| The same, an anchor of 5 KAS | 2,862 | 19,764 | about 16,000 |
| The same, a note of 0.2 KAS, an anchor of 1 KAS | 2,862 | 243,764 | the note alone 200,000 |
| A cancel | 2,740 | 5,764 | 2.6 to 2.8 kB |
| A refund | 2,675 | 5,803 | 2.6 to 2.8 kB |
| A taking, of 1, 3 or 6 legs, with a `delta` | 2,744 to 2,745 | 6,640 to 5,830 | about 3.2 kB |

A placement's storage mass is the sum of its outputs' (c): the anchor of 1 KAS 40,000, the note of 5 KAS 8,000, the copy
of 10 KAS 4,000; the paper's 46,000 took an order's placement (45,754) for it. A taking is below the paper's estimate
and the 3 kB measure, and does not grow with the legs: they are not shown.

**The library** (m: `offer_library`): 89 scripts (75 and 14), 90 copies with the second `KpfPriceCite`; the genesis of
one copy each is 8,096 bytes. At 8 KAS a copy its storage mass is 450,025 of 500,000 (2.6: 450,023 (c)), 720 KAS locked;
at 7 KAS it is no transaction a block takes; at the tool's least, 9 KAS (`bilateral_lib_copy_least(1)`: (89 + 2) x 4 x
10^12 / 450,000 = 8.09, rounded up), 400,002, and 810 KAS locked. `library create --form bilateral` writes 9 KAS a copy
unless `--carrier` (open question 2's recommendation).

**Departures, and why**

1. The model. `offer_take_refusal` takes the leaver's payment as its last argument and returns an owned string (the
   cooldown's refusal says its DAA, as 6.1's string does). Its order is the script's, which reads the side before the
   note (the note's hash is built from the side's places): "a side is 1 (A) or 2 (B)" first, then "the note is not of
   this position: ...", then 6.1's in its order; the strings are 6.1's, pinned by `offer_take_refused`.
   `offer_refund_refusal` has a second string, "a note is refunded holding a note's least at the least" (2.2, refund's
   rule 3). `Bilateral::offered` returns a `Result`: refused where `place` refuses it. Added beside 6.1:
   `offer_paid_least`, `BilateralOffer::{least, anyone, of_position, refunded, effective_entry, side_long}`,
   `Bilateral::short_of_maintenance` (4.3's check), and `OFFER_TAG` (31), `OFFER_EXPIRY_DEFAULT` (36,000 DAA) and
   `OFFER_MAX_DELAY_MIN` (50). A note's file is kind 31, word "offered side".
2. The builders take the script's copy, as every builder does, and `bilateral_offer_place` the note's value (the
   script's least is `gift + NOTE_MIN`, the tool's 5 KAS). `offers_of(notes, positions, key)` takes objects and not a
   folder (the protocol crate reads no file): each note of the key with the position it is of, or none.
3. `offer place` offers the side whose key is given (the funder's first), through an anchor as `order place` takes one
   (`--anchor FILE --registry R-tx.json`, or `--registry` and a node), and refuses an anchor of another registry than the
   position's (a note under another id is taken by nobody). It does not merge and net itself (R10): with `--dir DIR` it
   refuses, unless `--force`, a resting order of the key and positions of the key that merge now, and says to run
   `executor run --dir DIR --jobs merge,net` first; without `--dir` nothing of a folder is checked. It refuses a max
   delay below 50 DAA unless `--force` (4.2 names the floor for the taking and the book; a note no tool takes is not
   placed by default). It refuses before the side's cooldown (it says when) and a broken position, with no force; it
   writes an expiry of one hour unless told, and warns of an odd side cooldown and of warning 8 (its DAA the stayer's
   cooldown, or the present).
4. `offer take`'s committee line takes `--committee FILE` (the committee object's file) once a committee its legs name;
   a committee not given is refused as one below the line is, with no force (Q10). What stands under a committee: the
   pots of the bilateral positions of `--dir` whose legs name it, the taken position's always; and, at 6.92 %, the
   reserve-backed gross of the reserves of `--dir` (of the 249 form since review IR10-9; the 171-byte family's are
   legacy) in the markets the position's legs name, valued at `--price` (or the
   feed's newest reading; each market's limit where neither is given). A reserve's row says its market and not its
   committee, so the rows of the committee's other markets are not counted. The least stake of a quorum is
   `quorum_of(total)`: in the committee as built a member's weight is its stake, so the smallest stake of a quorum is the
   quorum's weight and no search of 2^15 sets is needed. The judge block's aged stake (4.1's third row) is not shown:
   the showings of section 4 beyond an offer's refusals are section 11's row 7.
5. `offer take`'s maintenance (Q8): the side, its margin raised by `--delta`, at `--price` (a price a market) or at
   every reading of `--feed-log` of a time of the grid within the max delay before the feed's newest, and at the newest
   (a newest read more than 8 s ago is refused unless `--force`), against `rate_up(w, mmr + g)` and what the side keeps
   whole, as a close counts it. With neither price it is refused unless `--force`. It does not write the position into
   a loop's folder before it sends: that folder is part B's.
6. `book --form bilateral --dir DIR --market M.json [--committee FILE] [--price KAS]` is the bilateral book;
   `--form any` and `--form reserve-backed` are not built (the reserve-backed book is `book` without `--form`, as
   before). An offered side whose committee is not given or is below the line is listed beside the book, NOT RANKED,
   with why; one of a max delay below 50 DAA is not listed (said beside); one of several legs is beside the book with its
   equity at `--price`. The orders of the market stand at their limits, a long a bid; every expiry is marked soft.

**Tests.** The default build passed 966 tests, as before; the build with `bilateral` 1,140 (1,118 before), none failed;
`kpf-artifacts check` passes in both, and `python tools/check-sil-comments.py` finds no error. New:
`crates/kpf-protocol/tests/bilateral_offer.rs` (21 tests) and `crates/kpf-cli/tests/bilateral4_cli.rs` (one, the story
of (a) to (e)); the pins of 87 in `bilateral_legs.rs` (`two3_library`), `bilateral_step1.rs`
(`bilateral_library`, and `two_forms_apart`'s list of what takes a bilateral position by type, now ten),
`bilateral_step2.rs`, `bilateral_cli.rs`, `bilateral2_cli.rs` and `bilateral3_cli.rs`; the strings of
`bilateral_cmds.rs` (the help, `lib_of`, `library create`); `help_cli.rs` holds `offer refund` and `book --form
bilateral`. Section 7's offered side is there by its names, with `offer_file` (the note as a file), `offer_forms_apart`
(`two3_forms_apart`'s extension: a note at the place of a position, an order or an anchor of every bilateral script that
opens one, and the two new shown every other object) and `offer_library`. The rows of section 8 that concern an offer:

| Row | Test | What it shows |
|---|---|---|
| 1 | `offer_dies` | the stayer's addition, withdrawal at a price off the entry and its application end the note, for 0.0223 KAS of fees and copies' fees (m) |
| 2 | `offer_survives_stayer_statement` | while a statement stands the position is its object: the taking is refused |
| 3 | `offer_survives_stayer_statement` | the note stands after the stayer's statement ended wrong, lapsed or void, and after its withdrawal at every entry's price |
| 4 | `offer_survives_additions` | the note stands after four additions, each at its earliest; the taking of the position as it then stands is taken, the position cooldown not waited for |
| 5 | `offer_dies` | a merge ends the note |
| 6 | `offer_take_delta`; CLI (e) | without `delta` the stayer's liquidation at a grid time before the taking is answered right, with it wrong; the tool refuses unless `--delta` covers the side |
| 7 | `offer_row7_false_close_after` | a false close by the stayer after the taking is answered wrong; 4 KAS of bond against 20 of margin, p* 0.833 |
| 8 | `offer_row8_broken`; CLI (e) | the script takes a broken position (it reads no leg); the decoders refuse it, and `offer place` and `offer take` refuse it even with `--force` |
| 9 | `offer_parity_kept` | odd stays odd; the newcomer's key alone does not merge it, the stayer's does |
| 10 | `offer_twice_then_late`; CLI (a) | a taking after the expiry is taken (soft); the tool's expiry is one hour |
| 11 | CLI (d), (e) | below the line `offer take` refuses with `--force`, and `book` does not rank it |
| 12 | `offer_twice_then_late` | a side is taken twice in a row at the most, then a max delay between two |

**Found while building.** `bilateral_artifacts.rs` said `KpfBiMerge` 2,331 and `KpfBiNet` 3,613, where 2,445 and 3,843 are
pinned (its comment corrected). `auditT32_legs.rs`'s `t32_forms_three_legs` lists nine scripts that take a bilateral
position by type; the taking is a tenth and passes that test unlisted (shown zeros at `who` it refuses anyway), so the
audit's file was left as it is. The placement's storage mass of 2.2 is low by about 6,000 (above).

**What stays open after part A**: the watch's loop (part B: duties 1 to 10, the delegate, `--reoffer` of 2.5); the
reserve-backed rows of a committee's other markets in the line (4 above); the merges and nets before an offer, done by
the tool itself rather than refused (3 above); the showings of section 4 beyond an offer's refusals; a review at the
engine, then testnet-10 (section 11, row 8).

## Read at the engine (review T34; 3 December 2026; one reviewer; `auditT34_offer.rs` of nine tests, `auditT34_cli.rs` of one)

**Verdict: part A may go to testnet-10 as built. Nothing found takes or locks another's coins through a note, its
taking, its cancel, its refund or a copy's release, alone or beside what exists; four findings are low, and one, of
step 2's builder read with 2.4, low to medium.**

**Found sound** (each by a test that ran in the engine; the two `.sil` read line by line against it). The money of a
taking: 2,000 takings at random (one to three legs, additions to either side after the offer, the stayer's margin
lowered, times odd and even, held at, above and a sompi below the pot, notes at and above their least, prices and gifts
up to `MARGIN_MAX`, `delta` below nothing, nothing, some, the top and a sompi past it, takers of the note, of none, the
leaver and the stayer, coins a DAA before, at and after the side's time, four forged notes): 448 taken and 1,552
refused, the engine as the model in every case; of each taken the value kept to the sompi, the leaver paid exactly the
least at the last output, the position holding what it held and `delta`, and what the taker spent equal to the price,
the margin above the base, `delta`, the copy's fee and the fee, less the gift; of 142 of them `delta` written to the
stayer, the position a sompi short, the leaver a sompi short and the leaver's payment one output earlier, each refused.
`delta` at seven edges (3 taken, 4 refused); 3 KAS held above the pot not taken by `delta`; `delta` credited to the
stayer refused. The note through four changes its hash leaves out (both additions, the stayer's withdrawal at the
entry, its close voided), the leaver paid 9 KAS to the sompi; a note on each side, the second of no position once the
first is taken. After a taking at the engine the newcomer adds, withdraws from its time, hands over, closes by both and
merges by both; the leaver's key in the same three places is refused; the stayer's close pays the newcomer and not the
leaver. Places: an anchor of another library refused by the anchor; a second object under the id beside a placement, a
cancel and a refund refused; a refund shown the note's own input. A copy of `KpfOfferPlaceBilateral` at the note's
place of a taking, its value written under the library's id to the taker: its `release` passes and the taking refuses
(the note's place is held to a slot of the object's length), so no copy is captured. Types: a side of 0, 3, -1 and
`i64::MAX`; five forged places and one that reads 0 but is not the object's 0; the places pushed by `OP_PUSHDATA1`; a
slot's length a byte short, a byte long and 34; `f` below nothing; the newcomer's key of 31 and 33 bytes (spliced into
the signature script, since the encoder refuses them; the same splice of the same 32 bytes taken), and `KpfBiHandOver`'s
newcomer of 33 bytes: all refused. Signatures of the five other kinds in `take`, `place` and `cancel`: 15 refused, the
three of the whole taken. The stack: `take` 74, `place` 60, `cancel` 71, `refund` 69 of 244; every argument is of a
fixed length, so nothing shown raises it. A broken position (T32-7) made by an undisputed lie and taken: three statements
on it, of two and of three rows, both verdicts run (12 answers): each answered wrong. The tool: a pot of 3,040 KAS
under a committee of 5,000 is refused with `--force`.

| | | What happens | To do |
|---|---|---|---|
| T34-1 | low | Checks no test of the builder's pinned: the leaver's payment moved one output earlier, `delta` written to the stayer, an anchor of another library, a second object beside a cancel or a refund, a copy captured through `release`, keys of the wrong length, signatures of other kinds in `place` and `cancel`, the places pushed not minimally | Pinned by the reviewer's tests, as they are |
| T34-2 | low | A re-strike does not end a note, it sets it aside: the stayer's withdrawal off the entry, then at its next time (2,700 DAA on) one back at the entry, gives the first root, counter margins and promised prices, and the old note is taken at its old price (9 KAS to the leaver, as before). Likewise once the stayer's key went to C and back. The paper (2.5, "dead") and `offer place` ("ends it") say otherwise | Say "set aside until cancelled or refunded"; `offer place` and part B's `--reoffer` cancel the note they replace (0 script bytes) |
| T34-3 | low (T29-9, T32-7) | The builder's flag, at the engine: a liar that wrote a count its chain does not have offers its side and is taken (paid its price and the note's coins; it is out), the newcomer then holds a side every statement on which is answered wrong, whose only exit is a close by both that the liar's victim prices; the victim's own side is taken too | As built (the tool refuses with no force) for testnet; the script's check costs about 150 to 200 bytes and 201 to 756 bytes a taking (below) |
| T34-4 | low | `offer take`'s committee line is drawn on the pot before `--delta`: a side of a 40 KAS pot taken with 3,000 KAS more is taken, where a pot of 3,040 KAS is refused with no way to force it | The line counts the pot with `--delta` (two lines, 0 script bytes) |
| T34-5 | low to medium (T32-9 read with 2.4) | The taking carries the position cooldown and writes none, so a taken position that nothing was added to is merged by nobody at once, by the script and the model (2.4 right); the builder's `merge_coin_time` (`bilateral_merge`, `merges_of`, so the tool) asks two max delays after each landing all the same (6,500 where the script takes 6,301): T32-9's "at once" is not reached through the tool | `merge_coin_time` holds only a position that carries a position cooldown (one condition, 0 script bytes) |

**T34-1. The checks pinned.** `t34_money_random` (the forgeries of a third of the taken), `t34_delta_edges`,
`t34_place_cancel_refund_release`, `t34_types_places_signatures`. Nothing to do but keep them.

**T34-2. A note set aside, taken again.** The note's hash `h` is the position with both margins, the position
cooldown and the other side's time zeroed (`KpfOfferTakeBilateral.sil` 129-130); the stayer's withdrawal writes the
root its last row says (`KpfBiState.sil` 256), its own time (233) and nothing of counter margins or promised prices
(`bilateral.rs` 1115-1128, `took`). Sequence (`t34_2_defect_a_restruck_note_is_taken_again`): A offers its side at 3
KAS, gift 1; the position as `t34_note_through_changes` leaves it (A's margin 22 KAS); B withdraws 0.1 KAS at 9.9 (the
root struck again: the taking refused); at B's next time B withdraws 0.1 KAS at 10, the first entry: the root, A's
margin (22 KAS) and every other byte of `h` are the first, and the note is taken, A paid 9 KAS, its old price. B's key
handed to C and back does the same. Harm: none in coins (the leaver is paid what its note said, its margin above the
base included), but a leaver that took its note for dead and placed another at a new price has two standing after the
second re-strike, the older one cheaper or dearer; the expiry is soft (one hour, then until somebody refunds), and B
can time both re-strikes within it; 2.2's "a note of no position is taken by nobody" (line 98) holds only while it
stays of none. Fix: the words of 2.5 and of `bilateral_cmds.rs` 1943; part B's loop already
cancels its own notes of no position (3.2, 8), which covers a set-aside note while it runs; `--reoffer` cancels before
it places (a cancel and a placement are two transactions: both ask one input under the registry's id). 0 script bytes.

**T34-3. A broken position offered.** `KpfOfferTakeBilateral.sil` 105-107 hold the position to its state alone; the
legs are not read (its header, 23-25). Sequence (`t34_3_defect_a_broken_position_is_taken`, T32's lie): A long 10 at
10 and 5 at 11 against B, merged; B states a withdrawal of 1 KAS at 9 whose last row's chain has three legs; nobody
disputes it; applied, the position's count says 2 and its chain 3, B's margin 59 KAS and A's 20. B places a note of its
side at 10 KAS; N takes it in the engine (B paid 15 KAS: the price and the note's 5); every statement on the position
after (N's close, A's close, A's liquidation of N, each of two and of three rows) is answered wrong; only a close by A
and N ends it, at a split A names. C takes A's side the same way. Who profits on purpose: the liar, who leaves a
position it locked, at a price; the newcomer pays it and is held by the victim. Refused today only by `offer take`
(`bilateral_cmds.rs` 1961, no force) and `offer place` (1887), and by any taker that reads the chain. The script's
check: `take` shown the terms (90 bytes) and the legs (111 a leg), `fixed == blake2b(terms + push(chain(legs)))` and the
count's legs equal to those shown: about 150 to 200 bytes of script (six unrolled leg hashes, as `KpfBiMerge` shows
its second position's legs) and 201 to 756 bytes a taking (2,745 to about 2,950 to 3,500 bytes, past the 3 kB measure
from four legs). Recommended: as built for testnet-10, said to takers who use another client; with step 4's bond.

**T34-4. The committee line and `--delta`.** `bilateral_cmds.rs` 1806-1813 sum `under` and `x` (the position as
offered) and 1981 call the line before `delta` is added; 4.1's line counts "the user's own margins under it", which
the taking raises by `delta`. Sequence (`auditT34_cli.rs`, offline, a committee of one member of 5,000 KAS): a position
of 1,520 KAS a side offered and taken: refused, "passes half the least stake of a quorum", with `--force`; a position of
20 KAS a side offered and taken with `--delta 3000`: taken, the position holding 3,040 KAS under the same committee.
Harm: the taker's own exposure past the line Q10 holds to with no force (the bait of Q10 is not reopened: the price is
not the issue). Fix: `committee_line` given the side and `delta`, the pot taken with it (two lines).

**T34-5. The builder holds a merge the script takes.** `KpfBiMerge.sil` 246-249 hold one side's or nobody's merge two
max delays only where a position carries a position cooldown, as `merge_refusal` (`bilateral.rs` 1595-1599);
`merge_coin_time` (`bilateral_build.rs` 716-725) asks two max delays after each landing whoever is not both, and
`bilateral_merge` (742) and `merges_of` (852) take the input from it. Sequence
(`t34_5_defect_the_builder_holds_a_merge_the_script_takes`): A's side taken by N (the position landed at 6,300, no
position cooldown); N's other position with B; a merge by nobody shown a coin of 6,301 is taken by the engine; the
builder finds no coin before 6,500. Harm: T32-9's case (a side near its maintenance whose hedge is merged only after the
counterparty's step lands) stays open for every user of the tool, 200 DAA a merge. Fix: in `merge_coin_time`, the two
max delays of a position only where its `cooldown` is not 0 (one condition); `net_coin_time` needs none (a net has two
legs, which only a merge writes, with a cooldown).

**The tests** (`crates/kpf-protocol/tests/auditT34_offer.rs`, registered under `bilateral`; `crates/kpf-cli/tests/auditT34_cli.rs`,
registered likewise in `crates/kpf-cli/Cargo.toml`, since that crate lists every test it runs):

| Test | Item | Ran |
|---|---|---|
| `t34_note_through_changes` | 1 | four changes out of `h`; the taking paid to the sompi; a note on each side |
| `t34_2_defect_a_restruck_note_is_taken_again` | 1, T34-2 | two re-strikes, the old note taken at 9 KAS; the stayer's key to C and back |
| `t34_money_random` | 2 | 2,000 takings: 448 taken, 1,552 refused, model and engine alike; 142 forged four ways |
| `t34_delta_edges` | 2 | seven `delta`s (3 taken); the excess of 3 KAS kept; `delta` to the stayer refused |
| `t34_place_cancel_refund_release` | 3 | another library's anchor; three second objects; a refund by the note's own input; a copy's capture |
| `t34_after_the_taking` | 4 | five operations of the newcomer taken, three of the leaver refused, the stayer's close |
| `t34_5_defect_the_builder_holds_a_merge_the_script_takes` | 4, T34-5 | a merge by nobody at 6,301 taken; the builder's 6,500 |
| `t34_3_defect_a_broken_position_is_taken` | 5, T34-3 | the liar's side and the victim's taken; 12 answers; a close by both |
| `t34_types_places_signatures` | 6 | sides, places, slot lengths, keys of 31 and 33 bytes, 15 signatures, the stack |
| `t34_4_defect_the_committee_line_leaves_out_delta` | 7, T34-4 | a pot of 3,040 KAS refused; 40 KAS and `--delta 3000` taken |

**Read and not changed by this review.** The paper's table of 2.5 (but its "dead" for a re-strike, T34-2), 2.4 (but the
tool's hold, T34-5), the attacks' rows 1 to 12 as the builder's tests show them, Q7, Q8 and Q13 as built. The tool signs
only what it prints: the taker's signature is of the whole and commits each input's amount and script, so a position or
note file that lies of its value or state gives a transaction no node takes, and one that lies of its landing writes a
time the script refuses (reasoned from `offer_take_cmd` 1957-2013, not run).

**Not done.** Anything on a node; a sweep of the new copies by `KpfFeeSweep` (no builder of a bilateral sweep; the
`release` entry is the other 87's text, and `KpfLibCopy` copies both in the builder's `offer_library`); non-minimal
pushes of the integer arguments (only the places' push was tried); `book`'s ranking beyond reading; part B.

## As built, part B (3 December 2026)

Built: sections 3 and 4 as part A's "What stays open" left them, but for the departures below (above all A1, no
`registry sync` of a bilateral registry, and A2, no citation by the loop), the corrections of review T34 that are the
tool's, the fee of a transaction bound to a time (live run 35, its first and third notes) and live run 35's small
notes. No script, artifact or manifest changed; `kpf-artifacts check` passes in both builds with nothing
regenerated. Where something was built otherwise than the sections above say, it is below with why; no claim of
sections 0 to 9 about what a note, a dispute or the loop can take or lock is changed by it. Nothing here ran on a
node: what only a node shows is the list at the end.

### The fee of a transaction bound to a time (`crates/kpf-cli/src/fees.rs`)

**What the node's estimate is of.** `getFeeEstimate` answers buckets of a feerate and the seconds a transaction
paying it is estimated to wait: the priority bucket, then the normal ones (the first within a minute), then the low
ones (the first within an hour). A feerate is sompi a gram of **the mass a block counts**: the largest of the compute
mass, the storage mass and the transient mass, each normalized to the block's compute limit (rusty-kaspa v2.1.0
`MutableTransaction::calculated_feerate`, `Mass::normalized_max`; at testnet-10's limits of 500,000, 500,000 and
1,000,000 the storage mass counts whole and the transient half). That is the tool's `FeeMode::Priority`
(`MassReport::priority_mass`). `FeeMode::Relay`, which every transaction paid, is charged on the compute mass alone:
the registry of live run 35 (storage mass 320,000, compute mass 5,282) paid 1.65 sompi a gram of what a block counts.

**What is paid.** With a node, a transaction bound to a time asks the estimate and pays, of the mass a block counts,
the ceiling of the cheapest bucket whose estimate is within half the time it has (never below the relay floor of 100);
where none is, the fastest bucket; where even the fastest is estimated past the whole time, a transaction that loses
where it lands late is refused unless `--force` ("the node's fastest bucket, R sompi a gram, is estimated at S s, and
this transaction has T s"). It prints what it pays and why ("network fee: the node's estimate for landing within X s
is R sompi a gram (its bucket: S s; it must land by DAA D, now N), of the mass a block counts", then "network fee
paid: F KAS (R sompi a gram of M grams ...)"). `--fee-rate N` pays N instead (of the mass a block counts, where there
is a node). `--fee-max KAS`, 1 KAS where it is not said, refuses unless `--force` a fee above it, with the estimate's
words ("...: Z KAS, above --fee-max W KAS"). A node that gives no estimate is said, and the relay floor paid. Without
a node nothing is asked and the fee is as before. The library's and every registry's genesis (`library create`,
`library create --form bilateral`, `registry create`) pay the mass a block counts at `--fee-rate` (100 unless said):
the bilateral library at 9 KAS a copy pays about 0.40 KAS where it paid about 0.04, its registry of eight anchors
about 0.32 KAS where it paid 0.005.

**The time each has** (`Bound`): a statement (`position withdraw`, `close`, `liquidate`, and the surplus withdrawal of
`leg net --withdraw-surplus`) must land by its time and max delay (`Land(t0 + max delay)`); a dispute by the last
time to dispute (`Land`). The others race another sender and lose nothing by landing late, so they are priced and
never refused (`Before`, `Race`): an answer, before a lapse may take the dispute (its landing and a dispute period:
the answers' scripts read no time, `KpfStmtDisputePoint.lapse` asks the period); a lapse, against a late answer from
the moment it may be sent (the fastest bucket). (As built, a dismiss was priced "before an answer could come no more"
and a void "before a dispute may take the late statement": review T35-1 found both mis-stated, as no lapse takes a
late dispute and no dispute a late statement; both are signed at the relay floor since: "T35's findings corrected"
below.) `statement apply`, orders, matches,
merges, nets, additions, offers and hand-overs keep today's fee unless `--fee-rate`.

Taken from KOB (`vendor/kob`: `kob-protocol/src/fee_estimate.rs`, `kobd/src/fee.rs`, `kob-cli/src/congestion.rs`): the
reading of the answer (the priority bucket required, the normal and low lists may be empty), the rate as the ceiling
of the bucket's feerate and never below 100, the storage-inclusive fee mode for what must be in a block soon (KOB's
`--priority-fee` and its note that the normal fee does not pay the storage mass a block ranks by), and the cap on one
transaction's fee (KOB's `--fee-max-tx-kas`, 1 KAS). KOB picks a bucket by a job's urgency; here by the time left.

**The reserve-backed form** keeps the fee of its statements the same way: a withdrawal, a leg's close, a liquidation
and its own kinds are bound to their time, a dispute, an answer, a void, a lapse and a dismiss as above (`reserve_cmds.rs`,
through `adone`). **Departure D1**: in the default build `--force` is no switch of those commands, so a refusal of the fee
there is not forced; `--fee-rate N` or a larger `--fee-max` is. A reserve's own statements (`reserve withdraw`,
`reserve call`) and `leg open` keep the relay floor: step 3 is the bilateral form's, and each is one line
(`bound(...)` before its `adone`) when its family is taken up.

### The corrections of review T34

- **T34-2.** The words: `offer place` says a withdrawal applied at a price off an entry SETS A NOTE ASIDE (taken again,
  at its price, where a later withdrawal brings the position back to the root it is of), and only `offer cancel` or a
  refund ends it. With `--dir DIR` it cancels first every note of the side's key and side that stands in DIR, of the
  position as it stands or of no position of the folder (set aside, or of a position gone), a transaction each, and
  places the new note chained on the last cancel's copy of `KpfOfferPlaceBilateral` and its change (both
  unconfirmed). Without `--dir` it says that no note placed before is looked for. **Departure C1**: the cancel needs the
  old note's file, so it is done where `--dir` holds it; the loop's `--reoffer` always gives it.
- **T34-4.** `committee_line` counts the pot with `--delta`: a side of a 40 KAS pot taken with `--delta 3000` is refused
  as a pot of 3,040 KAS is, with no way to force it. `auditT34_cli.rs`'s test is turned round
  (`t34_4_closed_the_committee_line_counts_delta`).
- **T34-5.** `merge_coin_time` holds two max delays only a position that carries a position cooldown, as `KpfBiMerge`
  and `merge_refusal` do; `merges_of` and `bilateral_merge` follow. `net_coin_time` is unchanged (a net shows two legs,
  which only a merge writes, and a merge writes a position cooldown). `auditT34_offer.rs`'s test is turned round
  (`t34_5_closed_the_builder_merges_what_the_script_takes`), and `bilateral3_cli.rs`'s coin a DAA before two max delays
  after two fresh positions now merges them.

**Live run 35's fourth note, the cause.** Not the markets. The builder held every merge that both did not sign to two
max delays after each position's landing, a position cooldown or not (T34-5): two positions fresh from their matches
were merged only with a coin of the funder's that landed 200 DAA after the later of them. The first merge of one market
came after the third order and its match, so the funder's change had landed 200 DAA after both positions and was
shown; the merge across markets came at once after the second market's match, whose change landed with the position
itself, so the tool asked a coin and sent itself one. With T34-5 neither asks one. Found with it: the dispatcher's
coin for a late time read a bilateral position as a reserve-backed one, took no time from it and sent a coin that might
land before the time the merge asked; it now takes the time the refusal names ("no input landed at or after DAA T").

### Live run 35's small notes

- **2.** Where the node refuses a transaction for "an output another transaction spent" and names the spender
  (`RejectDoubleSpendInMempool`), the command waits for that transaction to leave the node's waiting transactions
  (`getMempoolEntry`; in a block, or dropped), asked every 2 s, 60 s at the most, and runs again with what is at the
  node then, three times at the most; still waiting after 60 s, it says so and stops. A refusal that names no spender
  (an orphan) is tried again after 2 s.
- **5.** `leg net --feed-log` with an old last reading nets: the netting needs no price. Only the surplus withdrawal is
  left out of the pass ("--withdraw-surplus: REFUSED: the feed's last reading ... The netting needs no price and goes
  on"), and what each side may withdraw is not shown.
- **6.** The line of a position of several markets says each leg's market by the first 16 hex digits of its id.
- **7.** `market check` (and `market create`) speak the glossary's words: a statement, its max delay, the tolerance,
  the liquidation fee, the liquidator, positions; the term, idle, grace and fallback fields as the earlier families'.

### The watch's loop and its delegate (`crates/kpf-cli/src/bwatch.rs`)

`executor run --dir DIR (--keys KEY,... | --watch-for KEY,...)` is the loop where it is given `--watch-for`,
`--rounds`, `--loop`, `--bond-max` or a job other than `merge` and `net`; `executor run --dir DIR --jobs merge,net` alone
is step 2's one pass as it was. A round does section 3.2's duties in its order: 1 and 3 (each dispute on its own coin,
an end's or a row's answer chained on the unconfirmed dispute and its change), 2 (a right point of a wrong statement
disputed is answered right and the wrong point disputed chained on the statement that stands again), 4, 5 (apply, the
counterparty's too; void; lapse; dismiss), 6 (`--keys`), 7 (a delegate's by nobody's signature and same-way nets
alone), 8 (`--keys`: notes cancelled at their expiry or where of no position; `--reoffer` places a set-aside note again
at its price, cancelling it first), 9 and 10 (10: a file of a broken position, or any file not read, alarms with the
paper's words; a lie applied undisputed is not told apart from a right statement applied, whose position the folder
holds as it was written). What fails in a round is an `ALARM:` line and the next round comes; the
loop has no exit but `--rounds`. Its state is `DIR/watch-state.json` (positions stopped and why, the disputes it sent,
its measures), its reading of the chain `DIR/watch-place.json` (`watch-cursor.json` before the covenant index:
docs/DESIGN-OPTIONS.md, decisions 128 to 131).

Judging (3.3): the line of the statement's market at its own grid time from that market's log (`--feed-log
MARKET=FILE`, `MARKET` a market file or its id; a log without `MARKET=` serves every market), else the two grid times
either side, each held to the leg's limit; a price is disputed only where it is beyond the tolerance and `--margin-bps`
(16; below it refused unless `--force`) from every line; ends and rows exactly (`wrong_point` at the statement's own
prices). No reading of the market at that time: no price is disputed, and it alarms. A statement that stands again
after a dispute the loop sent (a bond lost) alarms until it leaves the folder, a verdict of its lie or a day, and stops
nothing (decision 246 of `DESIGN-STAKE-CAP.md`). A bond above `--bond-max` is not posted and
alarms. `D` is measured with a node (a statement's landing to the round that saw it, and the loop's sends to their
landing); the alarm of 9 is one and a half of the larger of `D` and `C` past the shortest period watched.

**Departures, and why**

- **A1. `registry sync` of a bilateral registry is not built.** The loop reads what it watches, as 3.1's fast listing
  does: one call lists the outputs of the watched objects (the positions of the keys, the statements and disputes on
  them, the keys' notes); an object gone is followed to its spender among the node's waiting transactions, else by the
  copies of the fifteen scripts that spend such an object (`WALKED`) walked back from where they stand to where the
  loop's cursor left them, through the chain blocks that accepted them (`xcmds::follow`'s way). What the spender made
  is rebuilt from its arguments and held to its output's script: a statement (`KpfBiState`), a dispute
  (`KpfStmtDisputePoint`), an answer, a void, a lapse, a dismiss and an application (by the hashes of what each may
  make), an addition, a merge (both positions of the folder) and a net. A hand-over, a taking, a close by both and a
  match are not rebuilt: the object is listed unread and alarms every round (3.1: no blind dispute). New positions of
  the watched keys come from the folder alone: the files the participant's tool writes, `--begin-from DIR` copying a
  folder in at the first round. So a delegate sees a position made by a match only if the participant's folder holds it.
- **A2. No worker threads.** The fast listing and the citations are one round in 3.2's order: every dispute and
  answer of a round is sent before anything after duty 4. The loop does not cite: members sign a disputed grid time on
  demand and nothing gives the loop their signatures, so a disputed price of its keys' statement alarms with the
  commands (`price write`, then `statement answer --price-note`), and `C` is the paper's 40 s until a citation is
  measured (the state's list for it stays empty in this build).
- **A3. `--coins N`**: with `--submit` and a node the loop splits the funder's coins (`key coins`) where it holds fewer
  than N of a bond and 1 KAS; else it alarms with the command. Every send of a round takes a coin of its own; a chained
  answer takes its dispute's change.
- **A4.** Without a node the loop reads the folder alone, the present is `--daa`, and one round is run unless `--rounds`
  says more. The loop's sends never take `--force`: a send the fee's estimate cannot land in time is an alarm.
- **A5.** A liquidation (duty 6) is `position liquidate` at the newest grid reading of its market's log, of a position
  of one market; one of several markets alarms (a price a market, by hand).
- **A6.** 3.2's "one reading of the feed a statement" (Q2): `tick_pick` and `grid_tick_pick` keep what they picked for
  one statement (`Picks`), the thread's, begun anew by every command (`run`, so every line of `shell` too) and by each
  statement of the loop; `stated_t0` takes the pick the statement has. The cache is not a parameter of each caller:
  every caller is one statement, and the shell was the same defect.

### What the tool shows before a signature (section 4)

- **4.1.** `order place --committee FILE [--dir DIR] [--judge-stake FILE]`, `offer place --committee FILE`, `offer take`
  and `book --form bilateral` show for each committee: the fewest members that make a quorum and the least stake of
  one, its judge block and the aged stake of the `--judge-stake` files held by keys that are not members, its answer
  time `C` (measured by the loop of `--dir`, else 40 s assumed), what stands under it, and the sentence of 4.1. Below
  the line `order place` refuses unless `--force`; `offer take` and `book` as part A (no force). **Departures B1 to B3**:
  `order place` without `--committee` says that the committee is not checked and places the order (it cannot count
  what it is not given; refusing would refuse every order of a tool given no committee file). The judge's aged stake is
  of the stakes given: a free stake stands at its owner's own address and no list of them is kept. An order counts
  twice its margin under the committee (its own and as much of whoever fills it). `buy`, `sell` and `market risk` are
  the reserve-backed form's and are unchanged: a bilateral `buy` and `sell` are `KpfTFill2`, not step 3's.
- **4.2.** `order place` and `offer take` refuse unless `--force` a dispute period below what the measured loop
  supports (600 DAA, six max delays, one and a half of the larger of `D` and `C` of `--dir`'s loop, 40 s where `C` is not
  measured) and a max delay below 50 DAA, and say the honest wait (a withdrawal's life, then the side's cooldown);
  `book` does not rank an offered side of such terms. `offer place` keeps part A's refusal of a max delay below 50.
- **4.3.** The nine warnings, numbered as there: before `order place` 1 to 6, before `offer place` 1 to 5 (and 8 as part
  A wrote it), before `offer take` 1 to 7 and 9.

### Tests

New: `crates/kpf-cli/src/fees.rs` (six unit tests: the answer read, the cheapest bucket within half the time, live run
35's close repriced at 701 sompi a gram against a fabricated estimate of that node's range, a time past or out of
reach refused unless forced, `--fee-rate` and no estimate, the cap); `crates/kpf-cli/src/node.rs`
(`a_copy_taken_by_a_waiting_transaction_is_waited_for_in_a_block`); `crates/kpf-cli/src/lib.rs` (the time a late
coin's refusal names); `crates/kpf-cli/tests/bilateral5_cli.rs` (two: `part_b_at_the_command_line`, T34-2, notes 5 to 7
and section 7's (f) to (m); `the_showings_before_a_signature`, section 4). Turned round: `auditT34_cli.rs`,
`auditT34_offer.rs`'s T34-5, `bilateral3_cli.rs`'s early coin. `bilateral4_cli.rs` places its orders of a max delay of
40 with `--force` (and asserts the refusal without); `committee_cli.rs` reads the market's words of note 7. The
default build passed 974 tests (966 before), the build with `bilateral` 1,160 (1,150 before), none failed;
`kpf-artifacts check` passes in both with nothing regenerated, and `python tools/check-sil-comments.py` finds no error.
Of section 7's (l) the alarm of a file not read is tested; `registry sync` of a bilateral registry is not built (A1).

### What only a node can show (testnet-10, in this order)

1. `kpf node call --method getFeeEstimate --node URL`: the buckets as the node gives them (that `feerate` is of the
   mass a block counts is read from rusty-kaspa's source, not measured).
2. `kpf library create --form bilateral --node URL --submit ...`: in a block at once on a busy node; its fee printed
   as the storage mass at 100 sompi a gram (live run 35's third note).
3. Two positions of one market and two of another; `position merge` of two fresh positions of two markets: merged at
   once, no coin sent (T34-5, note 4).
4. On a busy node (or while another key floods the copies of `KpfBiState`): `position close --side b --feed-log FILE
   --node URL --submit`: "network fee: the node's estimate for landing within X s is R sompi a gram", landed within the
   max delay; then the same with `--fee-max 0.0001`: refused with the estimate's words.
5. Two `order place` seconds apart with one copy of `KpfOrderPlace`: the second waits for the first's spend to be in a
   block ("it is waited for in a block") and lands (note 2).
6. `leg net --feed-log OLD --withdraw-surplus` with the feed stopped: the net lands, no withdrawal (note 5).
7. A delegate: `executor run --dir W --watch-for A --feed-log M.json=FEED.log --bond-max 10 --coins 2 --node URL
   --funder C --submit` running; B states a false close (`position close --side b --t0 T --price P --force`): the loop
   reads it (the fast listing, the walk or the waiting transactions), disputes it within the period, and `D` is printed.
8. The same with a statement whose end is not the rule's (a client other than this tool): the dispute and its answer
   chained on it land in one round; the bond's half is the delegate's.
9. A shield: B disputes its own false statement at a right point; the loop answers it right and disputes the wrong one.
10. B's withdrawal that stood: applied by the loop of A's keys (`--jobs keep`).
11. A's own loop with `--reoffer`: A offers; B adds 0.2 KAS, withdraws 0.1 at a price off the entry and applies it; the
    loop places the note again at its price, the old one cancelled first; C takes it.
12. A dispute answered right by B's citation (members signing the disputed time): the loop alarms and disputes on
    (decision 246 of `DESIGN-STAKE-CAP.md`).
13. A loop over one position while another key sends N transactions of the library a round: `D` against N (section 11,
    row 8).
14. `registry sync` of a bilateral registry is not built (A1): a delegate begun with `--begin-from` after a merge sees the
    merged position only where the participant's folder has it.

**What stays open after part B**: `registry sync` of a bilateral registry (A1) and with it a delegate that learns new
positions from the chain; a hand-over, a taking, a close by both and a match rebuilt from their arguments; the loop's
own citations (A2); the fee of a reserve's own statements (D1); a review of part B, then the list above on testnet-10.

## A statement that lands late on a bilateral position gives most of its bond back (3 December 2026)

**Why.** Live run 35, its first note: a right close of side B was accepted by a busy node 4.6 s after it was sent and
was in a block 802 DAA after its time, against a max delay of 100. `KpfStmtVoid` ended it: its stater lost the whole
bond, 2.17 KAS, half to whoever sent the void and half burned. The founder asked whether running out of time can
simply give the bond back. A late statement is never applied (`KpfStmtApply` refuses one that landed outside its
time), so the forfeit does two things only. It pays whoever ends it, and it prices a stater that states a time
ahead and ends the statement by a key of its own, which keeps the object out of everybody's hands for two fees. Two
builds that day (`7186434`, `9ddee78`) gave nine tenths back, a twentieth to whoever ended it and a twentieth to the
other side. Review T35 (the next section) found that their small outputs made the void dearer than what it paid
(T35-1, T35-8) and that a tenth did not deter a side from being late against its own liquidation (T35-10). The rule
below is the one decided after the review; this section is rewritten to it.

**An honest stater is late, never ahead.** Every statement the tool builds carries a lock time of its `t0`, so no
block takes it before its time: `thin_build.rs` (`stmt_state`, a position of 138 bytes; `state_raw`, through which
every statement of `KpfStmtState` goes: `position_state`, `backed_state`, a reserve's withdrawal and call;
`open_leg_state`, `open_leg_state_as`: `KpfBackedOpenLeg`'s entries) and `bilateral_build.rs` (`bilateral_state`:
`KpfBiState`). Every input is spent with a sequence of 0, so the lock time holds. A statement that lands before its
time is its stater's own doing (review T35 tested the lock time and the signature: `t35_never_ahead`).

**The rule** (`contracts/KpfStmtVoid.sil`, the entry `void`). The stake, the bond less what its ledger note would have
held (`NOTE_BACK` of kinds 8 and 13, as before), is lost everywhere but in one case: half of it, rounded down, to
whoever ends it at the last output; the rest to the burn script at the output before; the bond less the stake to the
stater two before the last, where that is above nothing. Out of time and everything else as at `5b26ad3`: anyone sends
it and nobody signs. The one case is a statement on a bilateral position that landed late (at its time or after, not
ahead) and no more than twice its max delay and two dispute periods after its time, which is before its stater may
state again (`KpfBiState.sil` writes that time, `t0 + 2 * (maxDelay + 2 * disputePeriod) + 1`, into the position the
statement binds, and the void gives that position back). In that case nothing is burned and the stake is shared:

- **whoever ends it**: `ENDER_PAY`, a fixed 0.1 KAS, or the whole stake where it is less, at the last output;
- **the side that did not state**: a quarter (`SIDE_CUT`) of what is left of the stake after the ender's pay, rounded
  down, credited to its margin in the position the void writes again. No output of its own. The void already shows
  the position (`shown`); it writes it again with that side's margin raised and holding what it held less the bond
  plus the quarter, every other byte as shown (`Statement::void_shown_after`, `Bilateral::voided`). Where the quarter
  would take the margin past `MARGIN_MAX` (2^60 less a sompi, 11.5 billion KAS), the margin is raised to `MARGIN_MAX`
  and what it cannot take is the stater's; a margin at it or past it (no script writes one) is credited nothing;
- **the stater**: the rest of the bond, the odd sompi of the quarter with it, at the output before the last, where it
  is above nothing.

**How the script tells the form.** A statement of kinds 2 to 4 is ended with the position it binds shown, a last
argument `shown` whose hash must be the statement's `position`. Shown in 216 bytes (`BI_SHOWN`: the push of the fixed
part's hash and a moving part of 183 bytes) it is a bilateral position: `KpfBiState` writes exactly that preimage;
`KpfStmtState` states kinds 2 to 4 on 138 bytes alone (171 shown); no other script writes those kinds; a
reserve-backed position (171 bytes) takes only kinds 7 to 15 and a reserve 5 and 11. A stater cannot show 216 bytes
for a position whose preimage is of another length (a second preimage of blake2b), and of every other kind nothing
shown is read, so no other form passes for a bilateral one. Whoever ends a statement of kinds 2 to 4 must show the
position, so a third key cannot hide a bilateral statement to take half of its bond. The stater is side A's key (at
34..66 of `shown`) or side B's (at 67..99); the other side's margin is read at 100..108 (A's) or 109..117 (B's): the
moving part's 67 and 76 after the 33 bytes of the fixed part's push. A stater that is neither side is refused, which
no statement of `KpfBiState` is. The cost: **1,145 bytes**, from 1,000 at `9ddee78` and 855 at `5b26ad3`. A bilateral
void carries 218 more bytes than at `5b26ad3` (the position shown); a void of a position of 138 bytes 173.

**The window is this build's own, beyond the request.** `KpfBiState` holds a side's `t0` to its time written, not the
landing to anything: a side whose time is far behind the chain (it has not stated for a day: 864,000 DAA) could state
a time long past, land late at once, and do it again 2,700 DAA further on, at once, some 320 times in a row. Shared as
above only within the window, a side's late rounds are at most two in quick succession (the first landed at its
window's edge, 2,600 DAA after its time) and then one in 2,700 DAA (15 an hour at the most: `t35_window_rounds`);
beyond the window it pays as before. An honest statement later than the window (2,600 DAA, 260 s, at the testnet's
terms) pays as before too.

**The split, to the sompi** (`Statement::void_split`; `void_split_shown` with the cap):

| | the least bond, 0.2 KAS | 2.17 KAS (live run 35's) | 4 KAS |
|---|---|---|---|
| late on a bilateral position, within the window: the stater; the ender; the other side's margin | 7,500,000; 10,000,000; 2,500,000 | 155,250,000; 10,000,000; 51,750,000 | 292,500,000; 10,000,000; 97,500,000 |
| of a time ahead, or beyond the window, on a bilateral position: the stater; the ender; burned | 0; 10,000,000; 10,000,000 | 0; 108,500,000; 108,500,000 | 0; 200,000,000; 200,000,000 |
| late or ahead on a reserve-backed position, a reserve, an entry, 138 bytes | 0; 10,000,000; 10,000,000 | 0; 108,500,000; 108,500,000 | 0; 200,000,000; 200,000,000 |

With `NOTE_BACK` (kinds 8, 13) the stater has its 5 KAS back besides, as before. Odd sompi: 0.2 KAS and 19 sompi late
on a bilateral position gives 7,500,015; 10,000,000; 2,500,004. A bond of 0.1 KAS or less (no `KpfBiState` bond is) is
all the ender's. B's margin at `MARGIN_MAX` less 1,000 sompi takes 1,000 of a 4 KAS bond's 0.975 KAS and A has
389,999,000 (`two2_void_the_quarter_in_the_margin`, at the engine).

**What is written, and no small output.** Late on a bilateral position the void writes the position (credited), the
copy, the stater's rest and the ender's pay. Where the ender funds the void, which every tool path does (`statement
void`, the watch's loop), the builder folds the pay into the funder's change: the last output is the change, at least
the pay (and `VOID_FOLD_ROOM`, 0.1 KAS, above it for the fee; else the pay is an output of its own), which the script
reads as it reads the pay (it bounds the output from below only). The one plain output of the split is then the
stater's: 0.075 KAS at the least bond (133,333 grams of storage mass), 1.5525 at 2.17 KAS, 2.925 at 4 KAS.
`VOID_OUTPUT_MIN` is gone: no output of a script's least bond needs a top-up; `VIABLE_OUTPUT_MIN` tops up what a bond
of a few sompi made by hand would write. Measured (`auditT35_void.rs` `t35_1_a_late_void_weighs_little_and_pays_its_
ender`, a position of 20 KAS, its void sent and funded by a third key):

| bond | the mass a block counts, `9ddee78` → now | compute mass | a third key nets at the relay floor | priced on the block's mass at 100 / 250 / 400 sompi a gram |
|---|---|---|---|---|
| 0.2 KAS | 347,038 → 139,127 (156,878 on a position of 2 KAS) | 5,377 | +0.092623 KAS | -0.041129 / -0.249823 / -0.458516 |
| 1 KAS | 302,594 → 20,588 | 5,377 | +0.092623 | +0.077412 / +0.046530 / +0.015648 |
| 2.17 KAS | → 12,187 | 5,377 | +0.092623 | +0.085813 / +0.067533 / +0.049252 |
| 4 KAS | 108,546 → 9,122 | 5,377 | +0.092623 | +0.088878 / +0.075195 / +0.061512 |
| 10 KAS | 46,880 → 6,922 | 5,377 | +0.092623 | +0.091078 / +0.080695 / +0.070312 |

Part B signs a void at the relay floor of its compute mass (it races nothing: T35-1 below), 0.005377 KAS, so a
stranger nets +0.0926 KAS at every bond. Priced on the block's mass it would lose at the least bond alone (the
stater's 0.075 KAS output). A position holding 0.25 KAS, and one holding 0.2 (a position's least), with a late
statement of the least bond: each void is a block's (storage 282,579 and 314,902 grams; T35-8 closed).

**What a deliberate late statement costs, a round** (stated and ended at the relay floor; `two2_void_the_quarter_in_
the_margin`, `two2_void_deliberate_rounds`, `two2_void_the_other_side`, `stmt_void_refund.rs` v4; pinned):

| | `9ddee78` | now |
|---|---|---|
| late, 0.2 KAS, ended by the stater's own key | 0.086612 KAS | **0.041345**: the other side's 0.025 in its margin, 0.004 to the copies, 0.012345 of fees |
| late, 2.17 KAS, own key | about 0.125 | **0.533846**: 0.5175 to the other side's margin and the same |
| late, 4 KAS, own key | 0.216613 | **0.991346**: 0.975 to the other side's margin and the same |
| late, ended by the other side or a stranger, 0.2 / 2.17 / 4 KAS | 0.029 / about 0.22 / 0.409 | **0.133968 / 0.626468 / 1.083968** (the ender's 0.1 more) |
| of a time ahead, or beyond the window, 4 KAS | 2.016212 | 2.016357 (the void's fee 0.000145 more, for the script's 145 bytes) |
| a reserve-backed position, 0.2 KAS, ahead or late | 0.116212 | 0.116357 |
| a call on a reserve of 1,000 KAS (anyone's), ahead or late | 5 KAS and the fees | the same |

Ended by the other side, it has the ender's 0.1 KAS in its change and its quarter in its margin: B nets +0.092622 KAS
of outputs at 4 KAS and 0.975 in its margin (pinned). The two sides one holder lose the copies' fees and the network's
alone, whoever ends it (tested).

**Why a quarter, and why in the margin** (review T35-10). At the moment a side becomes liquidatable its margin is about
the maintenance (5 % of the notional N), so its own statement's bond is 2 × 5 % × 10 % = 1 % of N. A statement of a time
past that lands late against its own liquidation holds the position for as long as nobody ends it, and is worth to
its stater the liquidation fee it avoids where the price comes back: at most 0.13 % of N in 10 s and 0.16 % in 20 s
(the builder's 3.56 days of the feed). Its price where the stater ends it itself, the cheapest, is the quarter of the
bond less 0.1 KAS (with 20 KAS of margin):

| leverage | N | bond then | a tenth (`9ddee78`) | the quarter (own key; 0.1 more by another) | worth of 10 s / 20 s | price over worth, 10 s / 20 s |
|---|---|---|---|---|---|---|
| 5x | 100 KAS | 1 KAS | 0.1 KAS | 0.225 KAS | 0.129 / 0.160 KAS | 1.74 / 1.41 |
| 20x | 400 KAS | 4 KAS | 0.4 KAS | 0.975 KAS | 0.516 / 0.638 KAS | 1.89 / 1.53 |
| 100x (below the maintenance at once) | 2,000 KAS | 4 KAS (lesser 20) | 0.4 KAS | 0.975 KAS | 2.58 / 3.19 KAS | 0.38 / 0.31 |

At 5x and 20x the quarter passes the worth by 1.4 to 1.9 times, where a tenth paid 0.6 to 0.8 of it; it covers bond
rates down to 6.4 % for 20 s and 5.2 % for 10 s (`0.25 × 2 × 5 % × r ≥ 0.16 %`). At 100x it does not deter, as no part
of a bond of the lesser margin does where the liquidated side's margin is a fifth of its maintenance; the whole stake
(4 KAS) did, 1.25 to 1.55. In the margin, and not in an output: the side the delay held up is paid where it bears the
position's risk; the pot grows by what the position holds, so every end reads it as before; no small output is
written (an output of 0.01 to 0.2 KAS weighs 50,000 to 1,000,000 grams); the side is paid where it never watched or
lost its key (any later end pays it); and the void needs no key of it. The other side is still the party the fault
inconvenienced and that cannot cause it: it delays no block, and a statement of its own spends the position's output,
so that the stater's fails to land at all (tested, (d) of `two2_void_the_other_side`).

**What an honest late stater now loses** (a statement a queue made late, with its own statement's fees, at the relay
floor): 0.041345 KAS at 0.2 where its own tool ends it, 0.133968 where another does; 0.533846 and 0.626468 at 2.17;
0.991346 and 1.083968 at 4. Live run 35's close lost 2.17 KAS at `5b26ad3` and about 0.125 at `9ddee78`; it loses 0.53
to 0.63 now. The price of a deliberate delay is paid by an honest one too. What keeps an honest statement from being
late is part B: its fee priced for half its time (`fees.rs`), and a statement that missed its time killed by its own
tool before anyone can land it late (T35-7, below).

**How often.** On a bilateral position a side's late statements are one in 2,700 DAA at the testnet's terms: after a
void its next statement of a time before its time written is refused by `KpfBiState.sil` 184 (`require(t0 >= iAt(mv,
timeAt))`; the test states `t0 + 2,600` refused and `t0 + 2,700` taken), and within the window its landing follows
its time. Rounds of a time ahead go as fast as two transactions land (each pushes the side's own time 2,700 DAA
further), at the old price. A reserve-backed position and a reserve write no time: a user, a holder, and on a reserve
anyone by a call, state again at once, at the old price.

**The margin raised, and what reads the position after.** The note of an offered side hashes the position with both
margins zeroed (`docs/spec/forms.md`), so a note on either side stands; where the credited side is the leaver, the
taking pays it the margin above `base`, the quarter with it. The prices promised, the counter margins, the cooldowns
and the position cooldown are as shown (only the 8 bytes of the margin differ: tested). The pot is what the position
holds, both raised by the quarter, so an end, a withdrawal and a liquidation read the margin as it now is and are
answered right: B's withdrawal of the most it may (0.975 KAS more than before), B's close paying B its margin with the
quarter, B's liquidation of A paying the pot, each stated on the credited position, disputed at its end and answered
right (`two2_void_the_quarter_in_the_margin`). A later statement's bond is of the lesser margin and rises where the
credited side's was the lesser. `KpfBiMerge` holds the summed margins to `MARGIN_MAX`, as before. The watch's reader
rebuilds a void's position with the credit (`bwatch::made_of`), and `statement void` writes it (`Bilateral::voided`).

**What else argues against it.**

- The script is 1,145 bytes, from 1,000: every void of any form pays 0.000145 KAS more at the relay floor.
- The quarter of a deliberate delay is paid by an honest one too: 0.975 KAS of a 4 KAS bond.
- At 100x (a side already below its maintenance) nothing short of the whole stake deters.
- At the least bond the stater's 0.075 KAS output weighs 133,333 grams: a void priced on the block's mass costs a
  stranger more than its pay there, and a node that ranks by the block's mass may hold a relay-floor void a while
  (part B's list).
- The ender's pay folded into its change changes the shape of the outputs: the last output is the funder's change; a
  reader that took the last output for the pay alone must not (the tests read it as "at least the pay").
- The window cuts an honest statement that a queue holds back more than 2,600 DAA (260 s) from the share; the founder
  may want it wider.
- A bilateral void is 218 bytes larger than at `5b26ad3`, and whoever ends one must know the position the statement
  binds (the tool keeps it with the statement; a stranger reads it from the statement's transaction).

**What it does NOT change.** A stater whose statement landed late still cannot state again on a bilateral position
until its side cooldown passes (2,700 DAA at the testnet's terms), and states again at a fresh time and price. The
remedy thought of, a statement struck again at the price of the grid time it landed in, is for step 4's paper; it is
not built. A late statement is never applied. The tool says which rule applied and what goes to each, in KAS: "landed
late on a bilateral position: 0.1 KAS to whoever ended it, a quarter of the rest to the other side's margin in the
position, the rest of the bond back to the stater: X KAS back to the stater, 0.1 KAS to the funder, which ends it, Y
KAS to the other side, in its margin in the position (it holds that much more)"; "of a time ahead: half of the stake
to whoever ended it, half burned"; "landed late, not on a bilateral position (...)"; "landed on a bilateral position
after its stater could state again: ...".

**Tests.** `crates/kpf-protocol/tests/stmt_void_refund.rs` (five, the default build: v1 the rule and the split to the
sompi in every case and 30,000 statements, the margin's cap at `MARGIN_MAX` less 5, at it, past it and below nothing,
the bytes written again differing at the margin alone; v2 the engine on statements made by hand of each form, ahead,
late and beyond the window, by a third key and by the stater: each output and the position a sompi short, the position
written as shown or with the quarter in the stater's margin, the stater's and the ender's to another key and swapped,
refused; no output of the other side's, nothing burned, the ender's pay in its change; v3 a form cannot pass for
another; v4 and v5 a reserve-backed position and a reserve pay as before, pinned), `bilateral_step2.rs`
(`two2_void_late_ahead_and_beyond`, `two2_void_deliberate_rounds`, `two2_void_the_other_side`,
`two2_void_the_quarter_in_the_margin`, `two2_lapse_late_dismiss`, `two2_holds`: `KpfBiState` statements at the
testnet's terms; the credited position exactly the bound one but for the margin and its value; later steps answered
right on it; the cap at the engine; the rounds at 0.2, 2.17 and 4 KAS pinned) and the reviewer's `auditT35_void.rs`
turned to the rule (3,000 statements at random, margins of every kind, 0 voids no block takes; six real statements of
both sides; two voids in one transaction; the window; the weights).

## Read at the engine (review T35; 3 December 2026; one reviewer; `auditT35_void.rs` of ten tests, `auditT35_cli.rs` of four)

**Verdict: part 1 (`KpfStmtVoid` at `9ddee78`) takes and locks nobody's coins by its script, and the engine is the model in every
case run; but its new small outputs, which part B prices on the mass a block counts, make ending a late bilateral statement a
loss below a bond of about 3 KAS (6 on a busy node), so a side can hold its own position for 0.029 KAS (T35-1, high). Part 2:
the watch's loop can be made to read nothing of a lie, two ways, at little cost (T35-2, T35-3, high); a delegate is no defence
on testnet-10 until both are closed. Three findings medium, one low to medium, three low.**

**Found sound** (each by a test that ran in the engine; the script read line by line against `thin.rs` and the builders).
The money: 3,000 statements at random (forms bilateral, 138 bytes and other kinds; kinds 2 to 15, `NOTE_BACK` kinds 8 and 13
above it; bonds from the least to 2,000 KAS, odd sompi; landings far ahead, a block ahead, in time, a block late, at the
window's edge, a block and far beyond; enders a third key, the stater, the other side): 2,655 voids taken (773 ahead, 677
late bilateral, 429 beyond the window, 776 late of another form), 344 in time refused whatever their outputs, 1 no block takes
(T35-8); of each taken, the outputs the model's split to the sompi (topped up as the builder says), the position restored at
output 0 with the bond less, the copy its fee, the value kept; 36,344 forgeries: each output the script asks a sompi short
refused and at its value taken, each such output's key swapped among the stater, the other side, the ender, the burn and a
stranger refused, the ender's and the rest's swapped refused. Real `KpfBiState` statements of six shapes (A's and B's
withdrawal and close, B's liquidation of A, A's of B), late: nine tenths to the stater, a twentieth to the side that did not
state (the liquidated side of a liquidation), a twentieth to the ender; the keys at 34 and 67 of the 216 bytes are the
position's. Places: two late voids of two ids in one transaction taken, each copy reading `n - 1 - 4j`; the two tails swapped,
one output for both staters, two objects of one id: refused; a void beside a statement taken; every current script indexes
by `4 * j` and uses at most four outputs, so no output serves two scripts of the library. The partition: kinds 7 and 2 (shown
bilateral) at max delays 0, 100, 499,999,999,998, the mark and the mark and 100, six landings each (60): exactly one of
`KpfStmtApply` and `KpfStmtVoid` takes each; a statement that stands again is voided only where it landed ahead (`KpfStmtApply`
102-104, `KpfStmtDisputePoint` 133-135 and `KpfStmtVoid` 128 agree). The window: A's banked side lands T - 2,600 at T and T + 100
at T + 201 (both nine tenths back), T + 2,700 is refused by `KpfBiState` 184 and T + 2,800 taken (landing T + 2,901): two in quick
succession, then one in 2,700 DAA, 15 an hour at the most, as the paper says; B's time is B's; a merge takes each side's later
time and a hand-over the later of it and its landing and a max delay, so no step lowers a side's time. "Never ahead": the lock
time is `t0`, every input of sequence 0, the stater's signature SIGHASH_ALL; the lock time changed after signing fails both the
statement's `checkSig` and the funding's, so no carrier moves it; the engine applies no finality (scripts run the same at any
landing), so the claim rests on the node's rule, not on anything tested here. The discriminator: kinds 2 to 4 come only from
`KpfBiState` (216 bytes) and `KpfStmtState` (138 bytes, 171 shown; it refuses kinds 2 to 4 on 171-byte moving parts, `stmt_void_
refund.rs` v3), so another form passes for bilateral only by a second preimage and an ender hides none. The liquidated side
has no lever on its liquidator's lateness (it can race the position's output, which makes a statement fail, not land late).
T34-5 at the engine: two fresh positions merged by nobody with a coin of 6,000, before both landed (6,300): taken; one carrying
a position cooldown: coins of 6,000 and 6,499 refused, 6,500 taken; `merge_coin_time` 6,500. Read and not changed: T34-2's
cancel-then-place, T34-4's line with `--delta` (their tests pass); the delegate's refusals of `liquidate`, `offers`,
`--reoffer`, `--withdraw-surplus` and of a merge or net not by nobody (`watch_dir` 1786-1805).

| | | What happens | To do |
|---|---|---|---|
| T35-1 | high | A void with a node is priced on the mass a block counts (`sign_bound`, `Bound::Before`), which for a late bilateral void is its small outputs' storage: 347,038 grams at the least bond (0.35 KAS at 100 sompi a gram, 0.87 at live run 35's 250, 1.39 at 400), 108,546 at 4 KAS; `5b26ad3`'s split weighed 205,769 and 15,769. A third key loses below about 3 KAS of bond (6 at 400), the other side below about 2; the loop pays 0.87 KAS a round to get 0.02, and past the last time to dispute (2.43 KAS) it refuses and the statement holds the position | The void signed at the relay floor: nothing races it (no dispute takes a late statement); and no small output (below, T35-10) |
| T35-2 | high | A lie bundled after another library operation on an object of another id is read as that operation: `script_run` and `args_of` take the first copy of the transaction. "Not rebuilt", alarmed, never disputed; applied after its period | Read the copy whose `who` names the input that spent the watched object (about 15 lines, 0 script bytes) |
| T35-3 | high (reasoned) | `walk` stops after 200 outpoints and moves its cursor to the present all the same: a burst of copy moves after a lie lands hides its transaction from every later round | Keep the cursor where the walk stopped; alarm (about 10 lines) |
| T35-4 | medium | One `--feed-log` without `MARKET=` judges every market: a right close of a two-market position disputed (a bond of 16 KAS), the position then stopped and every later lie undisputed; a labelled log of one market leaves the other's legs unjudged | Refuse an unlabelled log where a watched position has legs of two markets, and alarm a market with no log at the first round (5 lines) |
| T35-5 | low to medium | A node answer without `virtualDaaScore` reads as DAA 0: a statement (or the loop's dispute) is priced for years, the low bucket (115 for 5.4 s left), and lands late | `check_network` errs without the present (1 line) |
| T35-6 | low | `--force` is the one switch of both refusals of `fees.rs` (a time past, a fee above `--fee-max`): a forced statement pays any rate a node says, up to the funder's four largest coins; no estimate pays the floor for a statement, said, not refused | A cap raised only by `--fee-max`; a statement with no estimate refused unless `--fee-rate` |
| T35-7 | medium (reasoned) | A signed statement that did not land stays good until an input of it is spent; whoever holds it (its node, a peer, a dry-run file) picks its landing: in the window the stater loses a tenth, beyond it the whole stake, half to the ender (2 KAS against 0.4 at 4 KAS) | The tool spends the statement's funding coin back to itself when it has not landed by `t0 + max delay` |
| T35-8 | low | A late void of the least bond on a position holding below 0.258 KAS (a note's least is 0.2) is no block's: three small outputs and an object's output pass 500,000 grams; the builder refuses it. Ended by hand, with 0.01 KAS given to the position, it is taken | Closed by T35-10's split, or the builder gives the position what makes the void a block's |
| T35-9 | low | Duty 5 applies, once its period passed, a counterparty's statement the round judged WRONG and did not dispute (bond above `--bond-max`, a stopped position, no reading): the user's last 10 s of disputing it by hand are closed by its own loop | Apply no statement the round alarmed as wrong (1 condition) |
| T35-10 | medium | The tenth: a deliberate late statement against one's own liquidation costs a tenth of a stake of about 1 % of the notional and is worth up to 0.13 % (10 s) to 0.16 % (20 s): EV-positive at 5x and 20x (1.3 to 1.6 times its price), at 100x 6.5 to 8; the whole stake deterred it at 5x and 20x | The ender a fixed 0.1 KAS, the other side a quarter of the stake credited to its margin, the stater the rest (below) |

**T35-1. A priced void costs more than it ends.** `bilateral_cmds.rs` 1068 and `bwatch.rs` 615 sign a void by
`fees::sign_bound` with `Bound::Before(st.last_dispute())`; `fees.rs` 208-209 set `FeeMode::Priority`, the larger of the compute
and the storage mass. The void writes the stater's nine tenths and two twentieths topped up to `VOID_OUTPUT_MIN` (0.07 KAS):
10^12 / value each. Measured (`t35_1_defect_a_priced_void_costs_more_than_it_ends`), the mass a block counts, now and as
`5b26ad3` wrote the split: bond 0.2 KAS 347,038 / 205,769 grams; 1 KAS 302,594 / 45,769; 2 KAS 211,324 / 25,769; 4 KAS 108,546 /
15,769; 10 KAS 46,880 / 9,769. A third key's net at 100 sompi a gram: -0.399, -0.275, -0.113, +0.089, +0.451 KAS (at 400: -1.440,
-1.182, -0.747, -0.236, +0.310); as `5b26ad3`: -0.108, +0.452, +0.972, +1.982, +4.988. The loop (`auditT35_cli.rs`,
`t35_1_defect_the_loop_pays_more_to_void_than_the_void_pays`): live run 35's node, a least-bond late statement seen at t0 + 110:
the bucket within 29.5 s, 250 sompi a gram, 0.868 KAS paid, under the cap and sent; B nets -0.850 KAS for the 0.02 it is given;
at t0 + 800 the fastest, 701, 2.43 KAS, refused by the cap, an alarm, and the statement holds the position. `Before` is
mis-stated: no dispute takes a late statement (`KpfStmtDisputePoint.sil` 133-135 require it in time), so a void races only
another void; `fees.rs` 89-92 and the paper's "a void, before a dispute may take the late statement" say otherwise. Sequence
for the harm: A near its liquidation states a withdrawal of a time past at the least bond, landing late at once; B's liquidation
fails on the spent output; B's loop pays 0.87 KAS to end it (or, busy past the cap, does not); A has lost 0.029 KAS. Fix: a void
signed at the relay floor of its compute mass (`None` for its bound at `bilateral_cmds.rs` 1068, `bwatch.rs` 615 and
`reserve_cmds.rs` 4071, whose reserve-backed void has the same `Before`; 3 lines), and T35-10's split (no small outputs). 0
script bytes for the first.

**T35-2. A bundled lie is not read.** `bwatch.rs` 935-941 (`script_run`) names the first input whose last push is a
library script's code; 923-932 (`args_of`) reads the first input running that script; `made_of` 959-976 rebuilds the watched
position's statement from them and 1034-1038 return "not rebuilt" where no output fits; `read_chain` 1130 alarms "Unread: no
blind dispute". Sequence (`t35_2_defect_a_bundled_lie_is_not_read`): A long 10 at 10 against B, 20 KAS a side (position P);
A's position Q with C under another registry's id. One transaction: Q's object, P's object, Q's `KpfBiState` copy, P's copy,
A's coin; A withdraws 0.5 KAS of Q (right) and closes P at 13 KAS a unit (a lie: A paid the whole pot, 40 KAS, where 10 pays it
20). The engine takes it. The reader names `KpfBiState` and reads Q's arguments (Q's said, Q's time); rebuilt on P they fit no
output. Any other operation of another id placed first does the same (a deposit, an apply, a second copy of anything). Harm: the
watch's one purpose, against a lie of the whole pot, at the price of a second statement's fees. Fix: find the input spending
`l.f.op`, take the copy whose first push (`who`) names it, and read that copy's arguments (about 15 lines in `made_of`).

**T35-3. A walk cut short loses what it did not reach.** `walk` (`bwatch.rs` 1180-1183): `if !done.insert(op) || done.len() >
200 { continue; }`, then `write_cursor(&stand)` (1214) whatever was skipped. Every operation of the library moves one of the
fifteen walked scripts' copies. Sequence: A's lie on P lands; before B's loop's next round (`--loop`, 2 s), A lands about 200
operations of its own on its own objects (deposits, notes placed and cancelled, chained on the copies: about 1.4 KAS of copies'
and network fees); the round walks 200, writes its cursor at the present; P's file says spent, its spender "was not found
(neither waiting at the node nor in the span read)", every round after; nobody disputes it. Not run (no node); read from the
code; how many chained operations a round's seconds hold on testnet-10 is for a node to show. Fix: write the cursor only when the walk ended within its
cap (else keep `from` and `stood`, alarm, and go on next round); walk the outpoints whose spender is sought first.

**T35-4. One log judges every market.** `lines` (`bwatch.rs` 382) takes the leg's market's log, else one without `MARKET=`.
Sequence (`t35_4_defect_one_log_judges_every_market`, offline): A long 1 at 10 against B in market 1 and in market 2, 40 KAS a
side, merged; B closes at 31,000 at 10 and 20 (each market's own); the loop with one log of market 1's readings: "WRONG: ... its
price 20 KAS is beyond the tolerance and the margin (66 basis points) from the feed's 10 KAS ... (point 4)", "dispute: the point
4, a bond of 16 KAS". With both logs labelled: nothing. With market 1's alone: "no reading", an alarm, and a lie on market 2
would stand. Fix as in the table.

**T35-5. A node without its present.** `node.rs` 226: `.unwrap_or(0)`. `priced` (`fees.rs` 139-142) then counts `d - 0`
DAA. Sequence (`t35_5_...`): no `virtualDaaScore` (or `"638989446x"`): live run 35's close priced at 115 sompi a gram (the
900 s bucket), where the present gives 701; the refusal of a time past never comes. The loop's `present` (`bwatch.rs` 326) is
the same 0: its disputes are priced for years and dismissed. Fix: an error without the present.

**T35-6. One switch for two refusals.** `fees.rs` 147, 168 and 194 all read `--force`. Sequence (`t35_6_...`): a feerate of
10^9 is refused at 35 KAS and paid with `--force`; no estimate: a statement with 5 s left pays 100 sompi a gram. The DAA
rate (`fees.rs` 36: 10 where the chain makes about 9.95) counts 0.5 % less time than there is: the safe side.

**T35-7. A statement that did not land.** `ocmds.rs` 445-468 submit and return; nothing watches the stater's own
statement or spends its inputs when it misses `t0 + max delay`; a dry run writes the signed transaction (`dry-run/...-tx.json`).
A node that drops it, or any holder, lands it later when it likes (the position unspent); the void's window makes the choice
worth 2 KAS against 0.4 to whoever ends it at 4 KAS. Before `7186434` any late landing paid half; the window adds the cliff.
Fix as in the table (one transaction; the tool already chains on its own change).

**T35-8. A void no block takes.** `t35_1_...`: a position holding 0.25 KAS, a late statement of 0.2: "output 0 (object,
0.25 KAS) is too small to be mined: at least 0.258"; the half-and-half split of `5b26ad3` is a block's; a void giving the position
0.01 KAS of the sender's is taken (the script bounds the position from below only). Random cases: 1 in 3,000.

**T35-9. The loop applies what it alarmed.** `bwatch.rs` 617-623 apply every in-time statement once `now >= landed + period`,
including one duty 1 found WRONG and left (525-531, 512-518, 521-523). Low: anyone may apply it then; but it is the user's loop
that closes the user's window.

**T35-10. The tenth.** At the moment a side becomes liquidatable its margin is about the maintenance (5 % of notional N), so its
own statement's bond is 2 × 5 % × 10 % = 1 % of N and a tenth 0.1 % (plus 0.009 KAS of its statement's fees); the 0.5 %
liquidation fee is avoided where the price comes back, at most 25.8 % in 10 s and 31.9 % in 20 s (the builder's 3.56 days; 20 s
moves: median 2.8 bp, 99.9th 33, most 58, far inside a 5 % margin, so the capped loss adds nothing). With 20 KAS of margin:

| leverage | N | bond then | now: a tenth | before: the stake | worth of 10 s / 20 s |
|---|---|---|---|---|---|
| 5x | 100 KAS | 1 KAS | 0.1 KAS | 1 KAS | 0.129 / 0.160 KAS |
| 20x | 400 KAS | 4 KAS | 0.4 KAS | 4 KAS | 0.516 / 0.638 KAS |
| 100x (below the maintenance: liquidatable at its first grid time) | 2,000 KAS | 4 KAS (lesser 20) | 0.4 KAS | 4 KAS | 2.58 / 3.19 KAS |

Worth over price: 1.3 to 1.6 at 5x and 20x, 6.5 to 8 at 100x; before, 0.13 to 0.16 and 0.65 to 0.8. The other side, paid the
tenth when it ends the statement, expects to lose the same 0.13 to 0.16 % in fees not taken: under-paid. With T35-1 the delay is
not 10 s but as long as nobody's tool ends it. A tenth is defensible as the refund of a queue's delay, which part B now prices
away; it is not the price of a deliberate one. I would set: the ender a fixed 0.1 KAS (the whole stake below it), so that a
stranger ends every late statement at the relay floor; the other side a quarter of the stake, credited to its margin in the
position the void restores (the void rewrites one margin of `shown` and hashes it: about 50 script bytes, one output fewer);
the stater the rest in one output, or to the other side's margin below 0.1 KAS. At 4 KAS: 2.9 back, 1.0 to B, 0.1 to the ender;
a deliberate delay at 5x and 20x costs 0.25 % of N, 1.6 times its worth at 20 s, and covers bond rates down to 6.4 %; a market's
check warns where `2 × maintenance × bond rate × 1/4` falls below `0.32 × liquidation fee`. No output below 0.1 KAS, so T35-1's
weight and T35-8 go with it.

**What holding a bilateral position busy costs** (side A against B; testnet terms; A's cost a round when B ends it: what A's
statement and the void leave A, relay floor, `t35_holding_costs`; B's net a round when its tool ends it on live run 35's node,
250 sompi a gram; "an hour" is B ending each in 10 s, 360 rounds):

| | most an hour, one side | A a round, 0.2 / 4 KAS: before → now | B a round, 0.2 / 4 KAS: before → now | an hour, 0.2 / 4 KAS: before → now |
|---|---|---|---|---|
| late, within the window | 15 | 0.209 → 0.029 / 4.009 → 0.409 | -0.416 → -0.850 / +1.959 → +0.127 | 15 rounds only (2.5 min of 60) |
| of a time ahead, or beyond the window | no limit (two transactions a round) | 0.209 / 4.009 (as before) | -0.416 / +1.959 (as before) | 75.2 → 72.5 / 1,443 → 1,389 (15 late, 345 ahead) |
| one late round nobody's tool ends (T35-1) | | 0.209 → 0.029 / 4.009 → 0.409, once | | as long as B does not pay: the whole hour for 0.029 |

At the relay floor (offline builds) B's net a round now: +0.012 / +0.392 late, +0.093 / +1.993 ahead (`t35_holding_costs`).
The change halves nothing of the watched hour; it makes the unwatched or priced-out hour nearly free.

**The tests** (`crates/kpf-protocol/tests/auditT35_void.rs` and `crates/kpf-cli/tests/auditT35_cli.rs`, each registered under
`bilateral` in its crate's `Cargo.toml`):

| Test | Item | Ran |
|---|---|---|
| `t35_money_random` | part 1 | 3,000 statements: 2,655 taken, 344 in time refused, 1 no block's; 36,344 forgeries |
| `t35_real_statements_both_sides` | part 1 | six `KpfBiState` shapes, late, ended by a third key |
| `t35_two_voids_one_transaction` | part 1 | two voids of two ids; tails swapped, one output for two, one id: refused; a void beside a statement |
| `t35_window_rounds` | part 1 | landings 100,000, 100,201, 102,901; T + 2,700 refused; 15 an hour; merge and hand-over |
| `t35_never_ahead` | part 1 | lock time, sequences, SIGHASH_ALL; three lock times changed refused; no finality at the engine |
| `t35_apply_or_void_never_both` | part 1 | 60 landings, five max delays with the mark |
| `t35_1_defect_a_priced_void_costs_more_than_it_ends` | T35-1, T35-8 | five bonds, now and as `5b26ad3`, relay, 100, 400; 0.25 KAS position |
| `t35_2_defect_a_bundled_lie_is_not_read` | T35-2 | the bundle taken; the reader's two selections read Q's arguments |
| `t35_merge_fresh_with_an_older_coin` | T34-5 | coins of 6,000, 6,499, 6,500 |
| `t35_holding_costs` | the table | 0.2 and 4 KAS, late and ahead, B or A ending |
| `t35_5_defect_a_node_without_its_present_prices_a_statement_for_years` | T35-5 | no present, a bad string, the present |
| `t35_6_the_floor_the_cap_and_force` | T35-6 | no estimate, 10^9, `--force` twice |
| `t35_1_defect_the_loop_pays_more_to_void_than_the_void_pays` | T35-1 | 0.868 KAS sent at 250, 2.43 refused at 701 |
| `t35_4_defect_one_log_judges_every_market` | T35-4 | one log: a right close disputed; two logs: none; one labelled: an alarm |

**Not done.** Anything on a node: T35-3 and T35-7 are read from the code, and the claim that a block ranks a void by its
storage mass is part B's reading of rusty-kaspa, taken as it is; the loop's measures (`D`, `C`), its round when the node is
slow, `--coins` splitting, `--reoffer` and the cancel chained before a placement on a node (read only); the reserve-backed
form's statements under part B (`reserve_cmds.rs`, read only for their bounds: its void at 4071 has the same `Before`);
`registry sync` (not built); the research note on state-bound signatures.

## T35's findings corrected (3 December 2026)

Every finding of review T35 is corrected in this build, the rule of T35-10 as the founder decided it after the review
(the section "A statement that lands late on a bilateral position gives most of its bond back" above is rewritten to
it). Read by no reviewer and run on no node.

| | What was done | Where | The test |
|---|---|---|---|
| T35-10 | The late bilateral split: 0.1 KAS to whoever ends it, a quarter of the rest to the other side's margin in the position written again, the stater the rest; nothing burned, no output of the other side's | `contracts/KpfStmtVoid.sil` (1,000 to 1,145 bytes), `thin.rs` (`void_split`, `void_split_shown`, `void_shown_after`, `void_position`, `void_credit`), `bilateral.rs` (`Bilateral::voided`), `thin_build.rs` (`stated_void_shown`, `void_outputs`), `bwatch.rs` (`made_of` rebuilds the credited position), `bilateral_cmds.rs` (`statement void` writes it) | `stmt_void_refund.rs` v1 to v4, `bilateral_step2.rs` (`two2_void_*`, `two2_void_the_quarter_in_the_margin`), `auditT35_void.rs` turned |
| T35-1 | A void, and a dismiss, signed at the relay floor of the compute mass (or `--fee-rate`), the node's estimate not asked: no dispute takes a late statement, and a late dispute is never lapsed, so neither races anything a late landing loses; the ender's 0.1 KAS folded into its change where it funds the void (no output of 100,000 grams) | `fees.rs` (`sign_floor`; the bounds' words), `bilateral_cmds.rs` (`void_cmd`, `lapse_cmd`), `bwatch.rs` (duty 5's void and dismiss), `reserve_cmds.rs` (`void_cmd`, `dismiss_cmd`), `thin_build.rs` (the fold, `VOID_FOLD_ROOM`) | `auditT35_cli.rs` `t35_1_the_loop_voids_at_the_relay_floor` (0.005377 KAS paid, B nets +0.092623); `auditT35_void.rs` `t35_1_a_late_void_weighs_little_and_pays_its_ender` |
| T35-2 | The reader takes the copy whose `who` names the input that spent the watched object, and that copy's arguments; a transaction of several operations is read for each watched object it spends | `thin_read::spender_args`, `bwatch.rs` (`spender_of`, `made_of`, the lines read) | `auditT35_void.rs` `t35_2_a_bundled_lie_is_read`; `bwatch.rs` `t35_2_a_bundled_lie_is_read_and_disputed` (the lie on P read, judged WRONG at point 2, its dispute taken by the engine) |
| T35-3 | A walk cut at its bound of 200 outpoints keeps its cursor at the last reading with what is left (`left`) and where it began (`top`); an alarm says so; the next round reads on from there; a spent object whose spender is unread alarms every round and its file is not moved | `bwatch.rs` (`walk`, `walk_on`, `WALK_MAX`) | `bwatch.rs` `t35_3_a_walk_cut_at_its_bound_goes_on_next_round` (a lie, then 250 operations: 200 read and not the lie; the next round 51 and the lie; then nothing) |
| T35-4 | A `--feed-log` with no `MARKET=` serves the folder's one market alone: the loop is refused at its start where the folder holds positions of several markets, and each round where a second appears it serves none (an alarm); a market with no log of its own alarms each round and its legs are "not judged", never by another market's log; `position withdraw`, `close`, `liquidate`, `statement dispute` and the one pass of `executor run` refuse one `--feed-log` on a position of several markets | `bwatch.rs` (`log_of`, `folder_markets`, `one_market`), `bilateral_cmds.rs` (`one_market_log`) | `auditT35_cli.rs` `t35_4_one_log_judges_one_market` |
| T35-7 | A statement sent with `--submit` and a node is waited for, asked every second, until its time and max delay; where its output is not standing by then the tool kills it: a coin of its own funding spent back to the funder, alone (`thin_build::kill`), so that nobody can land it later. The bilateral statement commands do it (`position withdraw`, `close`, `liquidate`), and so the loop for its own liquidations, and the surplus withdrawal of a net; `--no-wait` returns at once and says how to kill it later. A command of its own: `statement kill --statement FILE [--tx FILE] [--daa DAA] [--force]`, of either form, refused before the statement's last time unless `--force` | `ocmds.rs` (`landed_or_killed`, `kill_cmd`, `kill_coin`), `bilateral_cmds.rs` (`state_cmd`, `take_surplus`), `lib.rs` (the help and the dispatch), `args.rs` (`--force` a switch of both builds, `--no-wait`) | `auditT35_cli.rs` `t35_9_and_t35_7_no_apply_of_a_lie_judged_and_the_kill` (refused before DAA 31,100; after it the kill spends the statement's own coin alone, back to its funder; another funder refused); `help_cli.rs` |
| T35-5 | A node answer with no `virtualDaaScore`, or one that does not parse, is an error, never DAA 0: `Node::check_network` and `Node::dag` (`present_of`); a node's UTXO entry with no `blockDaaScore` is refused | `node.rs`, `files.rs` (`parse_utxos`) | `auditT35_cli.rs` `t35_5_a_node_without_its_present_is_an_error` |
| T35-6 | `--force` lifts neither `--fee-max` (only a larger `--fee-max` does) nor the refusal of a statement whose time is past ("a statement past its max delay is not sent, --force or not"; a dispute past its time is still sent with `--force`); a node with no usable estimate refuses what loses where it lands late: "REFUSED: the node gave no fee estimate (...), and this transaction loses where it lands late (...): the relay floor may leave it waiting past its time. Nothing is sent; --fee-rate N (sompi a gram) pays a rate you choose"; a race is still paid the floor, said | `fees.rs` (`priced_as`, `held_to_cap`, `sign_bound`: a transaction with a lock time is a statement) | `auditT35_cli.rs` `t35_6_the_floor_the_cap_and_force`; `fees.rs`'s own tests |
| T35-9 | The loop applies no counterparty statement it judged WRONG, disputed or not: it alarms each round with what it judged and what was done (stopped position, bond above `--bond-max`, the last time to dispute past, the dispute not sent and why) | `bwatch.rs` (duties 1 and 5) | `auditT35_cli.rs` `t35_9_and_t35_7_...` (WRONG, its bond of 16 KAS above `--bond-max 1`, and at DAA 31,700 "not applied") |
| T35-8 | The builder's refusal of a void no block takes says what the sender can do: give the position, in the same transaction, what makes it a block's (the script bounds the position's output from below only). With the quarter the case is gone for every bond a script writes: a position of 0.2 KAS (its least) and one of 0.25 with a late statement of the least bond are each a block's (314,902 and 282,579 grams of storage) | `thin_build.rs` (`stated_void_built`) | `auditT35_void.rs` `t35_1_...` and `t35_money_random` (0 voids no block takes in 3,000) |

**The other bounds, read for T35-1's mistake.** `Bound::Land` of a statement (`state_cmd`, `take_surplus`, the
reserve-backed form's statements: `reserve_cmds.rs` withdrawals, calls, marks): right, a statement after its time and
max delay is void. `Bound::Land` of a dispute (`dispute_cmd`, the loop's disputes, the reserve-backed `dispute_cmd`):
right, a dispute after the last time to dispute is dismissed and its bond lost. `Bound::Before(dispute's landing +
period)` of an answer (`answer_cmd`, the loop's answers and its shield's answer, the reserve-backed `answer_cmd`):
right, a lapse may take the dispute from then. `Bound::Race` of a lapse (`lapse_cmd`, the loop's lapse, the
reserve-backed `lapse_cmd`): right, the stater's answer, which no script holds to a time, may come first. The
dismiss had T35-1's mistake (`Before(landing + period)`, as though a lapse could take a late dispute: `KpfStmtDisputePoint.
lapse` refuses one), and is now signed at the floor with the void.

**What T35's rule costs and pays, measured** (the rule's own section above has the tables): at the relay floor a
stranger nets +0.092623 KAS of ending any late bilateral statement; the void weighs 139,127 grams of the mass a block
counts at the least bond (the stater's 0.075 KAS output) and 9,122 at 4 KAS; a deliberate late round costs its stater
0.041345, 0.533846 and 0.991346 KAS at bonds of 0.2, 2.17 and 4 KAS where it ends it itself.

**Left, and why.**

- A kill cannot take a statement out of a node that holds it waiting: the node refuses the kill as a double spend
  until it drops the statement. A replacement by fee (rusty-kaspa's `submitTransactionReplacement`) would; it is not
  used, and whether a testnet node offers it is for a node to show. The race that remains: a statement a block takes
  before the kill lands as it landed (late: void, as the rule says).
- The reserve-backed form's statement commands send and return, as before: `statement kill` serves them by hand. The
  bilateral commands wait, up to the statement's max delay (10 s at the testnet's terms), which a loop's round that
  liquidates spends waiting.
- The loop applies a counterparty's statement it could not judge (no log, no reading) once its period passed, as
  before; only one it judged WRONG is held back.
- A statement command on a position of several markets takes `--price` once a market and `--force`; `--feed-log
  MARKET=FILE` on the statement commands is not built.
- A walk reads on from its cursor only where a watched object's spender is missing; a span of more than 200 answers
  of 1,000 chain blocks is not read in one round.
- At 100x (a side already below its maintenance) the quarter does not deter a deliberate delay (the rule's section);
  the market's check that warns where `2 × maintenance × bond rate × 1/4` is below `0.32 × liquidation fee` is not
  built.
- The reader rebuilds what it did (statements, deposits, merges, nets, disputes, answers, applies, voids); a hand-over,
  a taking, a close by both and a match are still not rebuilt (part B's list).

**What only a node can show, added to part B's list.**

15. A late bilateral void at the relay floor on a busy node (live run 35's 115 to 700 sompi a gram): its compute mass
    5,377 and the mass a block counts 9,122 at 4 KAS, 139,127 at 0.2: how long it waits for a block (T35-1).
16. A bilateral statement sent with `--submit` and a node that does not land by its max delay: the tool's kill, and
    the node's answer to it while the statement waits there; `statement kill` once the node dropped it (T35-7).
17. 250 operations of the library landed between two rounds of the loop: the round alarms its cut walk and the next
    reads the lie (T35-3), on a node's real `getVirtualChainFromBlock` answers.
18. A node's `getUtxosByAddresses` entries all carry `blockDaaScore` (now required, T35-5).

## Read by reading (review T36; 3 December 2026; one reviewer; `git diff aae565d 4bb1ccd`; nothing compiled or run)

The corrections of T36-1 to T36-7 are in the next section; T36-8 is an observation for step 4's paper.

One reviewer, 3 December 2026. Read-only: everything below was read at `4bb1ccd` (`git show`), nothing was compiled,
run, or sent to a node. One proposed test is in the scratchpad (`t36_walk_backlog.rs`, a function to paste into
`crates/kpf-cli/src/bwatch.rs`'s `mod tests`; bilateral feature); it was not compiled or run.

### Findings

| | Severity | What | New in 4bb1ccd? |
|---|---|---|---|
| T36-1 | high (reasoned; test proposed) | T35-3 closed only for its test case: an older backlog sorted before the lie takes every round's 200 outpoints, and a cursor older than the chain span read is lost outright | the ordering is new; the stale cursor and the span are older |
| T36-2 | medium (reasoned) | A void signed at the relay floor can wait out a busy node while the late statement holds the position; nothing escalates it, and the deterrence table assumes 10 to 20 s | new (T35-1's fix) |
| T36-3 | medium-low (reasoned) | The loop's liquidations now block the round for up to each position's max delay, even when the statement can no longer land | new (T35-7's fix) |
| T36-4 | low | The kill gets three cases wrong: `statement kill` sees only the 4 largest coins; the `--withdraw-surplus` statement is chained on an unconfirmed coin and reported as landed; the kill pays the relay floor, below what the statement paid | new (T35-7's fix) |
| T36-5 | low | When the node gives no fee estimate, T35-6's refusal also stops disputes: the loop's dispute is not sent, and the lie stands | new (T35-6's fix) |
| T36-6 | low | Duty 5 applies unjudged statements: when a second market appears mid-run, one unlabelled log judges nothing, and a WRONG verdict lasts one round only | new (T35-4 and T35-9) |
| T36-7 | low | T35-7's class covers disputes too: a dispute that missed its last time can still land; it is then dismissed, and the stater (the liar) gets a quarter of the bond, or half if it also dismisses | older, not addressed |
| T36-8 | low (observation) | A counterparty that relays the stater's transactions now gains 1.075 KAS at a 4 KAS bond by landing them late, instead of 0.4; a node that holds the statement refuses the kill | new incentive size |

No finding in the script `KpfStmtVoid.sil` itself (section A below says what was checked).

---

### A. The script, `contracts/KpfStmtVoid.sil` at 4bb1ccd

Read line by line against `KpfBiState.sil`, `KpfStmtState.sil`, `KpfStmtDisputePoint.sil`, `KpfBiMerge/Net/Deposit.sil`,
`KpfOfferTakeBilateral.sil`, and `thin.rs` (`void_rule`, `void_split`, `void_split_shown`, `void_shown_after`,
`void_credit`, `other_margin_at`, `num8`). Confirmed by reading:

1. **Offsets.** `shown` is `p33(fixed)` (33 bytes) followed by the moving part as `KpfBiState` binds it (183 bytes). The
   moving part has A's key at 1, B's key at 34, A's margin at 67 and B's at 76 (`KpfBiState.sil:50-51`, `183`). In
   `shown` that is A's key at 34, B's at 67, A's margin at 100, B's at 109 (`KpfStmtVoid.sil:52-55`). Kinds 2 to 4 are
   written only by `KpfBiState` (216 bytes) and `KpfStmtState`. `KpfStmtState` takes moving parts of 138 or 171 bytes
   only (`KpfStmtState.sil:144`), so its `shown` is 171 or 204 bytes. `KpfBackedOpenLeg` and `KpfBackedOpenLegOption`
   write kind 10 only. The answer and dismiss scripts rewrite a statement with its kind and position unchanged and the
   mark added to max delay, and such a statement can never be late. So 216 bytes with kinds 2 to 4 means
   `KpfBiState`'s preimage. Encoding: both sides write with `as byte[8]` and read with `int(byte[8])`, and the model's
   `num8` and `sm8` are sign-magnitude little-endian. Margins are at least 0 (`KpfBiState.sil:254-255`).
2. **The rest of the position.** The credit changes 8 bytes. The value grows by the same credit
   (`becomes(..., v - bond + credit)`, line 188). So every "value ≥ A's margin + B's margin" check still holds
   (`KpfBiMerge.sil:190-191`, `KpfBiNet.sil:228`, `KpfOfferTakeBilateral.sil:151`). `MARGIN_MAX` is respected
   (lines 177-180, as in `KpfBiDeposit.sil:93` and `KpfBiMerge.sil:199-200`). An offer note hashes the position with
   both margins zeroed (`KpfOfferTakeBilateral.sil:129`), so a note survives. The bond is still twice the lesser margin,
   and the lesser margin is still at most each side's own. I found no later script that refuses a credited position:
   no lock, no stuck coins.
3. **Value and places.** `toStater = bond - toEnder - credit`, and `credit ≤ (bond - toEnder)/4`, so `toStater ≥ 0`.
   For kinds 2 to 4, `lost == bond`. The object, the stater and the ender share `v` exactly, and the copy's fee comes
   from the funder. One void uses slots m, m-1 (late case) or m, m-1, m-2 (other cases), with `m = n-1-4j`. Two
   objects' slots are 4 apart, so the late case's `m-1` never meets another void's slots. The stater's and the ender's
   slots are P2PK, so neither can be a covenant output or a copy's output. Folding the ender's pay into the funder's
   change pays the ender only. It cannot make one output meet two requirements, and it cannot take from the stater or
   the position, because each is a separate output with its own lower bound.
4. **Who gains.** The credit comes from the stater's bond, which the stater brought from outside. No margin moves
   between sides inside the position, and the stater's cooldown is kept: the void restores `bound`, which has the
   stater's time written. Holding the position cheaply was already possible with an honest in-time statement (it holds
   the position through its dispute period, and its bond comes back), so a cheap late round is not new leverage. The
   paper's table checks out: at 5x, (1 - 0.1)/4 = 0.225 KAS against 0.129 and 0.160 KAS, ratios 1.74 and 1.41; at 20x,
   0.975 against 0.516 and 0.638, ratios 1.89 and 1.53; and r ≥ 6.4 % from 0.025 r ≥ 0.16 %. The 100x hole is
   admitted. Caveat: the table assumes the void lands within 10 to 20 s (see T36-2).
5. **Bonds.** No `KpfBiState` bond is below `NOTE_MIN` (0.2 KAS), so `ENDER_PAY` (0.1) never takes the whole stake in
   practice.
6. **The window against the cooldown.** `KpfBiState` writes the stater's time as `t0 + W + 1` with the same max delay
   and dispute period (`KpfBiState.sil:233`), and the void's window is `≤ W` (line 166). A side's next statement has
   `t0' ≥ t0 + W + 1`, so it is late in a new window: at most two late statements in quick succession, then one per
   `W + 100`. This matches the paper.

The model `void_rule` (`thin.rs:1201-1216`) agrees with the script's condition (lines 133, 165-166).

### B. The tool, finding by finding

- **T35-1: closed in every path.** The bilateral `void_cmd` and `lapse_cmd`'s dismiss use `sign_floor`
  (`bilateral_cmds.rs:1103, 1130`). The loop's void and dismiss are sent with `None` (`bwatch.rs:676, 875`). The
  reserve form's void and dismiss set no bound (`reserve_cmds.rs:4049-4080`). The opposite risk is T36-2.
- **T35-2: closed by reading.** `spender_args` takes the first copy whose `who` names the spending input at any place.
  I looked for a decoy, meaning a script of the library that can name the watched object at a place without being the
  operation on it. Every place that names another input requires that input's covenant id or script: the fee pool and
  the copy in `KpfFeeSweep.sil:84-104`, `CITE_SPK` in `KpfBiAnswerPrice.sil:213-220`, the operation's id in
  `KpfBackedMerge.sil:187`, `KpfBidMatch.sil:138` and `KpfResWriteExpiry.sil:208-214`. Two copies that both name the
  object at place 0 must agree on its one covenant output, so they are identical. I found no decoy. A sturdier form
  would try every copy that names the input until one rebuilds an output.
- **T35-3: not closed.** See T36-1.
- **T35-4: closed for what it names.** The residual is T36-6.
- **T35-5: closed** (`node.rs:present_of`, `files.rs:230`). The simple shape of a funding file stays lenient (line 245),
  which is fine.
- **T35-6: closed.** Only statements (`d.lock(t0)`) and order ends (`thin_build.rs:1078`, never signed through
  `sign_bound`) carry a lock time. Disputes, answers, lapses, voids and dismisses carry none, so
  `lock_time > 0 ⇔ statement` holds today. The heuristic is fragile: the first builder that adds a lock time to a
  non-statement will be refused under `--force`. The side effect on disputes is T36-5.
- **T35-7: partly closed.** It works where the node dropped the statement, or for a dry-run file. Still open: a node
  holding the statement in its mempool (admitted), the cases of T36-4, and disputes (T36-7).
- **T35-8: closed.** No void of a script's bond needs `VOID_OUTPUT_MIN`. A late void's outputs are the position (at
  least 0.225 KAS), the stater's rest (at least 0.075), and the ender's 0.1 or its change. Note that the late branch
  of `void_outputs` does not top up the stater's rest to `VIABLE_OUTPUT_MIN`, contrary to the paper's sentence. This
  cannot happen with `KpfBiState` bonds.
- **T35-9: closed for verdicts made in the same round.** The residual is T36-6.
- **Departures.** `VOID_OUTPUT_MIN` protected the old twentieths (0.01 KAS at the least bond) from making a void that
  no block takes, and nothing needs it now. `--force` as a switch of the default build changes nothing unsafe: in the
  default build, only `fees.rs` reads it. Statement commands waiting up to the max delay is T36-3.

---

### T36-1 (high, reasoned): a lie can still be held unread past its last time to dispute

**Where (bwatch.rs at 4bb1ccd):**
- `read_chain` 1141, 1157: the walk runs only when a watched object is spent and its spender is missing, so the cursor
  moves only then.
- `walk_on` 1249-1259: the place map is at most 200 answers from the cursor (`step.added >= 1_000`).
- 1265, 1270: `queue.extend(left_before)`, then `queue.pop()`, which is depth-first and takes `left` first.
- 1280: an outpoint missing from the place map is counted as done and skipped.
- 1310: `left` is sorted by txid string.
- 1313, 1315: where the cursor is written.

**What happens.** A walk cut at its bound now keeps `left`, but the order of work is set by the data:
- `left` is sorted by txid and popped largest first.
- Each pop is followed depth-first down its copy chain until a stop or the bound.
- New heads are reached only after every left entry.

So an older backlog whose ids sort above the lie's takes the whole bound of every round, and the lie's head waits. The
liar picks ids freely: varying its change and re-signing, about 16 tries to fix the first hex digit.

Sequence:
1. The liar makes the victim's loop walk once, for example with an innocent deposit on a watched position.
2. In the same round, or before it, the liar lands about 200 × R decoy operations on other copies' chains, ids ground
   to begin with `f`.
3. The lie lands, its id ground to begin with `0`. Nothing more is needed after it.

Each round reads 200 decoys. The lie is read only when they are exhausted. The proposed test
`t36_a_backlog_sorted_first_holds_a_lie_unread` (1,000 decoys) expects the lie in the fifth round after it landed,
where reading newest first would find it in the first.

**Numbers.**
- The dispute window from the landing is about 600 to 700 DAA (60 to 70 s) at the testnet's terms. Rounds take
  `--loop 2` plus the walk, about 2 to 4 s, so R is about 15 to 35.
- That is 3,000 to 7,000 operations. At about 0.0025 to 0.007 KAS each (0.002 to the copy plus the network's fee;
  T35's 1.4 KAS per 200), the cost is about 8 to 50 KAS.
- It buys a lie on the whole pot (T35-2's example pot was 40 KAS).
- The decoys can land at leisure before the lie, so throughput does not limit the attack.

**Two variants need no attacker.**
- *Honest traffic.* While no watched object is spent, the cursor does not move, so a shared library's traffic piles up
  behind it. At 1 operation a second, an hour-old cursor leaves about 3,600 outpoints, or about 18 rounds in the worst
  order. That alone can pass a 60 s window.
- *A cursor older than the span read* (older code, unchanged here). If the node pages its answers at about 1,000 chain
  blocks, which is the code's own assumption, a cursor older than about 200,000 chain blocks (hours of quiet) leaves
  the lie's transaction outside the place map. The heads are then counted done and skipped (1280), `left` comes out
  empty, the cursor jumps to the present (1313), and the lie is never read.

The alarms fire every round: "stopped at its bound" and "spent and its spender was not found". But they name no
transaction, so a human cannot dispute from them.

**Smallest fix, in order:**
1. Walk every round, even with nothing missing, so the cursor stays fresh. Or at least move the cursor each round with
   a walk that does nothing else.
2. Order the work by acceptance, newest first (the place map's index `k`), not by txid and depth.
3. While a watched object is missing, read without the 200 bound: it costs only node reads.
4. Never move the cursor past a place map that did not reach the present.

### T36-2 (medium, reasoned): a void at the relay floor waits while the late statement holds the position

**Where:** `bwatch.rs:676`, `bilateral_cmds.rs:1103`, and `fees.rs:232` (`sign_floor`).

**What happens.**
- No dispute and no apply takes a late statement, so only a void frees the position. Until it lands, neither side can
  liquidate, close, withdraw or deposit.
- The void now always pays the floor on its compute mass: 0.005377 KAS. The mass a block counts is 139,127 grams at
  the least bond (the stater's 0.075 KAS output) and 9,122 at 4 KAS, which works out to 3.9 and 59 sompi a gram.
- In live run 35 the node's buckets were 115 to 701 sompi a gram, and the statement itself landed 802 DAA late while
  paying more than that.
- The loop re-sends the same floor void each round, which the node takes as a duplicate. Nothing raises its fee.

A side near its liquidation states a time past at the least bond, choosing a moment when the network is congested. The
liquidation is then held for as long as the floor void waits, for 0.041 KAS (own key) to 0.134 KAS. The paper's
deterrence (price over worth 1.4 to 1.9) assumes the void lands within 10 to 20 s; it does not hold for longer waits.

**Smallest fix:**
- When the loop's void ends a statement on its own position (it is a side, and the hold is against it), price it on
  the mass a block counts at the node's estimate, capped by `--fee-max`. That side receives the quarter and 0.1 KAS,
  so it can afford it. Keep the floor for a third key's void.
- Or re-send a void that has not landed after N rounds at a higher rate (`submitTransactionReplacement`).
- Design option: credit the stater's rest to the stater's own margin as well. The void then has no plain output, and
  the mass a block counts falls to about its compute mass at every bond.

### T36-3 (medium-low, reasoned): the loop's liquidations block the round

**Where:** `bwatch.rs:911` calls `state_cmd` with the loop's `--submit` and no `--no-wait`. `state_cmd` then calls
`landed_or_killed` (`bilateral_cmds.rs:922`), which loops once a second until `now > deadline`
(`ocmds.rs:505-515`).

**What happens.**
- Each liquidation whose statement does not land at once holds the whole loop for up to the position's max delay,
  which is a term of the position (100 DAA, 10 s, on the testnet; a position may agree to a longer one).
- It also waits the full max delay when the statement can no longer land. Example: the other side's deposit spent the
  position output first, or reached a block first. The wait checks only whether the statement's output stands.
- With k liquidations in one round (a crash, the moment lies are most likely), the loop is blind on every other
  position for k × max delay. Six at 10 s is the testnet's whole 60 s dispute period.

**Smallest fix:** have the loop pass `--no-wait` and check its own pending statements at the start of later rounds
(killing them there). In `landed_or_killed`, stop waiting once the position outpoint the statement spends is no longer
standing and the statement's output is not standing either.

### T36-4 (low): three ways the kill misjudges

**Where:** `ocmds.rs:295` (`funding`: `u.truncate(4)`), 474, 516-523, 560-562; `bilateral_cmds.rs:1771, 1790`.

**(a) `statement kill` sees only the funder's four largest coins.** It reads coins through `funding`, which keeps the
4 largest. A statement funded by a smaller coin (the funder has since received larger ones) gets "none of the
statement's coins is an unspent coin of the funder: it landed". That is false. The user does not kill, and a holder can
land the statement late. Beyond the window, that costs the whole stake, half of it to the holder as ender: 2 KAS of a
4 KAS bond.

**(b) `--withdraw-surplus` statements are chained on the net's unconfirmed change.** `landed_or_killed` gets `change`
as the coins (1790). If the net has not landed by the deadline, the change is not in the node's UTXO index. The tool
prints "its coin is spent: the statement landed ... nothing is killed". The statement lands after the net, late:
0.1 KAS plus the quarter lost, or the whole stake beyond the window.

**(c) The kill pays less than the statement.** The kill is signed at `rate(a)`, the floor, but the statement paid the
node's estimate for half its time. Under the congestion that made it late, a peer's copy of the statement outbids the
kill.

**Smallest fix:**
- Look up the statement's own inputs among all the funder's coins (no truncation).
- When the coin is unconfirmed (its parent not landed), say so and wait or kill on the parent's landing; never report
  it as landed.
- Sign the kill at no less than the statement's own rate, and use replacement where the node offers it.

### T36-5 (low): with no fee estimate, a dispute is refused, not sent at the floor

**Where:** `fees.rs:178`. `Bound::Land` covers disputes as well as statements (`bilateral_cmds.rs:978`,
`bwatch.rs:780, 854`, `reserve_cmds.rs:4013`).

**What happens.** When `getFeeEstimate` errors or parses to nothing, every dispute is refused unless `--fee-rate` is
given. The loop forwards `--fee-rate` only if the user gave it. For a statement, refusing is safe: nothing is lost and
the stater states again. For a dispute it is the worse choice. Unsent, the lie takes the pot. Sent at the floor and
late, the dispute loses at most its bond. The old code sent it at the floor.

**Smallest fix:** refuse unpriced only what carries a lock time (statements). Send disputes at the floor, or at a
fixed fallback rate, with a warning.

### T36-6 (low): duty 5 applies statements the loop did not judge

**Where:** `bwatch.rs:468-470` (`one_market`), `log_of`, 681 (`wrong`, rebuilt each round).

**(a) A second market mid-run.** With one `--feed-log` that names no market, a position of a second market can appear
in the folder mid-run: the participant's own command writes it there, or a merge makes one. From then on the log
serves no market. Every counterparty statement is "not judged", and duty 5 applies it after its period, including the
first market's, which were judged before. A lie on the first market that the old code disputed is now applied by the
user's own loop. There is an alarm each round.

**(b) A verdict lasts one round.** A WRONG verdict lives only in the round's `wrong` map. If a later round cannot judge
the statement (the feed log rotated, so no reading at `t0`), duty 5 applies it.

**Smallest fix:** in duty 5, hold (alarm, do not apply) a statement whose market has no log of its own, and keep the
WRONG verdicts in the loop's state file.

### T36-7 (low, older): T35-7's class covers disputes

**Where:** `KpfStmtDisputePoint.sil:249, 258-275`. The kill exists for statements only (`state_cmd`, `take_surplus`).

**What happens.** A signed dispute that did not land by the last time to dispute stays good until its inputs are spent.
Whoever holds it (the liar's node, or a peer) can land it late. It is then dismissed: the stater, here the liar, gets a
quarter of the disputer's bond, the dismisser another quarter, and half is burned. The liar dismissing it itself gets
half. The statement then stands again and is applied. At a 4 KAS bond that is 2 KAS more for the liar.

**Fix:** extend the kill to disputes, deadline `last_dispute()`. In the loop, do it at the start of the next round.

### T36-8 (low, observation): the paper's "the other side cannot cause it" assumes it does not relay

**What happens.** A counterparty that relays or mines the stater's transactions (an Executor that is also the other
side) gains `0.1 + (bond - 0.1)/4` by landing a held statement late: 1.075 KAS at 4 KAS. Under the tenth it gained
0.4 KAS. A node that holds the statement refuses the kill (T35-7, admitted).

**What to do:** say this limit in the paper (DESIGN-STEP3-OFFERED, the late-statement rule's section). Advise sending
statements to a node that is not the counterparty's, or to two nodes at once.

---

### Verified only by reading; not executed

- Everything above. No cargo, no node.
- The proposed test (`t36_walk_backlog.rs`) was traced by hand: round A reads 200, then rounds B to E read 200 decoys
  each, and round F reads the lie. It was not compiled.
- Not confirmed:
  - whether rusty-kaspa's `getVirtualChainFromBlock` pages its answers (T36-1's span variant);
  - how a node ranks a void that pays 3.9 sompi a gram of the mass a block counts (T36-2; the paper's item 15);
  - how long a mempool keeps a statement or dispute before dropping it (T36-4, T36-7).

## Listening on one connection (3 December 2026)

The founder's ask, for the testnet run: one connection to the node, listened on, and the Executor and the Indexer run
on it; slow is fine, the node's load as low as it goes; the node's clock is not relied on, only the DAA score. Built in
the tool alone: no script and no rule changed. Run on no node: every number below is of the tests' node of a script
(`node::set_test_wire`, a `Wire` that answers from a table and notifies what it is told to).

**The connection** (`crates/kpf-cli/src/node.rs`). A connection is a `Wire` (the websocket, or a test's fake) inside a
`WsTransport`. A frame with an id is the answer of a request; a frame with no id and a method is a notification. A
notification that comes while an answer is awaited is kept in a queue (a DAA score's replaces the one just before it;
4,096 at the most, past which the oldest go and whoever listens reads everything again) and handed out by
`WsTransport::next_note`. What the notifications told is also kept in `Heard`, which nobody empties: the newest DAA score
and when it came, and for each address the count of the last change of its outputs; whoever reads it keeps its own
place (`Heard::since`), so a command run inside a loop's round takes nothing from the loop. A scope is held with a
count: sent once however many hold it, ended when the last lets go. `Node::check_network` on a connection whose network
was checked and that holds the DAA score is the score last notified (within 3 s: a liveness timeout), and asks nothing.
`Node::wait_daa` and `node::wait_outputs` wait on notifications for a score or an address's outputs, holding the scope
while they wait; where the node notifies nothing they say so and ask every 5 s, never every second.

**The frames** (rusty-kaspa v2.1.0: `rpc/wrpc/server/src/router.rs`, `rpc/core/src/api/ops.rs`, `notify/src/scope.rs`,
`rpc/core/src/api/notifications.rs`; the JSON framing of workflow-rpc as `node.rs` already used it):

```
-> {"id":2,"method":"subscribe","params":{"VirtualDaaScoreChanged":{}}}
-> {"id":3,"method":"subscribe","params":{"UtxosChanged":{"addresses":["kaspatest:..."]}}}
<- {"id":2,"method":"subscribe","params":{"id":7}}
-> {"id":9,"method":"unsubscribe","params":{"UtxosChanged":{"addresses":["kaspatest:..."]}}}
<- {"method":"virtualDaaScoreChangedNotification","params":{"VirtualDaaScoreChanged":{"virtualDaaScore":1234}}}
<- {"method":"utxosChangedNotification","params":{"UtxosChanged":{"added":[ENTRY],"removed":[ENTRY]}}}
```

ENTRY is a `getUtxosByAddresses` entry (`address`, `outpoint`, `utxoEntry`). The params are read with the variant's name
around them or without (which one the JSON port writes is for a node to show). A `UtxosChanged` scope of no address is
every address of the chain: the tool refuses to send one. A DAA score's notification without its score, or with one
that does not parse, is an error said as an alarm, and the score heard stays what it was: never 0.
`VirtualChainChanged` is not subscribed: with the accepted ids it pushes every id of the chain, about 70 bytes a
transaction of every user, all the time; `getVirtualChainFromBlock` gives them only when something the loop watches
moved.

**What starts a round** (`crates/kpf-cli/src/listen.rs`, `listen::run`). Before each round the loop reads from its
folders, asking the node nothing, what wakes it (`Plan`), and holds it on the connection before it reads (a change in
between is not lost):

| The event | The round reads again |
|---|---|
| an output of a watched object changed (a position, statement, disputed statement or offer of the watched keys) | the chain (`read_chain`) |
| the funder's coins changed | the coins (else the round uses the coins the last round left, where it sent nothing) |
| the registry's outputs changed (`--sync-dir`: the library's 75 scripts, the anchors, the fee pool, the folder's objects) | the registry's folder (`registry sync`) |
| the DAA score reached a time the folder waits for: a statement's dispute period's end and its last time to dispute, a disputed point's period's end, an offer's expiry, a position's side cooldowns and its two max delays after landing, with `liquidate` the next time of the price grid (plus 30 DAA for the feed to write it), a statement whose price the feed has not read yet (20 DAA later), a statement or dispute the loop sent and did not wait for (its last time, plus one) | nothing more: the duties at the present |
| the slow round, every `--resync-daa` DAA (600 unless said) | everything |
| the first round, a connection made again, a notification of an output of no address, a full queue | everything |
| outputs the round made are watched from now on | once, what they are of (they may have landed before they were held) |

Between rounds nothing is sent: the loop waits for a notification a second at a time (the socket's timeout). The DAA
score is the node's, as notified; this machine's clock times the socket's waits, the backoff, the silence of a
connection and the log's stamps, and nothing else. A connection that notified no score for 30 s is made again (it may
have lost its subscriptions); one that drops is made again after 1 s, doubling to 30 s, subscribed again, and
everything is read again: what happened while it was away is not replayed (as KOB's watch,
`vendor/kob/crates/kob-cli/src/watch/session.rs`). A node that refuses the outputs' subscription is said once, and the
loop goes on with the times it waits for and the slow round; one that notifies no DAA score is asked the present every
30 s.

**The commands.** `executor run --dir DIR --keys K | --watch-for K ... --listen [--resync-daa 600]` (the watch's loop,
`bwatch.rs` `listen_loop`; its duties and their order unchanged), with `--sync-dir DIR2 --sync-registry REGISTRY-tx.json
--lib GENESIS-tx.json [--from-now]` the registry's folder kept by `registry sync` on the same connection
(the Indexer: `market candles --dir DIR2` draws it). `registry sync` refuses a bilateral registry (its anchors are not
the thin family's), so the Indexer's registry is a reserve-backed one and has flags of its own beside the loop's
`--registry` (the bilateral registry offers are placed through). `executor run --reserve ... --listen` (the
reserve-backed loop, `reserve_cmds.rs`): a round where the registry's outputs or the funder's coins change, and the slow
round; its duties that only time brings (an apply after a period, a lapse, an expiry) wait for the slow round, a
minute at the most. `node daa --listen [--every N]`: the score as notified, a line `score S` where it passes a multiple
of N, the first heard `now S`; `tools/feed/xag_kas.py --tick N` runs it with `--every N` and reads at each line.
`--loop`, `--every` and `--follow` keep polling as before; with no node, one round over the folder as before.

**The load, counted** (`node::load`, `node::load_line`): connections opened, requests by method, notifications by
kind, bytes each way (the frames' text). Said every twenty rounds and at the end, and written to `DIR/node-load.txt`
after each round (the one line on demand). `node daa --listen` says it every 6,000 DAA.

**What is still asked, and how often** (measured on the tests' node; one watched position, the funder's coins at the
node):

| | Before | After (listening) |
|---|---|---|
| The watch's loop, an idle hour | `--loop 2`: 3 requests a round (the present, the watched outputs, the coins), up to 1,800 rounds: about 5,400; since T36-1's cursor 5 a round (measured: `listen_cli.rs` `the_loop_that_polls_asks_five_calls_a_round`, 1.5 kB sent and 5.9 kB received a round with the library's copies listed), about 9,000 | 243 (measured: `listen_cli.rs` `an_idle_hour_of_the_loop_listening_is_sixty_slow_rounds`): the network checked once, 2 subscriptions, then 4 a round (the copies' outputs and the chain's newest block, the watched outputs, the funder's coins) at the first round and 60 slow rounds; 36,000 notifications; 91 kB sent, 4.27 MB received |
| The watch's loop, a counterparty's statement landing on the watched position | found at the next poll (2 s at the most) | a round at the notification: the copies and the chain's newest block, the watched outputs, the waiting transactions, the copies and the newest block again, the chain's ids from the cursor (one answer of up to 1,000 chain blocks), the accepting block's header and the merged blocks' bodies until the transaction is found: about 9; then a dispute's fee estimate and its submission (2), the subscription of its output (1) and one reading of it (3) |
| The Indexer (`registry sync`), a reading with nothing moved | 6 (the present asked twice) | 4 (the present once: `getBlockDagInfo`, `getSinkBlueScore`; the list in two of 50 addresses); idle, at the slow round only: 240 an hour |
| The feed's clock (`xag_kas.py --tick`) | `node daa --follow 200`: 5 a second, 18,000 an hour | 2 a connection (the check, the subscription), none after |
| A statement waited for to land (`landed_or_killed`) | every second to its time: up to about 20 for a max delay of 100 DAA | 2 subscriptions, one list at the start and one each time the statement's or the position's outputs change, 2 to end them |
| The reserve-backed loop | `--every 10`: a reading of the registry (6) and the house each round, 360 rounds an hour | a round where the registry or the coins moved, and 60 slow rounds an hour (4 each for the reading, and the house) |

The DAA score's notifications are most of what comes: one a block, about 10 a second, 36,000 an hour, about 107
bytes each. Pushed, not asked: the node writes them once to each subscriber, and no index of the node is read for
them.

**What argues against it.** The bytes the node sends do not fall: an idle hour listening receives 4.27 MB, almost all
of it the DAA score's notifications, where the loop that polled every two seconds received about 1.3 MB by estimate
(its three small answers a round, before T36-1's cursor; not measured). What falls is the node's work: 243 requests an hour, each of which reads
an index of the node, against 5,400 to 9,000, and the feed's 18,000 to none. A loop that listens to the score only near a
time it waits for, and asks the present at the slow round, would receive almost nothing between; it is not built: the
liquidation's grid times, the brief's "DAA from notifications only" and a reconnection that is noticed within 30 s each
ask the score all the time. A connection is one point of failure: while it is being made again (1 s to 30 s) nothing
is watched, and what happened meanwhile is read at the reading that follows, not replayed.

**Review T36, corrected here** (its text is the section above):

- **T36-1, the walk.** `read_chain` reads where the library's copies stand and the chain's newest block before it lists
  the watched outputs, and where none is gone the cursor moves to that place: it is never older than the last round
  that read the chain (the slow round at the latest), never moved only when something is missing. The walk
  (`walk_from`) takes its work the newest first by the chain's acceptance (a heap on the place map's order), never by the
  ids a sender chooses; while a watched object's spender is unread no bound stops it (its reads are counted in the
  load's line); a place map that did not reach the present in 200 answers keeps the cursor where it was and what lies
  beyond it is left for the next round, never counted done; an unread spender's alarm names the output (its outpoint and
  address) and, where the spender was read and not rebuilt, the transaction and its DAA. Its cost: two calls a reading
  of the chain more than before (the copies' outputs and the chain's newest block), and with something missing the
  walk's own. Tests: `bwatch.rs` `t36_1_a_lie_is_read_in_the_first_round_after_it_landed` (the review's test, turned:
  read in the first round; and a lie under 1,000 later operations read in one round where it is missing),
  `t36_1_a_cursor_never_moves_past_a_map_that_did_not_reach_the_present`.
- **T36-3, the loop's liquidations.** The loop sends its liquidations with `--no-wait`; each is kept in its state
  (`ocmds::Unwaited`, as JSON in `watch-state.json`) and looked at at the start of later rounds (one list): landed,
  gone, or past its time and killed there. `landed_or_killed` stops waiting once the position output the statement
  spends stands no more and the statement's own output does not stand. Test: `ocmds.rs`
  `t36_3_a_statement_that_cannot_land_is_not_waited_for_and_the_loop_keeps_what_it_did_not_wait_for`.
- **T36-6.** (a) a `--feed-log` that names no market goes on serving the market it served while the folder held it
  alone (kept in the state), and never a second market's; (b) a WRONG verdict is kept in the state while its
  statement is in the folder, and duty 5 applies none, "judged so in an earlier round". Tests: `bwatch.rs`
  `t36_6_a_an_unlabelled_log_keeps_the_market_it_served`, `listen_cli.rs` `t36_6_b_a_wrong_verdict_is_kept_across_rounds`.
- **T36-5.** With no fee estimate, a statement is refused as T35-6 made it; a dispute is sent at the relay floor with a
  warning (late, it loses its bond; unsent, the lie takes the pot). Tests: `fees.rs`
  `the_rate_said_overrides_and_no_estimate_pays_the_floor`, `auditT35_cli.rs` `t35_6_the_floor_the_cap_and_force`.
- **T36-2.** The loop's void of a counterparty's late statement (the hold is against the watched keys) pays the node's
  estimate on the mass a block counts, to land within 5 s, held to `--fee-max`; a void of a statement of the loop's own
  keys stays at the floor, as `statement void` by hand does. A void sent three rounds without landing alarms each round
  with what to do. Test: `listen_cli.rs`
  `t36_2_the_void_of_a_counterpartys_late_statement_is_priced_and_one_that_does_not_land_is_said`.
- **T36-4.** (a) `statement kill` looks the statement's inputs up among every coin of the funder's, not its four
  largest; (b) a statement chained on a coin of a transaction in no block yet (the surplus withdrawal after a net) is
  never said to have landed: "not killed now; kill it once that transaction lands"; (c) a kill pays no less than the
  statement's own rate of the mass a block counts (the transaction's file now says its fee and that mass). Tests:
  `ocmds.rs` `t36_3_...` (the rate kept), `listen_cli.rs` `t36_7_...` (the kill).
- **T36-7.** The loop keeps each dispute it sends (as its liquidations), and a later round kills one that did not land
  by the last time to dispute; it sends no second dispute of a statement whose dispute it keeps. Test: `listen_cli.rs`
  `t36_7_a_dispute_that_did_not_land_by_the_last_time_to_dispute_is_killed`.
- Not reached: T36-8 is the paper's (an observation), and replacement by fee (`submitTransactionReplacement`) of a void
  or a kill that waits is not built.

**Feed freshness in DAA.** `grid_tick_pick` (a statement of the feed's grid time) judges the age of the feed's newest
reading against the node's DAA score where there is a node (80 DAA, the eight seconds it was), by when the feed read it
only where there is none; it listens to the DAA score while it reads the log again, and asks nothing each time. The
loop's liquidation looks at no reading older than the position's max delay, in DAA. Where there is no connection at hand
(`tick_pick`, the maintenance shown before a signature, `--price-file`, which says no DAA) the age is still the clock's.

**What is left, and why.**

- The retry of a command refused for a copy another transaction took (`lib.rs`, `Node::wait_out`) still asks every 2 s,
  a minute at the most: it knows the waiting transaction's id and not the address of the output it spent.
- The reserve-backed commands' fixed waits of 3 s after a send and the retries of `position merge --net` (2 to 5 s)
  are pauses, not asks; they stay.
- The reserve-backed loop that listens waits for no time of its own: duties that time brings come at the slow round.
- The loop that polls (`--loop`) asks two calls a round more than before, for the cursor (T36-1).
- The loop that polls the reserve-backed registry gives `--from-now` to every round's reading (it was so before; the
  loop that listens gives it to the first alone).
- No ping is sent: the DAA score's notifications keep the connection busy every 100 ms, and a connection silent for 30
  s is made again.
- `legacy exec-run` is frozen and polls as it did.

**What only a node can show** (testnet-10, in this order):

1. That the JSON port takes `subscribe` with these params, and which form of the notifications' params it writes (with
   the variant's name or without).
2. That `UtxosChanged` names the P2SH address of a covenant output in its entries, for the watched objects, the copies
   and the anchors, and that its `removed` entry comes when the spender is in a block.
3. How soon after a notification of an output `getUtxosByAddresses` shows the change (the utxoindex's lag), and so
   whether a round at the notification reads it (the slow round reads it otherwise).
4. The DAA score's notifications on testnet-10: how many an hour and their bytes, against this table.
5. That an `unsubscribe` of some addresses of a `UtxosChanged` scope ends those alone.
6. A node restarted under the loop: the connection made again, subscribed again, everything read again.
7. Whether `getVirtualChainFromBlock` answers in batches of 1,000 chain blocks (T36-1's map that does not reach the
   present).
8. The feed with `node daa --listen --every 100` (a release build of `kpf` with it: the one running now has not).
9. An hour of the watch's loop and the Indexer on one connection, its `node-load.txt` against this table.
10. The websocket's own reads, which no test reaches: a wait of a second by the socket's read timeout, and what has come
    taken in by a non-blocking read (a read timeout of a millisecond may be held longer by the system), on Windows.

## Read by reading (review T37; 3 December 2026; one reviewer; `git diff 4bb1ccd 53bb77c` and `git diff 344ada3 54fce3f`; nothing compiled or run)

The loop that listens and the one entrance, read after they ran on a node (`LIVE-36.md`). Its corrections are in
`LIVE-36.md`, "Review T37, corrected": every finding but the node that notifies no DAA score (T37-7, in part) and the
reserve-backed loop's test (T37-11).

One reviewer, 3 December 2026. **Nothing was executed.** No cargo, no test, no node, no network. Everything was read
with `git show 54fce3f:<path>` and `git diff 4bb1ccd 53bb77c` / `git diff 344ada3 54fce3f`. The working tree was not
read. Line numbers are at `54fce3f`.

Two proposed tests are in this folder. Neither was compiled or run.
- `t37_1_slow_round.rs`: paste into `crates/kpf-cli/src/listen.rs`, `mod tests`.
- `t37_5_feed_not_read_yet.rs`: paste into `crates/kpf-cli/src/bwatch.rs`, `mod tests`.

Both are expected to fail at 54fce3f.

**Tool only: verified.** `git diff --stat` shows no change under `contracts/` in either commit. The only changes in
`crates/kpf-protocol/src` are comments and removed `#[cfg(feature = "bilateral")]` lines. With those lines gone,
`thin_artifacts::base` now also finds the bilateral artifacts in every build. That is harmless: the names differ.

### Findings

| | Severity | What | New? |
|---|---|---|---|
| T37-1 | **high** | The slow round is counted from the last round of any kind. Deadline, coins and registry rounds read no chain. With `liquidate` (a round every 100 DAA) or a live `--sync-dir`, the chain is never re-read unless a watched output is notified. Even when not postponed, 600 DAA cannot catch a lie whose first read failed. | new (53bb77c) |
| T37-2 | **high** | A duty that fails in a listening round is never retried before the next event. This covers a dispute not sent, a failed chain read, and a spender "seen waiting". With the default jobs, the next event is the slow round, after the last time to dispute. An attacker can force the failure cheaply by keeping the `KpfStmtDisputePoint` copy busy. | new (53bb77c) |
| T37-3 | medium (suspected; node behaviour) | The walk decides it has reached the present by `step.added >= 1_000`. rusty-kaspa bounds a batch by merged blocks, so a batch that is not the last can hold fewer than 1,000. The lie past it is then read as "older than the cursor", and the cursor jumps past it. The opposite case (no answer reaches the present) leaves the cursor stuck forever. | heuristic older; now reachable (T37-1) |
| T37-4 | medium (suspected race) | The cursor is the consensus sink, but `stood` and the watched list come from the utxoindex. A spend accepted inside the index's lag lands before the cursor yet is missing from the list, so it is never read. | new (T36-1's fix) |
| T37-5 | medium | `lines` judges a statement on t0−100 alone when the feed has not yet written t0. Two results follow. A lie can be judged right, with no retry. A right statement can be disputed: the bond is lost and the position stopped. The paper's "not read yet, 20 DAA later" row almost never fires. | older (T29-10); exposure raised |
| T37-6 | medium | Because of T36-7's `disputing` skip, a kept dispute that the node dropped is never sent again. A node restart or a floor-priced eviction is enough, and the lie stands. | new (53bb77c) |
| T37-7 | medium | Degraded modes. When the node refuses outputs, the loop runs on deadlines and the 600-DAA slow round only, which is not fail-closed. `offered` is never reset on reconnect, so one refusal lasts for the whole process. When the node refuses the DAA subscription, deadlines can fire up to 300 DAA late. | new |
| T37-8 | medium | A position file that another process writes into DIR between rounds is not watched until the next round. With a different funder, that round can be the slow round. This is exactly the "false close right after the taking" window. | new |
| T37-9 | medium | Bilateral `buy`/`sell`, offered side. Without `--feed-log`, maintenance is judged at the user's limit, which flatters the side. `--force` is passed on to `offer take`, which lifts its maintenance refusal. | new (54fce3f) |
| T37-10 | low-medium | The crossing orders have no expiry. A failed or interrupted match leaves an order that can be matched at a stale price indefinitely. With `--no-save --submit`, the order is sent and no file is written to cancel it with. | new (54fce3f) |
| T37-11 | low | Reserve-backed listening loop. It has no deadlines, so a liquidation waits for an event or the slow round. A failed round is not retried. | new |
| T37-12 | low | T36-6 (a) is closed only for two markets at once. A folder that moves from market X to market Y has Y judged by X's unlabelled log. | older (T35-4) |
| T37-13 | low | T36-4 (b) in the loop. `kill_late` returns Ok for a coin of DAA 0, so step 0 forgets the statement. The later kill the message asks for never happens. | new |
| T37-14 | low | The book prints asks highest first while the help says "best first". The ranking ignores the fee a day, tips and the counter margin, and it lists orders that `buy` passes over. Two docs are out of date (`--fee-max-a-unit`, and a suggested `executor run` line that is refused). | new |

Areas found clean are listed at the end.

---

#### T37-1 (high): the slow round is postponed by any round, and only chain rounds read the chain

**Confirmed by reading.**
- `listen.rs:244` sets `last = wake.daa.or(last)` after every round.
- `listen.rs:317` runs the slow round only when `daa >= last + resync`.
- `bwatch.rs:648` calls `read_chain` only when `wake.chain`.
- A deadline round (`listen.rs:314-316`), a coins round and a sync round all have `chain = false`.
- With `--jobs ...,liquidate`, `plan_of` (`bwatch.rs:436-441`) adds the next grid time + 30 after every round. That gives a round every 100 DAA, so `daa >= last + 600` never holds. With `--sync-dir`, the library's 75 copy addresses are in `p.sync` (`xcmds::addresses_of`), and they move on every operation anyone makes on the shared library.
- From then on, the chain is read only when a watched output is notified, or by a "read once" round.

**What it breaks.** The slow round is the only backstop for these cases:
1. A watched output is not notified. Causes include the node dropping a subscription, utxoindex lag, or a refusal (T37-7).
2. The notified round's read fails. Examples: `read_chain` errors (`bwatch.rs:649-651`), the spender is "seen waiting at the node" in the acceptance/mempool race (`bwatch.rs:1508-1511`), or the spender is not found (`bwatch.rs:1504-1506`).

In each case no new event comes, because the position's output is already removed.

**Numbers, default jobs (not postponed).**
- A lie lands at t0+x, with x ≤ max delay = 100. Its last time to dispute is landing + 700 − x.
- The backstop read comes at R+600, where R is the last round before the landing. R's phase is uniform.
- A dispute needs about 50 DAA to land (the fee rule picks a bucket within half the time left).
- So for a lie landed at x = 100, the backstop is too late when R > landing − 50: about 8 % of the time.
- With `liquidate` or a busy `--sync-dir`, the backstop is late 100 % of the time.

**A second effect: the cursor ages without bound.** The cursor moves only in rounds that read the chain (`bwatch.rs:1479, 1495`). With rounds suppressed, it can be hours old when a lie arrives.
- The first walk then reads up to `PAGES_MAX` = 200 batches of `getVirtualChainFromBlock` with every accepted id. On testnet-10 traffic, that is megabytes and tens of seconds.
- If the batches do not reach the present, the lie is beyond them and is never read (T37-3).
- If the spender is never found, `unread` never empties and no bound stops the walk (`bwatch.rs:1672`). The round then walks the whole backlog while every other position goes unwatched.

**Smallest fix.**
- Keep `last_full`, the DAA of the last round with `wake.chain`. Fire the slow round on `daa >= last_full + resync`, and make the slow round `Wake::all`.
- Bound `--resync-daa` (`bwatch.rs:351` only floors it at 10) by the shortest watched dispute period. The default should be `min(600, shortest_period / 3)`. Refuse a value above `shortest_period − 100`. In a 600-DAA period, 200 DAA leaves room for two more tries; the cost is about 720 requests an hour instead of 240, still far below polling.
- Proposed test: `t37_1_slow_round.rs`.

#### T37-2 (high): a duty that fails in a listening round waits for the next event

**Confirmed by reading.** `round` returns `retry` only from `later()`, which is called only on a judging `Err` (`bwatch.rs:654-658, 817, 916`), and from unwaited statements (`679, 684, 984`). Nothing else schedules a retry:
- a dispute that is not sent (`bwatch.rs:839-845`, just an alarm);
- an answer, void, apply or lapse that is not sent (`892-894, 909-911, 969-971`);
- the chain not read (`649-651`);
- a spender seen waiting (`1508-1511`);
- a spender not found (`1504-1506`);
- an early `?` return of the whole round: `present` at 653, `coins` at 730, `state.write` at 1049. `listen_loop`'s `each` then returns `vec![]` (`bwatch.rs:358-364`).

The polling loop retried two seconds later. The listening loop retries at:
- the next notification of a watched or coin address. A failed send spends nothing, so the coins do not change.
- a folder deadline. For a statement these are `landed + dispute_period` and `last_dispute`, both at or after the end of the window.
- the slow round.

**Numbers, default jobs.**
- A lie lands at t0+x and is read about 5 DAA later. The dispute fails once.
- The next round comes at about landing + 605. The dispute must land by landing + 700 − x and needs about 50 DAA.
- So **any lie landed with x > 45 wins outright after one failed send.**
- With `liquidate`, the 100-DAA rounds re-run duty 1, so this case is covered there. T37-1 is the other side of the same choice.

**Attacker-forceable.** The dispute spends the library's single `KpfStmtDisputePoint` copy (`bwatch.rs:1079`, `script_in` → `found` at the node). LIVE-35's second note shows that on a busy node a copy "is taken for as long as the transaction that spent it waits".
- The commands retry this case: `lib.rs:410-430` waits for the named spender, then sends again.
- The loop's `send` does not retry.
- The liar keeps a chain of its own operations through that copy waiting at the node for the second around its lie's landing. A few operations at about 0.005 KAS each are enough. The victim's one dispute is refused with "already spent by transaction".

Other natural causes:
- `priced_as` refusing under congestion ("would land late");
- the pool being empty while an earlier send's change is unconfirmed;
- a node timeout.

**Smallest fix.**
1. In a listening round, any of the following adds `now + RETRY_DAA` to `retry` (bounded by its `last_dispute` or period end) and sets `chain` on the next wake: an alarm on a statement or point still within its time, a failed or partial `read_chain`, a spender seen waiting or not found, or a round that returns `Err`. In short: poll every 20 DAA while anything is wrong.
2. Give the loop's `send` the same retry the commands have: on "already spent by transaction", wait for the named spender (`node::spender_named`, `wait_out`), take the copy again, and rebuild.

The same applies to the reserve-backed listening loop (T37-11).

#### T37-3 (medium; suspected, it depends on the node): the walk's test for "reached the present"

**Where:**
- `bwatch.rs:1641-1647`: `Some(t) if step.added >= 1_000 => at = t`, otherwise `reached = true`.
- `bwatch.rs:1678-1683`: with `reached` true, an outpoint whose creating transaction is not in the place map is counted as done ("older than the cursor").
- `bwatch.rs:1716-1717`: the cursor moves to the present.

**Suspected.** From my reading of rusty-kaspa's `get_virtual_chain_from_block_call` (not checked against v2.1.0 here):
- With `includeAcceptedTransactionIds`, the batch is bounded by merged blocks: 10 × the mergeset size limit, about 2,480 at 10 BPS.
- `added` is truncated to the chain blocks whose merge sets fit.
- When merge sets average more than about 2.5 blocks, a batch that is not the last has fewer than 1,000 `added`. The code then reads it as the present.
- The lie's transaction falls beyond the map. Its copy outpoint is counted done, the cursor jumps to the present, and the lie is never read. The only sign is the alarm "spent and its spender was not found" in every round.

**Confirmed by reading (the converse).** When 200 batches do not reach the present (`bwatch.rs:1719`):
- the cursor keeps `from`, and the next round reads the same 200 batches again;
- this repeats for as long as the object is missing, so the spender is never read;
- the alarm's advice "keep it running" (`bwatch.rs:1586`) cannot help.

Both cases need an old cursor. Under polling the cursor was about 2 s old; T37-1 now makes it hours old.

**Smallest fix.**
- Page until a batch's `added` contains the sink read in the walk's own `snapshot` (or a later one), or `added` is empty. Never decide by a count.
- When not reached, move the cursor to the last batch's tip (keeping `left`, `top` and the outpoints met beyond) rather than staying at `from`, so that each round advances 200 batches.
- Make LIVE-36's item 7 a must-show: measure `added` per batch on testnet-10.

#### T37-4 (medium; suspected race): the cursor can be ahead of the index the list reads

**Where:**
- `bwatch.rs:1454`: `first = snapshot()` reads `n.utxos(copies)` from the utxoindex, then `n.dag()`, whose sink comes from consensus.
- `1458`: the watched outputs are listed from the utxoindex.
- `1477-1479`: when nothing is gone, the cursor becomes `first.sink`. `1494-1495` does the same when every spender was found waiting.

**The race (suspected).** rusty-kaspa commits the virtual state and then updates the utxoindex asynchronously, from the consensus notification. Suppose a chain-reading round runs in that lag, after a lie's acceptance but before the index removes the position's output:
1. The list still shows the position, so nothing is gone, and the cursor is written as the sink, which is *after* the lie.
2. The lie's own notification then starts a round. The position is gone and nothing is waiting, so the walk starts from the cursor.
3. The lie's transaction is not in the map (it was accepted before the cursor). `now.stand`'s new copy has rank −1 and is counted done (`1678-1683`). The cursor moves on.
4. The lie is never read, and the alarm "spent and its spender was not found" repeats in every round.

The chance per lie is about the index lag divided by the interval between chain rounds. Polling every 2 s with a lag of milliseconds gives under 1 %. It is new with T36-1's "the cursor kept at the present".

**Smallest fix.** Never let the next walk start exactly at the last `first.sink`. Keep the previous cursor, and start each walk from the older of the two. The `stop` set keeps the overlap cheap. Alternatively, treat a `now.stand` outpoint that is not in `stop` and whose creator is missing from a reached map as "map too short": walk the cursor back one cursor instead of counting it done.

#### T37-5 (medium): a statement read before the feed wrote its grid time is judged on t0−100 alone

**Confirmed by reading.**
- `lines` (`bwatch.rs:595-603`) takes the readings at t0. When there are none, it takes those at |t − t0| = 100. In steady state t0−100 always exists, so `lines` returns `Some([p(t0−100)])`.
- `judged` (`615-635`) then decides on that single line. `Err` (and so `later()`, the paper's "a statement whose price the feed has not read yet (20 DAA later)") happens only when t0−100 is missing too.

LIVE-36 timings: the feed's line for t0 appears 1.0 to 1.4 s after t0, and the listening loop reacts within about 1 s of a landing. A statement landed at t0 + 0 to 15 DAA is therefore often judged before t0's line exists. A liar can pre-sign its lie and land it at once.

The two errors:
- **(a)** A lie whose price is within the tolerance of t0−100 but not of t0 is judged right: `Ok(None)`, no retry. In default jobs it is re-judged only at the next event (T37-2), about 85 DAA before its last time at best.
- **(b)** A right statement, when the price moved more than g + margin in the 10 s from t0−100 to t0, is judged WRONG. It is disputed and the bond lost (14.4 KAS in LIVE-36). Worse, `state.stopped` (`bwatch.rs:760-763`) then stops every dispute on the position until `--resume`. A counterparty able to state within about 1 s of t0 can wait for a fast move to cause this.

**Smallest fix.** In `lines`, return `None` when t0 has no reading and the log's newest tick is ≤ t0 (the feed has not passed t0). Use the neighbours only once the log has moved past t0 without a t0 line. `judged` then errs and `later()` wakes the round 20 DAA later. Proposed test: `t37_5_feed_not_read_yet.rs`.

#### T37-6 (medium): a kept dispute that the node dropped is never sent again

**Confirmed by reading.**
- `kept_dispute` (`bwatch.rs:1170-1185`) puts the loop's dispute in `state.unwaited`.
- Duty 1 skips any statement in `disputing` (`791, 808-811`): "none sent again".
- Step 0 (`661-690`) checks `look_unwaited`. While the statement stands and the point does not, the answer is `Waiting`, and the record is kept until `last_dispute`, when `kill_late` kills the coin.

Suppose the node drops the signed dispute before mining it. Causes include a node restart (the reconnect "does not replay"), a mempool eviction of a dispute sent at the floor under T36-5's no-estimate path, or a mempool expiry. Then no dispute is ever sent again, and the lie stands with the dispute bond unspent. Each round prints a plain line ("its dispute was sent and is looked at each round"), not an ALARM. The same holds for the liquidations kept as `Unwaited`.

**Smallest fix.** In step 0, while a kept transaction is `Waiting` and before its deadline, submit the same signed transaction again. A duplicate is refused harmlessly as "already in the mempool". Or ask `getMempoolEntry` for its id and re-submit when it is absent.

#### T37-7 (medium): the degraded modes are not fail-closed

**Confirmed by reading.**
- `hold` (`listen.rs:138-147`): when the node refuses `UtxosChanged`, it sets `offered.utxos = false` and says "rounds come at the slow round alone". Under T37-1 that means detection after up to the whole dispute period, or never with `liquidate`.
- `offered` is created once (`listen.rs:163`) and never reset on reconnect (`179-196`). One transient refusal, for example during a restarted node's utxoindex resync, degrades the loop for the life of the process.
- When the node refuses the DAA subscription (`listen.rs:129-132, 297-310`), the present is asked every 30 s. Deadlines can then fire up to 300 DAA late, including `later()`'s 20 DAA retries and an unwaited statement's `deadline + 1`.

**Smallest fix.** Without outputs notified, fall back to the polling loop's behaviour (`--loop 2`): a round that lists the watched outputs every 2 s. Or refuse `--listen`, in keeping with fail-closed. Reset `offered` on every new connection. Without DAA notifications, ask the present every 2 s.

#### T37-8 (medium): files that another process writes into the folder are not watched until the next round

**Confirmed by reading.**
- `Plan` is built from `folder(w)` only at a round (`listen.rs:210, 257`; `bwatch.rs:389-450`). Between rounds nothing reads the folder.
- The participant's own `buy`, `order match`, `offer take` and so on, run in another process with `--out-dir DIR`, write the new position file into DIR. Nothing wakes the loop unless that process spends the loop's funder's coins, which triggers a coins round, then the plan, then "read once".
- With a separate trading key, or any funder other than the loop's, the new position is first watched at the next deadline or the slow round, up to 600 DAA later.

That is precisely the window the tool warns of ("your watch starts before you sign: a false close right after the taking takes your margin", `bilateral_cmds.rs` `offer_take_cmd`). The counterparty sees the match land and can lie at once. The odds are as in T37-1: about 8 % for a lie at the end of its max delay, more when the plan's deadlines suppress the slow round. The polling loop re-read the folder every 2 s.

**Smallest fix.** Between rounds, list the folder's file names once a second (no node request). A new bilateral file of a watched key sets "watched from now: read once".

#### T37-9 (medium): bilateral `buy`/`sell` can take an offered side that is already liquidatable

**Confirmed by reading.** `bilateral_cmds.rs:844-850`: without `--feed-log`, `offer take` gets `--price limit`, and `--force` is passed through.
- `offer_take_cmd` judges `short_of_maintenance` at that price (`bilateral_cmds.rs:2626, 2638-2645`).
- For a buy, the limit is at or above the side's effective entry, which is the side's own favourable direction for a long. With `--at-market` the limit is the best price plus 3 %. A long that is below maintenance at the market passes at the limit. A sell is the mirror image.
- The stayer may then liquidate the user at once.
- `--force` given to `buy`, perhaps only to accept a dispute period below the measured loop (`period_held`) or the committee line in `place`, also lifts `offer take`'s maintenance refusal for every side taken ("WARNING ... (--force)").

**Smallest fix.**
- Without `--feed-log`, judge an offered side's maintenance at its effective entry `at`, never at the limit, or refuse offered sides without a feed.
- Do not forward `force` to `offer take`; give it a flag of its own if one is wanted.
- Say in `told(Cell::Bilateral)` that an offered side is taken with its own margin, added nothing, which may be far thinner than `--margin` per unit.

#### T37-10 (low-medium): the crossing orders have no expiry; `--no-save`

**Confirmed by reading.**
- `bilateral_cmds.rs:863` builds the crossing order with `expiry: 0`, and `sub_args` (`875`) does not forward `expiry`/`days`.
- When the match fails (`909-913`), when the order is not in a block within 30 s (`893-896`), or when the process is interrupted between the two transactions, the user's order rests at the level's price with no end. Anyone can match it hours later at that now-stale price, and its coins stay locked until `order cancel`. Only the first two cases are reported.
- With `--no-save --submit`, `place` sends the order and returns `None` (`885-888`). The message says "the order stops here" but not that an order now rests, and there is no file to cancel it with.

**Smallest fix.** Give each crossing order a short expiry (for example now + 4 max delays) so that anyone can refund it after. Refuse `--no-save` with `--submit` on a bilateral `buy`/`sell`.

#### T37-11 (low): the reserve-backed listening loop

**Confirmed by reading.** At `reserve_cmds.rs:1033-1066`, the plan has no deadlines and no watched objects. An `executor_round` error is printed and not retried.
- Liquidations, driven by a price that `--price-file` dates by the clock, run only at an event or the slow round: up to 600 DAA, against `--every 10`.
- A failed dispute or answer of the holder's waits the same way (T37-2).
- In a busy registry the sync addresses (the 75 copies) suppress the slow round (T37-1). In a quiet one, time-only duties wait up to a minute, as the paper says.

**Fix.** The same as T37-1 and T37-2, plus a deadline at the next grid time while `liquidate` is wanted.

#### T37-12 (low): T36-6 (a) is closed only for the simultaneous case

**Confirmed by reading.** `bwatch.rs:696-702` sets `one_market = ms.len() <= 1` and overwrites `served` whenever the folder holds one market. `log_of` (`520-522`) gives the unlabelled log to whichever single market the folder holds.

So a folder that held market X (its positions closed, files moved to `spent/`) and then holds only market Y has Y's statements judged by X's log. Every right statement on Y is then disputed: bonds lost, the position stopped.

**Fix.** Fix the unlabelled log's market at the first round where the folder holds one market. Never reassign it, and alarm on any other market.

#### T37-13 (low): T36-4 (b) in the loop

**Confirmed by reading.** `kill_late` (`ocmds.rs:670-673`) prints "kill it once that transaction lands" for a coin of DAA 0 and returns `Ok`. Step 0 (`bwatch.rs:672-677`) keeps a record only on `Err`, so the statement is forgotten and the later kill is never sent. This is reachable with `--funding FILE` coins that carry no DAA.

**Fix.** Return a distinct value ("not yet") and keep the record.

#### T37-14 (low): the book, and words

- `entrance.rs:139` sorts both sides highest first, so the best ask is printed last, while the help says "best first".
- The ranking is by price a unit alone. It ignores the daily fee shown beside the line, a bilateral order's tip and the counter margin it asks.
- `bilateral_cmds::book_rows` lists orders of any terms, library or registry. `buy` passes over those not of the user's terms (`bilateral_cmds.rs:762-763`), so the "best ask" the INDEX line computes may be one this user cannot take.
- `docs/ARCHITECTURE.md:2640` still names `--fee-max-a-unit`.
- `told(Cell::Bilateral)` (`entrance.rs:69`) suggests `executor run --dir DIR --keys KEY`. That line is refused without `--bond-max` and `--feed-log` (`bwatch.rs:255-275`).
- `dispute_and_answer` reports "its dispute was not sent" when the dispute *was* sent and only the chained answer failed (`bwatch.rs:1083-1095`, 839-845).

---

### T36's corrections: closed or only their test case

- **T36-1.** The newest-first heap and the bound held while a spender is unread are as described. Three caveats:
  - The cursor "never older than the last chain round" is undone by T37-1: chain rounds can stop.
  - "Never past a map that did not reach the present" depends on the `added >= 1_000` heuristic and leaves the cursor stuck (T37-3).
  - Keeping the cursor at the present opened T37-4.

  On cost, an attacker cannot make the walk long directly, because only operations accepted between the lie and the walk's snapshot come first. Those are a few seconds' worth when the read is prompt. Combined with T37-1 or T37-3, the walk reads the whole backlog in one blocking round.
- **T36-2.** Closed for the loop: the void is priced, with `Before(now + 100)`. Not escalated (admitted). In listening mode the void is re-sent only at events, and `VOID_ROUNDS` counts rounds, which can be minutes apart.
- **T36-3.** Closed: `--no-wait` with `Unwaited`.
  - A crash between the submission and `state.write` at the round's end loses the record. A late landing then costs the loop's own key 0.1 KAS plus a quarter of the rest of its bond, minus the 0.1 KAS that comes back where the loop voids it itself. Low.
  - A dropped transaction is never re-sent (T37-6).
- **T36-4.** (a) closed (`ocmds.rs` `kill_cmd`, every coin). (b) closed for the command; for the loop see T37-13. (c) closed (`killed`, `rate.max(paid)`, priority mass).
- **T36-5.** Closed: only `lock_time > 0`, a statement, is refused unpriced (`fees.rs` `priced_as`).
- **T36-6.** (b) closed: kept while the statement is in the folder. (a) closed for simultaneous markets only (T37-12).
- **T36-7.** Closed for disputes the loop sends; the kill happens at `deadline + 1`. It introduced T37-6.

### Clean, by reading

- **A1 queue.** UTXO notifications are recorded in `Heard` when they arrive (`node.rs:375-404`). Only DAA notifications are coalesced. An overflow sets `blind`, which leads to a full read. `Heard::since` with several readers is sound, and no reader empties it.
- **A1 subscriptions.** Subscribing before reading, and "read once" for new addresses, are sound. The reference-counted scopes stay consistent on the partial-failure paths I traced.
- **A4 DAA only.** `present_heard` drains first and gives the newest notified score, falling back to asking after 3 s of silence. I found no case where a stale score makes a dispute or statement wrongly in time. The places still timed by the clock (`tick_pick` without a node, the maintenance shown, `--price-file`) are as the paper lists them.
- **A6 counters.** Every frame passes through `Socket` (connections, `call`, `send`/`recv`, `take_note`), and the tool runs one thread (no `thread::spawn` in `kpf-cli/src`). The "296 requests in 64 minutes" rests on complete counts for that process.
- **B1 gate.**
  - `Network` has one variant, and `Network::parse` refuses mainnet everywhere. Every bilateral command, the new `buy`/`sell` and `book` included, is testnet-10 only.
  - Form dispatch reads the file (`lib.rs:361-368`). The reserve-only verbs are unchanged.
  - `executor run` refuses mixed flags, and a reserve-backed `--position`/`--statement` given to the bilateral loop.
  - A reserve-style `buy` that omits `--reserve` fails in the bilateral path (unknown flags, `--margin` required) rather than opening a position.
  - The newly global switches (`rest`, `no-wait`, `both`, ...) collide with no value-taking flag.
- **B4 `--fee-bps`.**
  - Hundredths of a basis point are parsed once (`entrance.rs:21-42`) and rounded down, which is in the payer's favour on every path (`bid place` `fmax`, reserve `buy` bound, `leg open`).
  - Negative values are refused before anything is read.
  - `--fee-max-a-unit` fails closed through `only`.
  - A plain reserve-backed `buy` now takes fewer rows. That is the safe direction, it is said ("NOT TAKEN"), and no loop calls `trade_cmd`.
- **B5 told().** I found no false sentence of consequence. The minor ones are in T37-9 (no mention of an offered side's own margin) and T37-14.

### Verified only by reading; not executed

- Nothing was compiled, run or sent.
- The two proposed tests were traced by hand only.
  - `t37_1` expects one chain read where three or more are wanted.
  - `t37_5` expects `lines` to return the 6,400 reading for a statement of 6,500.
- Not confirmed, because each needs a node or rusty-kaspa's source at v2.1.0:
  - T37-3: how `getVirtualChainFromBlock` bounds and truncates `added`;
  - T37-4: the utxoindex's lag behind the consensus sink;
  - the relative order of mempool removal and utxoindex update (the "seen waiting" branch in T37-1 and T37-2);
  - T37-6: how long a node keeps a transaction that was sent.
