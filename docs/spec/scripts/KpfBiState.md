# KpfBiState

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2 and 5, and its section 10 (U1 to U6), which holds over the sections
above it; as built: its section 11; read at the engine: its section 12 (review T29), corrected: its section 13.
Layouts: `docs/spec/forms.md` (a bilateral position, a statement on a bilateral position). Of the build with the feature
`bilateral` alone: in no library of the default build.

A statement on a bilateral position, with a bond: a withdrawal (kind 2), a liquidation that ends the line (kind 3) or a
close (kind 4). It is `KpfStmtState`'s twin for a moving part of 183 bytes, taken by its type; the withdrawals, the calls
and the kinds of a reserve-backed position are not in it. Nothing is computed of what is stated but a withdrawal's outputs
(below): it is disputed a point at a time (`KpfStmtDisputePoint`), answered (`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfStmtAnswerRow`,
`KpfBiAnswerPrice`), applied (`KpfStmtApply`) or ended as void (`KpfStmtVoid`), all of which serve it as they
serve a statement on 138 bytes.

**Who states, and when** (review U2). A withdrawal and a close are stated by the key of the side said (`said`
0..8); a liquidation of a side by the OTHER side's key, and by no third key. The stater's side cooldown (at 166 for A,
at 175 for B) has come: `t0` is at it or after. The statement binds the position with the stater's side cooldown already written,
`t0 + 2 (max delay + 2 dispute periods)` (`KpfBackedAnswerWithdrawClose`'s rule), and the other side's as it was; so whatever becomes of
the statement (applied, answered wrong, lapsed, void), the position that comes back carries it. Each side states at
the most once in two lives of a statement.

**What is held.** The position's state is the slot's; the kind is 2, 3 or 4; the form (the terms and the root of the
legs, 122 bytes) closes its fixed part; `t0` is below the lock-time threshold and a multiple of 100 DAA, the
price grid (`GRID`, as `KpfStmtState`'s: review T31; 1,952 to 1,960 bytes), and not ahead of the present: the
transaction's lock time is `t0` or later (`require(tx.daa >= t0)`, review IR12-1; 1,919 to 1,932 bytes); the stater signs the whole
transaction (65 bytes, `SIGHASH_ALL`); the max delay is below the mark of a statement that stands again; `said` is
of the length and form of kinds 2 to 4 (116 bytes and rows of 112, its four push bytes where a leg has them) and
its side is 1 or 2.

**Small payments** (2.7, U1, U3, U4). A withdrawal says an amount of 0.1 KAS at the least (a withdrawal of nothing is no
statement: it was 2.4's one reason for a liquidation over a statement, which review U1 struck). `outs` is one to four
entries; every entry pays 0.1 KAS at the least, and the position as it goes on holds a note's least; a liquidation's and a
close's first entry is a payment (1): no end writes a state under the registry; the entries after the first are
payments, never ledger notes; and they sum to no more than the position holds, so that the statement can be applied.

**A withdrawal's outputs** (review T29-6) are held when stated to those its end holds it to (`KpfBiAnswerWithdraw`): exactly two
entries, the first the position as the statement binds it (the stater's side cooldown written) with its leg at the price of
`said`'s last row, A's gain there moved to A's margin, the amount out of the side's margin, no margin below zero,
holding what the position held less the amount (flag 0); the second the amount to the stater. A withdrawal has a row at
the least. So a withdrawal of flag 1, or one that writes in the position's place an anchor, an order, another key, another
counter margin or another time, is refused when stated; a false withdrawal nobody disputes lies of its amount and its last row
(the price, the gain, the legs re-struck) alone, and writes no state under the registry but this position's.

**The bond** (reviews T29-1 and T29-7) is twice the lesser of the two margins, and no less than twice the lesser of
the two counter margins, at the position's bond rate, rounded down, and a note's least (0.2 KAS) at the least, so that half
of it is a payment. The counter margins are written at the match and nothing moves them: a side whose margin a winner's
withdrawal wrote down to nearly nothing states a false close for no less than they give. A dispute posts the same (`KpfStmtDisputePoint`). On a
balanced position it is the pot's at the rate, as before; what a side adds to its own margin moves no bond, so that
neither side is asked more than twice the rate of its own margin to state or to dispute. The object goes on under
the statement's hash holding the bond more; the copy goes on.

**What it does not hold.** That a withdrawal's prices are right, or that an end pays the oracle fees: those are its points'
(`KpfStmtAnswerRow`, `KpfBiAnswerPrice`) and its end's (`KpfBiAnswerClose`). A false statement nobody disputes within its
period is applied; it holds that position's coins and no other's (2's section 1.3). The checks of the 138 form's
statement of the past are `KpfStmtState`'s, untouched.

**Sizes.** 1,952 bytes compiled (1,568 before review T29, 1,842 before its second round; the paper's estimate:
1,450). A statement is about 3,517 bytes (a withdrawal, a close) or 3,558 (a liquidation): 110 more than measured before
the second round, by the script's size; of storage mass 4,683. Its entry has 12 arguments; the most a run asked of
the stack was 106 of 244.

## Several legs (docs/DESIGN-STEP2-LEGS.md 2.2, 3.4 and its last section)

**The bond's floor is the counter margin asked of the stater** (review T29-12): B's ask (130) where A states, A's (121)
where B does; twice the greater of it and the lesser margin, at the rate, 0.2 KAS at the least. One read where there
were two: 1,919 bytes compiled (1,960 before).

**A withdrawal names no leg**: `said` 16..24 is 0 for a withdrawal, refused otherwise when stated (its end answers it wrong).

**The stater's side cooldown is odd** (the review's L1): `t0 + 2 (max delay + 2 dispute periods) + 1`. `t0` is of the grid
of 100, so the cooldown is odd, and a hand-over keeps the parity it finds: an odd cooldown tells a stater's from a
hand-over's, which `KpfBiMerge` and `KpfBiNet` read. The readers of a side cooldown: this script (`t0` no earlier than
the stater's cooldown: the next statement is the first grid time at or after the odd cooldown, the same as the rule's
where the rule's time is off the grid and 100 DAA later where it is on it, as at the testnet's max delay of 100 and
period of 600), `KpfBiHandOver` (a hand-over from the side cooldown, one DAA later), the merge and the net. The bound is
one DAA later than the rule's, never earlier: no statement is earlier than before.

**n legs.** A withdrawal's first entry is built from the last row and carries 84..183 (the count and the mark among
them); kinds 3 and 4 are of the whole as built (a first flag of 1). The most stack a run asked: 110 of 244.

## A part (docs/DESIGN-PORTS-LIVE.md, 3.3 and "As built, parts on the 183 form (P1)")

**No cut in a close** (review A24A-3). A close, or a liquidation of the whole, that names no leg says nothing at 108..116.

**The cut in `said`.** A withdrawal's units at 108..116 (side B's units of a leg that leaves, which a withdrawal leaves
nothing) are the cut u; the leg's place at 16..24 stays nothing, so no row answer takes the leg as one that leaves.

**The leg shown in the form.** `form` is the terms and the root (122 bytes) or the terms and the one leg (201 bytes),
whose chain from 32 zero bytes is the root: a part asks the second, which proves the position has that one leg of 111
bytes (no holding fee). 0 < u < n.

**The position after**, held as a withdrawal's (review T29-6): its second chain the cut leg at the last row's price
(`blake2b(32 zero bytes + leg[0..85] + (n - u) + leg[93..103] + price)`), both counter margins scaled to `(n - u) / n`
rounded up (n and n - u divided by `k = n / 2^31 + 1` first above 2^31 units, so that no product passes 64 bits), the
rest as a withdrawal writes it. The amount is nothing, the position then the one entry, or a payment (each entry's
least, 0.1 KAS); a withdrawal with no cut still takes out a payment.

**Sizes.** 3,147 bytes compiled (2,804 before). The most stack a run asked: 122 of 244 (`auditP1_part.rs`).

## The corrections of review IR19 (docs/DESIGN-PORTS-LIVE.md, "As built, the corrections of review IR19")

**The other side's margin on the cut units is paid to it** (review IR19-2). A part scales the other side's margin as it
scales the counter margins: of its margin after the row's gain, `m`, it keeps `ceil(m (n - u) / n)` (the same split
above 2^31 units) and the rest, `f`, is the last entry, a payment to its key, where it is 0.1 KAS or more and the position
as it goes on keeps a note's least (0.2 KAS); else `f` is nothing and stays in its margin. The position holds the amount
and `f` less. So the stater's next false close stakes against the other side's margin as it did before the part (review
IR16-2's protection) and that side states nothing for it: its own time is only raised.

**A part's least** (review IR19-3): `u` at least `n g / 10,000` (`g` the terms' tolerance) and `u`'s worth at the last
row's price, rounded down, 0.2 KAS or more.

