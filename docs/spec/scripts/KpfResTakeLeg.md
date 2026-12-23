# KpfResTakeLeg

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 3.4, 9.4 item 5, "The holding fee", "A hand-over and an offered side" and
its corrections (T40-1); `docs/DESIGN-RESERVE-SOUND.md`, 4.1 (rebuild D); `docs/RESEARCH-RESERVE-EXPOSURE.md` and its
"As built, the exposure rule" and "As built, the corrections of review IR9" (the exposure rule). Layouts:
`docs/spec/forms.md` ("A reserve of a bilateral registry").

The one script that writes a leg into a reserve of this form: the reserve behind a side of a new position takes the leg
in the same transaction that writes the position. **A reserve is spent only with its owner's leave** (RE-1): by its
owner's order spent beside it (`KpfResTakeLeg`, at a match; one book a market, `docs/DESIGN-ONE-BOOK.md`, merged its fee
twin in: `take` is shown the leg's fee a unit and its clock, both nothing for a leg of no fee, whose leg it writes with
no fee bytes; the order by its ten numbers, 90 bytes). (`KpfResTakeHandOver`, which took a
side into a newcomer's reserve at a hand-over or a taking, is retired by rebuild D: a newcomer behind a reserve enters
by a match.)

**What is held (the take of a match).** The reserve's state, no second key, a dispute period of nothing, **not
called**; the position's side `s` names this reserve and its key is the reserve's owner, its margin nothing; the
reserve's id rebuilt from its seed, the leg's committee, the terms and the position's max delay and bond rate; the input
`jo` of the id (`OpCovInputIdx`: an input of that id by the engine's own reading, not the reserve; docs/SIZE-V23.md,
decision 142) holds the order of tag 32 of these terms, owner the reserve's owner, `sid` this reserve, of side
`s`'s way (the direction's last digit; with or without the mark; above 20 where the other side is behind), the units
within its units left and min fill and the price within its limit and the market's; the position's output is the object
of `moving` with that leg. Then the row of the leg's market (`r`, empty or of the same head) and **the gate over every
row** (rebuild C, E4 (4a) of `docs/DESIGN-IR-CORRECTIONS.md`): what the reserve holds less what it owes covers the leg's
row's upper requirement at the leg's entry (5.5 % of its net and 3.13 % of its gross, `KpfBackedOpenLeg`'s) and every
other row's at what its legs were entered at (its last number `E`: the net's part `|net| x E / gross`, rounded up, at
5.5 %, and `E` at 3.13 %, each sum over the rows rounded up once; above 3,000,000,000 units a row's net and gross are
counted in a larger unit, the gross rounded down and the net up), or the leg asks its row no more. **The floors**
(rebuild D): the leg's floor is what it was entered at at the terms' maintenance, 5 % at the least, rounded up (and
thirty days of the fee where the leg has one and the side it backs pays it); what the reserve holds less what it owes
covers its floors with this one (`F`, the ledger's 19..27), whatever the rows' gate says: a hedge too. What the
reserve's output holds beyond its input is counted in what it holds, whoever brings it: coins its owner brings for a
hedge's floor, or a taker for a take its reserve holds too little free for (review IR9-3: `either::take_shortfall` is the
least, which `order match --add-max` and the loop bring). Nobody
signs.

**The exposure rule** (built after rebuild D, in place of the entry dispute). The side's order stood `REST` (600 DAA)
unspent since it landed: the transaction's lock time is at least `OpTxInputDaaScore(jo) + 600` (`tx.daa`, a check of the
lock time; an order spent and written again, a part filled or a new price, is a new output and waits again). Its expiry,
where it has one, is at least its landing and `REST + OPEN` (1,200 DAA): it stays takeable 600 DAA after its rest. The
counter margin it asks of the other side is at most the terms' maintenance (500 basis points at the reference terms),
which every order accepts unless it says otherwise, so that the orders standing on the book may take it (review IR9-1:
twice the floor's rate, as first built, let an owner shut every standing order out by one basis point). The reserve's
own output stood `QUIET` (20 DAA) unspent: the lock time is at least `OpTxInputDaaScore(k) + 20` (the jam). The three
numbers are the library's, the same for every market. The order's terms are shown whole at its placement
(`KpfOrderPlaceBehind`), and its owner cancels it no sooner than 1,200 DAA after it landed (the firm order:
`KpfOrderEndBehind`, beside a copy of this script and one of the match, each copy 40 DAA unspent; review IR10-1). The match holds
this script's copy, as its own, to the reserve's quiet (review IR10-1). So a reserve pays only at its own limit, after that limit stood a minute where anyone could take it first
and could not be taken off for a minute more (the reverse hole closes with the same check).

**What is written.** The reserve again at the id's output 0 (or 1 where it backs B and A is behind too): the row with
the reserve's units `+n` behind A and `-n` behind B, the gross sum, and the basis (what its legs were entered at, a long
leg above nothing and a short below), and the row's last number, what its legs were entered at, the leg's `floor(n x /
scale)` more; `F` the leg's floor more; what it holds, its input's and the coins added; its time as it was. The fee
twin adds to the basis thirty days of the fee where the side it backs pays it, and the gate asks it beside the
requirement.

