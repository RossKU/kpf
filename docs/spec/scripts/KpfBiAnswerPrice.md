# KpfBiAnswerPrice

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2.2 and 5; as built: its section 11. The family:
`docs/spec/scripts/KpfStmtDisputePoint.md`. Of the build with the feature `bilateral` alone.

The answer of a point 2i (the price of row i) of a statement on a bilateral position, by the committee's price note
for the leg's market at the statement's time, its band read in a citation (`KpfPriceCite` at place 1 of `who`).
`KpfStmtAnswerPrice`'s twin for a moving part of 183 bytes, taken by its type: the reserve-backed branch is out (rows of
256 bytes, a reserve's committee shown by a seed), and kinds 2 to 4 alone are taken.

**Right** when the chain before row i is the row before's, the price stated is above zero and within the bounds below of
the committee's price `c`, at most the market's limit, the citation being of the leg's committee and market and of the
statement's time `t0`, its spread times 4 at most g. **One-sided** (rebuild B, E5 of `docs/DESIGN-IR-CORRECTIONS.md`;
review IR2-5): against the side the stater states for, the price may lie as far as the tolerance g from `c` (to `c` less
g, or to `c` plus g rounded up); in its favour no further than the citation's spread, rounded inward (rebuild C, review IR4-4: `c` plus
the spread rounded down, `c` less it rounded up, so no sompi passes). The stater states for the side said, or for the
other side where it liquidates (kind 3); a higher price favours a side long in the leg (side A where the leg's direction
is 1). Before, a price within g either way was right, so whoever closed first took up to g of the notional (0.5 KAS on
100 KAS at 50 bp); now the spread at most (0.1 KAS at the testnet's 10 bp). The tool states its own ends moved the most
spread a citation carries against its stater, and the loop judges one-sided. Compiled with the address of the
default library's `KpfPriceCite` (as `KpfStmtAnswerPrice`).

**The band** (build BAND, review IR13-11, `docs/DESIGN-PRICE-BAND.md` 2.3). The bounds above are built from the note's
band `[lo, hi]` (the least and the most price its attest includes, at 159 and 168 of the citation's head), not from
the price `p` the attest claims, which its writer chooses within the spread. Two ends: `x`, from which the upper bound
is built, and `c`, from which the lower one is.

- **RIGHT** (verdict 1) builds them from the narrow ends, the upper from `lo` and the lower from `hi`: the price is
  within the bounds of every included price.
- **WRONG** (verdict 0) builds them from the wide ends, the upper from `hi` and the lower from `lo`: the price is beyond
  the bounds of every included price (or the row's chain is not the row before's, or the price is not above zero).
- A price between the two is proved neither way by that note; its point lapses at `P_PRICE`, both bonds back, the
  stater's time written.

In the script it is one swap of the two ends where the verdict asked is WRONG; the rounding, the favour (`up`) and the
cap at the market's limit `pm` (both ends held to it before they are multiplied) are as before. The writer of a note
passes no more than the spread above the least price of the quorum it includes, and a griefer's note proves no honest
price within the spread wrong. Two notes of one time each include a quorum of one member table (above half its weight),
so they share a member and its price, `lo1 <= x_m <= hi2` and `lo2 <= x_m <= hi1`; every bound is monotone in its end,
so no price is RIGHT by one and WRONG by another. The same in the four twins (`KpfBiAnswerPriceHoldingFee`,
`KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceHoldingFeeBehind`, `KpfBiAnswerPriceLegsBehind`). The model is
`thin::price_verdict`; the builders take their verdict from it and build no answer by a note that proves neither.

**The argument `seed`** of `KpfStmtAnswerPrice` is dropped with the branch that read it (2.2: "drops the branches of
kinds it does not take ... its reserve's seed"): 22 arguments where the paper's table said 23.

**Ends** as `KpfStmtAnswerPrice`. A point nobody answers lapses (`KpfStmtDisputePoint.lapse`), a price point no sooner than
`P_PRICE` (1,800 DAA) after its dispute where that is longer than the period (`KpfStmtDisputePoint.md`, "The lapse of a
price point"): both bonds back and the position as bound, its stater's side cooldown written (the committee's limit,
section 8 and review U2).

**Sizes.** 1,764 bytes compiled with the band (1,703 before it; 1,686 before the exit's rebuild, 1,599 before E5);
its fee twin `KpfBiAnswerPriceHoldingFee` 1,765 (1,704); the 249 form's `KpfBiAnswerPriceBehind` 1,764,
`KpfBiAnswerPriceHoldingFeeBehind` 1,801, `KpfBiAnswerPriceLegsBehind` 1,777 (1,703, 1,740, 1,716). An answer with its
citation, the members' note of three: 8,204 bytes on the 183 form and 8,269 on the 249 form (`auditIR1311_price_band`,
8,093 and 8,159 before the band). The most a run asked of the stack was 114 of 244 (113 before the band).
