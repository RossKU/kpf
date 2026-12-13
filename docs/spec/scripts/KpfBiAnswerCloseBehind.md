# KpfBiAnswerCloseBehind, KpfBiAnswerCloseLegsBehind, KpfBiAnswerPriceBehind and its twins

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 9.4 items 7 and 8, 9.5, "Several legs", "The holding fee" and "Legs of
several markets (as built)". Layouts: `docs/spec/forms.md`.

The answers of a disputed statement on a position of 249 bytes. The rows (odd points) are the built `KpfStmtAnswerRow`'s
and its fee twin's (they take the position's hash); the dispute, the application, the lapse and the void are the built
ones.

**The end (point 0).** `KpfBiAnswerClose`'s arguments with the 249 bytes; the verdict is 1 where the end of 9.5 is the
stated one exactly (the outputs' hash). For a side `s` in the position: `mine = m_s + gain_s` (its **whole** gain,
RE-2), `lo = rate_up(w_s, mmr - g) + e_s`, `line = rate_up(w_s, mmr + g) + e_s`; a close by a side in the position
always stands, by its own key, with the liquidation fee into the other side's reserve where `mine < line`; a close of a
side behind always stands, for nothing, whoever states it (its statement lets a stranger state it only where that side's
reserve is called); a liquidation of a side in the position stands where `mine < lo`; a side behind is never
liquidated. One side behind: `asked = max(gain_p, 0)`, the note holds `L + c` (`c` what `p` pays, its loss and the fee,
as far as its margin goes), `p`'s due to its key from 0.1 KAS. Both behind: the loser's note asks the gain, payee the
winner's reserve, holding `2L` (side B's note where A's gain is nothing or more). The twin of several legs reads a trace
of n rows, its last row summing every leg; the liquidation fee is the rate of the greater notional of all of them.

**The prices (even points).** `KpfBiAnswerPrice` of a position of 249 bytes, typed 249 and read only to hash it, the
citation's address a constant (`CITE_SPK`). Row i's price is answered against leg i's committee and market: a position
of several markets is answered by one committee note a market at one grid time. Twins: of several legs (the mark 34 in
the fixed part) and of a leg with a holding fee (129 bytes; one leg or several, chosen by the count). **One-sided**
(rebuild B, E5 of `docs/DESIGN-IR-CORRECTIONS.md`), as `KpfBiAnswerPrice.md` says: a price is right within g of the
committee's against its stater, and within the citation's spread in its favour, rounded inward (rebuild C, IR4-4).
**Judged for whoever states it** (rebuild C, review IR4-2): a key of side A states for A and one of side B for B,
whatever side the statement names (so B's key stating anyone's close of A is held to the spread in B's favour); a
stater that is neither side's key is held to the citation's spread on both sides. Anyone's close is stated at the
committee's own price of that time.

**Sizes and stack.** `KpfBiAnswerCloseBehind` 2,871 bytes, 112 of 244; `KpfBiAnswerCloseLegsBehind` 2,961, 121;
`KpfBiAnswerPriceBehind` 1,703 (1,686 before rebuild C; 1,599 before E5), 113 (113; 111);
`KpfBiAnswerPriceLegsBehind` 1,716 (1,699; 1,612), 115 (115; 113); `KpfBiAnswerPriceHoldingFeeBehind` 1,740 (1,723;
1,636), 114 (114; 112).

**A step (docs/DESIGN-LAYOUT-W3.md, 2).** A liquidation that says a cut is `KpfBiAnswerWithdrawBehind`'s, and this
script answers it neither way; a close that says a cut is wrong. A whole liquidation is wrong where the whole's fee is
above FEE_MIN (0.0368 KAS) and a step of n - 1 of the leg's n units would restore the side: the leg's scale (91..99)
and B's units (108..116) are read in `said`, which the row's answer holds to the leg.

**Several legs (`KpfBiAnswerCloseLegsBehind`, build STEP-LEGS, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.2).** The same
guard: a liquidation that cuts is not answered, a close that cuts is wrong. A liquidation of two to four legs is shown
the legs (`lk` and `mk`, as `KpfBiAnswerClose`), folded to the root; the whole is wrong where the deepest step worth the
most (`wd`) restores, as there, and no two legs share a market (the markets' pushes compared, every pair, the last
three kept): `KpfBiApplyWithdrawLegsBehind` holds one leg a row, so a position whose legs share a market (two of
opposite directions waiting for their net) or of five or six legs is never stepped, and its whole stands.

**A trace not the position's** (reviews IR25-1 and IR25-3). Both scripts read the (last) row only where its chain is
the position's root, and zeros otherwise, so that no number of a trace whose last row carries another chain is read and
its end is answered WRONG whatever it says; `KpfBiAnswerCloseLegsBehind` checks the root before its legs and reads their
deepest step only of a trace found right so far (`kind * ok` is 3 only there). `KpfBiAnswerCloseBehind` reads the units
and the scale said only so too (`v` times `ok`): a liquidation naming leg 2 of one, 10^18 units at a scale of 1, is
taken by `KpfBiStateBehind` (which holds them only in a mark or a step) and no row holds them, so that its whole refusal
failed both verdicts before; it is WRONG at point 0 now. `KpfBiAnswerCloseBehind` 3,823 bytes (3,819 before),
`KpfBiAnswerCloseLegsBehind` 5,200 (5,204 before); the deepest stacks 122 and 129 as before.

**The count before the legs** (review IR26-4). `KpfBiAnswerCloseLegsBehind` holds the position's count, less its mark,
to the number of rows before it reads the legs' deepest step, as `KpfBiAnswerClose` does: `ok` holds the count there,
so that row i of a trace of more rows than legs (a row of the stater's own put first) is never read as leg i's, and
such a trace is WRONG at point 0, not answered by neither verdict. 5,200 to 5,193 bytes; the deepest stack unchanged.
