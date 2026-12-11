# Review IR7: the design of a reserve its facing sides can rely on (7 December 2026)

**Scope.** `docs/DESIGN-RESERVE-SOUND.md` (at `1b2ad2c`, branch `review/2026-12-07`), read whole, against
`docs/audit/REVIEW-IR6-reserve-research.md` (IR6-1 to IR6-12), `docs/RESEARCH-RESERVE-SOUND.md`, `docs/PRINCIPLES.md`,
`docs/GOAL.md`, `docs/ECONOMICS-AS-BUILT.md` (2b, 2c), `docs/DESIGN-IR-CORRECTIONS.md` (measured sizes),
`crates/kpf-protocol/tests/auditIR2_econ.rs` (`ir2_3`, `ir2_4`), `crates/kpf-protocol/src/reserve.rs`, and the scripts
named below. By reading and `node -e`: a small model of the paper's rules (floors, `F`, senior and junior claims, the
call's `K`, `A1`, `A2`), checked first against the paper's own tables. Nothing compiled, run or sent to a node.
`docs/PRINCIPLES.md` holds over this page; nothing here asks for what `docs/GOAL.md` lists under "Not goals".

Marks as the paper's: **(c)** computed here, **(m)** measured in a test or run named, **(e)** estimated. Ten DAA a
second. Words as the paper's: side A, side B; R a reserve and B its owner (a participant); a facing side; the floor;
`F`; free coins; the window `W`; `E` the entry time; C a participant acting with B. "Rebuild D" is the paper's step 2
(floors, ranks, window, call); "step 4" is its entry dispute.

The paper's own numbers reproduce in the model: `ir2_3` P1 (A 30, C 71.6 silent and undisputed; A 30 or 5.8 silent and
disputed), P4 (A 5.08, C 96.52; A 6.6), section 4.5's table (liar 84.3, 44.3, 9.43), `ir2_4` (9.43 each), capital
97.3, 103 and 61. The findings below are paths the paper does not run.

## Summary

| | Severity | Build | One line |
|---|---|---|---|
| IR7-1 | critical | step 4 | A re-price note applied after its leg has left and `F` or the row was reset takes its difference from later legs: ten honest floors (50 KAS) read as free (`F` 0), the row's entries 0. The floor (P1) breaks where the committee answers |
| IR7-2 | high | step 4 | The dispute's bond is half the disputed leg's floor, which the colluder sizes: to dispute the leg that drains R a watcher posts half of R's free coins within 60 s (5,000 KAS where 10,000 are free), and a disputer that is right is paid nothing. A too-low entry's stake is 0.25 KAS: no deterrent |
| IR7-3 | high | D, step 4 | Anyone makes an honest gain junior (a mark under silence, bond back; in both worlds an unsigned merge and net), and juniors are first come, never call, and share by ask in a call. `ir2_3` silent with A marked by B: A 5 (paper 30); ten marked sides: first come (10 ... 9.3, 5), or 5 each beside a liar (paper 9.43) |
| IR7-4 | medium | step 4 | Members have the position's dispute period to answer, and the pair under attack sets it at its least, 600 DAA (max delay may be 0): an answer after 60 s finds the floor gone by a close by both. IR6-1 stays open wherever members are slower |
| IR7-5 | medium | D, step 4 | The position can be kept from the dispute in its window: a statement dated ahead passes the window's `t0` test and holds the object until voided (0.2 KAS a round for a too-low entry); unsigned additions contend for its output; a wrong-side dispute in a cell of two reserves runs out the window |
| IR7-6 | medium | D | `K` can be pinned at 1 by idle floors, and the second tier is shared by ask: under silence a lie takes A's gain beyond twice its floor (A 11.83 of 30). An idle leg held open by lapsing disputes holds every as-due part in proportion |
| IR7-7 | medium | step 4 | Honest takes of a resting order are judged against the price of the grid time before the landing, at the spread, and lose half the floor whatever the gap: about 6 % of 10 s intervals move more than 10 bp at a daily volatility of 5 % (e). The owner gains from disputing them |
| IR7-8 | medium | D, step 4 | "30 on every path" (answering) holds only on IR6's paths. At-market gifts nothing judges: a thin-margin colluder pair (A 14.28 of 30 at a 30 % move), the spread a round (half the free coins in 40 minutes), a fee at the cap (75 % of them in thirty days) |
| IR7-9 | medium | D | A junior claim is part of what R owes and has no end: no withdrawal at all (the withdrawal asks that R owe nothing), no take (hedges included), no `back`, for as long as it is unpaid |
| IR7-10 | low | D, step 4 | Bookkeeping: the ledger's 36..69 is the option rows' root constant at opening, not zeros; 18..27 is `owed2` in the model; `K` and its products overflow 64 bits; the stake from R' puts a reserve into the answer; 85.3 not reproduced (82) |
| IR7-11 | low | D | The fee's part of the floor stays thirty days while a fee leg has no end; at the cap the floor is 20 % of the notional for any gain. Say both |
| IR7-12 | low | D | "The same floor either way" holds only at 5 %; the window costs every exit 70 s in rebuild D with no dispute to serve; the told line omits 130 s and the junior day of a mark |

