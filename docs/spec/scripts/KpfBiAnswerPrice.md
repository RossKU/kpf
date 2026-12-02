# KpfBiAnswerPrice

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2.2 and 5; as built: its section 11. The family:
`docs/spec/scripts/KpfStmtDisputePoint.md`. Of the build with the feature `bilateral` alone.

The answer of a point 2i (the price of row i) of a statement on a bilateral position, by the committee's price for the
leg's market at the statement's time, read in a citation (`KpfPriceCite` at place 1 of `who`). `KpfStmtAnswerPrice`'s twin
for a moving part of 183 bytes, taken by its type: the reserve-backed branch is out (rows of 256 bytes, a reserve's
committee shown by a seed), and kinds 2 to 4 alone are taken.

**Right** when the chain before row i is the row before's, the price stated is above zero and within the tolerance
g of the committee's price (not below it less g, not above it plus g rounded up, at most the market's limit), the
citation being of the leg's committee and market and of the statement's time `t0`, its spread times 4 at most g.
Compiled with the address of the default library's `KpfPriceCite` (as `KpfStmtAnswerPrice`).

**The argument `seed`** of `KpfStmtAnswerPrice` is dropped with the branch that read it (2.2: "drops the branches of
kinds it does not take ... its reserve's seed"): 22 arguments where the paper's table said 23.

**Ends** as `KpfStmtAnswerPrice`. A point nobody answers lapses (`KpfStmtDisputePoint.lapse`): both bonds back and the position as
bound, its stater's side cooldown written (the committee's limit, section 8 and review U2).

**Sizes.** 1,599 bytes compiled (estimate 1,600). An answer with its citation is 7,989 bytes, of storage mass
27,795. The most a run asked of the stack was 111 of 244.