**Sizes.** 3,418 bytes compiled (3,147 before). The most stack a run asked: 134 (122 before) of 244 (`auditP1_part.rs`,
`auditIR16_part.rs`).

**A step (docs/DESIGN-LAYOUT-W3.md, 2).** A liquidation that names no leg (16..24 nothing) and says a cut (108..116) is
held to a part's outputs, the amount (the fee) out of the side's margin, with three differences: no piece least; the
fee and the stater's margin on the cut `f` one entry to the stater, or none where together below 0.1 KAS (`f` is then
the fee's negative: the fee goes into the stater's margin); and the stater's time in the position after t0, the max
delay, a dispute period and one, made odd.

## A leg out (docs/DESIGN-LEG-OUT.md)

A withdrawal whose `said` names leg k at 16..24 (`lo`, read as nothing of another kind, and not below nothing) takes it
out whole: one check, `require(count % 1000 >= lo + 3 / (lo + 2))`, holds the count's legs to `lo` at the least, and to
two at the least where `lo` is 1 (`3 / (lo + 2)` is 1 where `lo` is 0 or 1 and nothing above), so that `lo` is one of
the count's legs (review IR23-1: a leg beyond them named no row, and `k` and the drop of the count were the stater's to
pick) of a position of two legs or more (review IR24-3: this page named two checks, which the script never had; the two
measured 4,073 bytes and 141 deep, and say the same of every count a position holds, six legs at the most, where
`(lo + 5) / 6` is 0 or 1); the units at 108..116 are B's in the leg (below nothing
where A is long) and `u` their size, not nothing; `k` is `100..108 x (1 - o) + lo`, `o` 1 where `lo` names a leg. Its
outputs are a part's of the whole leg (the piece w its notional at row k's price, both asks and the other side's margin
scaled to `(N - w) / N` rounded up, `f` to the other side), with no piece least, and the count of the position after one
less: `aft[138..157] + (count - o) + aft[165..183]`. Through the side's ticket: a kind 2 that names a leg is the
ticket's k, its amount the fee, and fires where a level keeps nothing (`kp` nothing) or the note's time has come; a part
keeps `kp` above nothing; a close (kind 4) through a ticket is taken only where the count's legs are 1. The time fires
where `kp` is nothing, of a close of one leg or of a leg out.