---

## IR7-1 (critical): a re-price note applied late takes other legs' floors

**Path.** The answer writes the leg at the spread's edge into the position and a re-price note (tag 37) to R, which
anyone applies later (`KpfResRepriceBilateral`): the row's entries and the basis by the difference of the two entries,
`F` by the difference of the floors, "none below nothing" (paper 4.6). The paper says that until it is applied, `F` and
the row read high, "which only makes R stricter". That holds only while nothing resets them, and two rules do:

- the payer writes a row's entries nothing where its gross is nothing (`KpfResApplyLeftBilateral.sil` 176);
- the paper writes `F` nothing where every row's gross is nothing (4.7).

R keeps rows, not legs, so the note cannot tell whether its leg is still in R. A note applied after its leg has left and
a reset has happened takes its difference from legs that came later. Nothing in the paper makes anyone apply it in
time, and the owner is the one who chooses when.

**Numbers** (c). R opens with 100 KAS. B's order behind R, long 1 unit at 1,900 on the testnet market (index 10): floor
95. C takes it. Someone disputes and members answer: the entry is moved to 10.01, floor 0.50. The re-price note asks
`F` -94.50 and the row -1,889.99. Nobody applies it. After the window C closes (gain 0.01): the payer takes the new
floor off `F`; every row is empty, so `F` and the row are written nothing. Ten honest sides then take R's orders at
10, 100 KAS each: `F` 50, the row 1,000. B applies the old note: **`F` 0 (true 50), the row's entries 0 (true
1,000).**

- R now reads its ten floors as free coins: a senior gain of any other leg beyond its floor is paid from them at once,
  and the floors themselves are then paid from what is left. P1 ("nothing the owner signs, no other leg's note ...
  takes it") fails in the world where members answer.
- The take's gate counts that row as asking nothing (`KpfResTakeLeg.sil` 225-237 read each other row's entries), so R
  takes legs in other markets beyond its gate.
- The own-move rule reads that row as asking nothing (`KpfResApplyLeftBilateral.sil` 257-268), so the notes of a move
  are paid first come again.

B's cost: C's stake, half the old floor (47.5 KAS), half of it back where B's loop is the answerer.

**Change.** Make the order fixed, not hoped for. Recommended: the answer "off" writes a third mark at 147..156 (re-price
pending, `MARGIN_MAX - 2`); every exit and merge refuses it; `KpfResRepriceBilateral` spends the note, R and the
position together and clears the mark. The leg cannot leave before its difference is applied, so no reset comes
between. Cost (e): the re-price script shows the position (249 and 122 bytes) and writes it again, about +400 bytes;
the exits already read 147..156 for the mark D. The other way: every note of a re-priced leg holds the entry R took
beside the new one, and the payer takes off the old notional and old floor and pays at most the new floor (about +9
bytes in that note's hash and a branch in each payer); merges then refuse re-priced positions.

---

## IR7-2 (high): the dispute's bond is the disputed leg's half floor, and a disputer is never paid

**Path.** The disputer posts `B = max(0.2 KAS, half the leg's floor at entry)`, the same number as the facing side's
stake (4.6). The colluder chooses the leg, so it chooses the bond. A large gift needs a large floor, so the largest gifts
ask the largest bond, posted within the window. A disputer judged right has its bond back and nothing else (the stake
goes half to the answerer, half to the pool); one judged wrong loses it. Disputing pays nothing and risks the bond:
the paper's "one running loop of any facing side protects them all" rests on a loop that holds the cash and works for
free. And a too-low entry (R short below the market, the facing side long) has a small floor, so its stake is the
least and deters nothing.

**Numbers** (c).

| R's free coins | Largest off-market floor | Its dispute bond |
|---|---|---|
| 85.8 (`ir2_3`) | 85.8 | 42.9 KAS |
| 1,000 | 1,000 | 500 KAS |
| 10,000 | 10,000 | 5,000 KAS |

A facing side of 100 KAS with 10 KAS in its position cannot dispute the leg that drains the reserve it faces. The
paper's deterrent `p* = G / (G + S + f)` is 0.67 for one unit at 1,900. For R short 10 at 1 while the market is 10 (C
long, gain 90, floor 0.5, stake 0.25 KAS) it is **0.997**: the attempt pays unless caught 997 times in 1,000. (In that
direction the own-move rule calls R where R keeps other short rows, and `K` then protects them; where R's other rows
are long, C's gain beyond its floor is paid at once.)

**Change.**
1. The disputer's bond a fixed least that pays an answer (for example 1 KAS; an answer and its price note cost about
   0.035 KAS), not tied to the leg. Under an answering committee a griefer still loses it.
