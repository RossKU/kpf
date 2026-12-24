# Token collateral on the live forms (steps T1, T2, T3.1 and T3.3)

The five scripts of `docs/DESIGN-TOKEN-LIVE.md`, step T1, as built (its section "As built, T1"): `KpfBiDepositToken`,
`KpfBiStateToken`, `KpfBiAnswerCloseToken`, `KpfBiAnswerPriceToken` and `KpfBiPayVaultNote`. Their layouts are in
`docs/spec/forms.md`, "A position of both margins with a token leg". The three of the 249 form, step T2
(`KpfBiDepositTokenBehind`, `KpfBiStateTokenBehind`, `KpfBiAnswerCloseTokenBehind`), are at the end of this page
("The 249 form"); their layouts are in `docs/spec/forms.md`, "A position of one side behind its reserve with a token
leg". The two of a withdrawal, step T3.1 (`KpfBiStateTokenWithdraw`, `KpfBiAnswerWithdrawToken`), are last ("A
withdrawal"); their layout is in `docs/spec/forms.md`, "A withdrawal of a position of both margins with a token leg".

## The rule

A token leg is margin of one side. It counts as coins worth TK, its worth at `p* = min(the stated price, the cap)`
less the haircut h, each step rounded down as the scripts round (`worth(x, p*, scale)`, then `w (10,000 - h) / 10,000`
split at 10,000), in that side's standing alone: whether it is liquidated, whether it stands at its maintenance to
close, what it has for its fee. No coin leaves against it: a withdrawal's floor counts none (step T3.1).
At the end its side's coins pay first; what it owes beyond them, R (its loss and the fee its coins do not pay), is paid
in its tokens: the least units `u` whose count at `p*` is R or more, or every unit where none is, to the other side's
key; the rest goes back to the token side's key. The end writes a vault note that anyone pays later.

## Why the fixed part's mark is a prefix

The paper wrote the token position's fixed part `blake2b(terms + push(root) + i9(35))`, as the 249 form's several
legs write `i9(34)` after the root. Since build L, `KpfBiState` opens the fixed part from a `form` of any length:
`blake2b(form[0..90] + 0x20 + form[90..])`. A form of 131 bytes, the terms, the root and `i9(35)`, would open the
suffix, and the built statement would take a close of a token position paying coins alone and writing no vault note.
The mark is written first instead, `blake2b(i9(35) + terms + push(root))`: byte 90 of that preimage is the terms' last
push (`0x08`), never `0x20`, so no form of `KpfBiState` opens it, and the scripts that rebuild `blake2b(terms +
push(root))` from their arguments open it by no root. The same holds on the 249 form.

## The end's arithmetic (`KpfBiAnswerCloseToken`)

As `KpfBiAnswerClose`, with these changes:

- The trace's last row is the token row: its chain is the root, its price the token's, its sums the other legs' (the
  token row's own point says so). The position has a row a leg, two at the least, and names no leg. The last row is
  read only where its chain is the root, and is zeros otherwise (review IR26-2, as the five ends of review IR25-1): a
  trace whose last row is not the position's is WRONG at point 0 whatever it says, and one whose last row is and whose
  numbers fail the end is answered at a row the position's chain opens. 5,689 to 5,705 bytes.
- `tlack` is what the token side owes beyond its coins (`lack` where it is A, `owed` where it is B). The token side's
  standing is its coins, TK, less `tlack`; the other side's is its coins.
- A liquidation's fee is the liquidation rate of the notional that leaves, the side's coins and TK at the most; its
  coins pay `fc = min(fee, coins)`, the rest is in R. A whole is WRONG where a step can be stated ("A step", below).
- A close at a token price of 0 by the token side's key, where it owes beyond its coins, stands without the close
  test: every unit goes to the other side. By the other side's key it asks no unit (R is taken as nothing). Either is
  right by construction (`docs/DESIGN-TOKEN-LIVE.md` 2.3).
- `u` is shown, and held to be the least: `u < amount` asks its count R or more, `u > 0` asks `u - 1`'s below R. No
  division, so no product passes 64 bits.
- The outputs: A's due, B's due, the fee's coins (each 0.1 KAS or more), the vault note (flag 2, holding 1 KAS), and an
  exit's fee last. A payment comes first: an end with no payment of 0.1 KAS is wrong (coins are added first).

## The price answer (`KpfBiAnswerPriceToken`)

Every even point of a token position, a futures row's price as `KpfBiAnswerPrice` answers it, the token row's by its
market's citation, its cap the price limit and a price of 0 allowed. A token price of 0 in a close stated by either
side's key is right with no citation, and never wrong. The token row's odd point, which `KpfStmtAnswerRow` cannot open
(its leg is 144 bytes), is answered here from the statement alone. The futures rows' odd points stay
`KpfStmtAnswerRow`'s. It takes a moving part of 183 or 249 bytes, so that the 249 step answers its prices with it.

