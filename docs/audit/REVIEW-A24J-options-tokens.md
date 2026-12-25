# Review A24J: the options and the token as margin, at the engine (25 December 2026)

**Scope.** The library at `9ed059d0` (after decisions 430 to 436): the options and the tokens on 183 and 249 bytes, first by a
derivation from the scripts, then at the engine, with one owner on both sides in turn. No script and no tool code is changed.
**(e)** shown at the engine, in `auditA24J_*` (`auditA24J_options.rs`, `auditA24J_tokens.rs`, `a24j/called.rs` of
`auditA24C_reserves.rs`); **(r)** by reading. The tests show each finding as it is today. Bytes of a fix are estimates: nothing was compiled.

## Verdict

**No undisputed word of an option or a token position reaches another's coins or vault. But a lie between two keys of a reserve's
owner calls that reserve, and a called reserve lets anybody close before the day every option it wrote (A24J-1, high).** The writer
keeps the premiums and pays only what the options are worth exercised at that moment. Beside it, one mix of legs is closed by
nobody (A24J-2), and three limits of 64 bits or of a sign are left.

| # | Severity | Shown | Who, with what keys | It costs them | The loss |
|---|---|---|---|---|---|
| **A24J-1** | **high** | e; the holder's loop r | whoever writes options behind its reserve, with a second key of its own | fees; the bonds and its coins come back | the time value of every option that reserve wrote: at or out of the money, the whole premium |
| **A24J-2** | **medium** | e | the side that owes at an option's day, once another market of the two is silent; its key alone | fees | the whole position, the payoff in it, held until that market speaks or both sign |
| **A24J-4** | medium (tool) | e | nobody's act: a leg past some 2^31 units beside an option | | the tool states no whole liquidation of the position and answers none; the other side bears what the margin lacks |
| **A24J-5** | low | e | nobody's act: a step or a leg out worth more than 9.22 million KAS | | the side is liquidated by nobody while that step is the least |
| **A24J-3** | low | e | anyone, two keys of its own | fees | as A24H-3, which it opens again: a side bought through a tool that does not read the other margin |

## A24J-1 (high): a writer calls its own reserve and ends what it wrote

**Where.** Before its day a close of an option is wrong at its row, but where `said` carries the called mark. `KpfBiStateOptionBehind`
writes that mark where it is shown the writer's reserve called: by the side's own key or by any other. It asks nothing of why the
reserve is called. S14 of `docs/DESIGN-OPTIONS.md` closed the same act through a ticket, as high (review R1, H2), by this mark.

**The path** (`auditA24J_1_...`):

1. B's reserve holds 300 KAS. A buys a call of 10 units at the market's price from it, twenty days, for 4 KAS.
2. C is B's second key, with one unit of a future against the same reserve. B states the close of that side with a note asking 400 KAS.
   The bond counts no ask of B's own reserve. Nobody disputes. The payer cuts the ask to 40 (decision 431), and that is enough: it
   fails the payer's test, so the floor is paid, the rest is a claim, and the reserve is called with 304 KAS in it and 39.5 owed.
3. B closes A's option at 9.9, nineteen days before its day. Disputed, its row and its end are answered RIGHT and by no other verdict.
4. A has 0.2 KAS, what was left of its margin, and nothing for the call. C's claim is paid whole, the call ends at once, and B
   withdraws all its reserve holds.

B chooses the moment, so an option of that reserve never pays more than it is worth exercised when B likes. **By reading**: A's own loop
does step 3 for B (decision 126, `called_close`), so the call alone is enough. No ask has to be a lie of size: any ask that fails the payer's test calls.

**The fix.** In `KpfBiStateOptionBehind`, where the called mark is said, the stater is the holder:
`require(mv.slice(1, 33) == byte[](stater));`, some 12 bytes. A called reserve then gives its holders a way out early and its owner none. The
claims lose nothing they can count on: a floor is paid called or not, and the option's row leaves at its day. The loop's job
is then the holder's choice, not a duty: it should close early only where the option is worth little beyond its worth exercised. Until then the
tool should say at a match that a writer behind a reserve can end the option at any time.

## A24J-2 (medium): an ended option beside a silent market

**Where.** `KpfBiStateNoPrice` refuses a statement while another option leg has ended (`require(d == asked)`, S2), because such a leg "is dropped first ...
no other price read". Decision 216 has since closed that way: `KpfBiMergeOption.drop` takes only a leg a statement entered again at or
after its day, and that statement needs a price of every leg, the silent one's too.

**The path** (`auditA24J_2_...`). Q holds a call of P's and is owed 40 KAS by a day note that stands. P and Q also have a small
future, 2 KAS a side, in a market that stopped being signed before the day. Both carry the mark. P alone merges the two (Q signs nothing). From
the day on:

- Q's close and Q's settlement name a price of the silent market. P disputes it, nobody can answer, it lapses;
- the drop beside the true day note is refused;
- "no price" of the silent leg is refused whatever day it asks (a hundred DAA before the day it is taken);
- "no day note" of the option is ended by the note, at the cost of Q's bond, 3.15 KAS here, half of it to P.

59 KAS wait. P can ask for any part of the 40 for its signature. Apart, both positions end by themselves. The same comes about with no
attack, in any position of two markets.

**What to do now**: a side closes or states on a small position with a counterparty before an option's day (an odd time bars a merge the
other side makes alone), and states "no price" before the day, not after.
**The fix.** `KpfBiStateNoPrice` takes an ended leg of another day beside its day note: the note shown as `drop` reads it, and the leg counted at
the note's price in place of unwound. Some 250 bytes, in the part of several legs. (Giving the drop back its old way opens review R2 again.)

## A24J-3 (low): a fee below nothing writes a margin with no coins