2. A quarter of the stake to the disputer when the entry is judged off: paid for an act, as a price answer is.
3. The stake up to the facing side's whole margin where judged off, not half the floor. Say that a too-low entry is
   deterred only by being caught.

---

## IR7-3 (high): anyone makes an honest gain junior, and juniors are first come

**Path.**
- (a) **A mark is free under silence.** The point lapses, its bond comes back (4.6), and every note of the position is
  junior (4.2). B's own loop can dispute every take of R in its window, for a fee each; so can anyone.
- (b) **In both worlds, an unsigned merge and net.** Anyone merges two positions of the same two keys and reserves
  (`KpfBiMergeBehind.sil` 13-21) and nets their opposite legs (`KpfBiNetBehind.sil` 14-19), unsigned, once past the
  max delays and the window. The net's gain beyond the floors is junior (4.3), whoever sent it.
- (c) **Juniors are first come.** A day-old junior is paid `min(rest, held - F - (owed - J))`: the oldest takes all that
  is free. It never calls R. In a call juniors share "by what they ask" (4.5): IR6-4 (a) again, among them.

The net's junior rule also protects nothing the mark does not: a net asks what two entries locked, which two statements
at the market would ask together; an off-market entry is what the mark (or, answered, the re-price) is for.

**Numbers** (c). `ir2_3`'s book, silent; B's loop disputes A's entry when A takes R's order (a fee):

