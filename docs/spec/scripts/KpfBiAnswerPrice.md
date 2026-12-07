# KpfBiAnswerPrice

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2.2 and 5; as built: its section 11. The family:
`docs/spec/scripts/KpfStmtDisputePoint.md`. Of the build with the feature `bilateral` alone.

The answer of a point 2i (the price of row i) of a statement on a bilateral position, by the committee's price for the
leg's market at the statement's time, read in a citation (`KpfPriceCite` at place 1 of `who`). `KpfStmtAnswerPrice`'s twin
for a moving part of 183 bytes, taken by its type: the reserve-backed branch is out (rows of 256 bytes, a reserve's
committee shown by a seed), and kinds 2 to 4 alone are taken.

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

**The argument `seed`** of `KpfStmtAnswerPrice` is dropped with the branch that read it (2.2: "drops the branches of
kinds it does not take ... its reserve's seed"): 22 arguments where the paper's table said 23.

**Ends** as `KpfStmtAnswerPrice`. A point nobody answers lapses (`KpfStmtDisputePoint.lapse`), a price point no sooner than
`P_PRICE` (1,800 DAA) after its dispute where that is longer than the period (`KpfStmtDisputePoint.md`, "The lapse of a
price point"): both bonds back and the position as bound, its stater's side cooldown written (the committee's limit,
section 8 and review U2).

**Sizes.** 1,686 bytes compiled (1,599 before E5; estimate 1,600; the same after IR4-4, its bytes new); its fee twin
`KpfBiAnswerPriceHoldingFee` 1,687 (1,600; the same after IR4-4). An answer with its citation is 8,076 bytes (`bilateral_step2`; 7,989 when the form was built, the script 87
bytes shorter). The most a run asked of the stack was 113 of 244 (111 before E5), of the fee twin 113.