`KpfBiState`, `KpfBiStateOption` and `KpfBiStateTokenWithdraw` hold a step's fee to no sign. A fee of -100 KAS is taken out of the side stepped,
so its margin grows by 100 and the other side's falls by 100, below nothing (`auditA24J_3_...`, all three): 125 and -89.8 on
35.2 KAS of coins. It is A24H-3's effect by another word, and decision 432 (`w <= n`) does not reach it. `KpfBiOut` refuses margins below nothing,
a merge and a net hold the coins to the sum, and KPF's tool does not read such a position. On 249 bytes the stater's bond pays
the difference, so the coins are there (r). **Fix**: `require(amount >= 0);`, 4 bytes in each of the three.

## A24J-4 (medium, tool): a leg past 2^31 units has no search

An order is of 2,000,000,000 units at the most, but `KpfBiNet` joins legs without that bound. On a market of a scale of 10^8, 2^31 units
are 21 units of the market, some 200 KAS at 10. The corners of the search (`corner`, "for m below 2^31") pass 64 bits somewhere above it; at 6,000,000,000
`KpfBiRiskOptionLegsAll` runs on no head. `KpfBiRiskOptionLegsSearch` still takes a proof that no cut restores, and a named cut (e). But
the builders count every corner before either: `risk_head` is `None`, and `liq_or_step` turns that into "not below its line". So the loop of
the other side says nothing while the margin runs out (`auditA24J_4_...`). A search that comes within its rounding is then shown by nothing.
**Fix**: in the tool, a corner that fails is no candidate, and the proof is still sought; `liq_or_step` passes an error on. No script.

## A24J-5 (low): a step above 9.22 million KAS

The least of a part, `w * BPS >= n * g || step`, is computed whole, for a step and a leg out too. A piece `w` above 2^63 / 10,000 sompi fails it.
The whole is wrong where a step restores, so neither can be stated. A match allows such a leg (20 million KAS in the test, a step of 11.9 million; one of 1.19 million is taken). Shown on
`KpfBiState` and `KpfBiStateOption`; the same line stands in `KpfBiStateBehind`, `KpfBiStateLegsBehind` and
`KpfBiStateTokenWithdraw` (r). **Fix**: `w / g >= n / BPS` in its place, or the test under `if`; no bytes to speak of.

## What held

**The words of a caller** (r, then e). What an undisputed lie writes in an option or token position, and where it stops:

| Word | Goes into | Held by |
|---|---|---|
| the root after, the gain, `N`, the piece, the payment, the amount (183) | the own position | the coins of the pot; every script that lets a third key in asks its signature, or is `KpfBiOut`, which opens no marked position |
| the holder's mark on a written option (249): price, root, gain | the writer's reserve | `KpfBiApplyWithdrawOptionBehind` computes each again; the pay leaves every floor |
| a written close's ask | the writer's reserve | the payer's cut (decision 431); what is left is free coins, and the call (**A24J-1**) |
| a step on a held option (249) | the own position | the leg is shown; the holder's note asks nothing |
| the units of a vault note or of a part; the chain before the token's leg | the own vault | the leg shown is the one the fixed part holds; units within it; the vault's id in it |
| `said`'s other words, the rows' prices and notionals | nothing written | |

**The walk of lies on options** (e): 40 lives of up to 60 acts of two to four positions of one owner, calls, puts and futures of two markets, merged
and dropped; one word of a true statement told wrong at a time, or a root of legs nobody entered. Each statement the scripts' text takes, read
again in 128 bits, the engine took (310; the text refuses 349 more). The coins, the margins' sum, both asks, the base, the keys, periods, births and the count were counted apart: none was made
or lost. **The walk on tokens** (e): 300 lives, the same, with units (476 taken, 1,309 refused by the text); every unit of each vault is paid once, to its two keys, and no note of a liar is paid from
another's vault. (What the text refuses was not sent to the engine. Neither walk drew the fee of A24J-3; its own tests do.)

**The risk scripts** (e): R, the lines, W and the cuts of 260 positions of one to five legs in three markets, and 232 cuts of them, are a 128-bit model's of my own to the sompi; a sompi off
each is refused. 2,327 whole liquidations placed at the sompi where some cut restores, and up to 40 about it, against every cut tried: the part that tries them all was right in each. 13,962 false proofs
were refused. The builders' proof was there in 1,612; in the other 715 none restores within the proof's rounding, and the part that tries them all answers. At five legs that answer is 54,767 bytes and
60,797 grams of compute, inside a standard transaction.

**No close.** An option past its day: with a note, late or not, either side closes; with two, no price is right by one and wrong by the other (r, as decided); with none, "no day note" ends it. A held or
written option of 249 bytes has one leg, so A24J-2 is of 183 bytes alone.

**Tokens** (r). A second token beside the first is refused (the deposit opens an unmarked position alone), and after the first has left it is taken. Tokens beside options are refused alike by the deposit,
the merge and every state script: each opens its own mark. A hostile program harms its own vault: the vault note stands apart from the coins, which are paid without it. An amount that counts nothing at its cap is
taken and counts nothing.

**The new limits** (r). No honest ask of an option is cut: a payoff and a premium given back are at most the units at the limit, rounded as the cap is. `w <= n` refuses no honest piece: a leg cut counts in the greater
notional. The takes' sum counts a row at its limit, far above any strike.

## Not covered

- Nothing was seen on a node; the loops were read, and only where a finding needs them.
- The matches, the firm ends of a series' orders and the sales on 249 bytes were read, not attacked at the engine. The walk of review A24F with A24H's
  liars has written options and tokens on 249 bytes; the steps of a held option told wrong were read only.
- Tickets on options, late voids and holding fees beside a token were read or left to the reviews before.
- The race of a stale series order after its day (S4) was not looked at again. The fixes were not compiled.