| Path | Paper | With A marked |
|---|---|---|
| C's leg disputed by A's loop (C junior), A closes within the day | A 30, C 71.6 | **A 5**, C 96.6 (both junior; C's is older) |
| C's leg undisputed (senior): R called, A's claim counted first up to `K` x floor | A 30, C 71.6 | **A 5**, C 96.6 (A junior, outside the call's first parts) |

Ten facing sides of 100 KAS, R at its gate (86.3), floors 50, a 10 % move:

| Case | Paper | Here |
|---|---|---|
| No attack | 9.43 each | 9.43 each |
| All ten marked under silence | (not run) | first come: eight paid 10, one 9.3, one 5 (rebuild C took first come away) |
| All ten marked, one liar closed first asking 900 | honest 9.43 | liar 49.3, **each honest 5** |

A's two positions with R (long 10 at 10, then short 10 at 13 at the market): a stranger's merge and net write a note of
30: 11.5 at once (the two floors), 18.5 junior, after a day and first come.

**Change.**
1. **Juniors are paid as a call's claims are**, never first come: a first part up to `K_j` x floor, `K_j` fixed at the
   first junior's day as `max(1, free / (open floors + junior floors))`, paid as due; the rest by floor weight (IR7-6).
   They still never call R. One more number in the ledger: the floors of juniors pending. With it (c): the two `ir2_3`
   rows give A 30, C 71.6; the ten marked sides 9.43 each, the liar 9.43.
2. **A net is senior unless one of its legs is marked.** IR6-2's concern is met by the mark and the re-price; the net's
   own rule only demotes honest sides.
3. **A lapsed point pays the marked side a fixed part of the disputer's bond** (for example 0.2 KAS), so a mark under
   silence costs whoever makes it.

---

## IR7-4 (medium): members have 60 s, and the pair under attack sets it

**Path.** The window is `maxDelay + disputePeriod` of the position; the point lapses after its dispute period; a marked
position's exits open at `E + W + disputePeriod` (4.4). Both periods are the orders' terms: the match asks only
`late >= 0` and `disputePeriod >= 600` (`KpfOrderMatchBehind.sil` 251-267). A pair that plans a gift sets 0 and 600:
watchers have 60 s to dispute, and members 60 s from the dispute to answer. Then the point lapses, the mark stays, and
at `E + W + dp` a close by both pays C its floor at once (4.3). The "late answer" (4.6) finds no position: the leg has
left with its floor.

**Numbers.** P4 (one unit at 1,900) where members answer in 90 s: A 6.6 or 5.08 (the silent rows), not 30. No run has
measured members' answer time (W3 not run).

**Change.** The entry point's period and the window as numbers of the market file, sized from W3, not of the position.
A marked leg's floor waits for its point to end, answered or lapsed. The told line says "where members answer within
N seconds".

---

## IR7-5 (medium): the position can be kept from the dispute in its window

**Path.**
- (a) **A statement dated ahead.** The window's test on a statement reads `t0` (4.4), the time it prices at, which the
  stater chooses. `KpfBiStateBehind` asks only that `t0` is on the grid and not before the side's time (135-139, 176).
  A statement of `t0 = E + W` lands at once and turns the position into a statement object. The dispute spends a
  position, so it lands only after someone voids the statement (`KpfStmtVoid.sil` 129-133: landed before `t0`), and both
  must land before `E + W`. The stater loses its stake each round: 0.2 KAS where its counter margin is small (the
  too-low entry of IR7-2), 19 KAS at one unit at 1,900.
- (b) **Additions.** The paper keeps additions in the window. Anyone adds, unsigned (`KpfBiDepositBehind.sil` 3-12),
  and each addition is a new turn of the position's output that the dispute must win (review T29-8 found additions
  holding a hand-over the same way).
- (c) **A wrong-side dispute.** With both sides behind, the dispute names one reserve. A colluder's dispute naming the
  other holds the mark until it is answered "not off", after `E + W`; the window has closed for the right one.

**Change.** A statement asks a coin landed at `E + W` or later, as the paper already asks of the other exits. No
addition inside the window. The answer judges the entry for both reserves at once (the point names no side). Since the
window comes in rebuild D, (a) and (b) belong there.

---

## IR7-6 (medium): K pinned at 1, and the second tier by ask

**Path.** `K = max(1, (held - F) / Fc)` (4.5). The owner raises `Fc` with floors that do nothing: a set-off pair of
at-market legs with colluders in another market. At `K = 1` each claim's first part is its floor; the rest of every
claim shares "by what they ask" once every row is empty, so a lie at the limit takes nearly all of it. And a leg kept
open by lapsing disputes (under silence anyone's close of it lapses: `ECONOMICS-AS-BUILT.md` row 5) holds `K` x its
floor in the denominator of every as-due part, and every second-tier part waits for it.

**Numbers** (c). `ir2_3`'s book (R 100, A's floor 5, A owed 30 at 13) and a liar L at the market (floor 5) whose lie at
the limit stands under silence, asking 900:

| | `K` | A | L |
|---|---|---|---|
| Nothing else | 9.08 | 30 | 71.6 |
| A colluder pair in a second market, floors 90 (margins 45 each, back at no move) | 1 | **11.83** | 91.37 |
| The same, rest shared by floor weight (change) | 1 | 30 | 73.2 |

An idle leg's floor of 450 kept open beside ten honest claims (R at its gate): first parts paid 8.9 % as due (44.3 over
500) until it closes.

**Change.** Share what is left after first parts by floor weight, capped by each ask: every claim paid
`min(ask, L x floor)` for the largest `L` the coins cover, not by ask. Tell that a leg held open by a dispute holds a
part of every claim.

---

## IR7-7 (medium): honest takes judged off by the grid's lag

**Path.** The reference is the price of `T = E` rounded down to the grid (4.6): up to 10 s before the landing. A
reserve's resting order is taken when the market crosses it. Where the price at `T` was already past the order's price
by more than the spread, the take is "off": moved to the spread, and the facing side's stake (half the floor: 2.5 KAS
on 100 KAS) lost, for a gap of 11 basis points as for 1,000 %. R gains the re-price and, where its owner's loop
answers, half the stake. So the owner's loop disputes every such take.