**Unsafe, said.** The gate reads the other rows at what their legs were entered at, not at the market: a row whose
market has moved is answered by the call of a note's own move (`KpfResApplyLeftBilateral.md`), not by the gate. The
floor is sized at the leg's own entry: nothing judges that price. Under the exposure rule a price far from the market
goes to whoever takes it first, not to the owner's friend; but the coins still leave the reserve, and an owner moved by
spite, or with no other taker watching, still gives its free coins away through such a leg
(`docs/DESIGN-RESERVE-SOUND.md`, 7.1, P4; `docs/RESEARCH-RESERVE-EXPOSURE.md`, 11).

**Sizes and stack.** `KpfResTakeLeg` 2,780 bytes since the library compiled for size and the order found by
`OpCovInputIdx` (docs/SIZE-V23.md); 3,771 bytes since one book a market (the fee twin merged in), 166 of 244 at its
deepest in `auditOB_one_book.rs`; before it 3,612 bytes (3,603 before the corrections of review IR9, 3,499 before the
exposure rule, 3,365 before rebuild D, 2,425 before the gate over every row), 167 of 244 at its deepest in `exposure.rs`
(166 before); `KpfResTakeLegFee` 3,765 (3,756, 3,656, 3,517, 2,573), 174 (170). The
loop over the four rows, unrolled, is about 940 bytes of each. A library holds two copies of each take of a match (a
match of two sides behind runs both).

## What the script is, and its entries

`KpfResTakeLeg` puts the leg of a new position, with a holding fee or without, into the ledger of the reserve behind one
of its sides. It runs beside `KpfOrderMatchBehind`, a copy a side behind. It spends the reserve only with its owner's
leave: the side's own order is spent in the same transaction, placed by the reserve's owner, and naming this reserve.
The leg is within that order's units and limit. An order of tag 32 that names a reserve is spent by
`KpfOrderMatchBehind` alone, its match or its firm end: `KpfOrderMatch` opens no order that names a reserve,
`KpfOrderCancel` cancels none, and the firm end spends no other object of the id but the reserve the order names,
written again as it was. So the match spends it here, and the match holds this script's address.

The gate is that of an entry into a reserve, over every row: what the reserve holds covers the leg's row with the leg
and each other row at what its legs were entered at, or the leg asks no more of its row. Beside it the reserve holds the
floors of its legs with this one: what each was entered at, at the maintenance and 5 % at the least. Coins the
transaction brings into it, from anyone, are counted (`docs/DESIGN-RESERVE-SOUND.md`, 4.1). The side enters only through
its own order that stood 600 DAA unspent since it landed, open to anyone to take first, asking the other side the
maintenance and no more, and the reserve's output stood 20 DAA unspent (`docs/RESEARCH-RESERVE-EXPOSURE.md`). Where the
leg has a fee and the side this reserve backs pays it, thirty days of it from the leg's clock are held in the reserve's
basis with what the leg was entered at, and the gate asks them beside the rows' requirement. The leg's floor holds them
too. A fee the reserve is paid is not counted.

**The entry `take(who, ageb, slotLen, tpl, rows, gbook, smoving, seed, moving, s, r, jo, of, n, x, fee, from)`.**
Anyone, and nobody signs. `who` names the reserve. `s` is the side it backs and `r` its row. `moving` is the position
written. `jo` places the side's order among the inputs of the reserve's id and `of` is its twelve numbers after its
reserve. Units n are taken at the
price x, with the fee a unit a day and its clock the match writes: a fee of nothing writes a leg of no fee, and its clock
is not read.

**The entry `release(l, k)`.** The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**What it reads and writes.** It reads a reserve, an order of tag 32, and the position the match writes. It writes the
reserve with the leg.
