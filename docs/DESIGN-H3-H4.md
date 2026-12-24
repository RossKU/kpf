# Design: the two script holes of the next library, H3 and H4 (24 December 2026)

**Built the same day**: section 10 has what differs and what was measured; the text before it is the paper as reviewed. It stands on
`main` at `4e2713a9` and on the two branches of fixes for reviews A24A (decisions 352 to 359) and A24B and A24C
(A24C-F1 to F6). **(m)** is read from a manifest of those branches, **(c)** computed by the model of section 3.5, **(e)**
an estimate. Decisions are 400 to 424, in section 6.

**Changed the same day by its review** (`audit/REVIEW-H3H4-paper.md`, R0 to R9): every change is taken in, two of them in
another form than the review's words (section 9).

The holes are those of `GOAL-COVERAGE.md`:

- **H3.** Facing a reserve, the side in the position cannot offer an option's or a token's side, nor hand over an
  option's, and an option is not closed by both.
- **H4.** A token position of both margins has no step: it is liquidated whole.

## 0. The answer first

1. **H3 takes no new script, and two go.** The side in the position leaves by the hand-over and the taking of an offer that the
   form of both margins has, each for both forms and for futures, options and tokens alike: they take the fixed part by its
   hash. One close by both serves the futures of one leg and of several, and options.
2. **H4 as `GOAL-COVERAGE.md` had it would do almost nothing for the side whose margin is the token.** A step "paid from
   the side's coins" asks that its coins cover its whole loss. A side that stands on tokens has lost its coins long
   before it falls below its line. Of 200,000 token sides just below their line, 5 % had such a step **(c)**. So the step
   here **pays in tokens what the coins do not pay**, as the end does. Then every one of the 200,000 has a step. A token whose
   one unit counts more than the tolerance of the notional pays no step: it would be drained a unit a step (R1).
3. **H4 takes two new scripts and changes four.** The statement of a cut, and the vault's payment of a part.
4. **The library stays at 132 names** and 145 outputs at its genesis, at 13 KAS a copy (section 5).
5. **Found on the way, in the library as it stands and in both branches: `KpfBiStateTokenWithdraw` lacks the guard of
   review IR24-1.** By reading it is critical (section 4). The review confirms it by reading. Two `require`s close it. **It is a fix of today's
   library, made on the branch of A24A's fixes, and comes before H3 and H4.**

## 1. What the design stands on

- One script a call. A part of a source refuses what another part takes.
- A script that pays a key that does not sign, at an output counted from the last, stands alone (`alone`, A24C-F5).
- An answer RIGHT waits 1,200 DAA, a WRONG one nothing. Every point lapses at 1,800.
- Tokens are one side's margin. They count in its standing and in what it has for its fee, never for a coin out.
- Names below: `mv` the moving part, `s` the side in trouble, `o` the other side, `h` the haircut, `sc` a scale.

## 2. H3: the side in the position leaves

### 2.1 The hand-over: `KpfBiHandOver`, for both forms

It takes the place of `KpfBiHandOverTokenBehind` (601 bytes **(m)**) and the case of a leaver in the position of
`KpfBiHandOverBehind`. It has the fixed part by its hash already. What changes is that `moving` may be of 249 bytes.

    handOver(who, ageb, slotLen, fixed(32), moving, side, to, f, s, t)

- **Signs**: the leaver (`s`) and the newcomer (`t`), each the whole transaction. The side behind does not: whom it
  faces changes, what backs the leg does not (as built for futures and tokens).
- **Reads**: the position alone. No price, no reserve, no leg.
- **Checks**, in order:
  1. `who` names one input three times. **`moving` is of 183 or 249 bytes.** `blake2b(push(fixed) + moving)` is that object's
     state. The two preimages are of 216 and 282 bytes, so the length is the form.
  2. `side` is 1 or 2. **Of 249 bytes**, its reserve's 32 bytes are nothing and the other side's are not. So a position of both
     sides behind is refused, and so is the side behind.
  3. `to` is neither key of the position.
  4. The input holds both margins at the least, **and 1 KAS more where it is of 249 bytes**.
  5. `f` is an input that landed at or after the side's time. The time written is the later of it and of the landing of
     the position and the max delay, one more where the parity would change.
  6. Both signatures.
  7. The id has one input and one output: the object's script again, its state `push(fixed)` and the moving part with `to` at
     the side's key and the time written, the rest of its bytes to its end as they were, holding no less.
- **Output's place**: the id's one output, wherever it is. No key is paid by the script, so it need not stand alone.