**Numbers** (e: 10 s moves taken as normal with the day's volatility):

| Daily volatility | 10 s spread of moves | Share of 10 s moves above 10 bp |
|---|---|---|
| 3 % | 3.2 bp | 0.2 % |
| 5 % | 5.4 bp | 6.3 % |
| 10 % | 10.8 bp | 35 % |

A take in those intervals risks 2.5 % of its notional for an order that was about 0.1 % off.

**Change.** Judge against the two grid times around the landing (`T` and `T + 100`): off only beyond the spread of
both. A stake that grows with the gap (for example the amount the re-price moves, up to the facing side's margin), not
half the floor. Tell takers before they sign.

---

## IR7-8 (medium): the answering column holds only on IR6's paths

**Path.** Free coins are the owner's to give (paper 2, 8), and three ways need no off-market entry, so nothing judges
them:
- (a) **A thin-margin colluder pair at the market**, one long and one short facing R, each with the least margin (5 %).
  On a move past twice the floor, the winner's true gain is a claim and the loser's margin is all R gets. Before a call
  only B may liquidate a side in the position (`ECONOMICS-AS-BUILT.md` 2c, "the liquidator").
- (b) **The spread a round**, a round each window (paper 8).
- (c) **A holding fee at the cap that R pays a colluder**: the floor holds its thirty days, and no price is disputed.

**Numbers** (c). `ir2_3`'s book with a pair of 95 units each at 10 (floors 47.5 each, `F` 100):

| Move | A owed | A paid | C1 paid (C2 loses its 47.5) |
|---|---|---|---|
| 10 % | 10 | 10 | 95 |
| 30 % | 30 | **14.28** | 135.6 |

Spread rounds at 10 bp and a 5 % floor: 2 % of free coins a round, half in 34 rounds (40 minutes at 70 s), nothing left
after a day; at 12.5 bp, half in 32 minutes. A fee at the cap: floors of 20 % of the notional, so legs of five times the
free coins, which pay 75 % of them in thirty days (2.5 % a day).

**Change.** Restate the summary table in both worlds: the floor, its first part in a call (`K` x floor), the side's own
margin; beyond them, what is free when the side closes. Replace "30 on every path IR6 names" with the rows above. The
loop's close at its limit is what bounds (a) to (c); say how fast each moves.

---

## IR7-9 (medium): a junior claim freezes its reserve

**Path.** `J` is part of what R owes (4.2). The withdrawal asks that R owe nothing (`KpfResWithdrawBilateral.sil` 96),
so `held >= owed + F` (4.7) is not the rule: any junior shuts it. The takes ask `held - owed >= F`, a hedge too (the
hedge exception excuses the rows, not `F`); `back` asks `held >= owed + F`. A junior is paid only from free coins,
never calls R and has no end. One larger than what R will hold free stays in `J` for good: no withdrawal, no take, no
hedge, no `back` of a called reserve. Under silence a lie on a marked position makes one for the cost of the disputes
it outlasts; an honest net or marked close after a loss makes one too.

**Change.** A hedge that brings its own floor in coins passes whatever `J` is. A junior's rest ends at a call's end,
after its share. Tell that the owner withdraws nothing while any junior is unpaid.

---

## IR7-10 (low): bookkeeping

- **36..69 is not "nothing at the opening".** `KpfResOpenBilateral.sil` 164-165 writes the push of the option rows'
  root, `0xcc9fc119...` (`Reserve::root_opened`, `reserve.rs` 304; `books_head` 325). `J`, `K`, `A1`, `A2` there need the
  opening, its artifact, the model and every reader that rebuilds the ledger changed (the check IR6-10 asked).
- **18..27 is `owed2`** in `reserve.rs`'s `Claims` (274-284), the older form's second class. Check that no reader of the
  bilateral form reads it before `F` goes there.
- **Overflow.** `K` reaches `(held - F) x 10,000 / Fc`: with a floor of one sompi (a dust leg) and 100 KAS free, `K` is
  10^14 basis points and `K x F` 10^24, above 2^63. Cap `K` (for example so that `K x Fc` is at most `held`), and use the
  split units of `KpfResCallPayBilateral.sil` 155-167 for `a1 x W'`, `K x F` and `A1 + K F`.
- **The stake from R'.** "Taken from R''s free coins at the answer" means the answer spends R' (about 750 bytes shown
  and a turn of its output), against "the citation's transaction spends no reserve" (4.6). Or a note to R', which may
  find nothing free.
- **85.3 not reproduced.** Set off with no call, the model gives 82 (as IR6): once the first winner leaves, the row is
  net long and the own-move rule sees no row on the winners' side. Either way it lies between 57 and 100.

---

## IR7-11 (low): the fee's thirty days

- The floor holds thirty days of the fee from the take; a fee leg of this form has no end. Past thirty days the fee owed
  is a gain beyond the floor. At the cap (50 bp a day) a leg of ninety days owes 45 % of its notional in fee, of which
  the floor holds 15 %.
- The floor pays the price gain too, up to its whole size: a fee leg at the cap has a floor of 20 % of its notional for a
  close on day one, against 5 % for a leg with no fee.
- **Change.** Say both in the told line; the loop closes and enters again a fee leg before its thirty days (about 0.12
  KAS a time on 100 KAS).

---

## IR7-12 (low): what the told line and the paper's section 3 claim

- "The same floor either way" (section 3) holds only at 5 %. A facing side's order may ask a counter margin above the
  maintenance (`KpfOrderMatchBehind.sil` 282-308); in a position it is kept for that side, behind a reserve it is "met
  by the gate" and the floor stays 5 %. Say so at the order (founder's question 9).
- In rebuild D the window costs every exit 70 s and serves nothing until step 4. Build it with the window as a market
  number set to nothing until step 4, or say why it comes first.
- The told line says "You cannot close in the first 70 seconds". Under silence a mark makes it 130 s and puts the gain
  beyond the floor behind a day. Say both.

---

## IR6 findings: closed or not

| IR6 | The paper's answer | Closed? |
|---|---|---|
| IR6-1 (critical) | re-priced in the window where members answer; said plainly under silence | **Not closed.** Under silence open, and said. Where members answer: open where no watcher holds half the free coins (IR7-2), members take over 60 s (IR7-4), or the position is held from the dispute (IR7-5); and the re-price note itself breaks the floor (IR7-1) |
| IR6-2 (high) | a close by both pays at most the floor; a net's gain junior | **Closed** for the close by both (P5: A 30, c). The net's rule is not needed and demotes honest sides (IR7-3) |
| IR6-3 (high) | no day; `E` from the landing; newcomer-behind cells refused; merges refused in the window | **Closed**: (a) no day to wait out; (b) the cells refused; (c) `E` governs only the window, and merges inside it are refused. The window has its own leaks (IR7-5) |
| IR6-4 (high) | first parts up to `K` x floor, paid as due | **Partly.** (a) closed in the first tier; open in the second tier where `K` is pinned at 1 (IR7-6) and among juniors (IR7-3). (b) first parts paid as due, but a leg held open holds a part of each, and the second tier still waits for every row |
| IR6-5 (medium) | `max(mmr, 5 %)` and the loop's limit | **Closed** (principle 8's equality only at 5 %: IR7-12) |
| IR6-6 (medium) | capital restated | **Closed, with corrections**: 61 pays every side only by a call that ends the book; 82 to go on (paper 85.3) |
| IR6-7 (medium) | the fee's thirty days in the floor | **Closed** for thirty days (IR7-11) |
| IR6-8 (medium) | twelve honest costs listed | **Partly**: missing the takers' stake judged at the grid's lag (IR7-7), the call at the first winner of a set-off book at 61, anyone's net making a gain junior (IR7-3), the freeze by a junior (IR7-9) |
| IR6-9 (medium) | the third default adopted | **Adopted**, but a mark is free under silence and juniors are first come (IR7-3) |
| IR6-10 (low) | `F` reset, `back`, senior against senior, 36..69, kind 35 | **Partly**: 36..69 is a constant root, not zeros; 18..27 is `owed2` in the model; the withdrawal asks that R owe nothing (IR7-9, IR7-10) |
| IR6-11 (low) | every estimate at four times | **Closed** |
| IR6-12 (low) | no coin of a side behind in the position | **Closed**; the stake from R' puts a reserve into the answer (IR7-10) |

---

## Recomputed numbers

All (c) by the model unless marked; the reference terms of `ECONOMICS-AS-BUILT.md` (maintenance 5 %, gate 5.5 % of a
row's net and 3.13 % of its gross, 1 KAS a position of which 0.8 comes into R, R's own 1 KAS).

**Table 1. `ir2_3`'s book (R 100; A long 10 at 10, floor 5, owed 30 at 13).**

| Path | Paper | Here |
|---|---|---|
| P1 silent, undisputed | A 30, C 71.6 | A 30, C 71.6 |
| P1 silent, disputed, A within the day | A 30, C 71.6 | A 30, C 71.6; **A 5** where B marked A's entry |
| P1 silent, undisputed, A marked | (not run) | **A 5**, C 96.6 |
| P4 one unit at 1,900, silent | A 5.08 / 6.6 | A 5.08 / 6.6 |
| P4 answered off, its note applied after a reset | (not run) | `F` 0 with 50 of honest floors open (IR7-1) |
| A liar at the limit, silent | (not run) | A 30, L 71.6; with idle floors (`K` 1): **A 11.83**, L 91.37 |
| At-market colluder pair, answering | (not run) | A 10 of 10 at a 10 % move; **A 14.28** of 30 at 30 % |
| A's two legs merged and netted by a stranger | (not run) | 11.5 at once, 18.5 junior |

**Table 2. Ten facing sides of 100 KAS, R at its gate 86.3, a 10 % move.**

| Case | Paper | Here | With IR7-3's change |
|---|---|---|---|
| No attack | 9.43 | 9.43 | 9.43 |
| The owner gives its free coins first, silent | 5.88 | 5.88 | 5.88 |
| All ten marked, silent | | first come: 10 x 8, 9.3, 5 | 9.43 |
| All ten marked, a liar first | 9.43 | 5 each (liar 49.3) | 9.43 (liar 9.43) |

**Table 3. Capital, ten legs of 100 KAS, a 10 % move** (+11 KAS in every reserve column: 1 KAS a position and R's own).

| | (A) enter | (B) pay every side, R called | (B) pay every side, R not called |
|---|---|---|---|
| One-sided | 97.3 (the gate binds) | 103 | 103 |
| Set off within one market | 61 (the floors bind) | 61: called at the first winner; every position then closed by anyone | **82** (paper 85.3) |
| As built (behind) | 97.3 / 42.3 | | 103 / 57 |
| Margins in positions | 50 | | 100 |

At 71 KAS (60 in R) the set-off book is called at the third winner; at 81 at the fifth; from 82 not at all (c:
R must hold `50 + 4.2 k` at the k-th winner, 71 at the fifth).

**Table 4. Bonds, deterrence and gift rates.**

| Item | Number |
|---|---|
| Dispute bond for the largest off-market leg | half of R's free coins (42.9; 500; 5,000 KAS at 85.8; 1,000; 10,000 free) |
| `p*` one unit at 1,900 (high entry) | 0.67 (paper) |
| `p*` R short 10 at 1, market 10 (low entry) | 0.997 |
| Spread rounds, 10 bp, floor 5 % | 2 % a round; half in 34 rounds, 40 minutes |
| Spread rounds, 12.5 bp | 2.5 % a round; half in 27 rounds, 32 minutes |
| Fee at the cap | 75 % of free coins in thirty days |
| Holding a position from the dispute by a statement dated ahead | 0.2 KAS a round (low entry); 19 KAS (one unit at 1,900) |

**Table 5. Sizes** (m: `contracts/artifacts/either/manifest.json`, `DESIGN-IR-CORRECTIONS.md`; growth c from the paper's
section 5).

| Item | Now | Paper's reading | Four times |
|---|---|---|---|
| The library (29 scripts) | 76,535 bytes | 84,767 to 89,267 | 95,547 to 100,047 |
| `KpfResApplyLeftFeeBilateral` | 7,739 | 8,439 | 10,539 |
| `KpfResApplyLeftManyBilateral` | 6,229 | 6,869 | 8,789 |
| `KpfResCallPayBilateral` | 2,181 | 2,601 | 3,861 |
| A note of one leg applied | 5,988 bytes (m) | | about 8,150 |
| A note of two legs applied | 8,445 bytes (m) | | about 11,000 |
| A match of two sides behind | 15,246 bytes, transient 60,984 (m) | | about 16,370, transient about 65,500 of 100,000 |

---

## Capital and usability, plainly

**The reserve's owner.** At entry a reserve now costs more than margins in positions in every book: 97.3 against 50
one-sided, 61 against 50 set off. It saves only to pay a set-off book in one market after a move: 61 against 100 where
the first winner calls R and every position of R is then closed by anyone (the book ends), 82 against 100 to go on. A
reserve at its floors is one gain beyond a floor away from a call. A hedge needs fresh coins for its own floor. The
owner withdraws nothing while any junior is unpaid (IR7-9), and nothing while a short leg is open (the keep, as built).

**An honest facing side, against margins in positions** (principle 8's other way):

- **Cover.** In a position, the side's gain is kept up to the counter margin it asked, at any rate it chose. Behind a
  reserve, only the floor (5 %) is kept; beyond it, what is free when the side closes, which the owner may give away
  (IR7-8); in a call, a first part of `K` x floor.
- **Time.** No exit in the first 70 s (130 s where marked). A close by both pays at most the floor; more needs a statement
  (75 s and a bond of a fifth of the gain). A net's gain beyond the floors waits a day, even where a stranger netted it
  (IR7-3).
- **Risk at entry.** Half the floor at stake on every take of a reserve's order, judged against the grid time before the
  landing (IR7-7).
- **Shared fate.** One claim R cannot cover calls it, and every position of R, honest ones included, is closed by anyone.

**Against a venue with cross margin** (e). A venue asks margin on the net of a market: a book set off within one market
asks little beyond a small charge on the gross; the one-sided book of 1,000 KAS asks its initial rate, about 50 to 100
KAS at 20 to 10 times. It marks every position after every fill, so every accrued gain is backed, a gain is margin at
once, and an exit is open at any time. Here: 61 for the set-off book, 97.3 one-sided (no more than about 11.6 times);
no gain of the reserve counted for anything until its leg ends; only the floor backed without trusting the owner;
legs in several markets summed row by row, one market's move taken for the others.

---

## Feasibility

- **Stack** (of 244; m before, e after). The merges are the nearest: 188 and 197, plus the window for both positions, two
  marks and the later `E` (about six to ten items): about 195 to 210. The payers (125 to 130) gain the floors of up to
  six legs, `F`, `J`, `K`, `A1`, `A2`, the kind and the claim's floor: about 150 to 165. The call's pay (134), two tiers
  as due and juniors last: about 160 to 170. The takes (157, 164), the floor, `F` and coins added: about 170 to 180. None
  is at 244 by this reading; the merge with a fee stays the first to measure.
- **Mass.** The heaviest transaction stays the match of two sides behind (about 16,370 bytes at four times, transient
  about 65,500 of a standard transaction's 100,000). The fee payer's transaction with six fee legs is about 13,000 to
  14,000 bytes (e: the script at four times, the one-leg payer's 2,121 bytes beside its script, six legs of 129),
  transient about 54,000. The entry answer with its citation is about 10,500 to 12,000 bytes, about
  12,000 to 13,700 where it spends R' for the stake (IR7-10). The library's genesis about 446,700 of a block's 500,000
  storage mass (the paper's, c).
- **The rule most at risk of not fitting** is the call's pay, by arithmetic, not by stack: `KpfResCallPayBilateral`
  grows from 2,181 to about 3,861 bytes at four times, and each of `a1 x W'`, `K x F` and `A1 + K F` needs the split units
  of lines 155-167 and a cap on `K`, or it overflows (IR7-10). With IR7-3's and IR7-6's changes the same two-part rule
  runs for juniors and for the second tier: one more number in the ledger, which has no free byte left at 36..69 once
  `J`, `K`, `A1` and `A2` fill it (`K` fits in 4 bytes; pack it, or widen the ledger, which is every reader). Second at
  risk: IR7-1's fix, which brings the position into the re-price note's transaction (about +400 bytes, e).

---

## Verdict

**Rebuild D can be built**: each leg's floor, `F` and its invariant, the close by both at the floor, the newcomer-behind
cells refused, the call's first parts up to `K` x floor paid as due. It gives, in both worlds and without trusting the
owner, the floor and the side's own margin, and in a call a first part of `K` x floor. That is a real gain over as built
(A at least 5.08 against 1.6 in `ir2_3`'s book), and it is the promise to tell.

**Build D with these changes:**
1. Juniors paid as a call's claims are (first part, then by floor), never first come; a net senior unless a leg is
   marked (IR7-3, 1 and 2).
2. The second tier by floor weight, capped by ask; `K` capped and the products split (IR7-6, IR7-10).
3. A hedge that brings its own floor passes whatever `J` is; a junior's rest ends at a call's end (IR7-9).
4. The window's statement test by a coin's landing; no addition inside the window; or the window left at nothing until
   step 4 (IR7-5 (a) and (b), IR7-12).
5. The ledger's 36..69 and 18..27 checked and the opening changed (IR7-10).
6. The summary table and the told line restated: the floor, its first part in a call, the 130 s and the day of a mark,
   the fee's thirty days, the 5 % whatever the side asked (IR7-8, IR7-11, IR7-12).

The model of step 1 should run what this review ran: re-price notes applied late, marks by the owner, nets by strangers,
idle floors before a call, a colluder pair at the market.

**Step 4, the entry dispute, should not be built as written.** Before it: the re-price fixed in order (IR7-1); a fixed
disputer's bond and a disputer paid when right (IR7-2); the point's period and the window as market numbers sized from
W3 (IR7-4); the entry judged for both reserves at once (IR7-5 (c)); the two grid times and a stake that grows with the
gap (IR7-7). With those, it closes IR6-1 where members answer in time and a watcher disputes; under silence it still
does not, as the paper says.
