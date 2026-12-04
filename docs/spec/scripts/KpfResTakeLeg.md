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
of `moving` with that leg. Then the row of the leg's market (`r`, empty or of the same head) and the gate of
`KpfBackedOpenLeg`: what the reserve holds less what it owes covers the row's upper requirement at the leg's entry (5.5 %
of its net and 3.13 % of its gross), or the leg asks the row no more. Nobody signs.

**What is written.** The reserve again at the id's output 0 (or 1 where it backs B and A is behind too): the row with
the reserve's units `+n` behind A and `-n` behind B, the gross sum, and the basis (what its legs were entered at, a long
leg above nothing and a short below); its time as it was. The fee twin adds to the basis thirty days of the fee where
the side it backs pays it, and the gate asks it beside the requirement. The take of a hand-over is shown the position
before (one leg, its side not this reserve) and after (its side this reserve, the owner's key, no margin), gates at the
leg's entry, and writes the reserve as the id's last output; it counts no inputs exactly (the spender does).

**Unsafe, said.** The gate reads one row at the entry's price (SC-2): a reserve short in another row takes entries.
A newcomer behind at a hand-over is gated at the leg's entry, not at the market (the side that stays signs since T40-1).

**Sizes and stack.** `KpfResTakeLeg` 2,425 bytes, 147 of 244 (the gate it copies held `KpfBackedOpenLeg` at 239);
`KpfResTakeLegFee` 2,573, 154; `KpfResTakeHandOver` 2,465, 165. A library holds two copies of each take of a match (a
match of two sides behind runs both); one of the take of a hand-over.
