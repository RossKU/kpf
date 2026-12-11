# KpfResTakeLeg, KpfResTakeLegFee, KpfResTakeHandOver

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.4, 9.4 item 5, "The holding fee", "A hand-over and an offered side" and
its corrections (T40-1). Layouts: `docs/spec/forms.md` ("A reserve of a bilateral registry").

The one script that writes a leg into a reserve of this form: the reserve behind a side of a new position takes the
leg in the same transaction that writes the position. **A reserve is spent only with its owner's leave** (RE-1): by its
owner's order spent beside it (`KpfResTakeLeg`, `KpfResTakeLegFee`, at a match), or by its owner's signature of the
whole transaction (`KpfResTakeHandOver`, at a hand-over or a taking).

**What is held (the take of a match).** The reserve's state, no second key, a dispute period of nothing, **not
called**; the position's side `s` names this reserve and its key is the reserve's owner, its margin nothing; the
reserve's id rebuilt from its seed, the leg's committee, the terms and the position's max delay and bond rate; input
`jo` under the id holds the order of tag 32 of these terms, owner the reserve's owner, `sid` this reserve, of side
`s`'s way (the direction's last digit; with or without the mark; above 20 where the other side is behind), the units
within its units left and min fill and the price within its limit and the market's; the position's output is the object
of `moving` with that leg. Then the row of the leg's market (`r`, empty or of the same head) and **the gate over every
row** (rebuild C, E4 (4a) of `docs/DESIGN-IR-CORRECTIONS.md`): what the reserve holds less what it owes covers the leg's
row's upper requirement at the leg's entry (5.5 % of its net and 3.13 % of its gross, `KpfBackedOpenLeg`'s) and every
other row's at what its legs were entered at (its last number `E`: the net's part `|net| x E / gross`, rounded up, at
5.5 %, and `E` at 3.13 %, each sum over the rows rounded up once; above 3,000,000,000 units a row's net and gross are
counted in a larger unit, the gross rounded down and the net up), or the leg asks its row no more. Nobody signs.

**What is written.** The reserve again at the id's output 0 (or 1 where it backs B and A is behind too): the row with
the reserve's units `+n` behind A and `-n` behind B, the gross sum, and the basis (what its legs were entered at, a long
leg above nothing and a short below), and the row's last number, what its legs were entered at, the leg's `floor(n x /
scale)` more; its time as it was. The fee twin adds to the basis thirty days of the fee where
the side it backs pays it, and the gate asks it beside the requirement. The take of a hand-over is shown the position
before (one leg, its side not this reserve) and after (its side this reserve, the owner's key, no margin), gates at the
leg's entry, and writes the reserve as the id's last output; it counts no inputs exactly (the spender does).

**Unsafe, said.** The gate reads the other rows at what their legs were entered at, not at the market: a row whose
market has moved is answered by the call of a note's own move (`KpfResApplyLeftBilateral.md`), not by the gate. A newcomer behind at a hand-over is gated at the leg's entry, not at the market (the side that stays signs since T40-1).

**Sizes and stack.** `KpfResTakeLeg` 3,365 bytes (2,425 before the gate over every row), 157 of 244 with two rows
(147; the gate it copies held `KpfBackedOpenLeg` at 239); `KpfResTakeLegFee` 3,517 (2,573), 164 (154);
`KpfResTakeHandOver` 3,368 (2,465), 175 (165). The loop over the four rows, unrolled, is about 940 bytes of each. A library holds two copies of each take of a match (a
match of two sides behind runs both); one of the take of a hand-over.
