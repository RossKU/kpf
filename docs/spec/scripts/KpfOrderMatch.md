# KpfOrderMatch

Design: `docs/DESIGN-BILATERAL-STEP1.md`, 3, and its sections 10 to 12, which hold over the sections
above them. Layouts: `docs/spec/forms.md` (a bilateral order, a bilateral position). Of the build with
the feature `bilateral` alone: in no library of the default build.

Two crossing orders of one template, a long and a short of two keys, become a bilateral position of
one futures leg, A long `n` units at `x`. Nobody signs: whoever sends it pays the fee and has the
two tips' shares.

**What is held.** Both orders' states are of the template shown (201 bytes), the long of way 1 at
`who[0]` and the short of way 2 at `who[1]`, which `who[2]` names again. They are of two keys: a
position of one owner is no bilateral position (`KpfBidMatch` matches one key with itself instead). They are
under one id, which has these two inputs and no other. `n` is within what both have left and each
order's min fill, or all it has left. `x` is within both limits and the market's. The leg is
within its bound, so that its worth at any price of the market is computed without overflow. The
template's maintenance rate is above zero and at most 10,000; its max delay is the terms', the
dispute period 1 to 864,000 and the bond rate 1 to 10,000.

**Every range again** (review S2). A statement nobody disputed writes under an object's id any state
it says, so an order can stand under the registry with no `KpfOrderPlace` behind it. The match asks of
both orders every range a placement asks (but the way, which it reads from the state), and reads
what each holds from its input.

**The counter margins and keep.** Each order asks its ask of the worth of `n` at `x`, or the maintenance
rate where that is more, rounded up; each side's margin is at least what the other asked. No
tolerance: a position entered at the maintenance is not liquidated at its own entry's price. An order
says the most counter margin its owner is held to (`keep`, review S4): the other's ask, or the maintenance,
is at most its keep, or the maintenance where that is more.

**The prices promised.** `d = floor(c scale / n)` of a counter margin `c`: A's price is `x + d`, at most
the market's limit; B's is `x - d`, not below zero. Rounded toward the counter margin: the loss at the
price promised is at most the counter margin, and a price unit further it may be more. The paper's reviewer
kept this rounding (the paper's section 9, question 3).

**What rests.** An order with units left is written again with `left - n`, `margin - am`,
`tip - lf` and the rest as it was, holding what it held less its shares, a note's least or more. A
used-up order pays what it held beyond its shares to its owner at its own index from 0.1 KAS; below
that it is the sender's. The places are below the count of inputs: no script that pays at
`outputs.length - 1 - 4 * j` beside it asks the same output (question 6).

**The price is the sender's**, within both limits, as the frozen `KpfTMatch`'s (3.4; question 5: right
for step 1). A third party that sends can sell the band between two limits. The tool sends at the
limit of the order whose output landed first, and picks none where it does not know which.

**The stack.** The entry has 24 arguments. It first asked 245 of the 244 places of a script's stack,
and was written again (each block keeps what its helpers use to itself) with no check dropped. No
place is left for a check more.

**Sizes.** 2,996 bytes compiled; a match is 4,483 bytes with one order's rest written. At the
scripts' least (0.2 KAS) a match that writes a position and two rests is refused for storage mass:
a position needs 0.41 KAS at the least. The tool writes 5 KAS (docs 15.21).

**What review T28 found** (at the engine; nothing critical, high or medium in the five):

- T28-3: units above what an order has left were refused in the tests by another row (`sv >= 0`);
  the row `n <= sl` works, and the test now gives the order a surplus.
- T28-4: only the long's keep was varied; the short's is tested too.
- T28-5: the match reads the template's numbers at their places and never its push bytes. A
  template with a wrong push is matched where the tool refuses it (`BilateralTerms::from_bytes`). Only
  owners that hashed such bytes meet so. A template's form is the tool's; a script of step 2 does
  not trust a fixed part's push bytes.
- T28-7: this page, and the two forms in `forms.md`.

## Several legs (docs/DESIGN-STEP2-LEGS.md 3.1 and its last section)

**The mark.** An order's way is 1 or 2, or 11 or 12 with the mark (the review's L8: 3 and 4 are a leg's option codes).
A 25th argument `g` (0 to 3: 1 the long's mark, 2 the short's) says which: the long's state is hashed at way `1 + 10
(g % 2)`, the short's at `2 + 10 (g / 2)`, so a `g` that is not the orders' opens neither state. Each rest is
written with its own way. The position's count is `1 + 1000 (g / 3)`: marked only where both orders are. The leg's
own way stays 1 (A long).

**The least dispute period.** A template's dispute period is 600 DAA at the least (the design's decision 3), 864,000
at the most.

**The stack.** With 25 arguments it compiled at its first writing (the compiler refuses past 244); a run asked 119
places at the most. 3,061 bytes compiled (2,996 before); a match of two marked orders with one rest is 4,636 bytes.
