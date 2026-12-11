# Design: a leg out (10 December 2026)

Status: **built** (build OUT; "As built" at the end). Written as a design on paper, at branch `par/legout` from
`4948d55`; the founder took every recommendation of section 13. Where the build found the paper wrong, the text is
corrected in place and marked "(corrected in the build)", and "As built" says why. Review IR23's findings are fixed: "As
built", "The corrections of review IR23". The numbers marked (c) were computed with `node` (BigInt, in sompi) outside
the repository. `docs/PRINCIPLES.md` holds over this page.

It answers the limit left by `docs/DESIGN-LAYOUT-W3.md`, "As built, a ticket a market" (its decision 2) and
`docs/audit/REVIEW-IR22-cross-feature.md`, "Decisions taken beyond the founder's", 1: a part cannot take a leg to
nothing, so a stop that keeps nothing closes the whole position, and the loop holds back every merge across markets
where such a stop stands. That limits principle 8's pooling for every participant whose stops close whole, which is the
default (`--stop-keep` nothing).

**Marks on numbers.** (c) computed; (m) measured or read, with where; (e) estimated. Bytes estimated are given twice, my
reading and four times the new part (`docs/DESIGN-MARK-LIVE.md` 3.9: the copied part once, the new part four times;
here nothing is copied, so the estimate is the script as built plus four times the new part). Stacks are of the engine's
244 against the project's budget of 230, at the "mine" column, as 3.9 says stacks come in.

**The terms** are `docs/ECONOMICS-AS-BUILT.md`'s reference terms: maintenance 500 bp, tolerance g 50 bp, liquidation fee
50 bp, bond rate 1,000 bp, max delay 100 DAA, dispute period 600 DAA, ten DAA a second.

**The book P12** (IR22-1's, merged): P1, A long 10 of market M1 at 10 against B, 10 KAS each; P2, A long 5 of market M2
at 20 against B, 10 KAS each; both marked. Merged, one position of two legs: A 20 KAS, B 20 KAS, each side's ask 4 KAS
(2 a position, assumed). On the 249 form, **P12-249**: the same legs, A in the position with 20 KAS, B behind its
reserve R.

**Words.** *A leg out* is a statement that takes one leg of a position of several legs out whole, at its price, the
other legs going on. It is not the sort's out (`KpfBiOut`, which re-pairs a whole position of one leg). k is the leg's
place (1 to n), n_k its units, w its notional at row k's price, N the position's notional at the stated prices (the last
row's), *the stater* whoever signs the statement, *an Executor* anyone who states through a ticket for its fee.

## 0. The answer first

1. **A leg out is a part whose cut is the whole leg, said by the field a liquidation already names a leg in.** It is a
   withdrawal (kind 2) whose `said` 16..24 names leg k, 24..108 that leg's head and 108..116 side B's units in it:
   exactly the bytes a close or a liquidation of a position of one leg writes today (16..24 is 1 there). No byte of
   the layout moves: LAYOUT-W3's one table (section 1) already reads 91..108 as "the leg leaving's scale and limit
   where 16..24 names a leg, and the cut otherwise".
2. **No row answer changes.** `KpfStmtAnswerRow` and `KpfBiAnswerRowHoldingFee` already answer, for kinds 2 to 4, a
   row whose place 16..24 names: its sums count the leg at its price, its head and units are held to `said`, and its
   second chain passes it by (`KpfStmtAnswerRow.sil` 266-290 and 345-359; `KpfBiAnswerRowHoldingFee.sil` 248-254 and
   284-296). The refusals are in the state scripts and the ends alone.
3. **Five scripts change**: on the 183 form `KpfBiState` and `KpfBiAnswerWithdraw`; behind a reserve
   `KpfBiStateLegsBehind`, `KpfBiAnswerWithdrawBehind` and `KpfBiApplyWithdrawLegsBehind`. About +520 bytes at my
   reading, **+2,080 at four times** (e). The deepest of the five rises from the apply's 193 to about 195 (e); the
   deepest of all stays the fee merge's 202, 28 below the budget.
4. **The money is a part's with u = n_k.** Every leg's gain at the stated prices moves into the margins and every leg
   that stays is entered again at its price; both asks and the other side's margin (where it is in the position) are
   scaled to (N - w) / N rounded up, the rest `f` paid to the other side's key; the stater keeps its whole margin less
   what it states out, held to its floor on what stays. Behind a reserve, the reserve takes the leg out at the new entry
   and its floor `F` falls by the leg's. No piece least (the leg leaves once).
5. **A ticket is of its leg.** On a position of several legs, a level that keeps nothing, and the ticket's time, take
   the ticket's leg out; on a position of one leg they close it, as now. Behind a reserve where no part is built (both
   sides behind, or five or six legs) they close the whole, as now. So no merge, by the loop or by anyone, changes what
   a stop does on the forms where a leg out is built.
6. **The loop's second merge guard goes** for positions of a library that holds the leg out; the first guard (a ticket
   the loop would not place again) stays.
7. **Recommended: build it**, one build of two halves (the 183 pair and the 249 trio), before run W3. Leaving the guard
   costs principle 8's pooling for the default stop, and guards only the loop's own merges: a merge by nobody's
   signature, by the counterparty or by an older loop still widens a whole stop today (section 9).
8. **Ten questions for the founder** are in section 13, each with a recommendation.

## 1. The limit, and what the scripts already hold

**The limit as built.** A ticket binds leg k's identity and reads row k's price (LAYOUT-W3 4.1 and 4.2). A level that
keeps units parts leg k alone; a level that keeps nothing, and the time, state the side's close (kind 4), and a close is
of the whole position. These refusals keep it so:

| Where | What it refuses | Line (m) |
|---|---|---|
| `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee` | a cut not above nothing and below the leg's size | 353; 290 |
| `KpfBiState`, `KpfBiStateLegsBehind` (a ticket) | a part whose keep is nothing (`require(kp > 0)`) | 249; 251 |
| `KpfBiState`, `KpfBiStateLegsBehind` (every kind 2) | a withdrawal that names a leg (`said` 16..24) | 362; 332 |
| `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind` | the same, answered WRONG | 233; 227 |

Merged across markets, the stop of market M1 would close M2's legs too. The loop's second guard (`bwatch::merge_wholes`)
therefore makes no merge across markets where a stop or a take on either input keeps nothing.

**What already exists.** The first row of the table is not the only way a leg leaves. A statement names a leg leaving
whole at `said` 16..24, with its head (the hash of its kind and market, its committee, scale and limit, 84 bytes) at
24..108 and side B's units in it at 108..116 (below nothing where A is long):

- **The row answers take it for kinds 2 to 4.** At the named row the head and the units are held to the leg shown; the
  row's sums count the leg at its price like any other; the second chain passes the leg by. Nothing in either row
  answer asks the kind. A row of an option leaves by its holder's side alone.
- **The 171 family took a leg out by it, the position going on**: `KpfStmtAnswerClose` (one of the eight shared
  scripts only that family's and the thin family's objects reach) answers "a partial liquidation (kind 3) and ... a
  leg's close by its party's own statement (kind 4)"; "a partial liquidation takes one leg, for a fee", and its first
  output is "the position without the leg that leaves, the other entries at the prices stated", its root the last
  row's second chain. That is the precedent this design follows.
- **The live forms use it for an end of one leg**: `KpfBiAnswerClose` holds the named leg to 1 on a position of one leg
  and to 0 (every leg) on several (245).
- **A count that falls and a fixed part that changes form** have a precedent too: `KpfBiNet` writes "the count of legs
  left", and `KpfBiNetBehind` writes the fixed part of several legs (`i9(34)`) only where two or more are left
  (`KpfBiNetBehind.sil` 262-263).

So a leg out needs no new field, no new row rule and no new kind: the state scripts must let a withdrawal name a leg,
the ends must answer it, the count must fall by one, and behind a reserve the apply must take the leg out of its row.

## 2. The rule

### 2.1 What a leg out is

A withdrawal (kind 2) on a position of n >= 2 legs whose `said` names leg k at 16..24 (1 to n). It is a part of leg k
with u = n_k, and every rule of a part holds but the piece's least:

- The position after: every other leg entered again at its row's price (its fee's clock moved), leg k gone (the last
  row's second chain, which passes it by), A's gain at the stated prices in A's margin, the amount out of the stater's
  margin, the count n - 1 (with its marks as they were).
- w = leg k's notional at row k's price: `quoteAt(|B's units|, scale, row k's price)`, the scale read at 91..99 (the
  head's scale, which row k's answer holds to the leg), exactly row k's notional less row k - 1's.
- Both asks scaled to (N - w) / N, rounded up (above 2^31 sompi through k as built).
- The other side, where it is in the position, has its margin scaled the same, the rest `f` paid to its key as the
  last entry where it is a payment and the position keeps a note's least (IR19-2), else it stays.
- The stater is not below its own line on the whole (IR16-1); it keeps its floor on what stays after the amount; the
  other side is not below its line on the whole (P1's decision 1). Where either fails, the leg out is WRONG.
- **No piece least.** A part's least (w at least N g / 10,000 and 0.2 KAS, review IR19-3) made every griefing part cut
  at least the tolerance's share. A leg out leaves the leg for good, so it repeats at most n - 1 times on a position,
  and a ticket on a small leg must still fire.
- One leg a statement, as one cut a statement (LAYOUT-W3 3.1).

A leg out of a position of one leg is refused: that is the close (kind 4), as built.

### 2.2 Who states it

| Stater | What | Time written |
|---|---|---|
| the side's own key | its own leg out, the amount nothing or a payment (its margin freed, held to its floor on what stays) | the side's: it ends the side's own tickets, as every own statement does |
| the counterparty's key | its own leg out, as the side said: the same leg leaves for both sides, and the side it faces is paid `f` | the counterparty's alone: the facing side's tickets on the other legs stand |
| anyone, through the side's ticket | the side's leg out at the level, its amount the ticket's fee | none |

A side behind its reserve states its own leg out with the amount nothing, or through its ticket with the fee, which its
reserve pays at the apply, as for a part (LAYOUT-W3 4.1).

### 2.3 A ticket is of its leg

The ticket's bytes do not change (`xn`, the note's state and its `h`, LAYOUT-W3 4.2). What its trigger asks does:

```
a  = row k's price x 10,000
kp = leg k's units less said's u,  of a part (kind 2, 16..24 nothing, 100..108 the ticket's k), above nothing
kp = 0,                            of a leg out (kind 2, 16..24 the ticket's k)
kp = 0,                            of a close (kind 4), only where the position takes no leg out (below)
time fired: after > 0 and t0 >= after and kp == 0
low fired:  lo > 0 and a <= lo (10,000 - g/2) and keepLo == kp
high fired: hi > 0 and a >= hi (10,000 + g/2) and keepHi == kp
```

**A position takes no leg out** where it has one leg (the close is the leg's end), and behind a reserve where no part
of several legs is built: both sides behind (cell c, LAYOUT-W3 3.3), or five or six legs (`KpfBiStateLegsBehind` takes
a mark of four at the most). (Corrected in the build: two to four legs behind a reserve two of which share a market, of
opposite directions, take the leg out at the state script and no apply, which holds one leg a row; their ticket waits
for the net of the two legs, the side's own loop closing the whole by its own key. "As built", correction 2.) There the ticket closes the whole, as now. Elsewhere a level that keeps nothing, and the
time, take the ticket's leg out, and a close through the ticket is refused. One statement fits each fired trigger; the
Executor chooses nothing.

Why: a ticket binds one leg's identity and reads one market's price, and since "a ticket a market" a side holds one
ticket a market. A stop that keeps nothing was set to end its market's exposure. Taken as its leg out, it does on a
merged position what it did on the position it was set on, whoever merged them. The whole position is ended by the
side's own close, by hand or by its loop; or by a ticket a market, each taking its leg, the last one closing.

What the time becomes is the same reasoning: an option's ticket at its day (LAYOUT-W3 6.1, 9) on a position of several
legs then ends the option leg, not the futures beside it.

## 3. The statement layout

`said` of a leg out, the 183 form and the 249 form of several legs alike:

| Bytes | What | Held by |
|---|---|---|
| 0..8 | the side said (1 or 2) | the end |
| 8..16 | the amount: of the side's own, nothing or a payment; through a ticket, its fee | the state script (the fee to `xn`'s), the end |
| 16..24 | **k, the leg out** (1 to n, n >= 2) | the state script (row k exists; through a ticket, the ticket's k), the end (n >= 2) |
| 24..57 | `push(blake2b(i9(14) + push(market)))` of leg k | row k's answer |
| 57..90 | `push(committee)` of leg k | row k's answer |
| 90..99 | `push8(scale)`: 91..99 the scale the piece is counted with, the place a cut's scale has | row k's answer |
| 99..108 | `push8(limit)`: 100..108 is the limit, not a cut's k | row k's answer |
| 108..116 | side B's units in leg k: -n_k where A is long, n_k where A is short | row k's answer |
| 116.. | the rows, one a leg, of the position before | the row answers, the price answers |

The state scripts already require the pushes at 24, 57, 90 and 99 of every statement; the head fits them. A reader
tells a leg out from a part by 16..24 alone: where it names a leg, 100..108 is the limit and 108..116 the units of the
leg, never a cut.

The outputs (`outs`), as a part's:

- **The 183 form**: flag 0, the position after (its fixed part `blake2b(terms + push(the last row's second chain))`, the
  count at 157 one less), held `held - amount - f`; the amount to the stater where it is a payment; `f` to the other
  side where it is one.
- **The 249 form of several legs**: flag 3, the position after, its fixed part with `i9(34)` where n - 1 >= 2 and
  without it where one leg is left (as `KpfBiNetBehind` writes a net), the count one less; `f` to the side in the
  position where the side behind states.

Nothing else moves: `xn` stays 64 bytes and leg k, the ticket's `h` its 217 or 250 bytes, the births and every other
number of the moving part are copied. The ticket's `h` is the same preimage on `KpfBiStateBehind` and
`KpfBiStateLegsBehind`, so the tickets on the other legs stand where a leg out leaves one leg behind a reserve.

## 4. The scripts

### 4.1 The 183 form

- **`KpfBiState`.**
  - The kind 2 path takes 16..24 naming a leg: kind 2 only, the count's legs 2 or more; u = |B's units|, the leg k =
    16..24 (in place of 100..108); no piece least; the count in the position after one less (`aft.slice(138, 156) +
    i9(count - 1) + aft.slice(165, 183)` in place of `aft.slice(138, 183)`; the marks are above the legs' digit, so
    nothing borrows).
  - The ticket's branch: a kind 2 naming a leg has kp nothing and names the ticket's k; a kind 2 that cuts is as built;
    a kind 4 is taken only where the count's legs are 1; the time fires where kp is nothing.
  - A step (kind 3) is unchanged: it names no leg.
- **`KpfBiAnswerWithdraw`.** Answers a kind 2 naming a leg where the rows are 2 or more (16..24 then not WRONG by
  itself); u = |B's units| and the leg k from 16..24 (where it now sets u to nothing); the tail of `outs` with the count
  one less. The rest (both lines, the floor on what stays, the scaled asks, `f`, the payments) is the part's code,
  unchanged.
- **Unchanged**: `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee` (section 1), `KpfBiAnswerPrice` and
  `KpfBiAnswerPriceHoldingFee` (row k's price is judged at point 2k by leg k's market's note, as every row),
  `KpfBiAnswerClose` (a leg out is never kind 3 or 4; a close through a ticket on several legs never reaches it),
  `KpfStmtApply` (it writes the position `outs` names, count and all), `KpfStmtVoid`, `KpfStmtDisputePoint`.

### 4.2 The 249 form

- **`KpfBiStateLegsBehind`.** The same changes as `KpfBiState` on its mark path (cells a and b, two to four legs),
  and the fixed part of the position after without `i9(34)` where one leg is left. The ticket's branch the same, a kind
  4 through a ticket taken only with both sides behind or five or six legs.
- **`KpfBiAnswerWithdrawBehind`.** As `KpfBiAnswerWithdraw`, and the tag of the position after counted from n - 1 (it
  counts the bound position's from n, 169-170).
- **`KpfBiApplyWithdrawLegsBehind`.** The leg k and its cut are read from 16..24 where it names a leg (u then the leg's
  own size, which it is shown); `require(u < size)` becomes `u <= size` for that leg alone; and the second chain it
  folds passes the leg by where u is its size (304). Everything else a leg out asks of the reserve is the part's code
  with u = n_k: the row's units, gross and entries, the ledger's gross, the basis and the fee's bound, `F` less the
  leg's floor, the test. It writes the position `outs` names; it counts no legs.
- **Unchanged**: `KpfBiStateBehind` and `KpfBiApplyWithdrawBehind` (one leg: the close), `KpfResSettleBilateral` (cell c
  of several legs takes no part), `KpfBiAnswerCloseLegsBehind`, `KpfBiAnswerCloseBehind`, the price answers of several
  legs, the merges and the nets.

### 4.3 Who writes the count

No apply counts legs. The state script writes the position after into `outs` (the count, the fixed part's form), the
end holds it, and the applies (`KpfStmtApply`, `KpfBiApplyWithdrawLegsBehind`) write the position `outs` names. So the
count is written in two scripts a form and checked in one. The 249 apply changes for the chain and the reserve's row,
not for the count.

### 4.4 Bytes and stacks

Each change is new code in a built script; nothing is copied. Plan on the four-times column.

| Script | Now (m, the artifacts) | Change | Mine (e) | Four times (e) | After (e) | Stack now (m) → after (e) |
|---|---|---|---|---|---|---|
| `KpfBiState` | 3,858 | the named leg on kind 2, u and k from it, no least, the count; the ticket's kp, its close on one leg, its time | +130 | +520 | about 4,380 | 131 → about 135 |
| `KpfBiAnswerWithdraw` | 3,858 | the named leg on kind 2 of two legs or more, u and k from it, the count | +75 | +300 | about 4,160 | 125 → about 128 |
| `KpfBiStateLegsBehind` | 4,577 | as `KpfBiState`; the tag of the position after; the ticket's close only where no part is built | +175 | +700 | about 5,280 | 126 → about 130 |
| `KpfBiAnswerWithdrawBehind` | 4,322 | as `KpfBiAnswerWithdraw`; the tag after | +95 | +380 | about 4,700 | 120 → about 123 |
| `KpfBiApplyWithdrawLegsBehind` | 13,694 | k and u from the named leg; u up to the size; the chain passes the leg by | +45 | +180 | about 13,870 | 193 → about 195 |
| `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee` | 2,871; 3,337 | none | 0 | 0 | the same | 113; 160 |
| **Total** | | | **+520** | **+2,080** | | |

- **The stack is measured first** (3.9): the apply's 193 is the deepest of the five. The new numbers are read without
  reassigning at the entry's scope (LAYOUT-W3 8: a variable reassigned inside an `if` at the entry's scope cost 14
  items). Where the leg is named, k is counted without a branch: with `o = (16..24 + 5) / 6` (0 or 1, the named leg
  being at most 6), `k = 100..108 x (1 - o) + 16..24`, in the style of the built `(side - o) * (side - o)` and
  `41 * ((f + f) / (f + 1))`; u is `n_k` in the apply (it is shown the leg) and `|108..116|` in the state scripts and
  the ends, each in a block. Even at the "mine" estimate plus ten, the apply stays below 205, 25 under the budget; the
  deepest of all stays the fee merge's 202 (m, STEP-LEGS).
- **The transactions** (e): a leg out through a ticket on the 183 form, about 6,700 bytes (the part through a ticket,
  6,010 at build L, `KpfBiState` 160 longer since, and 520 more); its apply a part's, 2,691 bytes (m). Behind a reserve
  the four-leg apply about 17,430 bytes, a transient mass about 69,700 of 100,000 (17,249 and 68,996 now, m). Every mass
  stays under 100,000.
- **On every statement.** Each statement on the 183 form carries `KpfBiState`, and each of several legs behind a reserve
  `KpfBiStateLegsBehind`: about 520 and 700 bytes more, about 0.001 and 0.0014 KAS at the relay floor (e: 0.009974 KAS
  for 4,987 bytes, m). An end is carried only by a dispute's answer, the apply by each mark of several legs (about
  0.0004 KAS more).
- **The pins.** The 183 and 249 manifests, the live library's hashes, its genesis and its registry move; each taken from
  a fresh compile (`kpf-artifacts write`, then `check`). No name is added: the genesis keeps 72 outputs, its size and
  storage mass, and the least copy, 7 KAS (6.40). (Corrected in the build: the paper said 66 outputs and 6 KAS, the
  numbers before the sort's out and token collateral.)

### 4.5 The model, the Indexer, the loop and the tool

- **The model** (`kpf-protocol`): `PosWithdraw` reads a kind 2 naming a leg as a leg out (`leg_out()`, beside
  `cut_at`); `Bilateral::took_cut_at` and `after_of` drop leg k and count n - 1; the statement builders state one (the
  side's own, with the most it may take out; a ticket's, `part_by`, where the fired level keeps nothing or the time
  fired on two legs or more); the row judge's `leave` (`thin::row_judged_cut`) is already there. Behind a reserve,
  `either_legs.rs` the same, with the reserve after the apply and the position of one leg after it handed to `either.rs`
  (as a net to one leg is).
- **The Indexer** (`made_of`, which `registry sync` and the loop's chain reading run) reads a leg out by the model and
  writes the position of n - 1 legs, behind a reserve under the form of one leg where one is left.
- **The loop** (`bwatch.rs`, `bwatch_either.rs`):
  - `exits`: a fired level that keeps nothing, or a time, on a position that takes a leg out states the leg out of the
    ticket's leg (kind 2 naming k), not a close; where the position takes none, the close as now. One statement a
    position a round, as built (decision 7 of "a ticket a market").
  - `judged`: judges a leg out (both lines, the floor on what stays, `f`, the count), disputes point 0 of a wrong one
    with `KpfBiAnswerWithdraw` or `KpfBiAnswerWithdrawBehind`.
  - The merge job: `merge_wholes` (the second guard) is not asked of two positions of a library that holds the leg out;
    it stays for positions of a library written before, which keep their scripts. `merge_keeps` (the first guard)
    stays. The 249 loop has no merge job, as built.
- **The tool**:
  - `position exit ... --stop-keep 0` says on a position of several legs "takes this market's leg out (the close, where
    it is the only leg)", in place of "closes the whole, every leg of every market" (`exit_cmds.rs` 519).
  - The side's own leg out: `position close --leg K | --market MARKET [--take KAS]`, its amount the most above the floor
    on what stays where `--take` is not said; `position close` without them is the whole, as now.

## 5. Interactions

- **STEP's steps.** A leg out is not a step: kind 3 stays a cut below the leg's size, and the whole's refusal still
  tests each leg's deepest step, n_l - 1 units (SL.2). A step and a leg out race for the position like any two
  statements. A side below its line takes no leg out (it is the other's to step), and a side whose counterparty is below
  its line takes none either (it steps the other instead): the part's rules (section 6, E2, for what that does to a
  ticket). A side between its line and its floor may take its losing leg out to stand at its floor again: the floor on
  what stays falls with the leg's notional.
- **LEGS.** Behind a reserve a leg out is a mark of several legs (cells a and b, two to four legs), applied by
  `KpfBiApplyWithdrawLegsBehind` with each leg in its own row (`r`) and its length by `mask`; the leg out is one leg of
  that loop with u = n_k. Two legs of one market and one direction never share such a position (gap C), so a market's
  exposure in one direction is one leg there; opposite directions of one market are netted.
- **BAND.** Row k's price is judged at point 2k by leg k's market's note, its band as built; every other row by its
  own market's note. The ticket's trigger reads row k, as built. Nothing changes in the price answers.
- **Birth and time.** Births are copied. Times as in 2.2. Tickets bind no root, count or fixed part, so the side's
  tickets on the other legs stand through anyone's leg out but the side's own; the ticket on the leg that left fires on
  nothing (its leg is gone) and the loop spends it with the dead ones at its next `replace`. Times never fall (IR12-9).
- **The sort's out.** `KpfBiOut` takes positions of one leg. A leg out that leaves one leg makes the position one the
  sort may take; nothing else touches.
- **Merges and nets.** Unchanged scripts; they read the count a leg out wrote. A leg out names one leg: two legs of one
  market and direction on the 183 form (a merge within one market, before the loop's net joins them two max delays
  later) leave one at a time, the ticket firing again on the other (it is written again by the first).
- **Holding fees.** A fee leg's fee to t0 is in its row's gain (`KpfBiAnswerRowHoldingFee` counts it at the named row
  as at any row), so the leg leaves with its fee settled. Behind a reserve the leg's fee bound leaves `F` and the basis
  with it (the part's `bu` at u = n_k). The count's fee flag stays, as it stays once a fee leg was there.
- **The least piece, 0.2 KAS.** Not asked (2.1). The amount is nothing or a payment and the ticket's fee is its gift,
  as for a part; `f` below a payment stays in the margin.
- **FEE_MIN.** The least fee of a step (0.0196 KAS on the 183 form, 0.0368 behind a reserve) and the whole's refusal by
  it are unchanged: a leg out is no liquidation and pays no liquidation fee. The ticket's fee pays the Executor (0.2 KAS
  by default against a leg out's cost of about 0.021 KAS on the 183 form, section 8).
- **Options and tokens** (LAYOUT-W3 6.1). The option row answer to come applies 16..24 as the built row answers do. A
  token position has one leg, so it takes no leg out.

## 6. Money

**E1, P12 at M2's stop** (c). A's stop of market M2 at 19 keeps nothing; M2 is stated at 18.9 and M1 at 10.2; the
ticket's fee 0.2 KAS.

| | A | B | Paid out | The position after |
|---|---|---|---|---|
| gains at the prices | +2 on M1, -5.5 on M2: -3.5 | +3.5 | | |
| margins at the prices | 16.5 | 23.5 | | |
| N, w | | | | N 196.5, w 94.5 |
| **the leg out** | 16.3 (the fee out) | 12.1985 (23.5 scaled to 102/196.5) | f 11.3015 to B; 0.2 to the Executor | A long 10 of M1 entered at 10.2; A 16.3, B 12.1985, asks 2.0763 each; pot 28.4985 |
| the close as built | 16.3 paid | 23.5 paid | both | none: M1's leg ends too |
| unmerged, P2 closed | 4.3 paid, 10 in P1 | 15.5 paid, 10 in P1 | | P1 as it was, A +2 unrealized |

What each holds is worth the same three ways (A 16.3, B 23.5): the leg out moves no value, it only keeps M1's leg. The
checks: A's floor on what stays 5.61 against its 16.3; B's due 23.5 against its line 8.84 on the whole.

**Where the margins go.** A position's margins are not of a leg (principle 8). The stater's stays whole, less what it
states out; the other side keeps the share of its margin that backs what stays, (N - w) / N, and is paid the rest, so
its ratio of margin to notional is what it was (12.0 % here); the asks scale with it. Unmerged, B's 10 in P1 would back
P1 at 7.8 % after M1's move: the pool keeps the leg better backed, as IR22-1 found the merge does (A's line on M1 from
9.42 to 8.85 with M2 still).

**P12-249** (c, the same move). A pays its fee and its loss in the position: 20 - 3.5 - 0.2 = 16.3. R's held rises by
its gain, 3.5; its M2 row loses B's 5 short units (net and gross), the 100 KAS they were entered at (its entries and its
basis) and their floor, 5 KAS of `F` (5 % of 100); its M1 row is entered again at 10.2. No `f`: B keeps no margin in the
position. R's free coins rise by 8.4: its gain 3.5 and the M2 leg's floor 5, less 0.1 more floor on M1 entered
again at 10.2. Where B states through its own ticket, its fee comes out of R, and A's margin is scaled, the rest paid
to A.

**E2, the other side below its line** (c). M1 at 11.5 and M2 at 19.4: A gains 12, B's due is 8 against its line 9.54
on N 212. A's stop of M2 at 19.5 fires (at 19.45125 or below) but the leg out is WRONG: B is below its line, and A's own
key is to step B first. A close of the whole would stand (the close's rule lets a side close where the other is below
its line). As M2 falls B gains, and at 19.105 or below B stands at its line and the leg out stands: 4.475 KAS of A's M2
loss against 2.75 at 19.45, 1.725 more, while A's M1 gain is 15 and B's pooled margin backs it (P1 alone at 11.5 would
leave B's margin 5 KAS short of A's gain). The delay is bounded by the move that lifts the other side to its line, and
A's loop, where it runs, steps B first. Section 13, question 5.

**The pot.** It falls by the amount and `f`; the position keeps a note's least (0.2 KAS), `f` held so; behind a reserve
the position keeps each side's least as before.

## 7. Security

- **A lie.** A leg out is judged at every row's point (each by its own market's note) and at point 0; the other side's
  line on the whole bounds a lied leg out as it bounds a lied part (PORTS-LIVE, the lied-part table): the most a liar
  nets is the gain at the other side's line less its floor on what stays, here the other legs' floor, so never past a
  lied close's and below a part leaving one base unit.
- **The counterparty executing the side's ticket** takes its own favour within the spread on the leg that leaves (g/2
  of w: 0.24 KAS on E1's 94.5), as on a part's cut notional; on the legs that stay a shade within g moves a gain now
  and gives it back through the entry struck at it.
- **Griefing.** The counterparty can take any leg out as its own statement; it could close the whole already, and part a
  leg to one unit since P1. Each costs it a statement and its bond's risk, writes its time (2,601 DAA to its next) and
  holds the position for its statement's life; a leg leaves once, so at most n - 1 times a position. It ends no ticket
  of the side's but the one on the leg it removed, whose exposure is gone. A stranger states a leg out only through a
  ticket whose trigger holds, judged at row k by leg k's note. Behind a reserve, a leg out that the reserve's test or a
  call gives back costs its Executor its transaction fees (about 0.031 KAS) and leaves the ticket standing, the class of
  LAYOUT-W3 4.5's "holding a side behind with failing parts"; a leg out frees `F`, so the test fails less often than a
  part's.
- **Races.** One statement spends the position: two markets' stops firing at one grid time state one, the other a
  round later on the position after (about a dispute period and a grid, 70 s, later); a leg out against a step, a
  close, a merge or a net, the first to land stands and the other's input is spent. A statement built on a position
  before a leg out names stale places and fails at its spent input. The ticket's k is its leg's place on the position
  stated, so it fires at the new place after legs ahead of it leave.
- **What is closed.** As built, a merge by nobody's signature of two marked positions where neither side stated, by the
  counterparty's key alone where its own time is even, or by an older loop, widens a stop that keeps nothing to every
  market's legs: the loop's guard holds back only its own merges. With the leg out, no merge by anyone changes what a
  ticket does, on the 183 form and behind a reserve in cells a and b up to four legs. Left: both sides behind (a merge
  there is both sides' own act, gap B) and five or six legs behind a reserve (a merge to them needs two legs of one
  market in opposite directions, which a net sets off). (Corrected in the build: also two to four legs behind a reserve
  two of which share a market, of opposite directions, which a merge by nobody may make: there a stranger's execution
  waits for the net, and the side's own loop closes the whole by its own key; the two legs are each other's hedge.)

## 8. Economics

- **A leg out costs a part's** (m, PORTS-LIVE and LAYOUT-W3 4.6): on the 183 form a statement and its apply, about
  0.0196 KAS, plus about 0.001 for the longer state script (e); through a ticket the statement with the note written
  again, about 0.045, and the apply 0.0056 (m, IR14-5), paid by the ticket's fee. Behind a reserve the apply of several
  legs about 0.032 KAS at four legs (e).
- **Against the close as built**, which ends M1's leg too: the side enters M1 again for a close's and a match's fees and
  a second spread (about 0.06 KAS on 50 KAS of notional, PORTS-LIVE 3.5), and its loop places its ticket again
  (0.0834 KAS a placement, m).
- **Against not merging** (the guard): nothing more is paid, but each market's position keeps its own margins. On P12,
  A's line on M1 moves from 9.42 (P1 alone) to 8.85 merged (m, IR22-1): pooling is what principle 8 accepts and what the
  guard withholds from a default stop.
- **Every statement** on the forms carries the longer state script (4.4): about 0.001 KAS on the 183 form, 0.0014 on a
  position of several legs behind a reserve.

## 9. Against leaving it (the guard)

| | The guard, as built | The leg out |
|---|---|---|
| Scripts | none | five changed, +2,080 bytes at four times; no row answer, no layout |
| Stacks | as built | the apply about 195 (e), the deepest of all still 202 |
| Pooling across markets (principle 8) for a stop that keeps nothing, the default | withheld by the loop | made |
| A merge by nobody, by the counterparty alone or by an older loop | widens a whole stop to every market's legs | changes no ticket (cells a and b up to four legs, and the 183 form) |
| What a stop that keeps nothing does | closes every leg of the position | takes its market's leg out; closes a position of one leg |
| A side that wants pooling and a stop | must keep a unit (a dust leg no ticket takes out) or merge by hand and let the stop close all | sets its stop as it likes |
| Two markets' stops at one grid time | each its own position, at once | one, the other a round later (about 70 s) |
| A stop while the other side is below its line | the close stands | waits for the other side's line or the side's own step (E2) |
| Pins, library | as built | new manifests and live library; positions of a library written before keep the guard |

**Recommended: the leg out.** The guard leaves the default stop without pooling and still lets anyone but the loop widen
it, against LAYOUT-W3 4.1's principle (a ticket follows its position through everything others do). The leg out closes
both at the cost of five scripts and no new field, by the precedent the liquidation of a named leg and the 171 family's
leg close set. Its two costs are each a property of a pooled position, not of the leg out: one statement a position at
a time, and the part's line of the other side, which bounds a lie.

## 10. Alternatives not taken

- **A cut to nothing** (100..108 k, u = n_k). Both row answers would change (`u <= size`, and the chain passing the leg
  where nothing is left), and the ends, shown no leg, could not tell a cut to nothing from a cut, so the count would
  need a flag of its own in `said`. The named leg already is that flag and already answered: more bytes for the same.
- **A close that names a leg** (kind 4, 16..24 k, the position going on). `KpfBiAnswerClose` and
  `KpfBiAnswerCloseLegsBehind` pay a position out; making them write it on, with the part's arithmetic and `f`, would
  copy `KpfBiAnswerWithdraw` into them (about 1,000 bytes each at my reading, e). The live forms split the ends by "goes
  on" and "ends"; a leg out goes on.
- **A market out by a mask** (every leg of the ticket's market in one statement, a bit a leg, LEGS's `mask` and the
  whole's `mk` as precedent). The row answers would test the mask and drop the units' check (two legs of one market have
  two sizes), the ends would sum the pieces over it, and a mask of two firing tickets would show two `xn`. It serves
  only two legs of one market and one direction on one position, which the 183 loop joins by a net within two max delays
  and which no position behind a reserve holds (gap C). Not taken; a statement takes one leg.
- **Keep "nothing" as the whole and add a value for the leg** (a keep of -1, say: section 13, question 2's other
  answer). Old meanings stay, but the whole close keeps its mode, its guard and its widening by others' merges; about
  +40 bytes a state script more (the value made nothing on a position of one leg).

## 11. Tests the build needs

**At the engine** (`kpf-protocol`, a new `legout_w3.rs`, beside `legs_w3` and `steplegs_w3`):

- The 183 form, two to six legs, k first, middle and last, a fee leg among them: the side's own leg out (amount nothing,
  and the most), the other side's, a stranger's through a ticket (a level that keeps nothing; the time). Each RIGHT at
  point 0 (`KpfBiAnswerWithdraw`) and at every row (`KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`), and applied
  (`KpfStmtApply`): n - 1 legs, the root without leg k, the count with its mark, the asks scaled, `f` paid, the amount
  paid, the stater's time as 2.2 says.
- WRONG or refused: a leg out of one leg (refused by the state script; WRONG at the end); 16..24 naming a leg on kind 3
  (still WRONG at `KpfBiAnswerClose`, refused by the state script as a step); the head or the units lied (row k WRONG);
  the count not lowered, or lowered by two (point 0 WRONG); the stater below its line; the other side below its line;
  the floor on what stays; `f` wrong.
- The ticket: on two legs or more, a close through a level that keeps nothing refused, the leg out of its k taken, of
  another k refused, a level that keeps units with a leg named refused; the time takes the leg out; on one leg the close
  as built; the note written again; after the apply the side's tickets on the other legs fire, the one on the leg out
  fires on nothing; the side's own leg out ends its tickets.
- Behind a reserve, cells a and b, two to four legs, fee legs: the leg out by the side in the position and by the side
  behind (its fee out of its reserve), applied by `KpfBiApplyWithdrawLegsBehind` (the row's units, gross, entries, the
  ledger's gross, the basis and the bound, `F`, the chain), each against the model and the reserve computed apart
  (`expected`), and 4,000 random books as LEGS ran; two legs to one writes the fixed part without `i9(34)` and the next
  statement goes through `KpfBiStateBehind`, the tickets standing; given back where the reserve is called or fails the
  test, and by `back`.
- Both sides behind, and five legs: the ticket's close of the whole taken, a leg out refused.
- Bytes, stacks (each path's deepest) and masses pinned for the five scripts; `kpf-artifacts check`.

**At the command line** (`kpf-cli`):

- `auditIR22_cli`'s guard tests turned for a library with the leg out: A's stop of M1 keeps nothing, M2's keeps units;
  the loop merges across markets; M1 at its stop, the loop's own key states M1's leg out; M2's leg and its ticket stand;
  the Indexer and the loop read a position of one leg. With a library written before, the guard holds as built.
- A merge by nobody's signature of two marked positions of two markets (as a stranger would send it): A's stop that
  keeps nothing still takes only its market's leg out.
- `position close --market M` by the side: its leg out, the most it may take out, its tickets ended and placed again by
  its loop in one `replace`.
- E2: the leg out refused while B is below its line, said by the tool; A's loop steps B; the leg out stands after.
- Behind a reserve: a leg out through a ticket on a position of two markets in cell a, then the position of one leg
  under `KpfBiStateBehind`.
- The Indexer's reader (`made_of`) of a leg out on both forms; `merge_default_cli`'s merges across markets with a stop
  that keeps nothing.

## 12. Build order, and what is not known

**One build, OUT, of two halves in parallel**: the 183 pair (`KpfBiState`, `KpfBiAnswerWithdraw`, the model of
`bilateral.rs`, the loop's `exits` and `judged`, the tool) and the 249 trio (`KpfBiStateLegsBehind`,
`KpfBiAnswerWithdrawBehind`, `KpfBiApplyWithdrawLegsBehind`, `either_legs.rs`, `bwatch_either.rs`). Then the merge
guard's lift, the pins from one fresh compile, the CLI tests. Then run W3.

**Not known.**

- The stacks and bytes are estimates (4.4); the apply's is measured first, by the padding method (LAYOUT-W3 8).
- The least copy of the new genesis is measured at the build (7 KAS: corrected in the build, 6 was of before the sort's
  out and token collateral; it does not move).
- Whether the founder wants the whole close kept as a ticket's mode (question 2).

## 13. Questions for the founder (each with a recommendation)

1. **Build the leg out, or keep the guard?** Recommended: build it, as build OUT before run W3. It gives the default
   stop principle 8's pooling and makes 4.1's principle hold against anyone's merge, for five scripts and no layout;
   W3 is where merges across markets first run on a node, and the pins move once.
2. **What a level that keeps nothing does on a position of several legs.** Recommended: its leg out; the close on a
   position of one leg (2.3). The other answer keeps "nothing" as the whole and adds a value for the leg (section 10):
   it keeps a stop that closes every market's legs at one market's price, which the loop never places, and with it the
   guard and the widening by others' merges.
3. **The ticket's time on several legs.** Recommended: its leg out, as its levels; an option's day then ends the
   option leg alone. The whole stays the side's own close.
4. **Behind a reserve, where no part of several legs is built** (both sides behind; five or six legs). Recommended:
   the ticket closes the whole there, as now. Both sides behind merge only by both signatures (gap B), and five or six
   legs need two legs of one market in opposite directions, which a net sets off. Building a leg out with both sides
   behind waits for the transaction of two reserves (about 94,000 of 100,000 of transient mass, LAYOUT-W3 3.3).
5. **A leg out while the other side is below its line.** Recommended: WRONG, as a part is (P1's decision 1). It bounds
   a lied leg out by the other side's line; the ticket waits until the other side is back at its line or the side's own
   loop steps it (E2: 1.725 KAS of the stopped leg's loss on 15 of gain). The other answer lets a leg out stand there,
   as a close does, and widens a lie's bound to a close's.
6. **No piece least for a leg out.** Recommended: none. The leg leaves once, at most n - 1 times a position, and a
   stop on a small leg must fire; the part's least stays for parts.
7. **One leg a statement.** Recommended: yes, no mask. Two legs of one market and one direction share a position on
   the 183 form only until the loop's net joins them, and never behind a reserve (gap C).
8. **A step that takes a whole leg out.** A leg of one unit has no step today (STEP 2.1), and a step of n_l units could
   restore where n_l - 1 do not. Recommended: not in OUT. With the leg out built it is a small paper of its own: the
   step's kind 3 naming a leg, and the whole's refusal's deepest step at n_l units on several legs
   (`KpfBiAnswerClose`, `KpfBiAnswerCloseLegsBehind`), each measured already.
9. **The side's own leg out at the command line.** Recommended: `position close --leg K | --market MARKET [--take KAS]`,
   the whole without them as now. A ticket's leg out is stated by the loop's own key of no side, as its parts are.
10. **Positions of a library written before.** Recommended: they keep their scripts, so the loop keeps the second
    guard for them and lifts it for positions of the new library alone; nothing on a live position changes meaning.

## As built (11 December 2026)

Built on branch `par/legout` from `b83b5a5` (the review line `750d682` and this paper). The founder took every
recommendation of section 13: build it before run W3 (1); a level that keeps nothing, and the ticket's time, take the
ticket's leg out of a position of several legs (2, 3); both sides behind, and five or six legs, close the whole as before
(4); a leg out is WRONG while the other side is below its line (5); no piece least (6); one leg a statement (7); no step
of a whole leg (8); `position close --leg K | --market MARKET [--take KAS]` (9); a library written before keeps the
loop's second merge guard (10).

### What was built

- **The scripts.** Five change; no row answer, no layout, no name.
  - `KpfBiState`: `lo`, said's 16..24 of a withdrawal (`16..24 x ((4 - kind) / 2)`, nothing of another kind), not below
    nothing, the count's legs above `(lo + 5) / 6` (two or more where it names a leg); since review IR23-1 one of the
    count's legs, `count % 1000 >= lo + 3 / (lo + 2)`. The units are B's in the leg; `u` is their size, not nothing
    where `lo` names a leg; `k = 100..108 x (1 - o) + lo`; no piece least where `lo` names a leg; the position after
    with the count less `(lo + 5) / 6`. Through a ticket: a kind 2 that names a leg is the ticket's k, its amount the
    fee, `kp` nothing; a close (kind 4) only where the count's legs are 1; the time fires where `kp` is nothing.
  - `KpfBiAnswerWithdraw`: a named leg WRONG of a trace of one row or with no units (since review IR23-1, beyond the
    rows or below nothing too, a trace found wrong reading no piece); `u` the size of the units, `k` from 16..24; the
    tail of `outs` with the count less one.
  - `KpfBiStateLegsBehind`: as `KpfBiState` on its mark path (the count's legs two to four by the fixed part's mark and
    `n <= 4`; since review IR23-4 `lo <= n`); the position after's fixed part with `i9(34)` only where two legs or more
    are left (`i9(34).slice(0, 9 x ((na + 4) / 6))`); a close through a ticket only where the count's legs are above
    four or both sides are behind.
  - `KpfBiAnswerWithdrawBehind`: `ko`, 16..24, WRONG below nothing, above the rows or of one row; the tag and the count
    of the position after from `n - 1`.
  - `KpfBiApplyWithdrawLegsBehind`: the leg k and its cut read at the entry's start (a leg out's cut marked -1); the
    piece `cut + (size + 1) x (1 / (cut + 2))`; the second chain picked by slicing (`u / size`); a row left with no unit
    written as the empty row (since review IR23-2 and IR23-3 its entries nothing, and a row that keeps a unit its own
    head).
- **The model** (`kpf-protocol`). `PosWithdraw::{leg_out, out_units, piece, piece_worth, of_leg_out}`;
  `Bilateral::{take_out, out_by, took_out_at, out_pays, take_max_out_at, leg_out_refusal}`, and the leg out in
  `take_outs_of`, `change_refusal_with`, `take_end_right` and `after_of`; `ExitNote::{fires, out_fires}` (the time fires
  where `kp` is nothing); `Either::{legs_taken_out, legs_out_by, legs_mark_max_out, legs_out_refusal, legs_out_built}`,
  and the leg out in `legs_mark_next_scripted`, `legs_mark_outs`, `legs_mark_refusal`, `legs_mark_end_right` and the
  ticket's path of `state_refusal_with`; `either_legs::mark_test_legs_piece`. The builders `bilateral_leg_out`,
  `bilateral_ticket_out`, `either_build::leg_out_behind`, `ticket_out_legs_behind`.
- **The tool, the loop and the Indexer** (`kpf-cli`).
  - `position close --leg K | --market MARKET [--take KAS]` states the side's own leg out on both forms (183:
    `bilateral_cmds::state_cmd`; behind a reserve: `either_cmds::legs_out_cmd`), by default all above the floor on what
    stays (nothing below 0.1 KAS; a side behind nothing), told before it is signed (the leg, the margins scaled, `f`, the
    lines, the tickets it ends); refused of one leg, above the most, and where either side is below its line, said why.
    `statement apply` says which leg left.
  - `position exit --execute` states the ticket's leg out where a level that keeps nothing or the time fires on a position
    that takes one (`exit_cmds::Pos::takes_out`: several legs on the 183 form; behind a reserve two to four legs, one
    side behind, one leg a row); the ticket's words say "takes leg K's market's leg out whole".
  - The loop's job `exits`: another key's ticket executed so, the position not counted closed; the participant's own
    crossing states its own leg out (`--leg K --take 0`), and its own close of the whole where no leg out is taken.
  - The merge job's second guard (`bwatch::merge_wholes`) is not asked of a position whose library holds the leg out
    (`bwatch::lib_takes_out`: a copy of this tool's `KpfBiState` under it, in `--scripts DIR` or at the node); it stays
    for a library written before. The first guard stays.
  - The Indexer (`made_of`, `registry sync`) reads a leg out through the model on the 183 form, and behind a reserve its
    apply through `mark_test_legs_piece`, writing the position of one leg less (of one leg, its fixed part of one leg).

### Corrections to the paper, and departures, with reasons

1. **The genesis and the least copy.** The paper said "the genesis keeps 66 outputs" and "the least copy (6 KAS now,
   5.87)": those were the numbers before the sort's out and token collateral. The live library's genesis writes 72
   outputs (6,443 bytes, 258,159 grams at 11 KAS a copy) and its least copy is 7 KAS (6.40); no name is added, so none of
   them moves. Corrected in 4.4 and 12.
2. **Two legs of one market behind a reserve.** The paper counted the positions that take no leg out behind a reserve
   as both sides behind and five or six legs. A position of two to four legs, one side behind, two of whose legs share
   a market (of opposite directions: gap C allows them, and a merge by nobody's signature may make one) is a third:
   `KpfBiStateLegsBehind` takes its leg out (it sees no market) and refuses a close through its ticket, but the apply
   holds one leg a row and takes none, so the leg out would be given back. Built: the model refuses such a leg out
   (`legs_out_refusal`, the net first), the participant's own loop closes the whole by its own key at its stop (not
   through the ticket: allowed), and a stranger's execution waits for the net of the two legs (`leg net`). The two legs
   are each other's hedge, so the exposure the stop guards is their difference. Corrected in 2.3 and 7. (Decision 1
   below.)
3. **A row emptied by a leg out.** The paper said everything a leg out asks of the reserve is the part's code with u =
   n_k. A part never empties a row; a leg out may take a row's last leg, and a payer writes such a row as the empty row
   (its market, scale and limit nothing), so that another market may be taken there. The apply writes it so, and the
   model too. (Corrected by review IR23: the build's `78 / (gross - u + 1)` was 1 to 39 where 1 to 77 base units were
   left, and shifted that row's head, IR23-2; and it kept the row's entries, a part's rounding a sompi above its leg's,
   IR23-3. Now `e1 = 1 / (gross - u + 1)` picks the empty head at `78 x e1` and writes the entries times `1 - e1`, and
   the model writes `entered: 0` there.)
4. **The apply reads the leg and its cut first.** The paper's branchless `k = 100..108 x (1 - o) + 16..24`, read where
   the old `kc` was, raised the apply's deepest stack from 193 to 200 (measured: the transient of the reads, with about
   35 items below them); and an `if` around the second chain cost 480 bytes over the four legs unrolled. Built: `kc` and
   `cut` read at the entry's start, where the stack is shallow (a leg out's cut marked -1, made the leg's size in the
   loop by `cut + (size + 1) x (1 / (cut + 2))`), and the chain picked by slicing the new hash and the old by
   `u / size`. With the emptied row, 195 deep, 14,048 bytes (+354).
5. **The bytes.** +1,015 in all, between the paper's "mine" (+520) and four times (+2,080); the state scripts +191 and
   +190, the ends +90 and +190, the apply +354. The stacks: 138, 125, 129, 121, 195 against the paper's about 135, 128,
   130, 123, 195.
6. **The model's payment on a piece of all the notional** (found in the build, not in the paper). `part_paid_within`
   paid nothing where the piece was the whole notional, the scripts the whole margin (a leg out whose other legs are
   worth nothing at their prices, or a part whose piece rounds to the notional). The model now pays as the scripts do.
7. **The ticket's time** (`ExitNote::fires`) fires where `kp` is nothing, of any kind, as the scripts' `kp == 0 && ...`
   now read it: of a close of one leg and of a leg out.
8. **The loop's own leg out takes nothing out** (`--take 0`), so that the side's margin stays behind the legs that stay,
   as a ticket's leg out leaves it (less the fee). The paper said the loop states the leg out; it did not say the amount.
   (Decision 2 below.)

### Security and economics, as built

- **No new trust, no new field.** A leg out is judged at every row by its own market's note and at point 0 by both
  lines, as a part is; the row answers are unchanged.
- **What is closed** (section 7): on the 183 form and behind a reserve in cells a and b up to four legs of as many
  markets, no merge by anyone changes what a ticket does; the loop merges across markets with any stops for a library
  that holds the leg out. Left: both sides behind, five or six legs, and two to four legs of which two share a market
  (correction 2), where a ticket closes the whole by its side's own key, or (both behind, five or six legs) through it.
- **Costs** (m): a leg out on the 183 form is a part's statement and apply, `KpfBiState` 191 bytes longer (every
  statement on the form carries it: 0.000382 KAS more at the relay floor, as `bilateral_step2`'s rounds pin it); behind a
  reserve `KpfBiStateLegsBehind` 190 bytes longer, and the apply of a leg out of four legs, two with a fee, through the
  side behind's ticket, 17,601 bytes (compute mass 22,091, transient 70,404, storage 5,539). The heaviest transaction of
  the project is still LEGS's apply of four legs with a part paying the side in the position, 17,603 bytes and a
  transient mass of 70,412 (17,249 and 68,996 before: the apply 354 bytes longer); every transaction is under 100,000 in
  every mass. (After review IR23 each is 40 bytes longer, and every statement on the 183 form 3: "The corrections of
  review IR23" below.)

### Decisions for the founder (each with a recommendation, taken)

1. **Two legs of one market behind a reserve take no leg out** (correction 2). Recommended: accept. They are each
   other's hedge, the side's own loop closes the whole at its stop, and `leg net` restores the leg out; letting
   `KpfBiStateLegsBehind` take a ticket's close there would need every leg's market shown to it.
2. **The loop's own leg out takes nothing out** (correction 8). Recommended: as built: a stop moves no margin; the side
   withdraws by its own act.
3. **A row a leg out empties is the empty row** (correction 3). Recommended: as built, as a payer writes it.
4. **A library written before is told by its copies** (`bwatch::lib_takes_out`): one with no copy of this tool's
   `KpfBiState` found keeps the second guard, and so does one the loop cannot read (no `--scripts DIR`, no node).
   Recommended: as built: the guard is the safe side.

### Bytes and stacks, measured

The deepest is the compiler's (section 4.4's padding: 245 less the first padding refused), the same as the engine's runs
of `legout_w3`'s paths.

| Script | Bytes before | Bytes at OUT | After review IR23 | Paper (e: mine; four times) | Deepest before | Deepest at OUT | After review IR23 | Paper (e) |
|---|---|---|---|---|---|---|---|---|
| `KpfBiState` | 3,858 | 4,049 | 4,052 | 3,990; 4,380 | 131 | 138 | 138 | about 135 |
| `KpfBiAnswerWithdraw` | 3,858 | 3,948 | 3,964 | 3,930; 4,160 | 125 | 125 | 125 | about 128 |
| `KpfBiStateLegsBehind` | 4,577 | 4,767 | 4,773 | 4,750; 5,280 | 126 | 129 | 129 | about 130 |
| `KpfBiAnswerWithdrawBehind` | 4,322 | 4,512 | 4,512 | 4,420; 4,700 | 120 | 121 | 121 | about 123 |
| `KpfBiApplyWithdrawLegsBehind` | 13,694 | 14,048 | 14,088 | 13,740; 13,870 | 193 | 195 | 195 | about 195 |
| **Total** | | **+1,015** | **+1,080** | +520; +2,080 | | | | |

- The deepest of all is still the fee merge's 202, 28 below the budget of 230 and 42 below the engine's 244.
- The row answers (`KpfStmtAnswerRow` 2,871, `KpfBiAnswerRowHoldingFee` 3,337) and every other script are unchanged.

### Pins, old to new

Every pin was taken from a fresh compile (`kpf-artifacts write`, then `kpf-artifacts check`: "pinned artifacts match a
fresh compile"), none by hand.

| What | Before (`b83b5a5`) | Now | Where |
|---|---|---|---|
| The 183 manifest | `ad1ef3af` | `a7efdfbd` | `either_engine` |
| The 249 manifest | `eff5efab` | `5e0b26d9` | `either_engine` |
| The default manifest | `aaa9af8a` | unchanged | `either_engine` |
| The live library, first 28 (`KpfBiState` and `KpfBiAnswerWithdraw` among them) | `5a99f5bd` | `fffa996d` | `either_engine` |
| The live library, all 62 | `3d429579` | `6a8516bb` | `either_engine` |
| Its genesis at 11 KAS a copy (72 outputs, 6,443 bytes, 258,159 grams: no name more) | `822fd84b` | `a7399b26` | `either_engine` |
| Its registry of four anchors | `76b8b19e` | `d511422a` | `either_engine` |
| The least copy, and the genesis at it | 7 KAS (6.40), 405,695 grams | unchanged | `either_engine` |
| A library written before: first 93 and all 119 | `0030c944`, `c4c21f20` | `bc15b266`, `506fd544` | `either_engine` |
| Its genesis and registry (11,402 bytes, 465,419 grams throughout) | `3f0c4a66`, `3c9d3383` | `105db318`, `3b433cca` | `either_engine` |

The scripts' sizes and stacks are pinned where they were (each said in its test): `KpfBiState` and `KpfBiAnswerWithdraw`
in `auditIR16_part`, `auditL_layout`, `auditP1_part`, `auditSTEP_step`, `bilateral_fee`, `bilateral_legs` and
`bilateral_step2`; `KpfBiAnswerWithdrawBehind` in `auditIR19_part_behind`, `auditM1_mark`, `auditM2_fee_mark`,
`auditM3_both_behind`, `auditP2_part_behind` and `auditSTEP_step`; the three of the 249 form in `either_engine`,
`legs_w3` and `steplegs_w3`; all five in `legout_w3`. `bilateral_step2`'s rounds at the relay floor carry the
statement's 191 bytes more: 38,200 sompi more each.

### Tests

- `crates/kpf-protocol/tests/legout_w3.rs`, 11 tests:
  - `legs_out_of_two_to_six_legs`: the 183 form, 2 to 6 legs of three markets, a fee leg among them; leg 1, the middle
    and the last taken out by each side's own key, nothing out and the most; stated, row k (`KpfStmtAnswerRow`,
    `KpfBiAnswerRowHoldingFee`) and the end RIGHT, applied by `KpfStmtApply`: the position after as computed apart
    (n - 1 legs, the count less one with its mark and flag, the asks and the other side's margin scaled), `f` and the
    amount paid.
  - `the_book_p12`: E1 to the sompi through A's ticket of M2 by a stranger (A 16.3, B 12.19847329, the asks 2.07633588,
    `f` 11.30152671 to B, the pot 28.49847329; A's floor on what stays 5.61, B's line 8.8425); the close through the
    ticket refused by the model and `KpfBiState`; a leg out of another k, and a level that keeps units with a leg named,
    refused; the time takes the leg out and closes no position of two legs; after the apply the ticket of M1 fires on
    the leg that stays and closes it, the one of M2 fires on nothing; the side's own leg out ends its tickets, the
    counterparty's does not; on one leg the close as built, no leg out.
  - `e2_the_other_side_below_its_line`: E2: WRONG at 19.40 (B 8 against its line 9.54), said why by the model; RIGHT at
    19.10 (B 9.5 against 9.4725).
  - `wrong_or_refused_183`: a leg out of one leg refused and its end WRONG; a liquidation that names a leg of several
    WRONG; the head or the units lied, row k WRONG; the count not lowered, lowered by two, `f` a sompi off, the floor
    passed, the stater below its line: point 0 WRONG; a key of no side without its ticket refused.
  - `a_merge_by_nobody_then_a_stop_of_one_market`: two marked positions of two markets merged by nobody's signature; A's
    stop of market 1, through a stranger, takes market 1's leg out alone.
  - `legs_out_behind_applied`: 2, 3 and 4 legs, cells a and b, a fee leg among them; leg 1 and the last out by the side
    in the position (the most), the side behind (nothing), and each side's ticket by a stranger; the end RIGHT (WRONG
    refused), applied: R as computed apart (`expected`, the leg whole out by `leave_fee`), `held - owed >= F`; of two
    legs the position of one leg with the fixed part of one leg, and a mark of it through `KpfBiStateBehind`.
  - `p12_behind_a_reserve`: P12-249 to the sompi: A 16.3, R's held 3.5 more, its M2 row left empty, `F` 4.9 less, its
    free coins 8.4 more, no `f`.
  - `legs_out_behind_given_back`: R called gives it back; `back` a grid step after, not before.
  - `no_leg_out_where_none_is_built`: both sides behind (the ticket's close taken, its end RIGHT, a leg out refused); five
    legs (the close taken, a leg out refused); two legs with one side behind (the ticket's close refused by the model and
    `KpfBiStateLegsBehind`).
  - `random_books_of_legs_out`: 2,000 random books behind a reserve, every leg out the apply takes keeping
    `held - owed >= F`, R as computed apart.
  - `sizes_stacks_and_masses`: the five scripts' bytes, the stacks within the compiler's deepest, the heaviest leg out's
    masses under 100,000.
- Turned for the leg out, each said in its test: `auditL_layout` (a ticket on leg 2 of two markets, and one that follows
  its leg to another place, take their leg out where they closed the whole), `birth_w3` (a stop of a merged position of
  two markets takes its own leg out), `auditIR14_exit` and `auditX1_exit` (two legs of one market behind a reserve: the
  ticket's close refused, B's own close stands), `bilateral_legs` (a take that names a leg of two is its leg out, taken).
- `crates/kpf-cli/tests/legout_cli.rs`, 7 tests: the loop of this tool's library merges across markets with a stop that
  keeps nothing, and at that stop states its market's leg out through the ticket by its own key of no side (or A's own
  leg out, nothing taken out), the other market's ticket standing; a stranger's merge by nobody and a stop of one market;
  `position close --market` and `--leg` (the most by default, `--take`, refusals); E2 refused and said; a leg out behind a
  reserve through a ticket and by each side, the position of one leg going on under `KpfBiStateBehind`; two legs of one
  market behind a reserve take no leg out; the Indexer's reader of a leg out on both forms.
- Turned at the command line: `auditIR22_cli`'s guard test (the merge made for this tool's library; the guard's every
  assertion kept against a folder of copies of other bytes, which stands for a library written before) and its
  part-on-one-market test's words; `merge_default_cli`'s merge across markets with levels that keep nothing;
  `legs_behind_cli`'s cut of all of a leg's units, refused as the leg out it is.

