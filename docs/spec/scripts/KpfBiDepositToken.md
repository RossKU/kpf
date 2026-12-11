# Token collateral on the form of both margins in the position (step T1)

The five scripts of `docs/DESIGN-TOKEN-LIVE.md`, step T1, as built (its section "As built, T1"): `KpfBiDepositToken`,
`KpfBiStateToken`, `KpfBiAnswerCloseToken`, `KpfBiAnswerPriceToken` and `KpfBiPayVaultNote`. Their layouts are in
`docs/spec/forms.md`, "A position of both margins with a token leg".

## The rule

A token leg is margin of one side. It counts as coins worth TK, its worth at `p* = min(the stated price, the cap)`
less the haircut h, each step rounded down as the scripts round (`worth(x, p*, scale)`, then `w (10,000 - h) / 10,000`
split at 10,000), in that side's standing alone: whether it is liquidated, whether it stands at its maintenance to
close, what it has for its fee. No coin leaves against it: T1 takes no withdrawal, mark or part of a token position.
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
  coins pay `fc = min(fee, coins)`, the rest is in R. There is no whole's refusal: a token position is liquidated
  whole, since no step of it is built.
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
rest to `owner`, one output where either is nothing; the vault and the note end.

## What else takes a token position

`KpfBiDeposit` (coins added), `KpfBiHandOver`, `KpfOfferTakeBilateral` and `KpfBiCloseBoth` take it, its fixed part
unopened; the shared `KpfStmtDisputePoint`, `KpfStmtApply` and `KpfStmtVoid` take its statements by their hash. A close
by both would end it with its vault unpaid for good: the tool refuses it, and it refuses the hand-over and the taking
of an offered side of a token position in T1.