**Sizes.** 4,052 bytes compiled (3,858 before the leg out; 4,049 before review IR23-1's bound). The deepest stack by
the compiler's count: 138 (131 before the leg out) of 244.

## The scale said and the cut (review IR24-1)

Where a piece is read (a part, a leg out or a step), the scale said at 91..99 is held to 1 to `SCALE_MAX`, 10^9, the
most a leg's scale is (`KpfOrderMatch`): `require(SCALE_MAX / sc > 0)`, the least exact check (nothing at a scale
of nothing or below, or above the most); and the cut `u` to above nothing, `require(u > 0)` (a leg out's units are
their size already). So the piece at `u - 1` that the end computes beside the one at `u` stays within 64 bits:
each of its products is no larger than the same product at `u`, than `x`, or than 10^18 (`(u - 1) % sc` times
`x % sc`), and each of its sums no larger than the piece at `u`, which this script computes; and row k's `size - u`
is within 64 bits too. Before, a scale of 10^18 and a cut of 10^18 were taken: the end then failed
for both verdicts (`KpfBiAnswerWithdraw`'s piece at `u - 1`), and the counterparty's loop panicked judging it. A scale
said that is not the leg's, or a cut past its size, stays row k's to answer WRONG. 16 bytes; the deepest stack is
unchanged: **4,068 bytes**, 138 deep.

## What is said, six rows at the most (review IR26-5)

`said` is held to `SAID_MAX`, 788 bytes: its 116 and a row of 112 for each of six legs, the most a position holds
(`require(said.length <= SAID_MAX)`). An end's answer carries what was said and the end's script with its arguments,
about 100 bytes more than the statement: a trace padded near the standard masses (each of compute, transient and
storage at most 100,000 grams, the transient four a byte) left an end whose answer no node relays, so that its dispute
lapsed and the position was held at no cost. At the cap every end's answer of every form stays under each mass, the
largest measured 8,175 bytes (`KpfBiAnswerCloseToken`, transient 32,700): the arithmetic is in
`docs/audit/REVIEW-IR26-dead-ends.md`, IR26-5's "Fixed". A fixed cap, not a row a leg of the count: a trace of another
count stays WRONG at point 0, and no honest statement is refused. 13 bytes; the deepest stack is unchanged: **4,081
bytes**, 138 deep. `KpfBiStateBehind`, `KpfBiStateLegsBehind` and `KpfBiStateToken` hold the same.

## What the script is, and its entries

The script's header says this in short and points here.

`KpfBiState` states a change of a bilateral position, with a bond: a withdrawal (kind 2), a liquidation (kind 3) or a
close (kind 4). The stater says what the position becomes and why. Of a withdrawal, the outputs are held to what its end
computes from its last row, so that a withdrawal nobody disputes writes no other state. A withdrawal may cut one leg k by
u of its units: a part (`docs/DESIGN-LAYOUT-W3.md`, 3.1), the cut written in row k's second chain, the counter margins
scaled by the notional that stays. A liquidation that names no leg and cuts one is a step (`docs/DESIGN-LAYOUT-W3.md`,
2): its outputs are held as a part's, the fee its amount. A withdrawal that names leg k of a position of two legs or more
is a leg out (`docs/DESIGN-LEG-OUT.md`): a part whose piece is the whole leg, the count one less. Nothing else stated is computed here. A key's own time is
written into the position the statement binds, so it stays whatever becomes of the statement. A point of it is disputed
(`KpfStmtDisputePoint`) and answered, it is applied (`KpfStmtApply`), or it is voided as late (`KpfStmtVoid`). A close or
a part of a side may be stated by anyone who spends that side's exit note, where its trigger holds
(`docs/DESIGN-LAYOUT-W3.md`, 4). The note is written again as it was: an execution takes nothing of its coins, and what
becomes of the statement moves none of them.

**Entry `state(who, ageb, slotLen, fixed, moving, kind, t0, said, outs, stater, form, xn, s)`.** The stater signs (`s`).
For kinds 2 and 4 it is the key of the side said, and for kind 3 the other side's key. `t0` is a multiple of 100 DAA.
`said` and `outs` are shown, and the statement keeps their hashes. Where the second and third places of `who` name an
input that is not the position, it is the side's exit note (an offer note of tag 31 to `EXIT_MARK` and a time), shown by
`xn`: its low and high levels, its time, its expiry, its gift (the fee), its leg k and the units each level keeps of leg
k (8 bytes each), then the chain before leg k and leg k. With it the statement is a part (kind 2) of leg k where the
fired level keeps units, or, where it keeps nothing or at or after the time, leg k's leg out (kind 2 naming it) of a
position of several legs and the close (kind 4) of a position of one, stated by any key at row k's price past a level by
half the tolerance. A close's fee is the last entry of `outs`,
to the stater, paid out of the side's own due when the close is applied (`KpfBiAnswerClose`). A part's fee is its
amount. The note is written again under the id, as it was. The side's own key writes the side's time, the other side's
key its own, and a stranger none.

**Entry `release(l, k)`.** The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**Reads and writes.** It reads a bilateral position, its moving part of 183 bytes; `form` is its terms and the root of
its legs, 122 bytes (layouts: `docs/spec/forms.md`). It writes the hash of the change, as `changeHash` builds it.
Design: `docs/DESIGN-BILATERAL-STEP2.md`, 2 and 10; `docs/DESIGN-LAYOUT-W3.md`, 2, 3.1 and 4; `docs/DESIGN-LEG-OUT.md`,
2 to 4.
