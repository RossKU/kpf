# Step 2 of the whole design: several legs between the same two, one margin a side (on paper)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: step 2 of `DESIGN-WHOLE.md` (WHOLE) Part 5 as its last two sections hold (3 December 2026), and only it:
`DESIGN-BILATERAL-REST.md` (REST) Part 1 in the form its review narrowed (R2, R3, R6, R7; R4 by the founder's
decision 2), with the two items `DESIGN-BILATERAL-STEP2.md` (STEP2) 16 gave this matter. On paper; read by no
reviewer; nothing built or run; feature `bilateral`, testnet-10 alone. **CHOSEN HERE** marks a choice with its reason.
STEP1 and HARDENING are `DESIGN-BILATERAL-STEP1.md` and `DESIGN-STEP1-HARDENING.md`; later sections hold over earlier.

## 0. What is built, and what it rests on

| Script | | Its one operation | Who signs | Bytes now; after (estimate) |
|---|---|---|---|---|
| `KpfBiMerge` | new | two positions of the same two keys made one (3.2) | nobody | about 3,000 |
| `KpfBiNet` | new | two legs of one market in one position set off or merged (3.3) | nobody | about 2,700 |
| `KpfOrderPlace` | changed | an order says whether it may be merged across markets: its way 3 or 4 (3.1) | its owner | 842; 846 |
| `KpfOrderMatch` | changed | the two orders' marks into the position; a dispute period of 600 DAA at the least | nobody | 2,996; about 3,060 |
| `KpfBiState` | changed | the bond's floor of the counter margin asked of the stater (T29-12); a withdrawal names no leg | the stater | 1,960; about 1,960 |
| `KpfBiAnswerWithdraw` | changed | the count against the rows; a withdrawal that leaves the other side to be liquidated is wrong | nobody | 1,979; about 2,150 |
| `KpfBiAnswerClose` | changed | an end of the whole of n legs; a liquidation's fee bounded as R6 measured (3.5) | nobody | 2,412; about 2,900 |
| `KpfOrderCancel`, `KpfBiDeposit`, `KpfBiCloseBoth`, `KpfBiHandOver`, `KpfBiAnswerPrice` | as built | (3.4) | | 1,370; 549; 420; 678; 1,599 |

