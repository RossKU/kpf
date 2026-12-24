# Design: the two script holes of the next library, H3 and H4 (24 December 2026)

**On paper.** No script, builder or command is changed by this page, and nothing in it was run at the engine. It stands on
`main` at `4e2713a9` and on the two branches of fixes for reviews A24A (decisions 352 to 359) and A24B and A24C
(A24C-F1 to F6). **(m)** is read from a manifest of those branches, **(c)** computed by the model of section 3.5, **(e)**
an estimate. Decisions are 400 to 420, in section 6.

The holes are those of `GOAL-COVERAGE.md`:

- **H3.** Facing a reserve, the side in the position cannot offer an option's or a token's side, nor hand over an
  option's, and an option is not closed by both.
- **H4.** A token position of both margins has no step: it is liquidated whole.

## 0. The answer first

1. **H3 takes one new script and changes four.** The side in the position leaves by one hand-over and one taking of an
   offer, each for futures, options and tokens alike: the fixed part is shown by its hash. One close by both serves
   futures of one leg and of several, and options.
2. **H4 as `GOAL-COVERAGE.md` had it would do almost nothing for the side whose margin is the token.** A step "paid from
   the side's coins" asks that its coins cover its whole loss. A side that stands on tokens has lost its coins long
   before it falls below its line. Of 200,000 token sides just below their line, 5 % had such a step **(c)**. So the step
   here **pays in tokens what the coins do not pay**, as the end does. Then every one of the 200,000 has a step.
3. **H4 takes two new scripts and changes four.** The statement of a cut, and the vault's payment of a part.
4. **A net of two names**: 134, 147 outputs at the genesis. They fit in one transaction at 13 KAS a copy, if the tool's own
   share of the block goes from 450,000 to 460,000 grams (section 5).
5. **Found on the way, in the library as it stands and in both branches: `KpfBiStateTokenWithdraw` lacks the guard of
   review IR24-1.** By reading it is critical (section 4). Two `require`s close it. **They belong in the fixes being
   written now, not in H4.**

## 1. What the design stands on

- One script a call. A part of a source refuses what another part takes.
- A script that pays a key that does not sign, at an output counted from the last, stands alone (`alone`, A24C-F5).
- An answer RIGHT waits 1,200 DAA, a WRONG one nothing. Every point lapses at 1,800.
- Tokens are one side's margin. They count in its standing and in what it has for its fee, never for a coin out.
- Names below: `mv` the moving part, `s` the side in trouble, `o` the other side, `h` the haircut, `sc` a scale.

## 2. H3: the side in the position leaves

### 2.1 The hand-over: `KpfBiHandOverInPosition`

It replaces `KpfBiHandOverTokenBehind` (601 bytes **(m)**) and takes the futures case out of `KpfBiHandOverBehind`.

    handOver(who, ageb, slotLen, fixed(32), moving(249), side, to, f, s, t)

- **Signs**: the leaver (`s`) and the newcomer (`t`), each the whole transaction. The side behind does not: whom it
  faces changes, what backs the leg does not (as built for futures and tokens).
- **Reads**: the position alone. No price, no reserve, no leg.
- **Checks**, in order:
  1. `who` names one input three times. `blake2b(push(fixed) + mv)` is that object's state. `mv` is 249 bytes by its type.
  2. `side` is 1 or 2. Its reserve's 32 bytes are nothing, the other side's are not. So a position of both sides behind
     is refused, and so is the side behind.
  3. `to` is neither key of the position.
  4. The input holds both margins and 1 KAS at the least.
  5. `f` is an input that landed at or after the side's time. The time written is the later of it and of the landing of
     the position and the max delay, one more where the parity would change.
  6. Both signatures.
  7. The id has one input and one output: the object's script again, its state `push(fixed) + mv` with `to` at the
     side's key and the time written, holding no less.
- **Output's place**: the id's one output, wherever it is. No key is paid by the script, so it need not stand alone.

**What the script no longer sees**: which family the position is of, and that a token position holds its vault note's
1 KAS. The family needs no telling, since no byte of the fixed part moves. The 1 KAS cannot be missing: every script that
writes a position again asks at least what it held. The buyer's tool reads both.

### 2.2 The taking of an offered side: `KpfOfferTakeInPosition`

New, from `KpfOfferTakeBilateral` (906 bytes **(m)**). The offer is placed, cancelled, refunded and replaced by the built
scripts: they read a hash, not a form.

    take(who, ageb, slotLen, fixed(32), moving(249), side, base, price, gift, to, expiry, delta, n, f, t)