Run each alone as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test legout_w3` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test legout_cli`.

Totals at build OUT: `kpf-protocol` 919 tests in 100 targets (its unit tests and doc tests among
them), all passing, `legout_w3` the longest at about 26 minutes; `kpf-cli` 318 in 56, all passing;
`kpf-artifacts check`: "pinned artifacts match a fresh compile".

### The corrections of review IR23 (11 December 2026)

`docs/audit/REVIEW-IR23-leg-out.md` found two High, a Medium and a Low in the build, and two notes; each is fixed or
recorded here, and each has a "Fixed" line there.

- **IR23-1 (high): a leg out that named no leg.** `KpfBiState` held 16..24 only to nothing or more, so a leg of 7 or
  more made `(lo + 5) / 6` two or more: leg k (`100..108 x (1 - o) + lo`) any row, the piece any amount and the count
  two or more less, RIGHT at every point. Now its one count check is `require(count % 1000 >= lo + 3 / (lo + 2))`: the
  named leg is one of the count's legs (the exact bound; six at the most, so `(lo + 5) / 6` is 0 or 1), and the count is
  two legs at the least where it names leg 1, one where it names none. `KpfBiAnswerWithdraw` answers WRONG where
  `skip < 0 || skip > n`, and a trace found wrong before the piece reads no piece (`u` is 108..116 times `ok`), so that
  `kc` is read only of a skip so bounded and the end of a trace found wrong before the piece is always answered (not
  the review's skip set to nothing: `kc` would then be read from 100..108, any number in a forged statement, and the
  answer could fail on a row not said; not every end, review IR24-1 found: a scale or a cut said past 64 bits failed the
  piece at `u - 1`, now refused at the statement, and a forged row past 64 bits fails the end, which is then answered at
  that row where the trace is the position's, and WRONG at point 0 where its last row is not, review IR25-1: "The
  corrections of review IR24" and "of review IR25" below). The
  model: `change_refusal_with` refuses a leg beyond the count's, `take_outs_of` writes no outputs of it,
  `take_end_right` answers a leg beyond the rows WRONG before its piece.
- **IR23-2 (high): a reserve row left with 1 to 77 base units got a shifted head.** Correction 3's
  `78 / (gross - u + 1)` was 1 to 39 there. Now `e1 = 1 / (gross - u + 1)`, 1 where the row is left with no unit and 0
  otherwise, slices the head at `78 x e1`. The other selectors of the build hold (`(lo + 5) / 6`, `(skip + 5) / 6` and
  `(ko + 5) / 6` with the leg bounded; `9 x ((na + 4) / 6)`; `u / size`; `1 / (cut + 2)`; `(f + f) / (f + 1)` and
  `(fp + fp) / (fp + 1)`), and the model kept the head.
- **IR23-3 (medium): a row a leg out emptied kept its entries' rounding.** A part or a step at a price that does not
  divide leaves a row's entries a sompi above its leg's; the leg out then left the row entered at 1, not the empty row
  `KpfResTakeLeg` takes a market in. Now the apply writes the entries times `1 - e1`, and `mark_test_legs_piece`
  `entered: 0`, where the row is left with no unit, as a payer writes it. (Correction 3 above is so corrected.)
- **IR23-4 (low).** `KpfBiStateLegsBehind` `require(lo <= n)` in the mark path; the model refused it already.
- **IR23-5 (note)**: as decision 1, no change.
- **IR23-6 (note): an option leg taken out, a known gap.** The scripts would take an option leg out by its holder,
  and the 183 end's floor on what stays falls by the option's underlying, which the holder's notional never counted. No
  cheap guard is in the scripts: `KpfBiState` sees no leg's direction (said's 25..57 hashes the row's kind with the
  market's name, which it is not shown, and an option's units are its size, as a futures leg's where A is short), and
  the row answers that see the leg serve every statement of the form. What guards it now: no script writes an option
  leg on these forms (a match writes futures legs, direction 1; merges, nets and hand-overs keep the legs they are
  given); the model and the tool refuse any leg out of an option (`leg_out_refusal`); behind a reserve the apply asks
  every leg to be futures, so such a leg out would be given back by `back`. To settle with the option leg's own row
  answer (`docs/DESIGN-LAYOUT-W3.md`, 6.1), before an option leg is live on these forms: it answers a leg out of an
  option WRONG, or the end counts the underlying.
- **A library of OUT's scripts.** `bwatch::lib_takes_out` knows a library that holds the leg out by a copy of this
  tool's `KpfBiState` bytes, so one written with OUT's scripts is read as a library written before: the loop keeps its
  second merge guard there, the safe side (decision 4).

**Bytes and stacks** (m: `kpf-artifacts`'s compile; the deepest by the padding of section 4.4):

| Script | Bytes at OUT | Bytes now | Deepest at OUT | Deepest now |
|---|---|---|---|---|
| `KpfBiState` | 4,049 | 4,052 | 138 | 138 |
| `KpfBiAnswerWithdraw` | 3,948 | 3,964 | 125 | 125 |
| `KpfBiStateLegsBehind` | 4,767 | 4,773 | 129 | 129 |
| `KpfBiAnswerWithdrawBehind` | 4,512 | 4,512 | 121 | 121 |
| `KpfBiApplyWithdrawLegsBehind` | 14,048 | 14,088 | 195 | 195 |
| **Total** | | **+65** | | |

A second `require(lo <= count % 1000)` beside the count check measured 4,073 bytes and 141 deep, and the review's
`require(lo <= 6)` 4,053 and 138: the one check is exact, the least bytes, and no deeper. The apply's 40 bytes are 10 a
leg, unrolled four times. The deepest of all is still the fee merge's 202. Every statement on the 183 form carries 3
bytes more (600 sompi at the relay floor); the apply of a leg out of four legs, two with a fee, through the side
behind's ticket is 17,641 bytes (m: compute mass 22,131, transient 70,564, storage 5,539; 17,601, 22,091, 70,404 and
5,539 at OUT), and LEGS's apply of four legs with a part paying the side in the position, still the heaviest, 40 bytes
longer too (e: 17,643 bytes, a transient mass of about 70,572): every mass under 100,000.

**Pins, old to new** (each from a fresh compile: `kpf-artifacts write`, then `kpf-artifacts check`, "pinned artifacts
match a fresh compile"):

| What | At OUT | Now | Where |
|---|---|---|---|
| The 183 manifest | `a7efdfbd` | `3948b8cd` | `either_engine` |
| The 249 manifest | `5e0b26d9` | `e95579b7` | `either_engine` |
| The default manifest | `aaa9af8a` | unchanged | `either_engine` |
| The live library, first 28 (`KpfBiState` and `KpfBiAnswerWithdraw` among them) | `fffa996d` | `c15ba033` | `either_engine` |
| The live library, all 62 | `6a8516bb` | `5e8218f8` | `either_engine` |
| Its genesis at 11 KAS a copy (72 outputs, 6,443 bytes, 258,159 grams: no name more) | `a7399b26` | `06802798` | `either_engine` |
| Its registry of four anchors | `d511422a` | `bc174f3a` | `either_engine` |
| The least copy, and the genesis at it | 7 KAS (6.40), 405,695 grams | unchanged | `either_engine` |
| A library written before: first 93 and all 119 | `bc15b266`, `506fd544` | `b590f177`, `94f1f29a` | `either_engine` |
| Its genesis and registry (11,402 bytes, 465,419 grams throughout) | `105db318`, `3b433cca` | `5fdbc2d3`, `d0bf2bfd` | `either_engine` |

The scripts' sizes are pinned where build OUT pinned them (`auditIR16_part`, `auditL_layout`, `auditSTEP_step`,
`bilateral_fee`, `bilateral_legs`, `bilateral_step2`, `either_engine`, `legs_w3`, `steplegs_w3`, `legout_w3`); no stack
pin moved. `bilateral_step2`'s rounds at the relay floor carry the statement's 3 bytes more: 600 sompi more each.

**Tests.** `crates/kpf-protocol/tests/auditIR23_legout.rs`, 4 tests, each failing before its fix at the place it
names (run against the artifacts as built at OUT):

- `ir23_1_a_leg_beyond_the_legs_183`: positions of three and four legs, a withdrawal of 25 KAS naming legs 7 to 13 (leg
  k 1 by 100..108, a piece of 20.7 units), with the outputs `KpfBiState` computed of it at OUT: refused by
  `KpfBiState` and by the model (`change_refusal_with`, `take_outs_of`, `take_end_right`); its end, forged, answered
  WRONG at the engine and its RIGHT refused; a true leg out of the last leg stands, RIGHT. At OUT the first was taken.
- `ir23_1_a_leg_beyond_the_legs_249`: three and four legs behind a reserve, a mark naming legs 7 to 13 with the outputs
  `KpfBiStateLegsBehind` computed of it at OUT: refused by the script and by the model. At OUT the first was taken.
- `ir23_2_rows_left_with_a_few_units`: R short 1, 2, 3, 77 and 78 base units in its M1 row, by a part of the M1 leg,
  then by a leg out of the position's other leg: M1's row keeps its head and units, the model's apply is taken, and R's
  owner withdraws 10 KAS after each (`KpfResWithdrawBilateral` reads the row's scale). At OUT the part's apply leaving 1
  base unit was refused.
- `ir23_3_a_part_at_a_rounding_price_then_the_leg_out`: the review's sequence: after a part of 1.99999999 units at
  20.00000001 R's M1 row is entered at 79.99999984 against its leg's 79.99999983; after the leg out of M1 at 20 it is
  `ReserveRow::EMPTY`, and a leg of M2 is taken in it. At OUT the leg out's apply (the model writing the empty row) was
  refused.

Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR23_legout`.

Totals, on this branch's last code: `kpf-protocol` 923 tests in 101 targets (its unit tests and doc tests among them),
all passing, `legout_w3` the longest at about 25 minutes; `kpf-cli` 326 in 57 (the merge of main brought
`next_grid_cli`), all passing, no test of it turned (the tool states no leg beyond the count's: `leg_out_refusal`);
`kpf-artifacts check`: "pinned artifacts match a fresh compile".

### The corrections of review IR24 (11 December 2026)

`docs/audit/REVIEW-IR24-legout-fixes.md` found the corrections of review IR23 right, and one High outside them, from
build STEP, with two notes; each is fixed or recorded here, and each has a "Fixed" line there.

- **IR24-1 (high): a scale or a cut said past 64 bits.** A part, a leg out and a step say the cut leg's scale at 91..99
  and the cut (a leg out's units) at 108..116; the state scripts held neither, and the end computes the piece at `u - 1`
  beside the one at `u`. A scale of 10^18 and a cut of 10^18 were taken: the piece at `u - 1` passed 64 bits, so that
  the end was answered by neither verdict (its dispute lapsed, both bonds back) and the model's judge panicked on it in
  the counterparty's loop, every round, so that nothing was disputed. Fixed at every level:
  - **The scripts.** `KpfBiState`, `KpfBiStateBehind` and `KpfBiStateLegsBehind`, where a piece is read, hold the scale
    said to 1 to `SCALE_MAX` (`require(SCALE_MAX / sc > 0)`, the cheapest exact check) and the cut to above nothing
    (`require(u > 0)`). Each product of the piece at `u - 1` is then no larger than the same product at `u`, than the
    price, or than 10^18, and each sum no larger than the piece at `u`, which the state script computes; row k's
    `size - u` stays within 64 bits too. The cut is held beside the scale, beyond the review's recommendation: a cut of
    -(2^63 - 1) at a scale of 10^9 and a price of 1 was taken, its piece about -9.2 x 10^9, while both the end's
    `u - 1` and row k's `size - u` passed 64 bits, so that neither point 0 nor row k was answered. No honest piece is
    refused: a leg's scale is 1 to `SCALE_MAX` (the matches), and a part or a step cuts 1 to n - 1 units.
  - **The model.** `bilateral::engine`, the engine's arithmetic, and `worth_checked`; a twin of each end's arithmetic on
    what the stater wrote (`Bilateral::withdraw_end_fails`, `close_end_fails`; `Either::mark_end_fails`,
    `close_end_fails`); `end_judged` has no verdict where it fails, `end_right` is WRONG there, and `wrong_point_band`
    names the first row wrong at its own prices (`wrong_row`), point 0 where none is. No panic on any number a stater
    writes into an end: the step ends' pieces by `worth_checked`, `take_end_right`'s floor only once the trace is the
    position's, `cut_scaled` by `cut_scaled_checked`, the 249 floor and whole refusal. The state scripts' twins refuse
    the scale and the cut (`change_refusal_with`, `take_outs_of`, `step_outs_of`, `either::piece_said_refusal`).
  - **The loop.** `judged` runs under `unpanicked` (`catch_unwind`): a panic in judging is an alarm, and the round goes
    on. A dispute of point 0 whose end no verdict answers is answered WRONG at the wrong row (the row answers take a
    point other than the one disputed where they answer it WRONG), left to lapse where no row is wrong; the loop's own
    dispute of such an end chains no answer of point 0.
  - **The paper.** The end is answered wherever its trace is found wrong before the piece (IR23-1 above, narrowed); a
    scale or a cut said past 64 bits in a part, a step or a leg out is refused at the statement (review IR25-3: of a
    whole liquidation they are read only by its end, of a trace found right so far); a forged row whose numbers pass 64
    bits in an end is answered at that row where the trace is the position's (review IR25-1: of a trace whose last row
    is not, the end reads no number, and point 0 is WRONG).
- **IR24-2 (note): the 249 end reads a piece of a trace found wrong.** Not changed, as recommended: no statement its
  state scripts take reaches it. At `KpfBiAnswerWithdrawBehind`'s next change, `u` times `ok`, as the 183 end.
- **IR24-3 (note): the spec page of `KpfBiState`** named two checks; it names the one.

**Bytes and stacks** (m: `kpf-artifacts`'s compile; the deepest by the padding of section 4.4):

| Script | Bytes before | Bytes now | Deepest before | Deepest now |
|---|---|---|---|---|
| `KpfBiState` | 4,052 | 4,068 | 138 | 138 |
| `KpfBiStateBehind` | 4,531 | 4,546 | 123 | 123 |
| `KpfBiStateLegsBehind` | 4,773 | 4,789 | 129 | 129 |
| `KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind` | 3,964; 4,512 | the same | 125; 121 | the same |
| **Total** | | **+47** | | |

The scale's check is 10 bytes, the cut's 6 (`sc > 0` beside `sc <= SCALE_MAX` measured 2 more, a joined `&&` the same 16);
`KpfBiStateBehind` takes them in 15. The deepest of all is still the fee merge's 202. Every
statement on the 183 form carries 16 bytes more (3,200 sompi at the relay floor).

**Pins, old to new** (each from a fresh compile: `kpf-artifacts write`, then `kpf-artifacts check`, "pinned artifacts
match a fresh compile"):

| What | Before | Now | Where |
|---|---|---|---|
| The 183 manifest | `3948b8cd` | `ec81744e` | `either_engine` |
| The 249 manifest | `e95579b7` | `f9658491` | `either_engine` |
| The default manifest | `aaa9af8a` | unchanged | `either_engine` |
| The live library, first 28 (`KpfBiState` among them) | `c15ba033` | `e0cff1c6` | `either_engine` |
| The live library, all 62 | `5e8218f8` | `110629ae` | `either_engine` |
| Its genesis at 11 KAS a copy (72 outputs, 6,443 bytes, 258,159 grams: no name more) | `06802798` | `5a709b04` | `either_engine` |
| Its registry of four anchors | `bc174f3a` | `d1ee2ea5` | `either_engine` |
| The least copy, and the genesis at it | 7 KAS (6.40), 405,695 grams | unchanged | `either_engine` |
| A library written before: first 93 and all 119 | `b590f177`, `94f1f29a` | `7c9839c1`, `60f37a3f` | `either_engine` |
| Its genesis and registry (11,402 bytes, 465,419 grams throughout) | `5fdbc2d3`, `d0bf2bfd` | `0e849233`, `94eb508c` | `either_engine` |

The scripts' sizes are pinned where they were (`auditIR16_part`, `auditIR19_part_behind`, `auditL_layout`,
`auditM1_mark`, `auditM2_fee_mark`, `auditM3_both_behind`, `auditP2_part_behind`, `auditSTEP_step`, `bilateral_fee`,
`bilateral_legs`, `bilateral_step2`, `either_engine`, `legs_w3`, `steplegs_w3`, `legout_w3`); no stack pin moved.
`bilateral_step2`'s rounds at the relay floor carry the statement's 16 bytes more: 3,200 sompi more each.

**Tests.** `crates/kpf-protocol/tests/auditIR24_scale.rs`, 4 tests; the three at the engine fail against the scripts
before the fix, at the state scripts (each statement was taken), and the model's panicked before (the review's run):

- `ir24_1_the_review_step_and_leg_out_183`: the review's step (P, a scale and a cut of 10^18) and leg out (three legs, a
  scale and units of 10^18, 25 KAS), the outputs as `KpfBiState` computes them: refused by `KpfBiState` and by the model
  (`change_refusal`, `step_outs_of`, `take_outs_of`); judged without a panic, `end_judged` none, named at row k (points
  1 and 3); held as a library written before held them, point 0 disputed and refused both ways, row k answered WRONG on
  that dispute.
- `ir24_1_the_scale_and_the_cut_183`: B's step of P183 at 9.42, taken; said at `SCALE_MAX`, taken and its end answered
  WRONG; at `SCALE_MAX` + 1, nothing, below nothing, or its cut below nothing, refused by the script and the model.
- `ir24_1_the_scale_and_the_cut_249`: the same of a step of one leg behind a reserve, of a step of two legs and of a leg
  out of two (the asks nothing, so that the outputs do not hang on the piece); a step of a scale and a cut of 10^18
  judged at row 1, point 0 refused both ways, row 1 answered WRONG on its dispute.
- `ir24_1_the_model_judges_every_number_without_a_panic`: 1,152 statements of kinds 2 to 4 on both forms, each with a
  number at an edge of 64 bits in a place a stater writes: no panic, and each end no verdict answers named at a row or
  at point 0.

`kpf-cli`'s `bwatch::tests::ir24_1_a_step_past_64_bits_is_judged_at_its_row`: the loop judges the review's step WRONG at
its row 1, its end answered by neither verdict (it panicked before), and a panic in judging is caught.

Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR24_scale`.

Totals, on this branch's last code: `kpf-protocol` 927 tests in 102 targets (its unit tests and doc tests among them;
the run was stopped once for the machine's memory and resumed target by target), all passing, `legout_w3` the longest
at about 35 minutes; `kpf-cli` 327 in 57, all passing; `kpf-artifacts check`: "pinned artifacts match a fresh
compile".

### The corrections of review IR25 (11 December 2026)

`docs/audit/REVIEW-IR25-scale-fixes.md` found the scale and the cut held right and the twins exact, and two High (one
introduced by the fix of IR24-1), a Medium and two notes; each is fixed here at every level, the scripts now, and has a
"Fixed" line there.

- **IR25-1 (high, introduced by IR24-1's fix): a dead end named at a row only its stater opens.** Where an end had no
  verdict, `wrong_row` named the last row of a trace whose chain was not the position's: a row made of a leg of the
  stater's own (B's liquidation of A, row 2 of a leg at a price of 2^62: the deepest step of leg 2, 4 x 2^62, failed
  `KpfBiAnswerClose`). The loop disputed it, could not answer it, and the stater answered it RIGHT: the loop's bond
  lost, the position stopped, the pot to B. Fixed:
  - **The scripts.** The five ends read the last row only where its chain is the position's root, and zeros otherwise;
    the close ends read the legs' deepest step, and the 249 mark end the piece (`u` times `ok`, IR24-2's note) and the
    amount the side in the position pays (`pa`), only of a trace found right so far. So a trace whose last row is not
    the position's is WRONG at point 0, whatever it says; one whose last row is, and whose numbers fail an end, is
    answered at a row of the position's own chain, which anyone opens (the row after the last row of another chain, or
    the first row wrong). Beyond the review's recommendation (the deepest step alone, `x` times `ok`): every number of a
    made-up last row failed the ends before any deepest step, as B's close whose made-up row says a gain of 2^63 - 2
    (A's margin and the gain) and A's withdrawal whose made-up last row keeps 2^63 - 1 whole (the floor's sum), each
    taken by `KpfBiState`; with the deepest step alone guarded they were left dead at point 0 (the dispute lapsing, the
    position held at no cost, once a window). The amount: the 249 state scripts hold a step's amount only beside the
    row's gain (`mo = margin + gain - amount`), so that the row read as zeros asks the amount read so too.
  - **The model.** The twins as the scripts (`withdraw_end_fails`, `close_end_fails`, `mark_end_fails`, the 249 twins
    told the stater's key, which the script's `ok` holds where it reads the piece, the amount or the units); `end_right`
    WRONG of a trace whose last row does not carry the root before any number of it is read; `wrong_row` names no row
    where the last row carries neither the root nor the seed, so that `wrong_point_band` names point 0.
  - **The loop.** The answer of an end or a row is built before its dispute is sent (`answer_first`: the dispute built,
    the answer built on its output), and the point is disputed only where that answer is WRONG. Where it is not built,
    or is RIGHT: of an end no verdict answers point 0 is disputed instead (nobody answers it either way: it lapses, both
    bonds back), else nothing is sent and an alarm said. The loop sends no dispute it cannot answer WRONG but that
    lapse.
- **IR25-2 (high): a spent statement's position after past 64 bits ended the walk.** The loop's walk, the Indexer and
  `statement apply` computed it in plain 64-bit arithmetic outside `unpanicked`: a close whose last row's gain is
  2^63 - 2, or a leg out of one unit at a scale of 10^9 and a price of 2^62, each taken by `KpfBiState`, ended every
  loop and Indexer that read its spend, at every start. Fixed: the position after by the engine's arithmetic
  (`took_at`, `took_out_at`, `took_cut_at`, `step_after`; `None` past 64 bits), the 249 walk's piece by `worth_checked`;
  the walk's `made_of`, the Indexer's `candidates` and `statement apply`'s position after under `unpanicked`, a spent
  object whose reading panics moved aside to `spent/` with an alarm, and a spent statement of the 183 form whose spender
  made an output not rebuilt the same (never read again). On the 183 form no script takes a statement that fails at its
  apply: `KpfBiState` computes the position after itself, of the units and the scale said, and `KpfStmtApply` pays its
  outputs as stated; the model's overflowed on numbers no script computes (a close's position after, which a close has
  not, and a leg out's piece of the leg's own size and scale). On the 249 form the apply computes the move of the leg's
  own size and scale at the row's price, which a price far past the leg's limit fails (2^62 does): such a statement is
  wrong at its row, given back at its grid step where it stood unapplied (`KpfBiApplyWithdrawBehind.back`), and the
  model has no position after of it.
- **IR25-3 (medium): the 249 whole refusal read units and a scale no row holds.** `KpfBiAnswerCloseBehind` multiplied
  the units and the scale said by the row's price whatever `ok` was: a liquidation naming leg 2 of one, 10^18 units at a
  scale of 1, failed both verdicts (the dispute lapsing, the position held). Fixed: `v` times `ok`; the model's
  `Either::close_end_made` the same, with the three conditions the script's `ok` holds there. The paper's "a scale or a
  cut said past 64 bits is refused at the statement" (the corrections of review IR24 above) is narrowed to a part, a
  step and a leg out: of a whole liquidation they are read only by its end, of a trace found right so far.
- **IR25-4 (note): the tests.** `auditIR25_dead` reaches `after_of_kind` with the review's statements and review IR24's
  sweep, judges at the statements' own prices as `judged` does, and pins the scale check by a case it alone refuses;
  `kpf-cli` runs the review's statement through the loop's dispute flow and a spent statement through the walk.
- **IR25-5 (note): `unpanicked`'s doc** names what it wraps and what each caller does with a panic.

**Bytes and stacks** (m: `kpf-artifacts`'s compile; the deepest by the padding of section 4.4):

| Script | Bytes before | Bytes now | Deepest before | Deepest now |
|---|---|---|---|---|
| `KpfBiAnswerWithdraw` | 3,964 | 3,972 | 125 | 125 |
| `KpfBiAnswerClose` | 4,077 | 4,088 | 122 | 122 |
| `KpfBiAnswerWithdrawBehind` | 4,512 | 4,535 | 121 | 121 |
| `KpfBiAnswerCloseBehind` | 3,819 | 3,823 | 122 | 122 |
| `KpfBiAnswerCloseLegsBehind` | 5,204 | 5,200 | 129 | 129 |
| **Total** | | **+42** | | |

The last row is read into a variable of a block and taken where its chain is the root (comparing the chain in the
trace's own slice measured 10 bytes more in `KpfBiAnswerClose`); the check of a trace of no row, or of a trace of the
wrong length, goes, the zero row's chain making it. The deepest step guarded once at its block (`kind * ok == 3`, 3
bytes) where `x` times `ok` costs 3 in each of the six unrolled legs (18). The 249 mark end's row stands in a block of
its own: at the entry's scope it measured 87 bytes more and one item deeper. No state script, row answer or apply
changes; the deepest of all is still the fee merge's 202. The answers' transactions carry the bytes (m,
`steplegs_w3`'s `sizes_stacks_and_masses`): the answer of a whole of four legs behind a reserve 7,776 bytes (7,780
before), compute mass 11,096, transient 31,104, storage 12,206; of a whole of six legs on the 183 form 7,049 (7,038
before), compute 10,369, transient 28,196, storage 11,156: every mass under 100,000.

**Pins, old to new** (each from a fresh compile: `kpf-artifacts write`, then `kpf-artifacts check`, "pinned artifacts
match a fresh compile"):

| What | Before | Now | Where |
|---|---|---|---|
| The 183 manifest | `ec81744e` | `b4d3f623` | `either_engine` |
| The 249 manifest | `f9658491` | `eb9cab1e` | `either_engine` |
| The default manifest | `aaa9af8a` | unchanged | `either_engine` |
| The live library, first 28 (`KpfBiAnswerWithdraw` and `KpfBiAnswerClose` among them) | `e0cff1c6` | `dd254fdb` | `either_engine` |
| The live library, all 62 | `110629ae` | `a513da05` | `either_engine` |
| Its genesis at 11 KAS a copy (72 outputs, 6,443 bytes, 258,159 grams: no name more) | `5a709b04` | `ca0d2e17` | `either_engine` |
| Its registry of four anchors | `d1ee2ea5` | `eec09776` | `either_engine` |
| The least copy, and the genesis at it | 7 KAS (6.40), 405,695 grams | unchanged | `either_engine` |
| A library written before: first 93 and all 119 | `7c9839c1`, `60f37a3f` | `ba594caf`, `d6257957` | `either_engine` |
| Its genesis and registry (11,402 bytes, 465,419 grams throughout) | `0e849233`, `94eb508c` | `e928da3f`, `efecc8f3` | `either_engine` |

The scripts' sizes are pinned where they were (`auditIR16_part`, `auditIR19_part_behind`, `auditL_layout`,
`auditM1_mark`, `auditM2_fee_mark`, `auditM3_both_behind`, `auditP2_part_behind`, `auditSTEP_step`, `bilateral_fee`,
`bilateral_legs`, `bilateral_step2`, `either_engine`, `legout_w3`, `steplegs_w3`); no stack pin moved, and no
statement's bytes, so `bilateral_step2`'s rounds stand.

**Tests.** `crates/kpf-protocol/tests/auditIR25_dead.rs`, 5 tests:

- `ir25_1_a_trace_not_the_positions_183`: the review's liquidation taken by `KpfBiState`, its end WRONG at point 0 in
  the model (no row named) and at the engine (RIGHT refused), row 2 not opened by the position's leg; B's close of a
  gain of 2^63 - 2 on the position's chain (the end failing, row 2 named and answered WRONG on the dispute of point 0)
  and on a made-up one (point 0 WRONG); A's withdrawal whose made-up last row keeps 2^63 - 1 whole (point 0 WRONG).
- `ir25_1_a_trace_not_the_positions_249`: B's whole liquidation of one leg and of two behind a reserve, its last row
  made up, at its own gain and at 2^63 - 2: taken, point 0 WRONG in the model and at the engine; a step whose made-up
  row says a gain of -(2^63 - 2) and the amount the same: taken, point 0 WRONG.
- `ir25_3_the_whole_refusal_reads_no_unit_of_a_trace_found_wrong`: the review's liquidation naming leg 2, 10^18 units at
  a scale of 1: taken, point 0 WRONG in the model and at the engine.
- `ir25_2_the_position_after_of_any_number`: the review's close and leg out taken by `KpfBiState`, their position after
  none, no panic; review IR24's 1,152 statements judged at their own prices, every row named one the position's chains
  or the seed open, and their position after computed on both forms, no panic.
- `ir25_4_the_scale_check_alone_refuses`: a step of each state script cutting one unit at `SCALE_MAX` (taken) and at
  `SCALE_MAX` + 1 (refused), its piece nothing and its outputs the same at both.

Before the fix, point 0 of the review's two statements of the first and the third was refused both ways at the engine
(the review's runs); the others but the step of the amount failed the ends as they were at the sums named, a number of
a made-up last row an end read whatever its chain (the tests hold the twins to fail on the same numbers in a row that
carries the root); the step of the amount fails no end as it was (its gain and amount cancel) and pins the amount read
only of a trace found right so far (A's margin less it passes 64 bits). `kpf-cli`'s
`bwatch::tests::ir25_1_a_trace_not_the_positions_is_disputed_where_it_is_answered` and
`bwatch::either::tests::ir25_1_a_trace_not_the_positions_is_disputed_where_it_is_answered` (the review's liquidation on
the 183 form, a close of a made-up row behind a reserve: judged at point 0; the answer built first, and the dispute of
point 0 and that answer taken by the engine; the made-up row not disputed, and of an end no verdict answers point 0
instead); `bwatch::tests::ir25_2_a_statement_past_64_bits_is_read_without_a_panic` (B's close of a gain of 2^63 - 2 and
B's own dispute of it read by `made_of`).

Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR25_dead`.

Totals, on this branch's last code: `kpf-protocol` 932 tests in 103 targets (its unit tests and doc tests among them),
all passing, `legout_w3` the longest at about 28 minutes; `kpf-cli` 330 in 57, all passing; `kpf-artifacts check`:
"pinned artifacts match a fresh compile"; the comments of every script of `contracts/` as `contracts/COMMENTS.md` asks.

### The corrections of review IR26 (11 December 2026)

`docs/audit/REVIEW-IR26-dead-ends.md` found the fixes of review IR25 right, and three High outside them (one reached
through review IR24-1's backstop, two on the token form, which the merge brought in without the treatment reviews IR24
and IR25 gave the other forms), two Medium and two notes. IR26-1 to IR26-5 are fixed here at every level, the scripts
now (the pins move anyway), each with a "Fixed" line there; IR26-7's tests are added; IR26-6 is left as the review
leaves it (no duty is blocked).

- **IR26-1 (high): a close's end past 64 bits, applied unjudged.** `Bilateral::ended` computed what the pot cannot pay A
  (`raw - pot`) whatever A's margin and gain were; `KpfBiAnswerClose` computes it only where they pass the pot. B's close
  whose row 2 says a gain of -(2^63 - 1), taken by `KpfBiState`, panicked the model; `unpanicked` caught it, so the
  statement was never disputed, and the loop's own keep job applied it: the whole pot to B. Fixed:
  - **The model: every verdict function past its twin mirrors its script.** An audit of every verdict function a twin
    lets through, of every form, for the same class (a sum, a difference, a product or a quotient the script does not
    make, or makes otherwise). Each verdict now computes what its script computes, in its order, each step by the
    engine's arithmetic (`None` or WRONG where one passes 64 bits, which the twin finds first), so that no number of a
    stater's panics it and its verdict is the script's wherever the script does not fail:
    - the 183 form: `ended` and the whole's refusal by `close_lines` and `whole_refused_by` (`KpfBiAnswerClose`'s
      `owed` and `lack`, each leg's deepest step by `engine::worth`; `whole_refused` took the line from
      `line_parts`, which computed `raw - pot` too, beyond the review's list); `take_end_right` and `step_end_right`
      by `withdraw_lines` and `other_line` (`KpfBiAnswerWithdraw`'s `cut` and `sx`), no longer through `line_at`;
      `line_parts`, `line_at` and `due_by`, the tool's, in 128 bits;
    - the row verdicts of every form (`thin::row_judged_cut`, `bilateral::fee_row_judged_cut`) in the row answers'
      order: the row before's sums plus the leg's and the cut leg's `size - u` by the engine's arithmetic, no verdict
      where one passes 64 bits (the row answers fail there; before, the model's row judge panicked, outside
      `unpanicked` where the loop answers a disputed row or a shield), the cut's bounds after them;
    - the 249 form: `Either::mark_end_script` (`KpfBiAnswerWithdrawBehind`: a mark, a part, a leg out and a step, of one
      leg or several) and `Either::close_end_script` (`KpfBiAnswerCloseBehind` of one leg, `KpfBiAnswerCloseLegsBehind`
      of several) make the script's checks and arithmetic line by line, on `said` as the statement shows it, by the
      engine's arithmetic: `None` where the script fails whatever verdict it is given, else its verdict. `end_judged`,
      `end_right`, `mark_end_right`, `step_end_right`, `mark_end_fails` and `close_end_fails` are these, the twin and
      the verdict one (`legs_mark_end_right` and `legs_step_end_right` go). What diverged, beside the plain 64 bits
      after the twins: the one leg's whole refusal counted the leg's own units and scale where the script reads those
      said, so that such a liquidation was called WRONG at point 0 where the script answers it RIGHT; a mark or a step
      was held to its leg's size and its piece to the leg's own scale, which the end does not hold (row 1's answer
      does); the twins made the outputs' arithmetic where the script does not. `step_restores` and `whole_refused`, the
      tool's, make no panic;
    - the token form: IR26-2.
  - **The loop.** `judged` (all three forms) says why it holds no verdict (`Unjudged`): its judging failed (a panic
    caught), or a price is not judged yet. A statement whose judging failed is written among what the round judged wrong
    ("not disputed: its judging failed, and the loop does not apply it"), kept across rounds as any, so that no keep job
    applies it; an alarm says its last time to dispute by hand (`failed_kept`). It is not disputed at point 0: with no
    verdict the loop does not know that point's answer, and it sends no dispute it cannot answer WRONG. A disputed
    statement whose judging failed has none of its ends or rows answered (a price still by the committee's note); the 249
    duty's end check after such a judging, outside `unpanicked`, is under it now.
- **IR26-2 (high): the token loop's judging panicked.** `TokenPosition::core` computed in plain 64 bits on the token
  row's numbers, outside `unpanicked`: a statement on a watched token position ended the loop's process at every round.
  Fixed: `KpfBiAnswerCloseToken` reads the last row only where its chain is the root (as the five ends of review
  IR25-1); `core` by the engine's arithmetic, `None` where the script fails; the token form's dead-end verdict
  (`end_judged`, `chain_wrong`, `wrong_row`); the token loop's judging under `unpanicked` with IR26-1's rule, and
  `token::duties` under it in the round (`docs/DESIGN-TOKEN-LIVE.md`, "The corrections of review IR26 on the token
  form").
- **IR26-3 (high): a token row named by its place.** The token loop judged row i by leg i and disputed it before
  building its answer, so that a row made of a leg of the stater's own was disputed by the loop, could not be answered
  by it, and was answered RIGHT by the stater: the loop's bond lost, the coin pot and all of A's tokens to B. Fixed: the
  chain check first (the row after the last row of another chain, which the position's own chain opens), each row
  opened by its chain (the token row by the chain of the other legs and the token leg, whatever its place), the answer
  built before the dispute (`answer_first`).
- **IR26-4 (medium): a 249 row opened by its place.** `row_answer_built` opened row i with leg i; the chain check names
  the row after a row of another chain, at another place where the trace has more rows than legs, so that the loop
  disputed point 0 of a dead end instead, which lapsed. Fixed: a row opened by the position's chain that hashes to it
  (`opening_bilateral`), the holding fee's row answers too (`either_build::answer_row_fee_behind`,
  `bilateral_build::bilateral_answer_row_fee`: the leg the chain names); `KpfBiAnswerCloseLegsBehind` holds the count
  before it reads its legs, so that such a trace is WRONG at point 0 (5,200 to 5,193 bytes), and the model's
  `Either::close_end_script` the same.
- **IR26-5 (medium): an end's answer past the standard masses.** A statement padded with rows near the standard masses
  had an end whose answer, about 100 bytes longer, no node relays. Fixed: the four state scripts hold `said` to
  `SAID_MAX`, six rows, 788 bytes (13 bytes each), and their twins; `answer_first` holds the answer it builds to the
  standard masses (signed, not sent) and disputes the first wrong row where an end's answer passes them. The arithmetic,
  in the review's "Fixed" line: at the cap the largest end's answer is about 9,000 bytes at the most, a transient mass
  near 36,000 of 100,000; measured, the 183 form's six legs 6,966 bytes (transient 27,864), the 249 form's 7,691
  (30,764), the token form's 8,175 (32,700).
- **IR26-6 (note).** Not changed: a spent 249 statement whose spender's output is not rebuilt stays in the folder with
  an alarm, as the review says (what a mark's apply makes hangs on its reserve, which may be learnt later; no duty is
  blocked).
- **IR26-7 (note): the tests.** `auditIR26_dead` sweeps closes and liquidations that say no cut at the edges on the 183
  form and on the token form, each held to the engine; the 249 form's in `auditIR26_behind`; the loop's tests run the
  token loop's judging and a row of another chain, the 249 loop's row opened by its chain, and an answer held to the
  masses.
- **The token form, re-audited for review IR24-1's class** (a scale, a cut or a price a stater writes past 64 bits at
  its state script or its ends): `KpfBiStateToken` reads no piece (it holds 108..116 to nothing and reads neither 91..99
  nor 100..108); the one number it multiplies, a ticket's row price times `BPS` at its trigger, refuses the statement
  where it passes 64 bits, never an end. `KpfBiAnswerCloseToken` reads the price held to the cap, the units and the
  scale of the token leg (held by the deposit), the units shown (held to the amount) and an exit's fee (at most what
  the position holds): only the last row's sums can pass 64 bits, and those are answered at a row (IR26-2).
  `KpfBiAnswerPriceToken` multiplies only prices held to the leg's limit (the token's cap, at most 10^14).
  `KpfBiPayVaultNote` reads the note's units, held to the amount by `KpfBiStateToken`. No other finding.

**Bytes and stacks** (m: `kpf-artifacts`'s compile; the deepest by the padding of section 4.4, unchanged in each):

| Script | Bytes before | Bytes now | Deepest before | Deepest now |
|---|---|---|---|---|
| `KpfBiState` | 4,068 | 4,081 | 138 | 138 |
| `KpfBiStateBehind` | 4,546 | 4,559 | 123 | 123 |
| `KpfBiStateLegsBehind` | 4,789 | 4,802 | 129 | 129 |
| `KpfBiStateToken` | 3,103 | 3,116 | 158 | 158 |
| `KpfBiAnswerCloseToken` | 5,689 | 5,705 | 208 | 208 |
| `KpfBiAnswerCloseLegsBehind` | 5,200 | 5,193 | 129 | 129 |
| **Total** | | **+61** | | |

The cap is one `require` (13 bytes); the token end's last row is read into a variable of a block and taken where its
chain is the root, as `KpfBiAnswerClose`'s (16 bytes); moving the count check before the legs saved 7. Every statement
carries 13 bytes more (2,600 sompi at the relay floor). The deepest of all is still the token end's 208, the fee
merge's 202 the deepest of the 183 and 249 forms, within the budget of 230.

**Pins, old to new** (each from a fresh compile: `kpf-artifacts write`, then `kpf-artifacts check`, "pinned artifacts
match a fresh compile"):

| What | Before | Now | Where |
|---|---|---|---|
| The 183 manifest | `b4d3f623` | `437f60e9` | `either_engine` |
| The 249 manifest | `eb9cab1e` | `21daeac9` | `either_engine` |
| The default manifest | `aaa9af8a` | unchanged | `either_engine` |
| The live library, first 28 (`KpfBiState` among them) | `dd254fdb` | `84f00a62` | `either_engine` |
| The live library, all 62 | `a513da05` | `53b0f129` | `either_engine` |
| Its genesis at 11 KAS a copy (72 outputs, 6,443 bytes, 258,159 grams: no name more) | `ca0d2e17` | `8a1da745` | `either_engine` |
| Its registry of four anchors | `eec09776` | `063ae4fb` | `either_engine` |
| The least copy, and the genesis at it | 7 KAS (6.40), 405,695 grams | unchanged | `either_engine` |
| A library written before: first 93 and all 119 | `ba594caf`, `d6257957` | `497968f3`, `c65c53f9` | `either_engine` |
| Its genesis and registry (11,402 bytes, 465,419 grams throughout) | `e928da3f`, `efecc8f3` | `9952503e`, `74d51290` | `either_engine` |

The scripts' sizes are pinned where they were (`auditIR16_part`, `auditIR19_part_behind`, `auditL_layout`,
`auditM1_mark`, `auditM2_fee_mark`, `auditM3_both_behind`, `auditP2_part_behind`, `auditSTEP_step`, `auditTK1_token`,
`bilateral_fee`, `bilateral_legs`, `bilateral_step2`, `either_engine`, `legout_w3`, `legs_w3`, `steplegs_w3`).
`bilateral_step2`'s rounds at the relay floor carry the statement's 13 bytes more: 2,600 sompi more each.

**Tests.** `crates/kpf-protocol/tests/auditIR26_dead.rs`, 7 tests:

- `ir26_1_a_gain_past_the_pot_183`: the review's close of B and liquidation of A whose row 2 says a gain of -(2^63 - 1),
  taken by `KpfBiState`: judged without a panic, their end RIGHT on its last row, row 2 named; at the engine point 0
  RIGHT taken and WRONG refused, row 2 WRONG taken.
- `ir26_1_the_sweep_of_ends_with_no_cut_183`: 448 ends (every value of the edges at every field of a close and of a whole
  liquidation that says no cut, on the root's chain, both sides, of two legs and of one), the model's verdicts made
  without a panic and each held to the engine: 127 RIGHT, 36 answered by neither verdict, the rest WRONG.
- `ir26_2_a_token_end_past_64_bits` and `ir26_2_the_sweep_of_token_ends` (256 token ends, each held to the engine: 95
  RIGHT, 12 answered by neither verdict, the rest WRONG); `ir26_3_a_token_row_of_another_chain`.
- `ir26_4_a_trace_of_more_rows_than_legs_249`: the review's liquidation of three rows, WRONG at point 0 in the model and
  at the engine; row 2 opened by its own chain and answered WRONG.
- `ir26_5_said_capped_and_the_answers_masses`: seven rows refused and six taken by the state scripts and the model; the
  padded liquidation's end answer past the standard masses, its row's within them; every end's answer at the cap within
  them.

`crates/kpf-protocol/tests/auditIR26_behind.rs`, 4 tests: `ir26_1_the_249_ends_mirror_their_scripts` and
`ir26_1_the_249_marks_and_steps_mirror_their_script` (closes and whole liquidations that say no cut, marks, parts and
steps, of one leg and of two, every edge in every place a stater writes: judged without a panic and point 0 answered at
the engine as the model says: 576 ends, 302 RIGHT and 33 answered by neither verdict; 552 marks and steps, 234 RIGHT
and 105 answered by neither verdict; the rest WRONG), `ir26_1_the_one_legs_whole_refusal_reads_the_units_said`,
`ir26_4_a_trace_of_more_rows_than_legs_is_wrong_at_point_0`. `kpf-cli`:
`bwatch::tests::ir26_1_a_gain_past_the_pot_is_judged_and_a_failed_judging_never_applied`,
`bwatch::tests::ir26_5_an_end_answer_past_the_standard_masses_is_disputed_at_a_row`,
`bwatch::either::tests::ir26_4_a_row_is_opened_by_its_chain`,
`bwatch::token::tests::ir26_2_and_3_a_token_statement_is_judged_without_a_panic_and_by_its_chain`.

Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR26_dead`.

Totals, on this branch's last code: `kpf-protocol` 944 tests in 105 targets (its unit tests and doc tests among them),
all passing, `legout_w3` the longest at about 39 minutes; `kpf-cli` 342 in 58, all passing; `kpf-artifacts check`:
"pinned artifacts match a fresh compile"; the comments of every script of `contracts/` as `contracts/COMMENTS.md` asks.