The generic scripts (`KpfStmtDisputePoint`, `KpfStmtAnswerRow`, `KpfStmtApply`, `KpfStmtVoid`, `KpfPriceCite`, the copies')
serve n legs as they are (3.4). The default build and its library of 75 do not change (STEP1 10, S1).

**Departures from WHOLE Part 5's row for step 2**: no `KpfTAgree2` (3.6); no leg closed or liquidated alone (3.5); no
half to the disputer (8.1); no bond-rate floor of 1,000 (Z11: the founder's, not decided; 8.3); one library (7.2).

**Rules of the reviews this step relies on and does not weaken.**

| Rule | Where | Here |
|---|---|---|
| The form is the length; every range read is asked again, none relying on "a match wrote it" (S2); a forms test that proves something (T28-1); no trust in a fixed part's push bytes (T28-5) | STEP1 1.2, 10, 12 | 2.1 (no new length); 3.2, 3.3 check what they read, legs by place; 6 |
| A registry of its own (tag 28); `keep` (S4); an addition of 0.2 KAS or more (S5) | STEP2 1.1; STEP1 10 | 4; unchanged |
| No liquidation over a statement, a withdrawal below the least payment refused (U1); a side cooldown written when it states (U2 i); a liquidation by the other side's key alone (U2 iii) | STEP2 10 | 3.2 row 5 rests on (i); 3.5 on (iii) |
| Kinds 3 and 4 take a first flag of 1, the entries no more than is held (U3); a due below 0.1 KAS to the other side (U4); a position holding less than its pot answered wrong | STEP2 10; 11, departures 3, 4; 2.7 | 3.5: every end here ends the position; 3.3; 3.2 row 10 |
| The bond: twice the lesser margin (T29-1), no less than twice a counter margin (T29-7), the counter margin asked of the stater (T29-12) | STEP2 13, 14, 16 | 2.2 |
| A hand-over waits for the side's own cooldown and writes it (T29-2); a withdrawal's outputs held when stated (T29-6); a withdrawal that leaves the other side to be liquidated is wrong (R9) | STEP2 13, 14, 16 | 3.2 row 5; 3.4 |
| A statement's time on the grid of 100 DAA; a dispute period of 600 at the least; half of a late or lapsed bond burned (T31-5) | HARDENING; WHOLE "Decided" 3 | 3.4; 3.1; the generic scripts as they are |
| Anyone merges only positions never stated on, each leg checked (R2); with a coin after all four times (R3); across markets as the founder says (R4) | REST, its review | 3.2 |
| The whole liquidated only where the largest leg does not restore (R6); counter margins scaled by what cancels (R7) | REST, its review | 3.5 (R6 not met by its letter: said there); 3.3 |
| The tool merges before it offers (R10); a lie lies of its legs (R11); two prices for one market's two legs are right (R12) | REST, its review | 5.3; 4; 3.4 |
| Only what adds to a pot needs no signature; what splits one needs a price or both (F15, F16); what moves between margins (F18) | `DESIGN-COMMITTEE.md` 8a, lines 956-958 | 3.2, 3.3 |

## 1. What the step gives a user

1. Positions between the same two keys, never stated on, are made one by anybody: legs side by side, pots summed.
2. Within one market always; across markets only where every order behind both said so (the mark: decision 2).
3. Legs of one market are set off or merged by anybody, no price; two that cancel whole end the position at once.
4. Then one floor for a withdrawal, one bond, one close alone, one liquidation, one hand-over: each of the whole.
5. The user's own tool does it after each fill (5.3): one row a counterparty, with nothing signed.
6. The cost: a lie nobody disputes takes all the two keys hold together (4); `--apart` keeps a position out.
7. Not given: legs with different counterparties (an auto top-up or a reserve); a leg that closes or is liquidated alone (3.5).
8. Six legs at the most; the tool keeps one leg a market, so six markets with one counterparty.
9. A hedged book in one pot asks about 6.0 % of worth (1.9 % at a hundred times) against 11.4 (7.4) apart (P5).
10. Z10: that book is of two markets, so it needs the mark, and at a jump one pot pays a winner no more than an auto top-up.

Line 9 is `DESIGN-RESERVE-BEHIND-PAIRS.md`'s review, P5; line 10 WHOLE's Z10 (at its counter margin and a hundred times one
pot pays 40 % at a jump of 5 % and 20 % at 10 %). Line 7: WHOLE Part 7, "One pot or a purse"; and 3.2, row 5.

## 2. The layout

### 2.1 What of the 183 bytes changes

| Bytes | At | Built (forms.md, "An account of two") | In this step |
|---|---|---|---|
| 120..138 | 121, 130 | A's ask (the counter margin B keeps), B's ask (the counter margin A keeps), of one leg | the counter margins of the whole: summed by a merge, scaled down by a set-off (R7) |
| 138..156 | 139, 148 | the prices promised of the one leg | the match's on a position of one leg; on a position a merge wrote, nothing promised: A's 0 and B's `MARGIN_MAX`, carried by a net |
| 156..165 | 157 | the count of legs, 1 | the count, 1 to 6, and 1,000 more where the position may be merged across markets (the mark) |
| 165..183 | 166, 175 | the two side cooldowns | as built; both of nothing means never stated on and never handed on (3.2, row 5) |

The legs live where they did, in the fixed part's chain (forms.md, "The fixed part"; `bilateral.rs` `Bilateral::legs_root`,
397); no list in the moving part. The merge and the net are shown every leg and fold them (`KpfBackedMerge` 146-164); a
statement shows its n rows; a row's answer one leg and the chain before it (`KpfStmtAnswerRow` 219-235).

- **CHOSEN HERE: the mark in the count's number** (`n + 1000 m`, m 0 or 1), because the 183 bytes have no free
  place and a byte more is a new form (STEP1 1.2), and the count is read only by scripts this step changes or adds
  (`KpfBiAnswerWithdraw` and `KpfBiAnswerClose` line 215, the merge, the net), each taking `count % 1000` and `count / 1000`;
  `KpfBiDeposit` (line 113), `KpfBiHandOver` (135) and a withdrawal's end (`KpfBiAnswerWithdraw` 270, bytes 84..183) carry it.
- **CHOSEN HERE: one counter margin a side for the whole**, not one a leg: one a leg is a new length again, and the floor
  of a withdrawal and the bond are of the whole (REST 1.3). A leg's own promise is then not kept apart.
- **CHOSEN HERE: nothing promised on several legs**, because no script of steps 2 to 6 reads a price promised
  (STEP2 2.6), a price is one leg's notion (REST 1.3), and writing it again where a net leaves one leg (REST 1.4)
  costs a net some 200 bytes for no reader. `KpfTOut2` (step 7) is the first reader, of a position of one leg.

### 2.2 The bond's floor (T29-12)

`KpfBiState` 220-227 take twice the greater of the lesser margin and the LESSER counter margin. As STEP2 16 asks, the
floor becomes the counter margin asked of the stater (`who2`, line 175): where A states (its withdrawal or close, its liquidation of B)
the one A keeps, at 130; where B states, at 121. A stater posts twice the rate of what it agreed to bring, a
disputer (who posts the stater's bond: `KpfStmtDisputePoint` 142-143) twice the rate of its own ask at the most. Lines
222-223 become one read; of n legs the counter margins are the summed ones, and a set-off lowers both (3.3).

### 2.3 The most legs: six

**Six, as REST 1.5 chose.** What binds, by the patterns' own sizes:

| | What | At six | Binds? |
|---|---|---|---|
| Loops | a script that reads every leg is unrolled to its most: `KpfBackedMerge`'s loop of six (153-159) is in 1,625 bytes, `KpfBackedNet`'s (241-248) in 2,190; the merge's body (a chain, a turn, a bound, a head) is about 150 bytes a leg | some 900 of the merge's 3,000 | **yes**: each leg past six is about 150 bytes in every merge and net, and 111 of its arguments |
| Rows | a statement says 116 + 112n bytes and each answer shows them (forms.md) | 788 bytes; a price answered about 8.6 kB | yes, with the loops |
| Sums (F58) | a leg's worth at its limit is at most `MARGIN_MAX` = 2^60 - 1 (`thin.rs` `leg_size_ok`, 1243); the withdrawal's end adds A's margin and A's gain and takes it from the pot unclamped (`KpfBiAnswerWithdraw` 220-223), so n legs and a pot P fit 2^63 - 1 where n + P / `MARGIN_MAX` is at most 8 | a pot of up to twice `MARGIN_MAX`, 2.3 x 10^10 KAS, four fifths of all KAS there will be | no: seven still leave one `MARGIN_MAX` (F58's 17 legs were at half their limit: `REVIEW-T1b.md` 3954-3955) |
| Stack | a trace is one byte string whatever n; the twins' deepest runs were 106 to 118 of 244 (STEP2 11); a loop's locals are its own | unchanged | no |

**CHOSEN HERE: six, because** the carried loops compile at six (`backed.rs` `C_LEGS_MAX`, line 132), F58 then
needs no check of a sum in any script, and each leg more is paid in every merge, net and answer.

## 3. The operations

### 3.1 The mark, at the order and at the match

An order's `way` (forms.md, "An order of two") is 1 long or 2 short; **3 is a long and 4 a short that may be
merged across markets**. The order's state keeps its form; `push8(way)` carries the mark.

| Script | Change | Lines |
|---|---|---|
| `KpfOrderPlace` | the way 1 to 4 | 122 |
| `KpfOrderCancel` | none: it hashes the way it is shown | 87-92 |
| `KpfOrderMatch` | one argument more, `g` from 0 to 3 (the long's mark, and twice the short's): the long's state hashed at way `1 + 2 (g % 2)`, the short's at `2 + 2 (g / 2)`, `g` itself 0 to 3; each rest written with its own way; the position's count written `1 + 1000 (g / 3)`, marked only where both are | 147-148; 276, 289; 266 |
| `KpfOrderMatch` | a dispute period below 600 DAA refused (decision 3; HARDENING A.1's constant for bilateral positions) | 201 |

- **CHOSEN HERE: the way, because** it changes `KpfOrderPlace` by one line and `KpfOrderCancel` not at all. Options: a field
  of its own after `end` (three scripts and the order's layout change); the template's terms, as WHOLE Part 6, 1
  had it: both orders of a match hash one template, so marked and unmarked orders would never match (the book in
  two), and positions of one market of different marks would be of different terms (N8: never merged). That
  answers WHOLE's "Not known" 3: the terms are the wrong place.
- **The stack.** `KpfOrderMatch` asked 245 of 244 and was written again in blocks (STEP1 11); a 25th argument may pass
  244. If the compiler refuses it, the ways are computed inside the block of 146-149 and inside each rest's, and
  the periods' block (196-205) moves into the template's; `legs_match_mark` pins the count and the size.
- **An order without the mark is never merged across markets.** Only the match writes a mark of 1, and only
  where `g` is 3; a merge writes the lesser of two marks (3.2); a net, a withdrawal (`KpfBiState` 254, `KpfBiAnswerWithdraw`
  270), an addition and a hand-over carry bytes 84..183 as they were. No script writes a 1 where a 0 was.
- **The tool.** `order place` marks by default (WHOLE Part 6, 1, as decided); `--market-only` writes way 1 or 2;
  `--apart` places from a key of its own (4). Before the order is placed it says which (WHOLE 4.7): "its position
  will be one margin with everything this key holds with whoever fills it, in this market [in every market]".

### 3.2 The merge

`KpfBiMerge.merge(who, ageb, slotLen, terms, legs1, moving1, legs2, moving2, f)`: nobody signs; the sender's
coins pay the fees and the copy's 0.002 KAS; no tip (a position has no field to pay one from: REST 1.3).

| | Asked, and refused otherwise | Why |
|---|---|---|
| 1 | X1 at `who[0]`, X2 at `who[1] = who[2]`, two different inputs of one id; no other input under it, and one output | the book (`DESIGN-COMMITTEE.md` 8a, 819-839); T29-3 |
| 2 | each state the slot's, hashed with `terms` and the chain of its legs shown (`legs1`, `legs2`: 111 bytes a leg, as many as its count says) | `KpfBackedMerge` 136-164; S2 |
| 3 | the same two keys, in the same places or the other way round; the other way, X2 is read turned: its sides swapped, each leg's way 3 - way | F9 (`DESIGN-COMMITTEE.md` 868); the match writes A as the long, so opposite positions of two keys stand the other way |
| 4 | bytes 93..120 equal (max delay, dispute period, bond rate); one terms (both states hashed with the one shown) | N8; REST 1.3 |
| 5 | **all four side cooldowns (166 and 175 of each) nothing** | R2. A statement binds the position with its stater's side cooldown written (`KpfBiState` 233), at least 2,400 at a period of 600, and every end gives that position back (STEP2 13); a hand-over writes the side's (`KpfBiHandOver` 135). Only a match writes a side cooldown of nothing; a merge, a net and an addition carry it |
| 6 | an input `f` landed at or after both position cooldowns; the position cooldown written the later of the two and of each input's landing and the max delay | N1, F104: `KpfBackedNet` `timeOf` (98-109) for each. **R3 holds by row 5**: every coin landed after side cooldowns of nothing |
| 7 | every leg of both: a scale from 1 to `SCALE_MAX`, a limit and a size above nothing, `size / scale <= MARGIN_MAX / limit - 1`; way 1 or 2; an entry from 1 to its limit | R2; F56 (`ARCHITECTURE-CLEARING.md` 236); `thin.rs` `leg_size_ok` 1243, `leg_kind_ok` 1237 without options |
| 8 | each count from 1, the two together no more than six; each mark 0 or 1 | 2.3 |
| 9 | **one market** (every leg's bytes 0..84, its market, committee, scale and limit, as X1's first leg's) **or both marks** | R4; decision 2 |
| 10 | each input holding at least its two margins | STEP2 2.7 |
| 11 | each summed margin no more than `MARGIN_MAX` | `KpfBackedMerge` 172-173; F58's room (2.3) |
| 12 | the output at X1's slot, the position below, holding at least what both inputs held; the copy goes on | REST 1.3 |

| Of the one position | Is |
|---|---|
| keys, max delay, dispute period, bond rate | X1's (row 4) |
| legs (the root) | X1's, then X2's, turned where row 3 turns them, each with its own size, way and entry |
| each margin; each counter margin | the sum, X2's sides swapped where turned |
| the position cooldown; the side cooldowns | row 6; nothing |
| the prices promised | nothing promised (2.1) |
| the count | n1 + n2, and the mark where both positions have it |

- **It asks no price**: no entry is struck again and no coin moves between the margins.
- **What a side is left unpaid never grows.** Write a side's raw due in position i (its margin and its gain at a
  price) as x_i and the pot as p_i: apart it is left `max(0, x1 - p1) + max(0, x2 - p2)` unpaid, together
  `max(0, x1 + x2 - p1 - p2)`, which is no more; it receives less together only where it is itself bust in one of
  them (REST, its review, "What stands": a model of 200,000 random pairs). That is F13, accepted for one market on
  21 November 2026 (`DESIGN-COMMITTEE.md` 846-851) and across markets here only with the mark.
- **A withdrawal's floor** after is of the summed worth and counter margin (`KpfBiAnswerWithdraw` 233-254): no more than the two before.
- **A hold, bounded**: an addition or a hand-over signed over either position is signed again; each merge makes two
  one, at will, none follows a hand-over, and a stranger merges only what the two keys' own orders made.

| Finding of the frozen family (`DESIGN-COMMITTEE.md` 8a) | In this step |
|---|---|
| F11, 862-867: a false position merged is paid from the other's real margin | the bilateral registry (S3) and row 5: only positions never stated on are merged; what is left is section 4 |
| F13, 846-851: a loss carried into another position's margin | by default within one market; across markets only with the mark, said before the order (3.1) |
| F15, 910-914: a position nothing could leave | a position of several legs is closed alone, liquidated, handed on and closed by both, of the whole; a leg alone later (3.5) |
| F16, 936-945: a leg that closes takes its own out of the netting | no leg closes alone in this step |
| F18, 946-955: what moved between margins escaped through a replacement | no script of this step replaces a side by its counter margins (`KpfBiHandOver` hands the margin on; `KpfTOut2` is step 7, with R5); a net scales counter margins down by what cancels and raises none |

### 3.3 The set-off and the merge

`KpfBiNet.net(who, ageb, slotLen, terms, legs, moving, ia, ib, ep, f)`: nobody signs. One position, its state the
slot's with all its legs shown (2 to 6), `0 <= ia < ib < n`, the two legs of one head (bytes 0..84), each of way 1
or 2; `f` and the position cooldown as row 6 of the merge; held at least its pot; not under a statement (by its state).

| The two legs | Become | Coins | Counter margins |
|---|---|---|---|
| the same way | one leg at `ia`'s place of the summed size S (held to its bound, as `KpfBackedNet` 156-158) at `ep`, the greatest price with `worth(S, ep) <= w < worth(S, ep + 1)`, w the two at their entries; `ib`'s left out | r = w - worth(S, ep) moves from A's margin to B's where A is long, from B's to A's where A is short (`KpfTMerge`, `DESIGN-COMMITTEE.md` 853-857) | as they were |
| opposite ways, sizes that differ | the larger less u, the smaller's size, at its own entry and place; the other left out | m = worth(u, es) - worth(u, el) moves from B's margin to A's (el the entry of the leg A holds long, es the short's); a loss the other way | both scaled (R7) |
| opposite, the same size, other legs stay | both left out, the count two less | m, as above | both scaled |
| opposite, the same size, the only two legs | **the position ends**: nothing under the id; A's margin after m paid at `outputs.length - 1 - 4j`, B's at the one before, each from 0.1 KAS, a due below it added to the other's (U4); what the position holds beyond its pot is the sender's (STEP2 2.7) | m | |

- **No price; the rounding.** `worth` is the trace's own floor (`KpfOrderMatch` 221; `KpfStmtAnswerRow`'s `quoteAt`): m is
  exact at the entries, and at any other price a side's worth before and after differ by a sompi at most, either
  way, which nobody chooses (a net costs fees far above it: STEP1 3.4). A merge's r goes to whom it disfavours.
- **R7.** W is the worth of all the legs at their entries before the net; cancel is `worth(u, el) + worth(u, es)`,
  no more than W. The share `s = floor(cancel x 10,000 / W)` is computed on cancel and W each divided by
  `k = W / 2^49 + 1`, so that no product passes 64 bits; each counter margin c becomes `c - floor(c s / 10,000)` by the split
  product of `KpfBiAnswerWithdraw` 234, rounded toward the side that asked it. A W of nothing leaves them.
- **Refused below nothing**, as REST 1.4: a clamp would forgive a debt that other legs' gains might pay. **CHOSEN
  HERE: not refused below its counter margin, because** a withdrawal's floor and a liquidation's threshold read a side's due (its margin
  and its gain at the prices stated), which a net leaves as it was to a sompi; a margin below its counter margin is where
  every losing side stands; and the refusal would keep the counter margins unscaled (R7's hostage) where the move is a loss.
- The tool nets opposite legs first, then the same way, until one leg a market.

### 3.4 What every existing script reads of n legs

| Script | What holds the count to 1 today | What it becomes | Bytes after; stack of 244 |
|---|---|---|---|
| `KpfBiState` | nothing: it never reads 157; a withdrawal's first entry is built from the last row (241-254) and carries 84..183 | T29-12 in 222-223 (2.2); a withdrawal with a leg named (`said` 16..24 not nothing) refused when stated, as it is always wrong at its end (`KpfBiAnswerWithdraw` 211; T29-6's rule); kinds 3 and 4 as built (U3) | about 1,960; 106 measured, no local more |
| `KpfBiAnswerWithdraw` | 215: `count != 1` | `count % 1000 != n`, n the trace's rows; R9 (below) | about 2,150; about 115 |
| `KpfBiAnswerClose` | 215 and 216: a count of 1, the leg named 1 | the count against the rows; the leg named 1 where n is 1 and 0 (the whole) where n is more (REST 1.5); the fee's base the greater of the two sides' worth in the LAST row (202-205), where 229-238 read the first; R6's bound (3.5) | about 2,900; about 125 |
| `KpfBiAnswerPrice` | nothing: row i and leg i (186-200), the leg's committee and market (225) | none | 1,599; 111 |
| `KpfStmtAnswerRow` (generic) | nothing: row i from row i - 1 and leg i (208-344); only a leg named is checked against `said` (262-286) | none: with the leg named 0 no row leaves, and the second chain, all legs struck, is read by no end of the whole | 2,694 |
| `KpfBiHandOver` | nothing: the fixed part as a hash (79, 135) | none: a side of n legs is handed on whole, the summed counter margins with it | 678; 40 |
| `KpfBiDeposit`, `KpfBiCloseBoth` | nothing (STEP1 5: "any number of legs") | none | 549; 420 |
| `KpfStmtDisputePoint`, `KpfStmtApply`, `KpfStmtVoid` | nothing: a statement as its hashes | none | as built |

The stack does not grow with n (the end twins read the last rows at fixed places; a loop's locals are its own);
the changes add at most six locals to runs measured at 106 to 118, and the compiler refuses past 244 (STEP2 11).

- **R9, the withdrawal that leaves the other side to be liquidated** (STEP2 16): after `KpfBiAnswerWithdraw` 263, the other side's
  due at the prices stated (the pot less the withdrawing side's due, as 247 computes it) below its maintenance at the rate
  less the tolerance, rounded up, with what it keeps whole (the liquidation's own test, `KpfBiAnswerClose` 277-280, 299) makes
  the withdrawal wrong. The withdrawing side liquidates it instead (U2 iii). `position withdraw`'s refusal (STEP2 14) stays.
- **A withdrawal over n legs** is of the whole: the floor of the summed worth (REST 1.5). Two legs of one market not set
  off may be stated at two prices, each within the tolerance: that is right (R12), and the tool nets before it
  states. Every leg's price is of one `t0` on the grid (HARDENING), each answered against its own committee and
  market (`KpfBiAnswerPrice` 225-228): a position of two markets is answered by two price notes of one grid time.

### 3.5 A step of one leg: not in this step (R6)

R6 asks that the whole be liquidated only where liquidating the largest leg would leave the side below its maintenance.
That presupposes a partial liquidation: a statement naming leg k of n with the position going on, its first entry held
when stated (REST 1.6). Options:

| | Option | Costs | Leaves |
|---|---|---|---|
| a | REST 1.6 here: kinds 3 and 4 with a first entry of flag 0 held when stated, a branch where legs stay in `KpfBiAnswerClose`, and R6's refusal | a second exception to U3 after T29-6; `KpfBiState` about 2,450, `KpfBiAnswerClose` about 3,200; and R6 with U2 (i) bars a winner that is made to liquidate one leg from stating again, a second liquidation among it, for two lives while the price moves (about 260 s at 100 and 600 DAA) | nothing of R6 |
| b | the whole only; R6's measured harm on the fee bounded: a liquidation of the whole pays the liquidation rate of its largest leg's worth where liquidating that leg alone would have left the side at or above its maintenance less the tolerance, and of the summed worth where not | about 500 bytes in `KpfBiAnswerClose` (a loop of six over the rows) | the loser's other legs closed at the liquidator's prices within the tolerance |
| c | the whole only, the fee of the summed worth (REST 1.5) | none | all of R6's harm: up to six times the fee |

**CHOSEN HERE: (b), because** a partial liquidation is the leg that closes alone (one branch for kinds 3 and 4), which
this step does not give; the winner's two lives under (a) need their own design; and (b) computes R6's own
predicate, which the later step turns from a fee into a refusal. In `KpfBiAnswerClose`: a leg's worth is its row's less
the row before's, the greater of the two sides' (229-238 read so); `fee1` the liquidation rate of the largest, at
most the side's margin; where the side's due less `fee1` stands at or above the maintenance less the tolerance of
the summed worth less that leg's (and what it keeps whole), the fee is `fee1`, else as built; of one leg, as built.
**Said as it is: R6 is not met by its letter in this step.**

### 3.6 A leg added by both: not in this step

`KpfTAgree2` (REST 1.2) would add a leg at a price two agree, lower counter margins beyond R7, mark positions whose orders
lacked it, and strike by both (WHOLE 2.5). **CHOSEN HERE: not now, because** everything this step promises comes
from orders, the match, the merge and the net with no second signature, none of those uses is its promise, and a
writer of any legs under two keys is one more that row 5 must be read against (WHOLE, the last reader's seventh
place). It goes with step 6, whose fallback close settles at the last strike.

## 4. What a false statement nobody disputes can now take

| | Before this step | After it |
|---|---|---|
| What it takes | all the margin of the side that does not watch, in the one position stated on (STEP2 14) | the same of the one position stated on, which by the tool's default holds all the two keys held together when it was stated: every market with the mark, the one market without |
| What it writes | that position's legs struck again at any entries, or a root nobody opens (T29-9; R11) | the same, of all its legs |
| What it reaches later | nothing | nothing: the lie writes its stater's side cooldown, so that position is merged by nobody again (row 5), and later positions of the two merge among themselves. R2's "one lapse poisons the key for good" is closed by the script |

**The limit, as it is: a side that does not watch, or leaves its keys with nobody who does, loses everything it
holds with that counterparty under that key**: STEP2 14's "an account of two is watched", over all the positions
merged. Under a bilateral registry a position is written only by a match of both keys' orders, a merge or a net of
such, a hand-over both sign, or a statement either could dispute (STEP2 1.3); nothing after a lie reaches into it.

- **After a lie nobody disputed** (applied, and wrong by its rebuild: HARDENING, "The tool", `rebuilt_wrong`) the tool
  says "move to a new key" (WHOLE 4.7) and places nothing more from that key (R2's tool rule, kept; row 5 now holds
  what it protected). **`--apart`**: an order from a key of its own, derived and kept by the tool; anyone merges
  only positions of the same two keys, so another key is apart whatever anyone sends. `--market-only` keeps the
  other markets out of reach, not its own.

## 5. The Rust side (feature `bilateral`)

### 5.1 The model, `crates/kpf-protocol/src/bilateral.rs`

- `MARK = 1_000`, `BILATERAL_LEGS_MAX = 6` (for `thin.rs` `LEGS_MAX`, 1028, in `Bilateral::check`), `BILATERAL_DISPUTE_MIN = 600`.
- `BilateralOrder`: a way 1 to 4, `side_way()`, `marked()`; `bilateral_match` writes the position's mark where both, refuses a
  period below 600, writes each rest with its way. `Bilateral` gains `mark: bool`; `moving()` writes `count + MARK *
  mark`; `from_parts` splits them; `check` asks one to six legs, the count the legs', a mark of 0 or 1.
- `Bilateral::turned()`; `Bilateral::merge(&self, x2, landed1, landed2, f_landed) -> Result<Bilateral>` and `merge_refusal(...)`,
  refusing 3.2's rows one by one, each with its reason.
- `Bilateral::net(ia, ib, ep, landed, f_landed) -> Result<BilateralNet>`, `BilateralNet::{Goes(Bilateral), Ends { pay_a, pay_b, to_sender }}`;
  `merge_entry(sa, ea, sb, eb, scale) -> (ep, r)`; `scaled(c, cancel, w)`.
- `two_bond(a_margin, b_margin, stater_counter_margin, rate)` (T29-12); `Bilateral::ended` of n legs (the leg named 0 or 1, the
  fee of 3.5); `Bilateral::take_end_right` with R9; `change_refusal` refusing a withdrawal that names a leg.
- `unpaid(side, accounts, prices)`, what a side is left unpaid, for 6's property.

### 5.2 Builders, `crates/kpf-protocol/src/bilateral_build.rs`; the list, `bilateral_artifacts.rs`

`bilateral_merge(lib, x1, x2, script, p) -> (OBuilt, Bilateral)` and `bilateral_merge_as` (any outputs, for the refusals);
`bilateral_net(lib, x, script, ia, ib, p) -> (OBuilt, BilateralNet)` and `bilateral_net_as`; `bilateral_match` with the orders' ways;
`merges_of(accounts, key)` (the pairs of a folder the script takes, oldest first) and `nets_of(account)`.
`BILATERAL` grows from ten to twelve; `bilateral_lib_names()` is the 75 and the twelve (7.2).

### 5.3 Commands, `crates/kpf-cli/src/bilateral_cmds.rs`

```
  order place   ... [--market-only] [--apart]   the mark by default (way 3 or 4), said before the order is placed
  position merge  --position FILE --position FILE    anyone: two positions of the same two keys made one
  leg net     --position FILE [--legs I,J]      anyone: two legs of one market set off or merged (the first pair)
  executor run   --keys K[,K] [--jobs merge,net,dispute,answer,apply] [--loop SECONDS]   every position of its keys
  two-positions --keys K                       one row a counterparty: a leg a market, both margins, the floor
  position withdraw | position close | position liquidate   as built, of n legs: a price a market, all of one grid time
```

**What the user's tool does by itself.** Each pass of `executor run` merges, for every counterparty of its keys, the
two oldest positions the script takes, one transaction a pair, again a max delay later, until one position a
counterparty (a second where six legs are full), then nets legs of one market, opposite ways first, funded by
`--funder` (fees and 0.002 KAS). Either side's tool may send it; the later is refused at the node for a spent
input. Nothing it is handing on is merged, and from step 3 it merges before it offers (R10).

## 6. Tests at the engine and at the command line

In `crates/kpf-protocol/tests/bilateral_legs.rs` and `crates/kpf-cli/tests/bilateral3_cli.rs`; every refusal at its edge, a
sompi or a DAA either side, by the model and by the engine.

- `legs_order_way`: ways 1 to 4 placed, 0 and 5 refused; ways 3 and 4 taken off and ended by `KpfOrderCancel`.
- `legs_match_mark`: the four pairs of marks: the position marked only where both are, each rest keeping its way,
  to the byte; a `g` that opens neither state refused; a period of 599 refused, 600 taken; 25 arguments pinned.
- `merge_two`: one market, the same way and opposite (turned), both orientations: 3.2's table to the sompi.
- `merge_refused`: each of 3.2's rows broken alone: a third key; each of the four side cooldowns at 1; `f` a block before
  either position cooldown and the time written a DAA off; in either position a leg a unit past its bound, a scale of 0
  and of `SCALE_MAX + 1`, a limit of 0, a way of 3, an entry of 0 and of its limit and one; legs not the root's; a
  count not the legs'; seven legs; a mark of 2; two markets with each of the three pairs short of both marks (taken
  with both); a byte of 93..120; a margin sum a sompi past `MARGIN_MAX`; an input a sompi short of its pot; the
  output a sompi short; a third input or an output more; one input twice; a statement or a point in either place.
- **`merge_never_unpaid`**: the property "what a side is left unpaid never grows by a gather", over 200,000 random
  pairs of positions and prices on the positions the builder writes, 2,000 of them run at the engine; and that a side
  receives less only where it is bust in one of the two.
- `merge_floor_bond`: a withdrawal's floor after is no more than the two before and no less than the summed counter margins;
  the bond is the sums' with the stater's counter margin. `gather_chain`: three positions in two merges, the second a
  block before the position cooldown refused. `merge_after_pass`: a position handed on refused by its side cooldown.
- `merge_lie`: an undisputed false withdrawal on X1, then a merge of X1 refused; a merge, then an undisputed false withdrawal
  on it takes both former margins (the limit, asserted as such).
- `merge_random`: 1,000 random pairs (one to five legs, both orientations, marks, markets): the engine takes what
  the model takes, and each taken one changed by a byte is refused.
- `net_merge`, `net_setoff`: 4,000 random pairs each: `ep` and r, or u and m, to the sompi; each side's worth before
  and after within a sompi at 40 prices, its sign asserted. `net_ends`: the only two legs cancel: two payments at
  their places, U4's fold, nothing under the id. `net_counter_margins`: R7 to the sompi, toward the asker; W of nothing.
- `net_refused`: legs of two heads, a way of 3, `ia = ib`, `ib` past the count, `ep` a unit off either way, the
  merged size a unit past its bound, a margin a sompi below nothing, the position cooldown, an output more.
- `legs_bond_stater`: B asked 20 KAS of A and A 5 of B: A states for twice the rate of 20, B of 5; a sompi off
  refused. `legs_take_names_no_leg`: a withdrawal naming leg 1 or 2 refused when stated.
- `legs_take`: three legs of two markets, at the floor of the whole and a sompi past it; `legs_take_leaves_liquidated`:
  R9 at its edge, both sides. `legs_end_whole`: a close alone and a liquidation of three legs (the leg named 0); 1 refused
  there, 0 refused on one leg. `legs_step_fee`: 3.5's bound a sompi either side of the restoring test.
- `legs_count_rows`: n - 1 and n + 1 rows, the count one off: answered wrong. `legs_points`: each of the 2n + 1
  points answered right and wrong at six legs.
- `legs_random`: 1,000 positions of one to six legs, each kind: the model's statement right at every point, and each
  with one number off has a wrong point its script finds.
- `legs_pass_add_both`: a position of three legs added to, handed on and closed by both, nothing else changed.
- `two3_forms_apart`: T28-1's test over the library of 87 with real arguments: the two new scripts stop at their
  type or state shown 138, 171, 180, an order, an anchor, a statement or a point; each of the 75 stops on a 183 of
  three legs where it stopped on one.
- `two3_library`: the 87 pass `bilateral_lib_check` at 8 KAS a copy and are refused at 7 for storage mass; `KpfLibCopy`
  copies the two new; every entry's count and size pinned.
- `two3_cli`, the whole story: (a) A buys 2 from B at 16 and sells 1 to B at 17 in one market; `executor run` merges
  (turned) and sets off: A long 1 at 16, one unit's gain moved to A, the counter margins halved; (b) a sale of the other 1:
  the position ends and both are paid; (c) two fills the same way merged; (d) two markets: `--market-only` positions
  refused by `position merge`, marked ones merged; (e) on a position of three legs a withdrawal, a close alone and, on
  another, a liquidation, each applied: coins in are coins out less the fees and 0.002 KAS a copy.

## 7. Sizes, and the library

### 7.1 Each script and each transaction

Built sizes are pinned (`contracts/artifacts/bilateral/manifest.json`) and measured (STEP2 11, 13); the rest are
estimates, a statement 112 bytes a row more.

| Transaction | Built | One leg | Three | Six |
|---|---|---|---|---|
| a placement; a match | 1,892; 4,483 | 1.9 kB; about 4.55 | | |
| a merge (of two positions) | | | about 4.8 kB | about 5.2 |
| a net | | | about 4.2 kB | about 4.5 |
| a withdrawal, a close, a liquidation stated | 3,407; 3,448 | the same | about 3.65 kB | about 4.0 |
| applied | 2,656 to 2,749 | the same | the same | the same |
| a withdrawal's end answered | 3,582 | about 3.75 kB | about 4.0 | about 4.3 |
| a liquidation's or a close's end answered | 4,016 | about 4.5 kB | about 4.75 | about 5.1 |
| a row answered; a price answered | 4,167; 7,989 | the same | about 4.4; 8.2 | about 4.7; 8.6 |

Against the measure (1 kB good, 3 kB large: WHOLE 4.4), everything here but an addition, a hand-over, a close by
both and a placement is above 3 kB; a merge is the largest new one. Not mended here (matter H).

### 7.2 The library

LIVE-34's genesis of 85 at 7 KAS a copy weighed 491,536 of a block's 500,000 (`LIVE-34.md`, first table); an
output weighs 4 x 10^12 over its value, 5,714 at 7 KAS, so two more are about 503,000 and refused (REST 6.2's "87
is the most at 7" leaves out the genesis's other outputs). At 8 KAS the 87 are about 440,000.

| | Library | A copy | Locked |
|---|---|---|---|
| 1 | the 75 and the twelve (87) | 8 KAS | 696 KAS |
| 2 | its own: the twelve, `KpfStmtDisputePoint`, `KpfStmtAnswerRow`, `KpfStmtApply`, `KpfStmtVoid`, `KpfPriceCite`, `KpfPriceWrite`, `KpfLibCopy`, `KpfFeeSweep`, `KpfFeePay` (21) | 2 to 3 KAS | about 50 KAS |

**CHOSEN HERE: 1, for this step, because** WHOLE 4.3 chose two libraries on REST's review's "a second library
reads the same notes", and `KpfPriceCite` does not: it holds a cited price note's output to its own library's id
(`KpfPriceCite.sil` line 64). A library of its own then needs every price note a citation reads written into it too
(`KpfPriceWrite` beside the committee's attest), which nobody has shown one attest can do for two libraries. Nothing of
this step needs the split, and step 3's three scripts still fit at 8 KAS (90, about 460,000). The library made
before this step (LIVE-34's 85) is worth nothing for it: a new library and a new registry.

## 8. What this step does not do; where to attack; what is open

### 8.1 Not done here, and where

| Not done | Where |
|---|---|
| A leg that closes alone; a partial liquidation; R6 in full | a step after step 3, on its own paper: REST 1.6 with the winner's two lives (3.5) |
| `KpfTAgree2`: a leg added, counter margins lowered, a mark or a strike by both | with step 6 (3.6) |
| The half of a wrong stater's bond to the disputer (WHOLE 2.1, row 4) | step 4, in every answerer of both forms at once: `KpfStmtAnswerRow` is one source in both, and three twins changed alone would leave a liar's own answer of a row point paid |
| The floor of 1,000 on the bond rate; the bilateral library of its own | the founder (8.3, 1); after the price notes (7.2) |
| The book, an offered side, a fill; a hand-over additions do not hold (T29-8); the watch's own feed reading (T29-10) | step 3 |
| Going out of the middle, a liquidation handed on, delegation; options as legs; legs with other counterparties | step 7; a paper of its own; not in this form (an auto top-up or a reserve) |

### 8.2 What a reviewer should attack first

1. **"Never stated on"** (3.2, row 5): any path, of this library or the generic scripts, that leaves a 183 with
   both side cooldowns nothing but a match, a merge or a net.
2. **The turn**: every byte of X2 swapped, each leg's way turned; a turned merge that changes anyone's due.
3. **The mark**: a 1 written where an order said nothing; an unmarked position merged across markets.
4. **The net**: m and r against the trace's floors; R7's division by k; a margin below nothing; an end's places.
5. **R6 by the fee** (3.5): the restoring test against the liquidation's own; a liquidator that gains by it.
6. **R9**: a right withdrawal answered wrong at the tolerance's edge; a stater that cannot then liquidate.
7. **`KpfOrderMatch`'s stack** with a 25th argument (3.1).
8. **Holds by merges** against a hand-over, an addition or a statement being sent (3.2): bounded, or not.
9. **Section 4's limit**: a lie that reaches a position merged after it, by any path.
10. **The count as `n + 1000 m`**: a reader that takes the field whole.

### 8.3 Open questions

1. The floor of 1,000 basis points on the bond rate (WHOLE 2.4, Z11): the founder's; `KpfOrderMatch` line 203.
2. Is R6 by the fee (3.5 b) acceptable until the partial liquidation, the loser's other legs closing at the liquidator's
   prices within the tolerance?
3. Does one attest write a price note into each of two libraries (7.2)? Then a library of its own costs about 50 KAS.
4. A position handed on is merged by nobody (row 5): acceptable, with no field to tell its side cooldown from a stater's?
5. Within one market a marked and an unmarked position merge into an unmarked one: right?
6. The tool's default, the mark: is "may be gathered across markets" what a user means when it says nothing?
7. Should a net that leaves one leg write its prices promised again now, not at step 7?
8. No tip: does a counterparty whose tool never merges leave the other to pay every merge?
9. Should `KpfBiState` also refuse a period below 600, as `KpfStmtState` does (HARDENING A.1)?
10. Should the disputer's half (8.1) come here, with `KpfStmtAnswerRow` changed in both libraries at once?

## The review of this paper, and what it changes (3 December 2026; one reviewer, on paper, with a model of its own; L1 to L10)

**Where this section and the sections above differ, this section holds.** Verdict: step 2 may be built at the
engine with the changes below. Nothing was found that takes a user's coins.

**What stands** (checked at the lines): an account that was stated on carries its stater's time at every end
(the settle, `KpfTPoint`'s lapse and dismissal, `KpfTChangeLate`, both twins' ends), so R2 is closed by the
script and R3 holds; only `KpfTStepEnd2` and `KpfTStepLiq2` read the count among the scripts; no script writes
a mark where none was; "what a side is left unpaid never grows by a gather"; a net's arithmetic is exact at the
entries and within a sompi elsewhere, a set-off removes the smaller leg whole (no grief a unit at a time), and
a net never makes a side one that can be stepped; F58 (no overflow at six legs).

| | | What happens | Changed |
|---|---|---|---|
| **L1** | high | Any statement writes a side's time for good (a right take of 0.1 KAS; a dispute the counterparty lost), and a hand-over does too. With `KpfTAgree2` left out, NOTHING gathers such an account, not even both signatures: a side that took a gain once and later sells finds its two accounts never net: both margins locked until two closes alone, and the counterparty can force it at will. "A close by an opposite order of the same key" fails after the first take | **A gather and a net signed by BOTH keys take accounts of any times** (an entry of each of the two new scripts; the funding coin landed after all four times: R3). **A hand-over's time is told from a stater's**: `KpfTChange2` writes a side's time ODD and `KpfTPass2` keeps the parity it finds, so anyone gathers accounts whose times are nothing or even. Section 1 says so |
| L2 | medium | Scaling the cushions at a set-off (R7) reopens T29-7, whose correction rested on "no cushion moves after the match": long 10 at 10 KAS, 9 sold back, gathered and set off: the cushions fall from 9.5 to 0.5 KAS and a loser's false close stakes 0.20 KAS where it staked 1.90. Asks of different rates are mixed (an ask of 50 % on the leg that stays becomes 17.3 %) | Said as R7's price, with tests of both numbers. The tool takes a side's surplus out after a net that makes its position smaller (what a false close can take is what is left in the account). The lasting answer is the covered form's: a statement's bond of a share of what it pays its stater beyond its own margin: with step 4 |
| L3 | medium | "A hold, bounded" is not bounded: anyone respends the account once a lateness, and accounts to gather are made at will by filling the victim's resting orders and netting them away; there is no floor as an addition's 0.2 KAS; each respend kills a statement, an addition or a hand-over in flight. At a lateness of 100 DAA a stater's window is about 5 s against landings of 4 to 5 | **A gather and a net by nobody's signature move the time at will TWO latenesses on** (an addition one, as built): a stater has a lateness and more between two of them. A test `gather_hold`. Said |
| L4 | medium | The cited note's line is as the author read it: one transaction serves one library. But members sign (committee, market, time, price) with no library, and the table goes on unchanged: the same signatures write a note into a second library by a second transaction (by reading; not at the engine) | The decided two libraries stand as the design. **This step is built in ONE library as an expedient of the testnet** (696 KAS; the split belongs to the last phase), and the builder shows at the engine that one attestation writes a note into two libraries |
| L5 | medium | Zeroing the promised prices at anyone's gather departs from decision 1 of `DESIGN-BILATERAL.md` 13 and was not listed as a departure. Nothing reads them today | **Decided by the author** (it keeps decision 1 where it can be kept): an account of several legs carries the sentinel; **a net that leaves ONE leg writes the two promised prices again** from that leg's entry and the cushions, as a match does; going out of the middle refuses the sentinel |
| L6 | medium | A statement on an account of two markets asks both committees at one grid time: the loser disputes the price point of a committee that did not sign that time, it lapses, and the stepper is barred two lives. The weakest committee holds steps on every leg | Said in the paper and shown by the tool before a marked order is signed |
| L7 | low | "The take's floor is no more than the two before" is false where a side is below its floor in one account (dues 5 and 100 with floors of 10 each: 15 apart, 20 together; 77,354 of 200,000 random pairs) | The claim and its test restricted to a side at or above its floor in both |
| L8 | low | An order's way 3 or 4 is a leg's option code elsewhere (`forms.md`; `KpfTStepRow`): a builder that writes the order's way into the leg makes a marked long a call struck at nothing | **Orders' marked ways are 11 and 12**; the leg stays way 1 or 2 |
| L9 | low | A stranger gathers an unmarked fill of one market into a marked account of that market and so removes the mark | Only accounts of equal marks are gathered |
| L10 | low | Readers that change were not listed: `two.rs` 442, 1020, 1043; `auditT29_two.rs` 635; `two_step1.rs` 1326 (each asserts that a count of two is wrong) | Listed |

**Sizes.** A gather and a net at 4.2 to 5.2 kB break the measure. To be built so: the first account shown as
its LAST leg and the hash of the chain before it (an unmarked account that may be gathered is of one market by
induction; a marked one needs no check of the market); the second account's legs in full; the row of leg
checks dropped (every leg was written by a match or a net within its bound). A gather of an account of one leg
is then about 3 kB whatever the other's size (the reviewer's estimate). A library of 87 at 8 KAS: about
441,000 of a block's 500,000 of storage mass.

**Decided by the author for this step** (under the founder's standing word; each may be said again): the
promised prices as L5; one library as L4; R6 by the fee of the largest leg until a step of one leg exists; six
legs.

**What a user has after this step, to the letter.** Its fills with one counterparty in one market become one
account of one leg by the tool's loop, with one margin a side; in different markets only where both orders
were marked, and then one margin behind all of them. A side that has ever stated on an account (a gain taken
is a statement) gathers that account again only with the other side's signature, or after the account is
closed and opened anew. No market's position leaves a gathered account alone. A lie nobody disputes takes all
that the two hold under that key in that account.

## As built at the engine (read by no reviewer at the engine yet)

Built behind the cargo feature `bilateral`, as the review's section leaves the paper: two new scripts (`KpfBiMerge`,
`KpfBiNet`) and six changed (`KpfOrderPlace`, `KpfOrderMatch`, `KpfBiState`, `KpfBiHandOver`, `KpfBiAnswerWithdraw`,
`KpfBiAnswerClose`), pinned under `contracts/artifacts/bilateral/` by `kpf-artifacts --features bilateral` (its `check` passes with
and without the feature; the default library of 75 and its artifacts unchanged); the model and builders in `bilateral.rs`
and `bilateral_build.rs`; one library of 87 (`bilateral_lib_names`, `BILATERAL` of twelve); the commands in `bilateral_cmds.rs`; the tests in
`kpf-protocol/tests/bilateral_legs.rs` (35 at the engine) and `kpf-cli/tests/bilateral3_cli.rs` (2). The default build is as it was: 956 tests passed, none failed (953 at the commit that counted it, and `auditT31_step1` of fourteen tests since: 956 before this step too); with `--features bilateral` 1,083 passed and none failed (1,046 before: 35 at the engine and 2 at the command line more). `kpf-artifacts check` passes with and without the feature.

| Script | compiled, before | after | arguments | most of the stack a run asked (of 244) |
|---|---|---|---|---|
| `KpfOrderPlace` | 842 | 854 | 15 | 66 |
| `KpfOrderMatch` | 2,996 | 3,061 | 25 | 119 |
| `KpfBiState` | 1,960 | 1,919 | 12 | 110 |
| `KpfBiAnswerWithdraw` | 1,979 | 2,189 | 19 | 116 |
| `KpfBiAnswerClose` | 2,412 | 3,298 | 20 | 122 |
| `KpfBiHandOver` | 678 | 701 | 10 | 41 |
| `KpfBiMerge` | (about 3,000) | 2,336 | 12 | 170 |
| `KpfBiNet` | (about 2,700) | 3,660 | 12 | 147 |

The compiler's own analysis refuses a script that could ask more than 244 places on any path: every one compiled at
its first writing, `KpfOrderMatch` with its 25th argument among them (no block was moved). `KpfBiAnswerClose`'s loop of six
over the rows (3.5 b) is about 730 of its bytes; `KpfBiNet`'s worth of every leg at its entry (R7) about 380.

| Transaction (signed, as the mass calculator counts it) | one leg | three | six | storage mass |
|---|---|---|---|---|
| a placement (marked or not); a match of two marked orders, one rest | 1,904; 4,636 | | | 45,754; 12,678 |
| a merge (the first's legs, the second's) | 4,263 (1 and 1) | 4,263 (3 and 1); 4,486 (1 and 3) | 4,263 (5 and 1) | 3,783 to 4,255 |
| a net (a set-off or a merge) | | 5,103 to 5,215 (2 or 3 legs) | 5,548 | 3,975 to 4,493 |
| a net that ends the position (A and B paid) | | 5,120 to 5,172 (2 legs) | | 4,249 to 4,811 |
| a withdrawal stated; a close alone stated | 3,484 | 3,709 | 4,045 | 3,960 to 4,683 |
| a withdrawal applied | 2,692 | 2,692 | 2,693 | 14,397 to 17,299 |
| a withdrawal's end answered (`KpfBiAnswerWithdraw`) | 3,793 | 4,018 | 4,355 | 5,121 to 24,016 |
| a liquidation's or a close's end answered (`KpfBiAnswerClose`) | 4,903 | 5,128 | 5,465 | 5,121 to 24,016 |
| a row answered; a price answered (with `KpfPriceCite`) | | | 4,730; 8,552 | 5,121; 8,939 |
| a library of 87 at 8 KAS a copy | 7,922 | | | 440,023 of 500,000 |
| a price note written into a library | 5,769 | | | |

At 7 KAS a copy the genesis of 87 is refused (a copy of 7 KAS is an output too small for its storage mass, 5,714
grams), as 7.2 said. Against the measure (1 kB good, 3 kB large) a merge and a net are above 4 kB, the largest new
transactions; the reviewer's estimate of about 3 kB for a merge of one leg was low by the second position's slot and
the moving parts shown (4,263).

**Departures from the paper (with its review), each with its reason.**

1. **`Bilateral` keeps `count` as the moving part has it** (`n + 1000 m`), where 5.1 gave it a field `mark`: the model reads
   `legs_n()` and `marked()`. Every struct literal of the existing tests stays valid, and the model holds the bytes.
2. **Nobody's path is a signature argument of 65 bytes whose last byte is not 1** (the tool sends 65 zero bytes):
   the ABI encodes a `sig` of 65 bytes alone, so an empty push could not be built. Both entries are one entry (one
   body: two entries would have doubled the script).
3. **The funding coin landed after all four side cooldowns in both paths**, not only by both signatures (L1's R3): a
   side cooldown may now be even (a hand-over's) where it was nothing, and R3's reason (a side cooldown spread by a merge) applies.
   The position cooldown is two max delays on in both paths (L3 names nobody's; by both it costs the two nothing).
4. **A merge writes each side's later cooldown, made odd where either was** (the paper wrote nothing): an odd cooldown is a
   stater's, so a merge by both of a stated position keeps it from being merged by nobody after (an even later
   time would have cleared the mark of a statement the victim's signature never undid). By nobody the times are
   nothing or even, and the later is even.
5. **The same market or the same mark by both signatures too**: both keys agree to a merge, not to the next fill
   of an unmarked order being merged across markets by a stranger, which the induction of "Sizes" (an unmarked
   position that may be merged is of one market) needs.
6. **A net by nobody asks both side cooldowns nothing or even** and its coin after the position cooldown alone (the side
   cooldowns are only carried). By both, any side cooldowns.
7. **The prices promised of one leg left (L5) are of that leg's own scale and limit**: the leg left after an equal
   set-off of three may be of another market than the pair.
8. **A net that ends the position pays A at the last output and B at the one before, each only where paid and each at
   or after the count of inputs**; the builder writes a filler after B where A is not paid.
9. **R6 by the fee (3.5 b)**: a leg's worth is the greater of the two sides' increments of its row, over the first
   six rows; "the summed worth less that leg's" is the side's worth less that greater increment, held at nothing.
   For futures legs (both sides' increments equal) it is the paper's to the sompi.
10. **The test fixtures of `two_step2` and `auditT29_two` keep a dispute period of 50 DAA**, written by hand after
    the model's match at 600 (`STATED_DAA`): `KpfBiState` holds no least period (8.3, question 9), and their times
    stay as they were but for the odd DAA. `two2_cli` migrated to 600 (a match asks it at the command line).
11. **The commands.** `executor run --dir DIR --jobs merge,net` (with `--keys`, and `--merge-script`/`--net-script`
    offline) where 5.3 wrote `--keys`: one transaction a pass (two in one pass would spend one funding coin twice).
    `--apart` derives a key a placement from the funder's secret and the anchor's outpoint and writes its key file
    beside the others (`keys::write_key`). A statement on a position of several markets takes `--price` once a
    market, in the order its legs name them. After a set-off `leg net` prints each side's surplus at `--price` and
    the `position withdraw` that takes it, and sends nothing (L2: offered, not forced). Not built: `two-positions`, `--loop`.
12. **Tests.** The paper's names are kept where a test is one (`merge_two`, `merge_refused`, `merge_never_unpaid`,
    `merge_floor_bond` restricted by L7, `merge_lie`, `merge_after_pass`, `merge_random`, `merge_hold`,
    `net_refused`, `net_ends`, `net_counter_margins` with L2's numbers, `net_random` for `net_merge` and `net_setoff`,
    `legs_order_way`, `legs_match_mark`, `legs_bond_stater`, `legs_take_names_no_leg`, `legs_take`,
    `legs_take_leaves_liquidated`, `legs_end_whole`, `legs_step_fee`, `legs_count_rows`, `legs_points`, `legs_random`,
    `legs_pass_add_both`, `two3_forms_apart`, `two3_library`); more: `merge_times_parity`, `merge_legs_and_markets`,
    `net_promised` (L5), `legs_parity_readers`, `legs_story_take_then_sell` (L1), `one_attestation_two_libraries`
    (L4), `legs_sizes_and_stack`, `net_promise_overflow`.

**The readers of a side cooldown once a stater writes it odd** (item 4 of the brief; `legs_parity_readers`):
`KpfBiState` takes a statement of a grid time no earlier than the stater's side cooldown. At the testnet's max delay of 100
and period of 600 the rule's time `t0 + 2,600` is on the grid: the next statement was of it and is now of the next
grid time, 99 DAA after the odd time (refused at the rule's, taken 100 DAA later, at the engine). Where the rule's
time is off the grid nothing changes. `KpfBiHandOver` hands the side on from its side cooldown: one DAA later. The merge and the
net read the parity. `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerPrice` and the generic scripts read no side cooldown
(the ends carry the bound position's 84..183). The time is a bound one DAA later than the rule's, never earlier: no
statement, hand-over or end is earlier than before, and none is made impossible (each waits 100 DAA at the most).

**Rules of the reviews relied on and not weakened**: STEP2 10 (U1: no liquidation over a statement, a withdrawal below the least
refused; U2 i: a side cooldown written when it states, now odd; U2 iii: a liquidation by the other side's key alone; U3: kinds
3 and 4 a first flag of 1, entries no more than held; U4: a due below 0.1 KAS to the other side, in the net's end
too); 12 to 14 (T29-1: the bond of the lesser margin; T29-2: a hand-over from the side's own cooldown; T29-6: a withdrawal's
outputs held when stated, a withdrawal naming no leg added); 16 (T29-12 built; a withdrawal that leaves the other side to be
liquidated answered wrong, built); HARDENING (the grid of 100 in `KpfBiState`; the least dispute period 600, now in
`KpfOrderMatch`); REST's review (R2 by the parity, R3 by the coin, R4 by the mark, R7, R9).

**Hazards found (not named by the paper).**

- **The prices promised of a net overflow at the scale's top** (`net_promise_overflow`): the match's formula
  `(c % z) scale` passes 64 bits where the leg left is above `2^63 / scale` (9.2 x 10^9 at a scale of 10^9: five
  orders of the most units merged) and the counter margin is large enough (above 92 KAS there). The script fails, so such
  a net that leaves one leg is refused (the model refuses it too); it is no loss, a lock of that net alone. At the
  testnet's scale of 10^8 it needs ten times more. Options: the promise written by a split division (about 60
  bytes), or the sentinel kept where it would overflow.
- **A withdrawal that leaves the other side to be liquidated is now refused** (STEP2 16 built): a winner whose withdrawal would do
  so liquidates instead; where its own side cooldown is written (it withdrew a gain earlier) it waits for it. Existing tests moved their
  prices for it (below).
- **A stranger's merges spend a user's positions once two max delays**; a hand-over or an addition signed over a
  position is signed again after each (L3 bounds it, it is not closed). `executor run` sends one transaction a pass.
- **A position whose count and chain disagree** (only a lie nobody disputed writes one, its stater's side cooldown odd) is
  merged only by both signatures; the merge shows the first by its last leg and does not count the legs behind
  `prev1`, so the count it writes is the field's, not the chain's.

**One attestation in two libraries (L4), at the engine** (`one_attestation_two_libraries`): the members sign
(committee, market, time, price) and no library; one `Attestation` wrote a price note into a second library by a second
transaction (5,769 bytes, as in the first), and that price note, cited in the second library, answered a price point of a
statement on a position under it, right. So a library of its own for bilateral positions (7.2, option 2) costs a second price note
transaction for each (market, time) a dispute needs there, from the same signatures; nothing of the members'
signing changes.

**The meaning of existing tests that changed.** `two_step1`: the library of 87, the sizes of `KpfOrderPlace` (854) and
`KpfOrderMatch` (3,061), a placement of 1,904 and a match of 4,549 bytes; `two_forms_apart` lets a merge's `moving1`
and `moving2` be of 183 bytes and lists the merge and the net among what takes a position. `two_step2`: a stater's
side cooldown is `T0 + 401` (it was `T0 + 400`); a statement at A's side cooldown is of `T0 + 500` and one "before" of `T0 + 400`; a
hand-over after A's withdrawal writes 7,101 (the parity kept) and N states from 7,200; B's withdrawal "at once" at 9.9 KAS
where it was 9, and the small withdrawal at 1.2 where it was 1.5 (both would leave the other side to be liquidated, now
wrong); the random statements run 1,100 cases where they ran 1,000 (fewer withdrawals are made); the library of 87 and the
five's sizes. `auditT29_two`: the same times; the bond's floor is the stater's counter margin (`two_bond` of four
arguments, `bond_of(stater)`): `t29_12_bond_script_against_model` asserts the stater's counter margin where it asserted the
lesser, and `t29_random_takes` bounds a bond by the greater of the stater's margin and its counter margin; T29-7's winner's
withdrawal that leaves the loser below its maintenance is now refused by the tool and answered wrong at the engine (then,
undisputed, applied as before); `t29_unwatched_false_statements`' false price is 11 KAS where it was 12 (at 12 the end
is now wrong), moving 10 KAS of B's where it moved 20; a withdrawal naming its leg is refused when stated (it was stated
and answered wrong); `t29_random_pass` writes the parity kept. `two_cli`: 87 scripts. `two2_cli`: a dispute period
of 600 (A's side cooldown 33,601, applied from 31,610) and a forced price of 11.4 where it was 11.5 (at 11.5 the withdrawal now
leaves B to be liquidated). The L10 readers (`bilateral.rs` `check`, `take_end_right`, `ended`; `auditT29_two` 635;
`two_step1` 1326) read `count % 1000` against the legs or the rows: a count of 2 on one leg is still wrong.

**The code lines changed** (`tools/check-sil-comments.py` reports them by rule 7 until committed; no other rule is
broken, no warning): `KpfOrderPlace` 125; `KpfOrderMatch` 52, 56, 136, 156-159, 212, 278, 288, 301; `KpfBiState` 222, 234,
244; `KpfBiHandOver` 123; `KpfBiAnswerWithdraw` 35, 217, 272-284; `KpfBiAnswerClose` 36, 218-221, 236-237, 241-252, 317-318, 320-324.
The two new scripts pass every rule.

**What is not tested.** Nothing on a node. A price answered with a citation on a position of two markets (each
market's committee: `legs_points` is of one market; `legs_random` checks the ends and the rows of two markets, not
their prices). A price answered at the command line. `two-positions` and `executor run --loop` (not built). The tool
taking the surplus (it prints the command). A merge with a third object of its id among the inputs (an output more
and one input twice are). The default 75 shown a 183 of three legs (`two_forms_apart` shows one leg). `net_f18`.
R6's predicate where a leg is an option (none is written in a bilateral position). A merge of two positions whose
summed counter margins pass 64 bits (counter margins are of worths within `MARGIN_MAX`).

## Read at the engine (review T32; 3 December 2026; one reviewer; its eighteen tests in `auditT32_legs.rs`)

**Verdict: step 2 stands at the engine once the corrections below are in. No way was found to take another's
coins.**

**Found sound** (the engine against the model, and for the two new scripts against the reviewer's own reading
of their arithmetic): 3,000 random gathers (384 taken, 149 of them by both keys; the value kept exactly,
margins and cushions summed; 540 forgeries of "the last leg and the chain before it" refused); 3,000 random
nets (609 taken: 227 merges, 345 set-offs, 37 ends) and 20,000 more at the model (the margins' sum kept; a
side's due moves by a sompi at the most; nobody profits by rounding); 1,500 statements on one to six legs of
every kind with margins at each rule's edge (892 right, 608 wrong); the bond is the stater's to the sompi; the
rule that a take leaving the other side to be stepped is wrong and the step agree in 60,000 cases, so there is
no price at which a winner can do neither; of 64 combinations of ways and marks exactly the four valid make an
account; nothing flips an odd time; signatures of five other kinds refused; 135 parameters of the 87 refuse an
account of three legs as one of one leg.

| | | What happens | To do |
|---|---|---|---|
| T32-2 | medium | EITHER side's statement shuts an account out of every gather by nobody. So the COUNTERPARTY makes one right take of 0.1 KAS on an account, and its owner's later hedge sits in a second account that neither gathers nor nets with the first without the counterparty's signature: at the engine the counterparty then steps the hedge for a fee of 0.51 KAS where the two together, flat, could not be stepped at all | Said by the tool before an order is signed. **The corrections of this round: a gather and a net signed by ONE side whose own time is nothing or even in both accounts** (the other side's odd time is its own doing and cannot shut this side out) |
| T32-5 | medium (L2, now in numbers) | The loser needs nobody for this: B buys 10 at 10, later sells 9 at 7.6, and anyone's net realises B's loss: B's margin falls from 22.42 to 0.82 KAS and the cushions from 8.42 to 0.50; B's false close then stakes **0.20 KAS** (4.48 before the net), and with nobody disputing it was applied: B was paid the whole pot, 44.84 KAS, and A nothing | Step 4's bond (a share of what a statement pays its stater beyond its margin). Until then the tool TAKES a winner's surplus after a net by itself, where it only printed the command |
| T32-3 | low to medium | The time at will is two latenesses after the INPUTS landed, not after the new account lands: a stranger respends an account once a lateness (gather, net, gather, net at 7,000, 7,100, 7,200, 7,300 all taken): a stater's window is 100 DAA, not "a lateness and more", and a hand-over of two signatures is killed each time. About 147 KAS a day holds hand-overs for as long as the victim has resting orders to fill | One line in each of the two scripts: the funding coin landed two latenesses after each account's own landing |
| T32-4 | low | The promised prices' overflow is reached with ordinary fills at the testnet's scale: the merge of the 49th fill of the largest size (one leg of 980 units worth 18,620 KAS) is refused by nobody and by both. Only that net is locked: on the two legs left a take, a close alone and a step are stated and answered right | The sentinel written where the arithmetic would pass 64 bits (about 20 bytes) |
| T32-6 | low | After its own take a winner neither takes again (a take that leaves the other side to be stepped is wrong) nor steps (its time) for 2,700 DAA (270 s), 100 more than before parity. Only its own statement writes its time: the loser cannot lengthen it | Said to users |
| T32-7 | low (T29-9, as before) | A lie nobody disputed wrote an account whose count and chain disagree: every statement on it is then answered wrong and no net takes it; only a close by both ends it, and the tool cannot load such a file to offer one | The tool loads it for `two-close` |
| T32-1 | low | Checks no test of the builder's pinned (the gather's and the net's places of `who`; nothing under the id at a net that ends; signatures of other kinds on the path of both) | Pinned by the reviewer's tests |

**What a user is told that the tool did not say**: the counterparty can split your margin with a take of 0.1
KAS (until the one-side gather above); after a net take your surplus at once; anyone respends your account
every lateness; after your own take you neither take nor step for 270 s; "one leg a market" can stop at two
legs.

## T32's findings corrected (behind the feature `two`; read by no reviewer yet; run on no node)

**Where this section and the sections above differ, this section holds.** Two scripts changed, `KpfTGather2` and
`KpfTNet2`, and no other (none of the default 75, none of the other ten of the twelve); the model and builders
(`two.rs`, `two_build.rs`), the commands (`twocmds.rs`), the tests (`two_legs.rs`, `auditT32_legs.rs`, `two3_cli.rs`)
and the pages (`docs/spec/forms.md`, the two scripts' pages). Outside the feature's own files one line: `args.rs` reads
`--alone` and `--take-surplus` as switches of the build with the feature `two`, beside `--both`. The artifacts were
written again by the repository's generator (`kpf-artifacts --features two -- write`); `kpf-artifacts check` passes
with and without the feature; the default library of 75 and its artifacts are unchanged.

| Finding | What changed |
|---|---|
| T32-2 | **A third way in both scripts: one side's key alone.** A side's place (`sa` A's, `sb` B's, of the first account's keys) holds its signature of the whole (last byte 1) or no signature (65 bytes of nothing, or a signature of another kind, which reads as none). A side's time is nothing or even, in both accounts of a gather and in the account of a net, **unless the other side signs**. So nobody's gather or net takes only accounts never stated on, as before; one side alone takes them where its own time is nothing or even, whatever the other side's; both, any. The model: `By::{Nobody, A, B, Both}` (a `bool` still reads as both or nobody), `gather_refusal`, `Two::gather`, `Two::net`. The tool: `two-gather` and `two-net --alone` (the funder's or `--key`'s side, the one whose own time is even); `two-watch --dir --do gather,net` gathers and nets by the funder's key alone where nobody's is refused (`gathers_of`, `nets_of` now say who signs). R3 stays: a gather's coin lands after all four sides' times, whoever signs |
| T32-3 | **Unless both sign, the input shown landed two latenesses after each account input landed**: `require(fl >= OpTxInputDaaScore(j1) + late + late)` and the same of `j2` in the gather, of `j` in the net. **One side alone is held to it**: the side a step is stated against is the one most moved to respend its own account (filling the other's resting orders makes accounts to gather, legs to net), and unheld it could kill every step sent at it, each block, for fees alone. **Both are not held**: a respend both keys sign kills only what the two signers themselves have in flight, and the time at will it writes still holds everyone else. The time at will written is as before (the later of both and of each landing and two latenesses). So a stranger, or one side, respends an account once in two latenesses at the most: a statement or a hand-over has 200 DAA (20 s) after each respend lands at the testnet's lateness of 100; the reviewer's cost of a hold falls from about 147 KAS a day to about 50 |
| T32-4 | **The promise written where it would pass 64 bits: the sentinel, and the net taken.** In `KpfTNet2`, of one leg left: a cushion whose whole units over the leg's size (`c / z`) are past `limit / scale` moves its price to the limit's end with no product (the clamp did the same after the product); where a cushion's remainder times the scale would pass 64 bits (`c % z > (2^63 - 1) / scale`), nothing is promised, A's 0 and B's `MARGIN_MAX`, the sentinel of an account of several legs. What else could pass 64 bits there is of a leg out of its bound (a limit near `2^62` or past it): the script fails and the model refuses, as before. The reviewer's case (the 49th merge of the largest fill: one leg of 980 units, cushions of 931 KAS) is taken by nobody and by both, nothing promised; `nets_of` goes on to it. Going out of the middle refuses the sentinel by the paper: nothing built for it |
| T32-5 | **The tool takes the surplus in the pass.** After a set-off `two-net` (and `two-watch --dir --do net`) says what a false close then stakes, by A and by B, against the whole pot, offers each side's surplus at the price (as before), and with `--take-surplus` takes the funder's side's out in the same pass: a take (`KpfTChange2`) of the account the net wrote, of the price and time `two-take` would hold (`--t0` or the feed's tick; a typed price held to the tick or `--force`; `--take-script` offline), funded by the net's change, so that it spends nothing the net spent. Where the funder's own time has not passed, or the model refuses the take, it says so and sends nothing more. A merge makes no position smaller: nothing offered. The lasting answer is step 4's bond |
| T32-7 | **`two-close` loads an account whose count and chain disagree** (`TwoObj::decode_to_close`: the count's number of legs left unread; the state held to the script's and the value to the pot as every load), and says what it is; a close by both ends it. Every other command refuses its file, as before |
| T32-6 | Said to users (below), not changed: after its own statement a side neither takes again nor steps for 2,700 DAA at the testnet's terms |
| T32-1 | Pinned by the reviewer's tests, as they were |

**Item 1: the reasoning, against the scripts as built, and the cases tried.** R2's poison is a false statement
nobody disputed: it writes any legs into the account it binds, and every end gives that account back with **its
stater's** time written (`KpfTChange2`, the settle, `KpfTPoint`'s lapse and dismissal, `KpfTChangeLate`, both twins'
ends: the review's "What stands"). A statement writes only its stater's time, always odd (`t0` of the grid of 100,
`+ 2 (lateness + 2 dispute periods) + 1`); a hand-over writes the side's time with the parity it finds, so a stated
side handed to a new key stays odd; a gather (by anyone) writes each side's later time, odd where either was; a net,
an addition and a take's end carry the times. So a side's time is even in an account only where no holder of that
side ever stated on it or on anything gathered into it. A one-side gather asks the signer's time even in BOTH
accounts: the signer never stated on either, so neither carries a lie of the signer's; whatever lie either carries is
the other side's, and gathering it hurts the signer alone, by its own will (the tool says so before it signs). The
other side cannot use the path at all where it stated: its own time is odd. Cases tried against it:

1. **The signer's own lie, then a hand-over to a key of its own**: a hand-over keeps the parity (`t32_parity_kept`),
   so the new key's time is odd, and a side whose own time is odd in either account is refused alone, by the model
   and the engine (`gather_times_parity`, `legs_one_side`).
2. **The other side's lie on one account, the signer pulling the other side's healthy account into it**: allowed. The
   lie favours its stater's side, so the healthy account's margins pooled with it pay the liar more, from the signer;
   the stater is not hurt by its own lie. Where the lie wrote a count its chain does not have (T32-7), the gather by
   the signer writes the mismatch on and locks both margins of the healthy account into an account only a close by
   both ends (`t32_count_chain_lie`: taken by A alone, refused by B alone, the liar). That reaches the non-signer's
   healthy margin only where the non-signer is itself the liar, or a newcomer that bought the lied side: and a
   newcomer signs its hand-over, of an account its own tool cannot load. Said, not closed.
3. **R3 turned round: the signer gathering to spread the other side's time over an account where the signer stands
   below its maintenance**: held by the coin after all four times, whoever signs. The price, as it stands: until the
   counterparty's own time passes (2,601 DAA after the time of its take, at the testnet's terms), the owner cannot
   gather, and the counterparty may step the owner's position in its other account (the reviewer's step of the hedge
   for 0.51 KAS stays possible in that window: `t32_counterparty_splits_margin`).
4. **The hold**: unheld, a loser signing alone could respend its account every block and kill each step of it: held
   two latenesses, as nobody's is (`gather_hold`).
5. **A one-side net during the other side's own time**: the netter (say a loser) scales the cushions down while the
   winner, its time running, cannot take its new surplus; the loser's false close then stakes little against the whole
   pot. T32-5's hazard, reached in that window by a path nobody's net did not open (an account with an odd time was
   netted by both alone). Not closed by holding the net to the other's time: the counterparty cannot step before its
   time passes, so the owner nets safely within it, and a hold would race the owner's net against that step at the
   moment the time passes (as case 3 races the gather). The defence is the dispute, the lasting answer step 4's bond.

Nothing found takes another's coins without a lie nobody disputed: **built.**

**Sizes** (compiled bytes; transactions signed, as the mass calculator counts them; the most stack a run asked of 244).

| | Before | After |
|---|---|---|
| `KpfTGather2` | 2,336; stack 170 | 2,403; stack 172 |
| `KpfTNet2` | 3,660; stack 147 | 3,837; stack 148 |
| a gather of one leg and one; of one and three | 4,263; 4,486 | 4,330; 4,553 |
| a net of two or three legs; of six | 5,103 to 5,215; 5,548 | 5,280 to 5,392; 5,725 |
| a net that ends the account | 5,120 to 5,172 | 5,297 to 5,349 |
| a library of 87 at 8 KAS a copy | 440,023 of 500,000 storage mass | 440,023 (unchanged) of 500,000 storage mass |

`KpfTGather2`'s 67 bytes more are its one-side path and hold; `KpfTNet2`'s 177 are the same (about 45) and the
promise's bounds (about 130: each cover's two tests and the flag). One-side transactions are the size of nobody's (a
signature of 65 bytes where 65 bytes of nothing were).

**The tool's own loop** (`gather_hold`): two fills that landed at 6,000 and 6,100 are gathered from 6,300; the account,
landed at 6,350, is netted from 6,550: one leg 450 DAA (45 s) after the later fill at the least, where it was 250.
Each step shows a coin of the funder's that landed after the hold (the account's own input never does): with
`--submit` and a node the tool's retry sends itself one (`LATE_COIN`), which lands in time only where the chain is
past the hold, so a pass sent at the hold's edge may need the next.

**What the tool says** (`legs_limits`, computed from the account's terms, before an order, a gather, a net, every take
and a hand-over of several legs): an account a side stated on is gathered and netted by the other side's key alone, or
by both: after a take of the counterparty's, the owner's tool gathers by its key alone once the counterparty's time
has passed (2,601 DAA after the time its take is of) and may until then be stepped in another account, and nets by
its key alone; after a statement of one's own one neither takes again nor steps for 2,700 DAA (about 270 s); anyone
respends one's account once in two latenesses, 200 DAA (about 20 s), within which a statement or a hand-over lands or
is signed again; after a set-off take the surplus at once (`--take-surplus`), as until then a loser's false close
stakes as little as the least bond against the whole pot; "one leg a market" is reached but where a set-off would take
a side's margin below nothing (that side can be stepped) or a merge would pass a leg's bound (the sentinel no longer
stops it); the rest as before.

**Tests.** Turned round, each attack kept: `t32_counterparty_splits_margin` (B's take of 0.1 KAS; nobody's and B's
alone refused; A's alone refused a DAA before B's time, the step of the hedge in that window right; from it A's key
alone gathers, the two together not below A's maintenance, and A's alone nets: the only two legs cancel whole, the
account ends, no account left to step), `t32_hold_once_a_lateness` (the reviewer's four respends now two latenesses
apart, each refused a lateness after the last and a DAA before two), `t32_promise_overflow_reach` (the 49th merge
taken by both ways, the script's arithmetic read again; take, close alone, step, addition, hand-over and close by both
on the leg left), `t32_gather_signatures` (a signature of another kind beside the other's of the whole is the other's
gather alone: taken where that side's time is even, refused where it stated; of a net the same), `net_promise_overflow`
(the sentinel at `c % z = (2^63 - 1) / scale + 1`, a price promised at the bound, each the other way refused).
Extended: `t32_gather_random` and `t32_net_random` draw one side alone as well (of 3,000 gathers 385 taken, 122 of
them by one side alone; of 3,000 nets 513 taken; the engine as the model in every case), the nets' coins at the
hold's edges; `t32_count_chain_lie` (A alone takes the lied account as
the first, B, the liar, alone does not); `gather_times_parity` (each odd place refused by its stater alone, taken by
the other alone); `legs_parity_readers`, `legs_story_take_then_sell` (B alone takes A's stated account, A alone does
not); `gather_hold` rewritten (above). New: `legs_one_side` (gather and net: each signer's time odd in one account,
the other side's key or a third party's in the signer's place, the other alone where it stated). At the command line
(`two3_cli`): the watch's gather refused with a coin a DAA before two latenesses after the later account; the set-off's
pass with `--take-surplus` sends the net and the take; after A's take applied, nobody's gather and A's alone refused
and B's alone (`--alone`) taken; an account of a count of one leg and a chain of two refused by `two-net`, `two-take`
and `two-add` and closed by both with `two-close`. Fixtures moved for the hold alone (a coin two latenesses after the
landing, where it was one or none); the pins of the two sizes. The default build: 963 passed, none failed;
with `--features two`: 1,109 passed, none failed (1,108 before).

**The code lines changed** (`tools/check-sil-comments.py` reports them by rule 7 until committed; no other rule is
broken): `KpfTGather2` 213-222, 242-249; `KpfTNet2` 49, 237-245, 257-259, 317-327, 338-341.

**What stays open.** T32-5's lasting answer: step 4's bond (a statement's bond of a share of what it pays its stater
beyond its margin); until then the surplus taken at once, and the window of case 5 above. T32-6, said to users. The
window of case 3 (R3: the counterparty steps the owner's other account within its own time). Not verified: anything on
a node (the take spending the net's unconfirmed output; the tool's coin sent to itself at the hold); `two-watch
--take-surplus` with `--tick-log`.

## The corrections read at the engine (review T32, second round; 3 December 2026; `auditT32_legs.rs` of twenty-four tests)

**Verdict: yes for testnet-10 with the founder's own keys; as the base of step 3 once T32-8 is said to users
and T32-9 corrected (both done the same day, below). Nothing found takes another's coins.**

**What stands**: the argument for one side signing alone (every end gives back the bound account with the
stater's time odd; parity never returns to even over 20,000 cases of the model and gathers at the engine; a
newcomer inherits the parity; a lie of count and chain spreads only onto the liar or a newcomer that took the
lied side); signatures (one side's in the other's place refused; a funder's coin's signature in a side's place
refused); the hold's edge exact for nobody and for one side, both signatures not held; the sentinel at the
boundary of 64 bits to the unit; 2,000 random gathers and 2,000 random nets with the four signers, the engine
as the model in each; the tool's `--take-surplus` takes the funder's side's surplus and no more, never a take
that leaves the other side to be stepped.

| | | What happens | Done |
|---|---|---|---|
| T32-8 | medium | The tool's own advice turns back on its user: a side that takes its surplus after a set-off has STATED, so its time is odd for good, and its key alone never gathers a later hedge into that account (the counterparty's key may, if it chooses): at the engine the counterparty then steps the hedge for 0.23 KAS where the two together, flat, could not be stepped. No cheap script answer: a stater that gathers alone reopens R2 (its own lie) | **Said by the tool** before a take and with `--take-surplus`: a take hands the gathering of that account to the counterparty; where the position is to be hedged later, close it alone and open anew in place of the take. The lasting answer is step 4's bond, after which a surplus need not be taken out for safety |
| T32-9 | low to medium | The hold delayed a HEDGE by two latenesses after it landed (450 DAA to one leg) while the counterparty's step needs no wait: a side near its maintenance that sells its position back was stepped on the first account, rightly by the script, where together it could not have been | **Corrected** (by the author; `KpfTGather2` 2,445 bytes, `KpfTNet2` 3,843; read by no reviewer): the hold is of accounts that carry a time at will alone (written by a gather, a net or an addition). An account fresh from its match joins at once; the one account they make is held two latenesses at every respend after. A stranger has one unheld respend of an account nothing has touched |
| T32-10 | low | The order of nets chooses whether the sentinel is written (three legs of about 922 units or more) | With step 7: going out of the middle computes the promise again where it finds the sentinel |

**The window after the counterparty's own take** (T32-2's remainder): until the counterparty's time, its
statement's time and 2,601 DAA, an owner's key alone does not gather that account, and the counterparty opens
the window again every 2,700 DAA for about 0.02 KAS of fees. It comes of R3 (the funding coin after every
side's time), which is what keeps a stepped side from spreading a time over its hedge. Said by the tool; not
closed.

