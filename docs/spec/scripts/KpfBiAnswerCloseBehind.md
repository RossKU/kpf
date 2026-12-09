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

**A step instead (one leg; docs/DESIGN-LAYOUT-W3.md, 2, "As built, build STEP").** A liquidation of the one leg is WRONG
where a step of it would bring the side to its floor: with `v` all the leg's units but one (`said`'s 108..116, B's,
below nothing where A is long) and `w1` their notional at the row's price by the scale at 91..99, where `mine` less the
liquidation rate of `w1` stands at or above `rate_up(w_s - w1, mmr + g) + e_s`. A scale of nothing or less is wrong. A
statement that names no leg and says units at 108..116 is a step, which `KpfBiAnswerWithdrawBehind` answers: it is not
answered here (`require`d).

**A step instead (several legs; "As built, build STEP-LEGS").** `KpfBiAnswerCloseLegsBehind` answers the same rule of
the leg a liquidation names: its largest, the first row whose leg added the most to either side's notional over the
trace (`kl`, as `KpfBiAnswerClose` finds it); a close names none. A liquidation naming another leg, or none, is WRONG.
The refusal is tested only where a step of that leg could be applied: four legs at the most, no two of one market
(`KpfBiApplyWithdrawLegsBehind` holds each leg in a row of its own of the reserve). For that the answer of a
liquidation of four legs at the most is shown the position's legs (`legs`, `mask`: leg i of 129 bytes where bit i is
set, else 111; two arguments after `ob`), which must fold to the root, and reads each leg's market (its first 33 bytes);
where two share one, or there are five or six legs, a whole that a step's arithmetic would refuse is RIGHT, since no
step of it could be applied. `w1` is read at row `kl`'s price. A statement that says a cut, a step, is not answered
here (`require`d).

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

**Sizes and stack.** `KpfBiAnswerCloseBehind` 3,789 bytes (3,438 before build STEP), 121 of 244 (as before);
`KpfBiAnswerCloseLegsBehind` 5,422 (3,539 before build STEP-LEGS), 129 (124);
`KpfBiAnswerPriceBehind` 1,703 (1,686 before rebuild C; 1,599 before E5), 113 (113; 111);
`KpfBiAnswerPriceLegsBehind` 1,716 (1,699; 1,612), 115 (115; 113); `KpfBiAnswerPriceHoldingFeeBehind` 1,740 (1,723;
1,636), 114 (114; 112).