## The deposit and the payment

`KpfBiDepositToken` is the 171 family's `KpfBackedDepositToken` on the 183 form: both keys sign, the position opens
unmarked with no fee flag and one to five legs, the leg's direction is 71 (A) or 72 (B), its scale 1 to 10^9, its cap
1 sompi to a million KAS, its worth at the cap within MARGIN_MAX, its haircut at least the liquidation rate and twice
the tolerance and below the whole; the vault is born under an id recomputed as the consensus derives it, holds 1 KAS,
and owns the tokens (scheme 4, borrowing off) in an output of 1 KAS; the position goes on marked, a leg more counted,
holding 1 KAS more, its position cooldown written as `KpfBiDeposit` writes it.

`KpfBiPayVaultNote` is `KpfBackedPayVaultNote` of the vault note of tag 36: anyone pays it, u units to `to` and the
rest to `owner`, one output where either is nothing; the vault and the note end. The first output of tokens is at the
vault's place and a second at the vault note's, and the transaction's inputs are five: the vault, the note, the tokens,
the copy and a plain coin of a key (reviews A24C-1 and A24B-1, decision A24C-F3). So no second vault note and no order
for the token is answered by the output that pays this one.

## What else takes a token position

`KpfBiDeposit` (coins added), `KpfBiHandOver`, `KpfOfferTakeBilateral` and `KpfBiCloseBoth` take it, its fixed part
unopened; the shared `KpfStmtDisputePoint`, `KpfStmtApply` and `KpfStmtVoid` take its statements by their hash. A close
by both would end it with its vault unpaid for good: the tool refuses it, and it refuses the hand-over and the taking
of an offered side of a token position in T1.

## The 249 form (step T2)

The token is the margin of the side in the position, `p`; the other side, `q`, keeps its margin behind its reserve,
which holds no token (`docs/DESIGN-TOKEN-LIVE.md` 2.1, 4.3). A position of both sides behind takes none.

- `KpfBiDepositTokenBehind` is `KpfBiDepositToken` of 249 bytes: it opens the position's fixed part of one leg
  (`blake2b(terms + push(root))`) or of several (the same and `push8(34)`), holds the token's side to the side in the
  position (its reserve's id 32 zero bytes, the other's not), spends no reserve (one object of the id), and writes the
  token's mark and the position cooldown as `KpfBiDepositBehind` writes it. Both keys sign; the side behind's is its
  reserve owner's, which the position names.
- `KpfBiStateTokenBehind` is `KpfBiStateLegsBehind`'s end of such a position, kinds 3 and 4: the token's `form` (266
  bytes, the token's mark); `ns` the side behind and the note its first output (flag 0), its root the chain of the
  other legs alone, so that `KpfResApplyLeftBilateral` (one leg) or `KpfResApplyLeftManyBilateral` (several) applies it
  as built; a payment to the side in the position; the vault note last. A liquidation is of the side in the position
  by the other's key; a close is the side's own, or anyone's of the side behind whose reserve is shown called (written
  again as it was, no time written). A side's own statement whose note asks the reserve behind more than the position
  holds and more than its bond counts without it shows that reserve. Its bond is `KpfBiStateLegsBehind`'s and a fifth of
  what the token counts at its cap. No exit note is taken.
- `KpfBiAnswerCloseTokenBehind` is `KpfBiAnswerCloseLegsBehind`'s end with TK: `p`'s standing is its margin, its whole
  gain and TK; liquidated below its maintenance less the tolerance; its own close at any time, for the fee below its
  maintenance and the tolerance more; `q`'s close for nothing, never liquidated. The fee is the liquidation rate of the
  greater notional, `p`'s coins and TK at the most, its coins paying `fc = min(fee, avail)`. `q`'s note holds its least
  and `c = min(loss, m_p) + fc`, and asks `p`'s gain where it won; `p`'s due is the rest of its margin at its key (in the
  note below 0.1 KAS); `R = max(loss - m_p, 0) + fee - fc` is paid in units to `q`'s key as on the 183 form, a token
  price of 0 in a close by `q`'s key asking none. No whole's refusal: no step of the 249 form is built.
- `KpfBiAnswerPriceToken` and `KpfBiPayVaultNote` serve both forms unchanged; `KpfStmtAnswerRow` answers the futures
  rows by the position's hash; `KpfStmtVoid` voids a late statement shown the 282 bytes, the stake it reads of them the
  position's own bond (the fifth of TK at the cap goes back to the stater).