**What the script does not see**: which family the position is of, and that a token position holds its vault note's
1 KAS. The family needs no telling, since no byte of the fixed part moves. The 1 KAS cannot be missing: every script that
writes a position again asks at least what it held. The buyer's tool reads both.

### 2.2 The taking of an offered side: `KpfOfferTakeBilateral`, for both forms

Changed as 2.1 is. The offer is placed, cancelled, refunded and replaced by the built scripts: they read a hash, not a form.

    take(who, ageb, slotLen, fixed(32), moving, side, base, price, gift, to, expiry, delta, n, f, t)

- **Signs**: the newcomer alone. The leaver signed its note.
- **Checks**: the length, the two reserves and the 1 KAS of 2.1, and what the script asks as built:
  1. The note at `who[1]` is under the position's id. Its state is that of tag 31 with `h`, the position's hash with both
     margins, the position cooldown and the other side's time as zeros. The fixed part is in `h` whole, and so are the
     reserves.
  2. `n` is the note's `to`, or `to` is nothing. `n` is neither key.
  3. The side's margin `m` is `base` or more. `delta` is 0 or more, and `m + delta` within `MARGIN_MAX`.
  4. The id has two inputs and one output: the position with `n`, `m + delta` and the time written, holding `delta` more.
  5. The leaver's key is paid `price + (m - base) + (the note's coins - gift)` at `outputs - 1 - 4j`, past the inputs' places.
  6. `alone(id)`.
- **The expiry** is hashed and held to nothing: no script can ask that a transaction land before a time (4.2).
- **Rounding**: none. **Dust**: a note holds its gift and 0.2 KAS at the least, so the payment is 0.2 KAS or more.

**One script for two forms** (R9) is one call still: the arguments and the outputs are the same. It costs a sale on the form of
both margins some 70 bytes **(e)**, and the sales of both forms wait for the same copies. So four copies of each are kept.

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
leaver in the position is 2.1's and 2.2's, which carry a third and a half of the bytes these two have now. In `KpfOfferTakeBehind`
the payment then goes into the leaver's note alone, an output under the id whose count is held, so `alone` goes too. An
option's writer behind does not use them: its row is an option's. It leaves by 2.3, or at the day.

### 2.5 What else must know of H3

**No new statement kind, and no value read by a dispute, an answer or an apply changes.** A position under a statement is
another object, so no side is sold under one. After a sale every statement script reads the newcomer's key at the side's
place: the close's note of cell b pays it, and the vault note pays it its tokens.

In the tool:

| Reader | What it must know |
|---|---|
| `either.rs`, `either_build.rs`, `side.rs`, `token.rs` (`handed`), `option_build.rs`, `token_build.rs` | the two forms by hash, the preimage, the note of cell a |
| `either_cmds.rs`, `exit_cmds.rs` | `offer take` and `offer place` name `KpfOfferTakeBehind` for a leaver in the position: now `KpfOfferTakeBilateral` |
| `bwatch.rs`, the lists of walked scripts | `KpfBiHandOverTokenBehind` and `KpfBiCloseBothLegsBehind` leave them |
| `split.rs`, `either_artifacts.rs`, `token_artifacts.rs`, `kpf-artifacts` | the names |
| `partial.rs`, `side_cmds.rs` | `key sign` says in words what an option's or a token's side facing a reserve is |
| `bwatch_either.rs`, `bwatch_option.rs`, `bwatch_token.rs` | a hand-over, a taking and a close by both followed in every family; the note of a close by both applied to the reserve |
| the Indexer (`bsync.rs`, `bsync_option.rs`) | the same |

**What the buyer's tool reads before it signs**, since no script does: the registry's and the library's genesis (the object's
script is the seller's to show, and is held to its own hash alone: `side_cmds.rs` reads both on the form of both margins
already); the reserve the side would face (its opening read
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
    v > 0 only where counts(1) <= floor(g N)
    restored at u:   S - fee(w) >= ceil((mmr + g)(N - w)),  and not at u - 1

    r = raw - fee(w)
    r >= 0:  s keeps r in coins;  need = 0, v = 0;  fc = fee(w);             o keeps pot - raw
    r <  0:  s keeps 0 in coins;  need = -r, v least with counts(v) >= need;  fc = max(fee(w) - need, 0);
             o keeps pot - fc - 0.2 KAS (the part note's coins)

`o`'s margin and both counter margins are then scaled to `(N - w) / N`, rounded up, as in every step. The rest of `o`'s
margin, `f`, and `fc` are paid to `o`'s key together where they make 0.1 KAS. Otherwise `fc` goes into `o`'s margin.

**Restored is judged by S, not by the units that go.** Rounding `v` up costs `s` less than one unit's count. If the test
counted that too, it could hold at no `u` and at no whole, and a side below its line could then be ended by nobody.

**So a step pays tokens only where one unit counts no more than `floor(g N)`** (R1). Without it a coarse token is drained: the
rounding alone puts `s` below its line again at the same price, and `o` takes a unit every 701 DAA. With it:

- A step that pays no tokens rounds nothing but sompi: `s` stands after it.
- After a step that pays tokens, `s` stands at `(mmr + g)(N - w)` less than a unit's count. It is below its line,
  `(mmr - g)(N - w)`, only where a unit counts more than `2 g (N - w)`. That is more than the rule allows on the new
  notional, and `s` has no coins, so a next step would have to pay tokens and is refused. **At one price at most one step
  pays tokens**, and what is right after it is the whole.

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
| `KpfBiAnswerWithdrawToken` | takes **every** kind 3 whose cut (108..116) is not nothing (`require`), and none whose cut is nothing: a whole liquidation is not its to answer. One that names a leg is WRONG (R8). It judges: the stater `o`'s key; S below the line; `amount` is `fee(w)`; restored at `u`, not at `u - 1`; `v` the least units for `need`, nothing where `need` is nothing; **where `v > 0`, `counts(1)` no more than `floor(g N)`** |
| `KpfBiAnswerCloseToken` | **of a kind 3 it `require`s that 108..116 is nothing**, where it answered WRONG. As it stands anybody could answer a true step WRONG with it. A close with a cut stays WRONG, so that every kind and cut has one end that answers it (R8). And the whole's refusal, below |

**The whole's refusal.** A whole liquidation is WRONG where a step is there to state. The answer is shown the futures legs
(`lk`, 111 bytes each: a token position has no fee leg), folded to `pre`. They are folded only for a kind 3 of a trace found right
so far, as `KpfBiAnswerClose` folds them. `wd` is the most a leg's deepest cut, all units
but one, is worth. With `f1 = fee(wd)`, the whole is WRONG where all of these hold:

- `wd > 0`, and `floor(liq N)` is above 0.0196 KAS;
- `S - f1 >= ceil((mmr + g)(N - wd))`;
- `raw <= pot`: `o` owes nothing beyond its coins;
- and where `slack + f1 > mine`, so that a part note may be needed (`slack` where `s` is the token's side):
  - `counts(units - 1) >= slack + f1 - mine`: a unit is left to stay as margin;
  - `counts(1) <= floor(g N)`: the unit is small enough to pay by (R1);
  - `pot - mine - 0.2 KAS >= ceil((mmr - g) N)`: `o` stands on its own line after it bore the part note (R2).

Every line and floor counts the `extra` the built ends count, though no leg of a token position has any.

**Refused means a step can be stated.** The deepest cut restores and nothing at all does not, so there is a `u` that
restores with `u - 1` not. Its fee is no more than `f1`, so its `need` is no more, so its `v` leaves a unit; the test of the
unit's size is the step's own. `o`'s margin is then scaled with the notional, rounding up, so **no step a stater is forced to
puts it below its own line**. The other way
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
- **Who sends it**: whoever does keeps the note's 0.2 KAS, for the script asks nothing of the coins under the `v` tokens. `o`'s own
  loop sends it at once. **Every loop pays each part note that stands before a payment to its own key, whoever the note pays,
  the oldest first** (R3): else an `o` that is gone would hold `s`'s tokens at the end. All it needs is on the chain: `v` in
  `said`, the leg among the statement's arguments.
- **The coins under the tokens**: 1 KAS where the sender is `o`, who has it back with the tokens; 0.2 KAS where another
  pays, who would give it away (masses: section 5).

### 3.5 Who gains what, and when

At the prices stated, when the step is applied:

| | `s`, below its line | `o`, the stater |
|---|---|---|
| Worth | less by the fee, and by less than one unit's count where tokens go: `floor(g N)` at the most | more by the same, less the part note's 0.2 KAS, which its loop has back when it pays the note |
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

**Checked by numbers (c)**, with the rules of R1 and R2 in it. The arithmetic above, in the engine's 64 bits, each product as the scripts would write it:

| Run | Drawn from | Result |
|---|---|---|
| 1,000,000 positions, 4 seeds (838,980 below their line) | 1 to 5 legs; prices 1 to 10^14; scales 1 to 10^9; notionals 0.01 KAS to some 3 x 10^6 KAS a leg; margins 0 to 30 %; tokens from 1 unit to all the notional, price 0 to the cap, haircuts to 90 %; six maintenance rates from 0.5 to 20 %, `g` 0.1 to 2 %, liquidation rates 0.1 % to above both together | 129,265 steps checked, 41,647 of them paying tokens; no number past 64 bits |
| 200,000 token sides 0 to 50 % below their line, one leg, tokens 2 to 50 % of the notional, coins up to 30 % | | 10,615 steps in coins alone, 189,385 paying tokens, none without a step |
| 19,996 positions followed through 60 prices | 1 to 4 legs | 153,311 steps, 98,709 paying tokens; coins and units kept to the last; every part note paid, in one order alone, whatever order they were tried in |
| **The reviewer's adversarial draw** (300,000, 4 seeds; 287,236 below their line), judged by this model and by the reviewer's `m2`, written apart | sides on their line and a sompi or two under it; liquidation rates one point about `mmr + g`; legs of 2 units; tokens of 1 to 5; coins of 0.2 KAS and a sompi less | **the two agree on every line, every refusal, every step and every number of it**: 39,119 steps, 7,106 paying tokens |
| The same, each step followed by the next at the same price | | no second step in any; 90 times `s` was below its line again, and each time the whole was right |

Held in each: a refused whole had a step (83,431 of 83,431 in the first run, 24,057 of 24,057 in the reviewer's draw); coins in
are coins out; `s` loses the fee and less than a unit's count and three sompi; `s`'s standing over its notional rises, or is
short of its floor by that rounding alone; `o`'s worth rises by the fee at the least; `o`'s coins over the notional fall by the
part note's 0.2 KAS and nothing else, and **in the 2,165 forced steps of the reviewer's draw that paid tokens `o` stood on its line after**. In the
first run 41,853 more cases had both a step and a right whole (21,605 before R1 and R2: the refusal is narrower). In 713,696 there
was the whole alone: the draw is wide, and most are bust, of one unit, or of a liquidation rate no cut can earn back.

**The reviewer's draining runs** (100 and 1,000 KAS, 3 to 50 units): with 3 to 8 units no step pays any, and the whole is right at once. With
12 units and with 50 one step is made, and `s` stands. **The run that thins `o`** still ends below `o`'s line after 2 to 12 steps where
`o` goes on by its own choice: the scripts no longer force it, and the loop does not choose it (3.7).

The model is not the scripts: it takes true prices, and the token row as `s` and `o` see it.

### 3.6 Ends and dust

| Case | What happens |
|---|---|
| A leg of one unit, one leg | no cut: the whole |
| A cut of all but one unit | allowed; the last unit goes by the end |
| The token's price is 0 | it counts nothing. Where the coins are gone, no cut restores: the whole |
| The token has one unit, or a unit counts more than `floor(g N)` | no part of it goes: the whole where `need` is above nothing |
| A unit that counts less | `v` rounds up to `o`'s gain, less than one unit. `s` is stepped again when the price moves, never by the rounding alone, but where a deep cut leaves less than half the notional: then the whole is right |
| `s`'s coins at 0 | it goes on with a margin of 0 coins. Its bond is by its counter margin and the token, as built |
| `f + fc` below 0.1 KAS | no payment; `fc` goes into `o`'s margin |
| `o`'s coins less 0.2 KAS are below its own line | a step that needs a part note may be stated, and the whole is right too |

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
| `bwatch_token.rs` | **a whole that a step should have been is judged WRONG and disputed**; a step judged, answered at each point, applied, void; the least of the steps stated before a whole, but no step that leaves its own side below its line: then the whole, or coins added first; every part note before a payment to its key paid, whoever it pays, the oldest first |
| `side_cmds.rs`, `vault_seen` | the vault may hold more than the leg says by its unpaid part notes. As it is every honest sale after a step would be refused |
| `post.rs`, `STATE_SCRIPTS` | a member reads by it which posted statement asks which price. The cut is a part of `KpfBiStateTokenWithdraw`, whose name the reader is given (`split::whole_of`), with the source's arguments: it follows, and a test must show it, or a step gets no price and lapses |
| `bwatch.rs`, the lists of walked scripts | the cut and the vault's part |
| `token_exit.rs`, `token_cmds.rs`, `partial.rs` | a vault that holds more than the leg says is right by what its unpaid part notes say. A buyer is shown both |
| the Indexer | steps, part notes, the vault's amount |

A loop of an older tool would state wholes that are now WRONG and lose its bond. A library names its scripts, so an older
tool refuses the new library: the two change together, as always.

## 4. Attacks tried, and what remains

### 4.1 Found in the library as it stands: a part of a token position whose row nobody can answer

**By reading and by arithmetic, confirmed by the review's reading (R0). Not run at the engine.** It is a fix of today's library and
precedes H3 and H4. `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind` and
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
- **The fix**: `require(1000000000 / sc > 0); require(u > 0);` where the piece is read. About 20 bytes **(e)**. Decision 418, on the
  branch of A24A's fixes.
- **A second lock** (R0): a row's answer computes `size - cut` only where the cut was found in range. Then no later statement
  script that forgets the bound leaves a row nobody answers. The line stands in three scripts, not one: `KpfStmtAnswerRow`,
  `KpfBiAnswerRowHoldingFee` and `KpfBiAnswerRowOption`. Decision 423.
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
  not. **Its expiry stops no taking** (R4). It lets anyone refund the note, for the 0.1 KAS a refund leaves to its sender. So a
  seller whose loop is off may have its option taken after the day at a price below the known payoff, or its token's side
  after a move. The loss is that payoff less the price asked. The seller's loop cancels its note at the expiry, as built,
  and `offer place` with no loop running says so in words. **No gift is added for it**: a gift goes to the taker, not to who
  refunds, so it would pay the late taking.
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
| A step on a step at one price, to take `s`'s tokens a unit at a time (R1) | a unit that could put `s` below its line again is too large to pay by: at most one step pays tokens at a price (3.1) |
| A stater driven below its own line by the refusal, then liquidated (R2) | the whole is refused only where `o` stands after the part note |
| An end that neither script answers | a kind 3 with a cut is the one's, everything else the other's (3.3) |
| A part note paid as the end's, ending the vault | the tag 40; and the vault goes on, by the script |
| A part note paid twice, or out of order | the leg's amount is the vault's, and it only falls |
| The part's payment beside a bid of the same key, or another vault's | five inputs, each named |
| The token leg leaving before the part note is paid | its vault note is of the smaller amount. The vault takes it only after the part note |
| `s` pushes the whole's refusal to be safe from both | no price has neither (3.5) |

**What remains.**

- *The haircut on what goes in tokens* (3.5), on every coin of loss that `s`'s coins do not pay.
- *Up to one unit's count a step*, in `o`'s favour, `floor(g N)` at the most and once at a price. A coarser token has no step that
  pays tokens. The deposit's tool warns where one unit counts more than half the tolerance of the notional.
- *A step may leave `o` below its line where `o` chooses it*, by the part note's 0.2 KAS on a small notional. It is then
  right to state the whole instead.
- *Near the edges the stater may choose the whole*: a token of few units, a last unit, `o` near its own line. In the
  positions followed through 60 prices these were 1,969 beside 153,311 steps **(c)**.
- *A token whose program stops moving* holds the part note as it holds the end's note. Known: the deposit takes a program with
  no freeze.
- *The 249 form has no step for a token position* (H7). Unchanged.

## 5. Bytes and room

Sizes now are the larger of the two branches' manifests **(m)**. Sizes after are estimates **(e)**: nothing was compiled.

| Script | Now | After | |
|---|---|---|---|
| `KpfBiHandOver` | 489 | 560 | both forms |
| `KpfBiHandOverTokenBehind` | 601 | | **goes** |
| `KpfOfferTakeBilateral` | 906 | 970 | both forms |
| `KpfBiCloseBothBehind` | 542 | 620 | three families |
| `KpfBiCloseBothLegsBehind` | 550 | | **goes** |
| `KpfBiHandOverBehind` | 1,648 | 1,550 | a leaver behind alone |
| `KpfOfferTakeBehind` | 1,973 | 1,780 | the same |
| **H3 together** | 6,709 | 5,480 | two names fewer |
| `KpfBiStateTokenWithdraw` | 1,623 | 1,330 | no cut |
| `KpfBiStateTokenCut` | | 1,950 | **new name** |
| `KpfBiAnswerWithdrawToken` | 1,889 | 2,490 | |
| `KpfBiAnswerCloseToken` | 2,494 | 2,990 | |
| `KpfBiAnswerPriceToken` | 1,560 | 1,610 | |
| `KpfBiPayVaultNote` | 810 | 810 | |
| `KpfBiPayVaultPart` | | 930 | **new name** |
| **H4 together** | 8,376 | 12,110 | two names more |

About 2,500 bytes more in a library of some 341,000. An offered side of futures facing a reserve is taken by a script of
half the bytes. A withdrawal of a token position is some 300 bytes shorter.

**The genesis** is as now: 132 names, 145 outputs, 443,017 grams at 13 KAS a copy **(m)**. The room is less than the 18 outputs
`GOAL-COVERAGE.md` has: the tool holds the copies to 450,000 grams of the block's 500,000, and 146 outputs are the most that fit
at 13 KAS. So one more name fits, and a second asks 14 KAS a copy.

Three more copies of `KpfBiStateTokenCut`, `KpfBiHandOver` and `KpfOfferTakeBilateral` are written after the genesis as those of
`EXIT_COPIES` are: a step is what a watch must land in time, and a sale should not wait for another's.

**Storage masses** (R7, by arithmetic; the limit is 500,000 grams at the block and at the mempool, and the relay's fee is not of
storage). An output under a covenant's id weighs 4 x 10^12 over its sompi, a key's 10^12.

| Transaction | Its small outputs | Grams, about |
|---|---|---|
| a part note paid | the `v` tokens on 1 KAS | 85,000 |
| | the `v` tokens on 0.2 KAS | 244,000 |
| the apply of a step | the part note at 0.2, a payment of 0.1, a bond of 0.2 KAS | 350,000 at the most, before the change |

The builder refuses a change that takes the apply past the limit.

**Stacks** must be measured: `KpfBiAnswerCloseToken` was the deepest of all before the compiler's change, and it grows here.

## 6. Decisions

400. **The side in the position leaves by `KpfBiHandOver` and `KpfOfferTakeBilateral` on both forms**, which take the fixed part by its
     hash and a moving part of 183 or 249 bytes (R9). Futures, options and tokens, and a family built later, are served alike.
401. **The scripts of a leaver behind keep that case alone.** One script a call.
402. **The position is asked to hold both margins, and 1 KAS more on the 249 form**, the most a script that opens nothing can ask. The vault note's
     1 KAS is the tool's to read.
403. **One close by both for the 249 form**, shown the fixed part's preimage. It writes the note itself and takes no ask.
404. **A token position is still closed by both on neither form.** Its side is sold instead.
405. **The buyer's tool judges the reserve it would face**; the script does not show it.
406. **An offer of an option's side expires an hour before its day at the latest, one of a token's side after a day**, by
     the tool's default. The expiry stops no taking (4.2): the seller's loop cancels the note then, and a seller with no loop
     is told so. No gift is put in for a refund.
407. **A step pays in tokens what the side's coins do not pay**, at the stated price less the haircut, as an end does. A step
     in coins alone would serve 5 % of the sides that stand on tokens (section 0). This goes past what `GOAL-COVERAGE.md` had.
408. **The token leg goes on with fewer units in the same vault**, and a part note pays them out. No second vault is born.
409. **The part note is of its own tag, 40, and holds 0.2 KAS out of the stater's margin.** The stater is who it pays. The 0.2 KAS
     is whoever's sends the payment.
410. **The units that go are said at 25..33** of `said`, held to 0 to all but one when stated, and read by an answer only in a
     step.
411. **"Restored" is judged by the standing before units are rounded**, so that a step and a whole leave no gap between them, **and a
     step pays tokens only where one unit counts no more than `floor(g N)`**, so that the rounding drains nobody (R1).
412. **A whole liquidation is WRONG where a step can be stated**, by one test of the deepest cut, as the futures' (SL.2), with
     conditions more: the stater owes nothing beyond its coins, and where a part note may be needed a unit is left, is small
     enough, and the stater stands on its own line after the note's 0.2 KAS (R2).
413. **The statement of a token position's cut is a part of its own**, for a part and a step. The withdrawal's part refuses cuts.
414. **The step's end is answered by `KpfBiAnswerWithdrawToken`**, as the futures' withdrawal answer does. An answer runs only
     where a statement is disputed, so a third end would cost a name for little.
415. **`KpfBiAnswerCloseToken` refuses to judge a kind 3 with a cut**, where it answered WRONG, and answers a close with a cut WRONG
     still. `KpfBiAnswerWithdrawToken` takes every kind 3 with a cut (R8).
416. **The vault's two payments are two parts of one source.**
417. *Withdrawn.* It gave the genesis 460,000 grams of the block; with 400 as it is now no name is added (R9).
418. **The guard of review IR24-1 goes into `KpfBiStateTokenWithdraw` now**, on the branch of A24A's fixes (4.1).
419. **No step on the 249 form here.** It waits for H7, which needs the same apply.
420. **H3 and H4 go into one library.** Either may be built first. Both wait for the two branches to be merged.
421. **Every loop pays the part notes that stand before a payment to its own key**, whoever they pay (R3).
422. **The loop states no step that leaves its own side below its line.** It states the whole where that is right, or adds coins.
423. **A row's answer computes what is left of a cut leg only where the cut is in range**, in all three scripts that compute it (R0): with
     decision 418 if its branch is still open, else with H4.
424. **The coins under the tokens of a part note are 1 KAS where their owner pays the note and 0.2 KAS where another does** (R7).

## 7. Tests that must exist

**At the engine, H3**

1. `h3_hand_over_in_every_family`: on both forms, futures of one leg, of several, with a fee, an option in each cell, a token, side A and side B.
   Refused: a side behind, both behind, a moving part of another length, a missing signature, either key as newcomer, an early time, a sompi less, a changed
   byte of the state.
2. `h3_offer_in_every_family`: on both forms, placed, taken after its expiry (it is), refunded at it, taken, margin added since, `delta`, named and open, cancelled, expired. An offer dead after a
   mark, a step, a part, a sale. Refused beside a KOB bid, a second offer and a foreign object
   (`refused_beside_a_stranger`).
3. `h3_close_by_both`: each family, its note applied to the reserve, called and not, and the reserve's row, floor and basis compared with
   the model's. Refused: a token position, a preimage of another length, the note with a root in cell a, one signature.
4. `h3_after_the_sale`: the newcomer closes, marks, is stepped (cell a), and is paid. The leaver's key does nothing.

**At the engine, H4**

5. `h4_part_said_past_64_bits`: section 4.1, on the withdrawal and the cut, each number at its edges; the second lock, by a statement put under
   the id by hand in each of the three row answers.
6. `h4_step_in_coins`, `h4_step_in_tokens`, `h4_step_of_the_other_side`: stated, disputed at every point, RIGHT at 1,200 and not
   before, applied, the part note paid.
7. `h4_step_lies`: each of these WRONG or refused: `u` one more and one less, `v` one more and one less, the fee, the stater, a side at its
   line, the token row cut, a leg said out, `v` with coins enough, `v` of all the units, `v`
   of a token whose unit counts a sompi more than `floor(g N)`.
8. `h4_ends_do_not_cross`: a true step at `KpfBiAnswerCloseToken` and a true whole at `KpfBiAnswerWithdrawToken`: neither verdict
   taken. A kind 3 with a cut and a leg named, and a close with a cut: each WRONG at one end and taken by no other.
9. `h4_no_gap`: random positions near the line. Either the whole or a step is answered RIGHT, and a refused whole always has a step
   the statement takes. The model of 3.5 beside the scripts, on the reviewer's draw too: each edge of the refusal a sompi either side,
   no second step at one price, no forced step that leaves `o` below its line.
10. `h4_vault_part`: one, two and three part notes paid in order. Refused: out of order, twice, by the end's script, beside a second vault,
    beside a KOB bid of the same key; with the rest of the tokens to a key; with the vault ended.
11. `h4_after_steps`: a close, a whole, a withdrawal, the token leg leaving, a statement of no price, a hand-over and a ticket, each after a
    step whose part note is paid and one whose is not. The end's vault note where a part note to the other side is unpaid and
    that side's loop is off: the token side's loop pays both.
12. The random walk of tokens (`a24b_walk_of_tokens`) with steps, every unit and coin counted.
13. Every part of a split source refuses the others' calls (`refused_by_other_parts`), the library's list, stacks and masses.

**In the tool**: the loop steps before it liquidates whole; disputes a whole a step should have been; pays part notes, the
oldest first; a member posts the price a step asks; `vault_seen` passes a sale with a part note unpaid and
refuses a vault that is short; follows a sale, a taking and a close by both in every family; judges no number a stater can write with a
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

## 9. The review's points, and what became of each

| | Taken | How |
|---|---|---|
| R0 | yes | 4.1, 418. The second lock in three scripts, not in `KpfStmtAnswerRow` alone (423) |
| R1 | yes, as written | 3.1, 3.3, 411. The run at one price ends after one step by arithmetic, not only by the draw |
| R2 | yes, as written | 3.3, 412; and the loop's own choice, 422 |
| R3 | yes | 3.4, 3.7, 421 |
| R4 | yes, **but for the gift** | 4.2, 406. The review has a refund paid by the note's gift, and asks for a gift above nothing. `KpfOfferPlaceBilateral.refund` leaves its sender 0.1 KAS (`PAY_MIN`) whatever the gift is, and the gift goes to the taker (`KpfOfferTakeBilateral`: the leaver is paid the note's coins less it). A gift would reward the taking it is meant to forestall |
| R5 | yes | 2.5, 3.7 |
| R6 | falls away with 417 | the genesis is as it is |
| R7 | yes, **with one case added** | 3.4, 5, 424: 1 KAS under the tokens only where their owner pays; else a payer under R3 gives 0.8 KAS away. 244,000 grams are within the limit |
| R8 | yes | 3.3, 415 |
| R9 | yes | 2.1, 2.2, 5, 400 |

## 10. As built

Every script of sections 2 and 3, their builders, the commands, the loop and the readers. What is not as the paper has it:

1. **The parts' names.** A source compiled into parts has no part of its own name (`split::PARTS`), so
   `KpfBiStateTokenWithdraw` is the source of `KpfBiStateTokenTake` (what cuts nothing) and `KpfBiStateTokenCut`, and
   `KpfBiPayVaultNote` that of `KpfBiPayVaultWhole` and `KpfBiPayVaultPart`. 132 names, as the paper counts them.
2. **Two answers are longer than the paper's estimate**, by some 340 and 510 bytes: the whole's refusal multiplies a leg's units by
   its price for each of five legs, and no product may pass 64 bits. No limit is near (below).
3. **The judge of the tool.** What a step's units count is computed by numbers a stater wrote; the tool's judge now fails as
   the script does past 64 bits, where it ended with a panic (found by `h4_the_edges`).
4. **A liquidation of the paper's table changed.** `DESIGN-TOKEN-LIVE.md`, 3.2, has a whole at 7.1 KAS with the token at 0.3:
   a step can be stated there, so that whole is WRONG now.

| Script | Before | Paper **(e)** | Built **(m)** | Deepest stack of 244 |
|---|---|---|---|---|
| `KpfBiHandOver` | 489 | 560 | 580 | 20 |
| `KpfOfferTakeBilateral` | 906 | 970 | 1,004 | 29 |
| `KpfBiCloseBothBehind` | 542 and 550 | 620 | 576 | 15 |
| `KpfBiHandOverBehind` | 1,648 | 1,550 | 1,545 | 34 |
| `KpfOfferTakeBehind` | 1,973 | 1,780 | 1,779 | 38 |
| `KpfBiStateTokenTake` | 1,638 | 1,330 | 1,379 | 41 |
| `KpfBiStateTokenCut` | | 1,950 | 1,793 | 41 |
| `KpfBiAnswerWithdrawToken` | 1,853 | 2,490 | 2,997 | 46 |
| `KpfBiAnswerCloseToken` | 2,462 | 2,990 | 3,329 | 63 |
| `KpfBiAnswerPriceToken` | 1,530 | 1,610 | 1,610 | 34 |
| `KpfBiPayVaultWhole` | 810 | 810 | 810 | 23 |
| `KpfBiPayVaultPart` | | 930 | 870 | 25 |

| Transaction | Bytes | Compute | Storage |
|---|---|---|---|
| a step stated | 3,908 | 7,308 | 4,409 |
| its end answered | 4,796 | 7,456 | 3,907 |
| applied, with a part note | 2,300 | 5,590 | 208,302 |
| a part paid, 1 KAS under its tokens | 5,568 | 9,408 | 122,294 (the paper: 85,000) |
| the same, 0.2 KAS | 5,568 | 9,408 | 282,294 (the paper: 244,000) |

**The rule held to a second model.** The reviewer's adversarial draw (a side a sompi or two under its line, a liquidation rate a
point about the maintenance and the tolerance, legs of 2 units, tokens of 1 to 5, coins a sompi short), 50,000 positions
below their line (`auditH4_step::h4_no_gap`, `H4_CASES=2500 H4_DUMP=FILE`): the builders' model and the Python model of
section 3.5 agree on every refusal and every number of every step: 5,325 wholes refused, each with a step; 9,270 steps, 1,361 of
them paid in tokens. 2,500 of the positions at the engine: 2,326 wholes and their steps each answered as the model says
and by no other verdict, and 3,341 steps beside a right one (a unit of the cut or of the token more or less) WRONG.

**The genesis**: 132 names, 145 outputs, 12,794 bytes, 443,017 grams at 13 KAS a copy **(m)**, as before.

Not shown: the look at the node for a vault with part notes unpaid (`side_cmds::vault_seen`; no test has a node), anything on testnet-10, and a second reading of the scripts by anyone but their writer.