- **Signs**: the newcomer alone. The leaver signed its note.
- **Checks**: those of 2.1 but for the leaver's signature, and those of the 183 form:
  1. The note at `who[1]` is under the position's id. Its state is that of tag 31 with `h`, the position's hash with both
     margins, the position cooldown and the other side's time as zeros. The fixed part is in `h` whole.
  2. `n` is the note's `to`, or `to` is nothing. `n` is neither key.
  3. The side's margin `m` is `base` or more. `delta` is 0 or more, and `m + delta` within `MARGIN_MAX`.
  4. The id has two inputs and one output: the position with `n`, `m + delta` and the time written, holding `delta` more.
  5. The leaver's key is paid `price + (m - base) + (the note's coins - gift)` at `outputs - 1 - 4j`, past the inputs' places.
  6. `alone(id)`.
- **Rounding**: none. **Dust**: a note holds its gift and 0.2 KAS at the least, so the payment is 0.2 KAS or more.

### 2.3 The close by both: `KpfBiCloseBothBehind`, for three families

    close(who, ageb, slotLen, pre, moving(249), ns, sa, sb)

`pre` is the preimage of the fixed part, whole. It tells the family by itself:

| Family | `pre` | Length | The root is at |
|---|---|---|---|
| futures, one leg (with a fee or without) | terms, push(root) | 123 | 91 |
| futures, several legs | terms, push(root), `i9(34)` | 132 | 91 |
| an option | `i9(38)`, `i9(base)`, terms, push(root) | 141 | 109 |
| a token position: **refused** | `i9(35)`, terms, push(root) | 132 | |

- **Checks**: `at` is 109 where `pre` is of 141 bytes and 91 otherwise. `pre[at - 1]` is `0x20`. A token position has the
  terms' last push, `0x08`, at byte 90, so it is refused there. `push(blake2b(pre)) + mv` hashes to the object's state.
  Both keys sign. The side `ns` is behind.
- **Writes** one output under the id, the note, holding 0.2 KAS, and 1 KAS more where the other side is behind too:
  - *futures, and an option written by the side behind (cell b)*: `i9(12) + push(sid) + i9(33) + push(root) + i9(ns) +
    push(the other side's reserve) + push(the other side's key) + i9(0)`. For cell b these are the bytes
    `KpfBiStateOptionBehind` writes at a close, asking nothing. `KpfResApplyLeftOptionBilateral` takes 0 as an ask: the
    option leaves its row, its floor and the basis, and nothing is paid.
  - *an option held by the side behind (cell a: 141 bytes and `ns` 1)*: the note of no legs, `i9(12) + push(sid A) +
    i9(33) + push(0) + i9(0) + push(0) + push(0) + i9(0)`, applied by `KpfResApplyLeftNoLeg`. That reserve has no row for
    the option. The note with a root would be applied by no script, and its coins would stand for good. **So the script
    writes the note, and the signers do not choose it.**
- The rest of the position's coins go where the two sign.
- `asked` is no argument any more: a close by both asks a reserve nothing (`DESIGN-RESERVE-SOUND.md`, 4.3).
- `KpfBiCloseBothLegsBehind` goes: a name less.
- A token position stays refused: the vault's tokens would be paid by no note. Its side leaves by 2.1 or 2.2.

### 2.4 The two scripts of a leaver behind get shorter

`KpfBiHandOverBehind` and `KpfOfferTakeBehind` keep only a leaver behind its reserve (`lb` is 1: a `require`). The case of a
leaver in the position is 2.1's and 2.2's, which carry a third and a half of their bytes. In `KpfOfferTakeBehind`
the payment then goes into the leaver's note alone, an output under the id whose count is held, so `alone` goes too. An
option's writer behind does not use them: its row is an option's. It leaves by 2.3, or at the day.

### 2.5 What else must know of H3

**No new statement kind, and no value read by a dispute, an answer or an apply changes.** A position under a statement is
another object, so no side is sold under one. After a sale every statement script reads the newcomer's key at the side's
place: the close's note of cell b pays it, and the vault note pays it its tokens.

In the tool:

| Reader | What it must know |
|---|---|
| `either.rs`, `either_build.rs`, `token.rs` (`handed`), `option_build.rs`, `token_build.rs` | the two forms by hash, the preimage, the note of cell a |
| `split.rs`, `either_artifacts.rs`, `token_artifacts.rs`, `kpf-artifacts` | the names |
| `partial.rs`, `side_cmds.rs` | `key sign` says in words what an option's or a token's side facing a reserve is |
| `bwatch_either.rs`, `bwatch_option.rs`, `bwatch_token.rs` | a hand-over, a taking and a close by both followed in every family; the note of a close by both applied to the reserve |
| the Indexer (`bsync.rs`, `bsync_option.rs`) | the same |

**What the buyer's tool reads before it signs**, since no script does: the reserve the side would face (its opening read
byte for byte, not called, what it holds free, the leg's floor in it), the option's day, the vault. It refuses a called
reserve and an option past its day without `--force`.

## 3. H4: a step of a token position

### 3.1 What it is

A liquidation (kind 3) that names no leg and cuts `u` units of the futures leg `k`. It is stated by `o`'s key on a side `s`
below its line. All legs are entered again at the prices stated, as in every step. Two sides can be the one in trouble:

- `s` is not the token's side: the step is the futures' step. `o`'s tokens do not move.
- `s` is the token's side: its coins pay its loss and the fee first. What they do not pay is `need`. The least units `v`
  that count `need` or more go to `o`. The token leg goes on with `v` units fewer, in the same vault.

The numbers, at the rows' prices, with `counts(x)` the token's worth held to the cap less the haircut, rounded down twice:

    pot   = both margins            raw  = s's margin + s's gain
    mine  = raw between 0 and pot   slack = what raw is below 0
    S     = mine, and where s is the token's side + counts(units) - slack
    N     = the legs' notional      w    = the cut's worth, rounded down
    fee(w) = min(max(floor(liq w), 0.0196 KAS), floor(liq N))
    below its line:  S < ceil((mmr - g) N)
    restored at u:   S - fee(w) >= ceil((mmr + g)(N - w)),  and not at u - 1

    r = raw - fee(w)
    r >= 0:  s keeps r in coins;  need = 0, v = 0;  fc = fee(w);             o keeps pot - raw
    r <  0:  s keeps 0 in coins;  need = -r, v least with counts(v) >= need;  fc = max(fee(w) - need, 0);
             o keeps pot - fc - 0.2 KAS (the part note's coins)

`o`'s margin and both counter margins are then scaled to `(N - w) / N`, rounded up, as in every step. The rest of `o`'s
margin, `f`, and `fc` are paid to `o`'s key together where they make 0.1 KAS. Otherwise `fc` goes into `o`'s margin.

**Restored is judged by S, not by the units that go.** Rounding `v` up costs `s` less than one unit's count. If the test
counted that too, it could hold at no `u` and at no whole, and a side below its line could then be ended by nobody.

### 3.2 The statement: `KpfBiStateTokenCut`

`KpfBiStateTokenWithdraw` becomes one source of two parts:

| Part | Takes |
|---|---|
| `KpfBiStateTokenWithdraw` (case 1) | kind 2 that cuts nothing: a withdrawal, and the token leg leaving |
| `KpfBiStateTokenCut` (case 2) | kind 2 or 3 that cuts: a part, as built, and a step |

Of a step the second holds, beside what the first holds of any statement (grid, times, bond with its token part, the
position's state, the marked fixed part, the token leg last):

1. The stater is `o`'s key, and `o`'s time has come.
2. `said`: 16..24 is nothing. The leg `k` (100..108) is 1 to `n - 1`: never the token row. **The scale said is 1 to 10^9
   and the cut above nothing** (review IR24-1; for a part too).
3. **`v` is said at 25..33**, eight bytes that are nothing in every built cut. It is 0 to `units - 1`: a token leg of no
   units is never written. It is above 0 exactly where `r < 0`, and then `s` is the token's side.
4. No margin after is below zero, and the position holds 0.2 KAS at the least.
5. The outputs, whole. No answer rebuilds them, and **no other script writes a cut on this fixed part**.

**`outs`**, and where `KpfStmtApply` puts each:

| Entry | What | Place at the apply |
|---|---|---|
| 1, flag 0 | the position: root the token row's second chain, margins and asks as in 3.1, `o`'s time `t0 + max delay + period + 1` made odd, the count as it was; it holds `held - fc - f`, and 0.2 KAS less where `v > 0` | the id's first output |
| 2, flag 1 | `f + fc` to `o`'s key, where 0.1 KAS or more | from the last, by the object's index |
| last, flag 2 | the **part note**, where `v > 0`, holding 0.2 KAS | the next one, under the id |

Then the stater's bond. Three entries at the most, where the apply takes four. `KpfStmtApplyPaid` applies a step with no
part note and `KpfStmtApplyVault` one with it, **both unchanged**.

**The part note**: `blake2b(i9(12) + i9(40) + push(blake2b(32 zero bytes + the token leg as it was)) + push(o's key) +
i9(v))`. The tag 40 is new after 12. It must not be 36: `KpfBiPayVaultNote` ends the vault, and the units left would then
back nothing.

### 3.3 The answers

| Script | Change |
|---|---|
| `KpfStmtAnswerRow` | none. It takes kind 3 with a cut, and reads 91..99 and 100..116 of `said` alone |
| `KpfBiAnswerPriceToken` | the token row's odd point: where `kind` is 3 and 108..116 is not nothing, the second chain appends the token leg with `units - v`. Nowhere else is 25..33 read. The prices are as built |
| `KpfBiAnswerWithdrawToken` | takes kind 3 of a cut that names no leg (`require`, both ways, so that a whole liquidation is not its to answer). It judges: the stater `o`'s key; S below the line; `amount` is `fee(w)`; restored at `u`, not at `u - 1`; `v` the least units for `need`, nothing where `need` is nothing |
| `KpfBiAnswerCloseToken` | **`require`s that 108..116 is nothing, where it answered WRONG.** As it stands anybody could answer a true step WRONG with it. And the whole's refusal, below |

**The whole's refusal.** A whole liquidation is WRONG where a step is there to state. The answer is shown the futures legs
(`lk`, 111 bytes each: a token position has no fee leg), folded to `pre`. `wd` is the most a leg's deepest cut, all units
but one, is worth. With `f1 = fee(wd)`, the whole is WRONG where all of these hold:

- `wd > 0`, and `floor(liq N)` is above 0.0196 KAS;
- `S - f1 >= ceil((mmr + g)(N - wd))`;
- `pot - mine >= 0.2 KAS`: `o`'s coins can bear the part note, and `o` owes nothing beyond its coins;
- `counts(units - 1) >= slack + f1 - mine` (`slack` where `s` is the token's side): a unit is left to stay as margin.

**Refused means a step can be stated.** The deepest cut restores and nothing at all does not, so there is a `u` that
restores with `u - 1` not. Its fee is no more than `f1`, so its `need` is no more, so its `v` leaves a unit. The other way
does not hold, on purpose: near the edges both are right, and the stater chooses. **There is no price at which neither is.**

### 3.4 The vault pays a part: `KpfBiPayVaultPart`

The second part of the source of `KpfBiPayVaultNote`. Anyone sends it, and nobody signs.

    pay(who, ageb, slotLen, rid, token, tpl, pre, suf, ext, leg(144), to, v, ti)

- **Inputs, five and no other** (A24C-F3): the vault, the part note, the vault's tokens, the copy, a plain coin of a key.
- **Checks**: as the whole's payment. The vault's state is that of the leg's own amount. The note is under `rid`, of tag 40,
  of this leg. `v` is 1 to `amount - 1`.
- **Outputs**: at the vault's index, `v` tokens to `to`. At the note's index, `amount - v` tokens owned by the vault's id
  as before (borrowing off, the same extension), holding what the token input held. Under the vault's id, one output: the
  vault with `amount - v`, holding what it held. The copy goes on. Under `rid`, nothing.
- **Order**: a part note is of the leg at one amount. The vault pays it only at that amount. Amounts only fall, so notes of
  several steps are paid in the order they were written, each once, and the end's vault note after them. An unpaid part
  note never holds the position. It holds only the later payments of the same vault, which anyone makes possible by
  paying it.
- **Who pays the fees**: `o`'s loop sends it. The 0.2 KAS came out of `o`'s margin and comes back to it with the tokens.

### 3.5 Who gains what, and when

At the prices stated, when the step is applied:

| | `s`, below its line | `o`, the stater |
|---|---|---|
| Worth | less by the fee, and by less than one unit's count where tokens go | more by the same |
| Its gain or loss so far | settled into the margins: coins first, then `v` units | the same; the units are its own when the part note is paid |
| Its tokens | `v` leave at the stated price less the haircut. The rest stay its margin | where they are `o`'s, none move, and none are counted for `f` |
| Margin against the notional | from below `mmr - g` to `mmr + g` or more | no thinner in coins: it is scaled rounding up |
| Against a whole liquidation | a smaller fee, fewer units, and the position goes on | a smaller fee |

A worked example **(c)**: A is long 10 units entered at 10 KAS, both margins 10 KAS, and A holds 100 tokens with a haircut
of 30 %. The rates are 5 %, 0.5 % and 1 %.

| Price, token | S / its line | The step | Tokens to B | A after | A whole liquidation |
|---|---|---|---|---|---|
| 9.2, 0.02 | 3.4 / 4.14 | 4.01 units, fee 0.369 | 0 | 1.63 KAS and 100 tokens | fee 0.92, 0 tokens |
| 9.0, 0.05 | 3.5 / 4.05 | 3.59 units, fee 0.323 | 9.24 | 90.76 tokens (count 3.177) | fee 0.90, 25.72 tokens |
| 8.9, 0.07 | 3.9 / 4.005 | 2.49 units, fee 0.222 | 24.94 | 75.06 tokens (count 3.678) | fee 0.89, 38.58 tokens |
| 7.0, 0.3 | 1.0 / 3.15 | 9.05 units, fee 0.634 | 98.26 | 1.74 tokens (count 0.366) | fee 0.70, 98.58 tokens |

**The haircut is a real price.** Units go at what they count, so at 30 % A gives 1.43 KAS of tokens for 1 KAS owed. That is
the end's rule, now met earlier and on less. A's own loop avoids it by adding coins, and the tool must say so.

**Checked by numbers (c).** The arithmetic above, in the engine's 64 bits, each product as the scripts would write it:

| Run | Drawn from | Result |
|---|---|---|
| 1,000,000 positions, 4 seeds (838,980 below their line) | 1 to 5 legs; prices 1 to 10^14; scales 1 to 10^9; notionals 0.01 KAS to some 3 x 10^6 KAS a leg; margins 0 to 30 %; tokens from 1 unit to all the notional, price 0 to the cap, haircuts to 90 %; six maintenance rates from 0.5 to 20 %, `g` 0.1 to 2 %, liquidation rates 0.1 % to above both together | 130,413 steps checked, 42,795 of them paying tokens; no number past 64 bits |
| 200,000 token sides 0 to 50 % below their line, one leg, tokens 2 to 50 % of the notional, coins up to 30 % | | 10,615 steps in coins alone, 189,385 paying tokens, none without a step |
| 19,996 positions followed through 60 prices | 1 to 4 legs | 153,311 steps, 98,709 paying tokens; coins and units kept to the last; every part note paid, in one order alone, whatever order they were tried in |

Held in each: a refused whole had a step (104,771 of 104,771 in the first run); coins in are coins out; `s` loses the fee and
less than a unit's count and three sompi; `s`'s standing over its notional rises, or is short of its floor by that rounding
alone; `o`'s worth rises by the fee at the least; `o`'s coins over the notional do not fall, the part note's 0.2 KAS aside. In the first run 21,605 more
cases had both a step and a right whole. In 712,604 there was the whole alone: the draw is wide, and most are bust, of one
unit, or of a liquidation rate no cut can earn back.

The model is not the scripts: it takes true prices, and the token row as `s` and `o` see it.

### 3.6 Ends and dust

| Case | What happens |
|---|---|
| A leg of one unit, one leg | no cut: the whole |
| A cut of all but one unit | allowed; the last unit goes by the end |
| The token's price is 0 | it counts nothing. Where the coins are gone, no cut restores: the whole |
| The token has one unit | no part of it goes: the whole where `need` is above nothing |
| Units that count much each | `v` rounds up to `o`'s gain, less than one unit. `s` may then still stand below its floor, or its line, and is stepped again |
| `s`'s coins at 0 | it goes on with a margin of 0 coins. Its bond is by its counter margin and the token, as built |
| `f + fc` below 0.1 KAS | no payment; `fc` goes into `o`'s margin |
| `o` holds less than 0.2 KAS | no part note can be written: the whole |

### 3.7 Every script and reader that meets the step

**Scripts, by what they read.** *The statement by its hash*: `KpfStmtDisputeOpen`, `...Lapse`, `...Dismiss`,
`KpfStmtHold`, `KpfStmtVoid`, `KpfStmtApplyPaid`, `...Vault`: unchanged. *The kind and the cut*: the four of 3.3.
*The token leg's amount, now less than the deposit's*: both parts of `KpfBiStateTokenWithdraw`, `KpfBiStateToken`,
`KpfBiAnswerCloseToken`, `KpfBiAnswerWithdrawToken`, `KpfBiAnswerPriceToken`, `KpfBiStateNoPrice`, `KpfBiPayVaultNote`: each
reads it from the leg it opens, unchanged. *The vault's amount*: the two payments. No other script opens the marked fixed
part. The scripts of the 249 form open one of 249 bytes, and `KpfBiStateTokenBehind` holds the cut to nothing.

**The time.** `o`'s time after a step is a futures step's: it may state again from `t0 + 701`. A step that does not stand
gives the position back with `t0 + 2,601`. `s`'s tickets stay good: neither its time nor its birth moves.

**The tool.**

| Reader | What it must know |
|---|---|
| `token.rs` | `step`, `least_step`, `step_end_right`, the refusal inside `core`, the token row with `v`, `PartNoteLive` |
| `token_build.rs`, `split.rs` | the cut's builder, the part's payment, the choice of the part, the apply by `outs` |
| `bwatch_token.rs` | **a whole that a step should have been is judged WRONG and disputed**; a step judged, answered at each point, applied, void; the least of the steps stated before a whole; a part note of its key paid, the oldest first |
| `token_exit.rs`, `token_cmds.rs`, `partial.rs` | a vault that holds more than the leg says is right by what its unpaid part notes say. A buyer is shown both |
| the Indexer | steps, part notes, the vault's amount |

A loop of an older tool would state wholes that are now WRONG and lose its bond. A library names its scripts, so an older
tool refuses the new library: the two change together, as always.

## 4. Attacks tried, and what remains

### 4.1 Found in the library as it stands: a part of a token position whose row nobody can answer

**By reading and by arithmetic. Not run at the engine.** `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind` and
`KpfBiStateOption` hold a cut's scale to 1 to 10^9 and the cut above nothing (review IR24-1). `KpfBiStateTokenWithdraw` does
not: it was joined later, and the re-audit of the token form (`DESIGN-LEG-OUT.md`) does not name it. Neither branch of
fixes changes it.

- **The path.** A or B states a part with the cut `-(2^63 - 1)` and the scale `-(2^63 - 1) / 7`. The piece is 7 units at
  the row's price, 70 KAS at 10 KAS, and passes the statement and its end. `KpfStmtAnswerRow` then computes `size - cut`,
  which passes 64 bits. The engine fails it for both verdicts. So row `k`'s second chain can be any chain: a leg of the
  stater's own, at any entry. The other rows follow from it and are right, and so is the end.
- **Fast, it is final.** The stater disputes its own true price and answers it RIGHT with the committee's note after 1,200
  DAA. That writes two marks, after which nothing is disputed (decision 354). Meanwhile nobody can answer row `k` WRONG.
  The apply gives a position whose legs the stater wrote, and its close takes the pot and the tokens.
- **Slow, it is a hold.** If the other side's dispute of row `k` lands first, it lapses and both bonds go back.
- **Who and what**: either side's own key, on any token position of 183 bytes. A part of a bond and the fees. The loss is the
  other side's margin and tokens. **Critical if the engine shows it.**
- **The fix**: `require(1000000000 / sc > 0); require(u > 0);` where the piece is read. About 20 bytes **(e)**. Decision 418.
- **The test**: that statement refused; and at the script as it is, both verdicts of point `2k - 1` failing.

### 4.2 H3

| Attack | Why it fails |
|---|---|
| One output answers two payments (A24B-1, A24B-3, A24C-1) | the taking stands alone. The hand-over and the close by both pay nobody but by signatures of the whole transaction |
| A fee or a price that empties a reserve (A24C-4) | no reserve is spent or asked by any of the three |
| A close by both that takes a reserve's coins in rounds | the note asks 0, and nothing else can be said |
| A close by both of a token position, leaving its tokens for good | byte 90 of its preimage is `0x08` |
| A close by both of a held option with a note no reserve can apply | the script writes the note of no legs |
| An old offer taken after the position changed | `h` binds the fixed part, both keys, the reserves, the births, the count and the leaver's time. A mark, a step, a part or a sale moves one of them |
| An offer of one family taken as another | the fixed part's hash is in `h` and in the state |
| The leaver's old ticket fired on the newcomer | a note is of the side's key |
| A side sold to the other side, or a side behind sold by 2.1 | both keys are refused; the side's reserve must be nothing |
| A newcomer behind a reserve | no argument names one |

**What remains.**

- *The reserve is called after the buyer signs and before its transaction lands.* The buyer then faces a called reserve:
  its leg's floor at once, the rest a claim. As with futures today. To show the reserve would spend it at each sale.
- *An offer is a free choice for the taker while it rests*: an option's worth or the token's price moves, the price asked does
  not. The tool gives an offer of an option an expiry an hour before its day at the latest, and one of a token's side one
  day unless told otherwise.
- *Two owners may end an option and leave a gain of a called reserve behind.* Known for futures (CS31).

### 4.3 H4

| Attack | Why it fails |
|---|---|
| A lie shielded by its own stater (A24A-1), a freeze that comes back (A24A-2) | the step is a statement like any other: decisions 352 to 356 hold it, in answers that keep their one end |
| A true step answered WRONG by another end's script | each end's script refuses the other's kind and cut before it judges (3.3) |
| A row nobody can answer | the scale, the cut, `k` and `v` are held to the leg's ranges when stated. The answers then stay within 64 bits |
| A larger cut than needed, for the fee and for the notional | `u - 1` must not restore |
| A whole where a step would do | refused, with the proof of 3.3 that a step is there |
| A step that no script can end, or a side nobody can end | "restored" counts no rounding of units; the refusal asks what the statement asks |
| More units than owed | `v` is the least. A false token price moves no more than the spread, and past that the bond, which counts a fifth of the token at its cap |
| Coins out against tokens | `f` is `o`'s own coins, in the ratio its notional falls. The fee is `s`'s coins as far as they go. Neither counts a token |
| A step on a step, to take `s`'s tokens a rounding at a time | each needs `s` below its line again, 701 DAA later. It pays less than one unit's count a step |
| A part note paid as the end's, ending the vault | the tag 40; and the vault goes on, by the script |
| A part note paid twice, or out of order | the leg's amount is the vault's, and it only falls |
| The part's payment beside a bid of the same key, or another vault's | five inputs, each named |
| The token leg leaving before the part note is paid | its vault note is of the smaller amount. The vault takes it only after the part note |
| `s` pushes the whole's refusal to be safe from both | no price has neither (3.5) |

**What remains.**

- *The haircut on what goes in tokens* (3.5), on every coin of loss that `s`'s coins do not pay.
- *Up to one unit's count a step*, in `o`'s favour. The deposit's tool should warn where one unit counts more than 0.1 % of the
  notional.
- *Near the edges the stater may choose the whole*: a token of few units, a last unit, `o` with less than 0.2 KAS. In the
  positions followed through 60 prices these were 1,246 beside 153,311 steps **(c)**.
- *A token whose program stops moving* holds the part note as it holds the end's note. Known: the deposit takes a program with
  no freeze.
- *The 249 form has no step for a token position* (H7). Unchanged.

## 5. Bytes and room

Sizes now are the larger of the two branches' manifests **(m)**. Sizes after are estimates **(e)**: nothing was compiled.

| Script | Now | After | |
|---|---|---|---|
| `KpfBiHandOverInPosition` | 601 | 560 | the name `KpfBiHandOverTokenBehind` goes |
| `KpfOfferTakeInPosition` | | 960 | **new name** |
| `KpfBiCloseBothBehind` | 542 | 620 | three families |
| `KpfBiCloseBothLegsBehind` | 550 | | **goes** |
| `KpfBiHandOverBehind` | 1,648 | 1,550 | a leaver behind alone |
| `KpfOfferTakeBehind` | 1,973 | 1,780 | the same |
| **H3 together** | 5,314 | 5,470 | no name more |
| `KpfBiStateTokenWithdraw` | 1,623 | 1,330 | no cut |
| `KpfBiStateTokenCut` | | 1,950 | **new name** |
| `KpfBiAnswerWithdrawToken` | 1,889 | 2,450 | |
| `KpfBiAnswerCloseToken` | 2,494 | 2,930 | |
| `KpfBiAnswerPriceToken` | 1,560 | 1,610 | |
| `KpfBiPayVaultNote` | 810 | 810 | |
| `KpfBiPayVaultPart` | | 930 | **new name** |
| **H4 together** | 8,376 | 12,010 | two names more |

About 3,800 bytes more in a library of some 341,000. An offered side of futures facing a reserve is taken by a script of
half the bytes. A withdrawal of a token position is some 300 bytes shorter.

**The genesis.** There are 145 outputs for 132 names, 443,017 grams at 13 KAS a copy **(m)**. With 134 names there are 147, some
449,100 grams **(c)**: under the block's 500,000. **But the room is not 18 outputs as the tool counts.** It sets a copy's
coins so that outputs x 4 x 10^12 / coins is 450,000 at the most: 146 outputs fit at 13 KAS and 147 do not (13.07). So the
number becomes 460,000 (decision 417). Otherwise the rule asks 14 KAS a copy: 147 KAS more at the genesis, and one more for
each copy after it.

Three more copies of `KpfBiStateTokenCut`, `KpfBiHandOverInPosition` and `KpfOfferTakeInPosition` are written after the genesis
as those of `EXIT_COPIES` are: a step is what a watch must land in time, and a sale should not wait for another's.

**Stacks** must be measured: `KpfBiAnswerCloseToken` was the deepest of all before the compiler's change, and it grows here.

## 6. Decisions

400. **The side in the position leaves by scripts that take the fixed part by its hash**, one for a hand-over and one for
     an offer, for futures, options and tokens of the 249 form. A family built later is served with no change.
401. **The scripts of a leaver behind keep that case alone.** One script a call.
402. **The position is asked to hold both margins and 1 KAS**, the most a script that opens nothing can ask. The vault note's
     1 KAS is the tool's to read.
403. **One close by both for the 249 form**, shown the fixed part's preimage. It writes the note itself and takes no ask.
404. **A token position is still closed by both on neither form.** Its side is sold instead.
405. **The buyer's tool judges the reserve it would face**; the script does not show it.
406. **An offer of an option's side expires an hour before its day at the latest, one of a token's side after a day**, by
     the tool's default.
407. **A step pays in tokens what the side's coins do not pay**, at the stated price less the haircut, as an end does. A step
     in coins alone would serve 5 % of the sides that stand on tokens (section 0). This goes past what `GOAL-COVERAGE.md` had.
408. **The token leg goes on with fewer units in the same vault**, and a part note pays them out. No second vault is born.
409. **The part note is of its own tag, 40, and holds 0.2 KAS out of the stater's margin.** The stater is who it pays.
410. **The units that go are said at 25..33** of `said`, held to 0 to all but one when stated, and read by an answer only in a
     step.
411. **"Restored" is judged by the standing before units are rounded.** So a step and a whole leave no gap between them.
412. **A whole liquidation is WRONG where a step can be stated**, by one test of the deepest cut, as the futures' (SL.2), with
     two conditions more: the stater's coins, and a unit left.
413. **The statement of a token position's cut is a part of its own**, for a part and a step. The withdrawal's part refuses cuts.
414. **The step's end is answered by `KpfBiAnswerWithdrawToken`**, as the futures' withdrawal answer does. An answer runs only
     where a statement is disputed, so a third end would cost a name for little.
415. **`KpfBiAnswerCloseToken` refuses to judge a cut**, where it answered WRONG.
416. **The vault's two payments are two parts of one source.**
417. **The tool's share of the genesis block goes from 450,000 to 460,000 grams**, so that a copy stays at 13 KAS.
418. **The guard of review IR24-1 goes into `KpfBiStateTokenWithdraw` now**, with the fixes of A24A to A24C (4.1).
419. **No step on the 249 form here.** It waits for H7, which needs the same apply.
420. **H3 and H4 go into one library.** Either may be built first. Both wait for the two branches to be merged.

## 7. Tests that must exist

**At the engine, H3**

1. `h3_hand_over_in_every_family`: futures of one leg, of several, with a fee, an option in each cell, a token, side A and side B.
   Refused: a side behind, both behind, a missing signature, either key as newcomer, an early time, a sompi less, a changed
   byte of the state.
2. `h3_offer_in_every_family`: placed, taken, margin added since, `delta`, named and open, cancelled, expired. An offer dead after a
   mark, a step, a part, a sale. Refused beside a KOB bid, a second offer and a foreign object
   (`refused_beside_a_stranger`).
3. `h3_close_by_both`: each family, its note applied to the reserve, called and not, and the reserve's row, floor and basis compared with
   the model's. Refused: a token position, a preimage of another length, the note with a root in cell a, one signature.
4. `h3_after_the_sale`: the newcomer closes, marks, is stepped (cell a), and is paid. The leaver's key does nothing.

**At the engine, H4**

5. `h4_part_said_past_64_bits`: section 4.1, on the withdrawal and the cut, each number at its edges.
6. `h4_step_in_coins`, `h4_step_in_tokens`, `h4_step_of_the_other_side`: stated, disputed at every point, RIGHT at 1,200 and not
   before, applied, the part note paid.
7. `h4_step_lies`: each of these WRONG or refused: `u` one more and one less, `v` one more and one less, the fee, the stater, a side at its
   line, the token row cut, a leg said out, `v` with coins enough, `v` of all the units.
8. `h4_ends_do_not_cross`: a true step at `KpfBiAnswerCloseToken` and a true whole at `KpfBiAnswerWithdrawToken`: neither verdict
   taken.
9. `h4_no_gap`: random positions near the line. Either the whole or a step is answered RIGHT, and a refused whole always has a step
   the statement takes. The model of 3.5 beside the scripts.
10. `h4_vault_part`: one, two and three part notes paid in order. Refused: out of order, twice, by the end's script, beside a second vault,
    beside a KOB bid of the same key; with the rest of the tokens to a key; with the vault ended.
11. `h4_after_steps`: a close, a whole, a withdrawal, the token leg leaving, a statement of no price, a hand-over and a ticket, each after a
    step whose part note is paid and one whose is not.
12. The random walk of tokens (`a24b_walk_of_tokens`) with steps, every unit and coin counted.
13. Every part of a split source refuses the others' calls (`refused_by_other_parts`), the library's list, stacks and masses.

**In the tool**: the loop steps before it liquidates whole; disputes a whole a step should have been; pays part notes, the
oldest first; follows a sale, a taking and a close by both in every family; judges no number a stater can write with a
panic. `key sign` says each in words. The Indexer shows the units that went.

**On testnet-10**, in the first run of the new library: an option's side sold facing a reserve, an option closed by both,
a step that pays tokens and its part note.

## 8. Commands

No new command: the built ones stop refusing.

| Command | New |
|---|---|
| `position hand-over --position FILE --side a\|b --to KEY --price KAS --partial FILE` | an option's or a token's side facing a reserve |
| `offer place --position FILE --price KAS`, `offer take --offer FILE` | the same; the default expiries of decision 406 |
| `position close --both --position FILE --to-a KAS --to-b KAS [--partial FILE]` | an option facing a reserve |
| `position liquidate --position FILE --side OTHER --price KAS --token-price KAS` | of a token position a step where one restores, else the whole; it says which, the units cut and the tokens that go |
| `vault pay --vault FILE --note FILE --tokens FILE` | takes a part note, and writes the files of the vault and of the tokens that stay |
| `executor run`, jobs `liquidate`, `keep`, `watch` | the duties of 3.7 |