- `KpfBiDepositBehind` adds coins to `p`'s margin, its fixed part unopened. `KpfBiStateBehind`, `KpfBiStateLegsBehind`,
  the end's answers of the 249 form, `KpfBiCloseBothBehind` and `KpfBiHandOverBehind` open
  the fixed part from the terms and a root, which the token's mark keeps from opening: they refuse it.

## A withdrawal (step T3.1)

`KpfBiStateTokenWithdraw` states kind 2 of a token position of 183 bytes, by the side's own key; `KpfBiAnswerWithdrawToken`
answers its point 0. Its rows and prices are answered as an end's (`KpfStmtAnswerRow`, `KpfBiAnswerPriceToken`, which
takes kinds 2 to 4), and `KpfStmtApply` applies it (a flag-0 position, the payments, a flag-2 vault note).

- **The mark of this form.** Every leg is entered again at its row's price, the gain moves to A's margin, the amount
  leaves the side's margin: `KpfBiState`'s withdrawal, of the marked fixed part. The root after is the token row's
  second chain (the token leg as it was), so the mark is kept: `blake2b(push8(35) + terms + push(row n's h))`.
- **A part** cuts a futures leg alone (`said`'s leg k below the token row), scaled as `KpfBiState` scales one. A step
  is below.
- **The token leg leaving** is named by `said`'s leg left out (16..24), nothing in every built withdrawal: the token
  row's place n. Only the token side's key states it, cutting nothing. The position after is the plain one (the row
  before's second chain, unmarked, a leg less counted), holding the amount and the vault note's coins less; the vault
  note (`u` 0) pays every unit back to the token side's key. Its floor is not capped at its due: the side stands without
  its tokens by a withdrawal's whole test.
- **Why TK counts in both lines and never in the floor.** The floor decides what coin leaves, so it counts no token
  (2.1). The lines decide who may be liquidated: a side that stands on its tokens is not below its line, so the other
  side's withdrawal is right (it could not liquidate it either), and the side's own part, which takes nothing out, is
  not refused.
- **Why the answer does not rebuild the outputs.** The statement holds them exactly to what its end computes (as
  `KpfBiState` does since review T29-6), and it is the one source that writes kind 2, or a cut, on this form: `KpfBiStateToken`
  takes kinds 3 and 4 alone, and no built statement opens the marked fixed part. So the answer judges the rule, and its
  stack stays within the budget (179 of 244 at the engine, against 230 when it rebuilt them).
- **No ticket.** A withdrawal of a token position spends no exit note; the bond is `KpfBiStateToken`'s.

## A step (docs/DESIGN-H3-H4.md, 3)

`KpfBiStateTokenWithdraw` is compiled into two scripts: `KpfBiStateTokenTake`, a withdrawal that cuts nothing and the token
leg leaving; `KpfBiStateTokenCut`, a part and a step (kind 3 that names no leg and cuts one), stated by the other side's key.

- **Who pays what.** The side's coins pay its loss and the fee first. What they do not pay goes in its tokens: the least
  units that count it at the token row's price less the haircut. One unit stays at the least. The other side pays the fee's
  coins, its margin on the cut and the 0.2 KAS of the part's note out of what is then all its own.
- **The end** (`KpfBiAnswerWithdrawToken`) holds the cut to the least that leaves the side at its floor (the maintenance and
  the tolerance of what stays), by its standing before any unit is rounded; the fee to the futures' step's; the units to the
  least; and a unit to no more than the tolerance of the notional where any go. So the rounding of units puts nobody below
  its line but where a deep cut leaves less than half the notional, and at one price no second step pays tokens.
- **The whole's refusal** (`KpfBiAnswerCloseToken`): a whole liquidation is WRONG where the deepest cut of a leg (all but one
  unit) leaves the side at its floor and can be stated: the other side owes nothing beyond its coins, and where the side's
  coins may not pay, a unit is left, a unit is small enough, and the other side stands on its line after the note's 0.2 KAS.
  It is shown the futures legs (`lk`), folded to the chain before the token leg.
- **Each end answers its own.** `KpfBiAnswerCloseToken` takes no kind 3 with a cut; `KpfBiAnswerWithdrawToken` takes every
  one, and is WRONG of one that names a leg too; a close with a cut stays WRONG at the first.
- **The vault goes on** (`KpfBiPayVaultPart`): `docs/spec/forms.md`, "A step of a position of both margins with a token leg".

## A hand-over (step T3.3)

`KpfBiHandOver` hands the side in the position of a token position of 249 bytes, the token's, to a newcomer in the position,
and either side of one of 183 bytes: `docs/spec/scripts/KpfBiHandOver.md`, "Both forms". The side behind is not handed over
by it. The side goes with its tokens: the end's vault note pays the key at the side's place, so what the leaver is paid for
them is the price the newcomer pays it in the same transaction. `KpfOfferTakeBilateral` takes an offered one.
