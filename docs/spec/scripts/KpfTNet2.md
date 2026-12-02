# KpfTNet2

Design: `docs/DESIGN-STEP2-LEGS.md`, 3.3, and its last section (the review, L1 to L10), which holds over the
sections above it. Layouts: `docs/spec/forms.md` (a bilateral position). Of the build with the feature `bilateral` alone.

Two legs of one market in one bilateral position are offset or combined. No price is read. Who signs is read as
`KpfTGather2` reads it: nobody where both sides' cooldowns are nothing or even; one side's key alone (`sa` A's, `sb` B's)
where its own cooldown is nothing or even, the other's any (review T32-2); A and B both for any cooldowns (L1). The sender
pays the fees and the copy's 0.002 KAS.

**What is held.** One object at `who[0]` (the three places name it), its state the slot's with every leg shown (2
to 6, `count % 1000`), `ia < ib < n`, the two legs of one head (bytes 0..84: market, committee, scale, limit) and
each of way 1 or 2. The position holds its two margins. An input `f` landed at or after the position cooldown, and
unless both sign two max delays after a position that carries a position cooldown landed (reviews T32-3, T32-9).

| The two legs | Become | What moves |
|---|---|---|
| one way | one leg at `ia`'s place of the summed size (within the bound a leg is held to) at `ep`, the greatest price at which the sum is worth no more than the two at their entries (`worth(S, ep) <= w < worth(S, ep + 1)`); `ib`'s left out | `r = w - worth(S, ep)` from A's margin to B's where A holds the leg long, from B's to A's where A is short: to whom the rounding disfavours |
| opposite, sizes that differ | the larger less the smaller's size `u`, at its own entry and place; the other left out | `m = worth(u, es) - worth(u, el)` from B's margin to A's (a loss the other way) |
| opposite, the same size, other legs stay | both left out | `m` |
| opposite, the same size, the only two | the position ends: nothing under the id; A paid its margin after `m` at the last output, B at the one before, each from 0.1 KAS and after every input's index, a due below it added to the other's | `m` |

`ep` is 0 for an offset. **No margin falls below zero**: a debt the other legs' gains might pay is not forgiven.

**The counter margins (R7)** of an offset: `W` the worth of every leg at its entry, `cancel = worth(u, el) + worth(u, es)`,
`s = (cancel / k) BPS / (W / k)` with `k = W / 2^49 + 1` (no product past 64 bits), each counter margin `c - floor(c s /
BPS)`, rounded toward the side that asked it. A merge moves none. The price of this (the review's L2): a false
close then stakes less; the tool offers each side its surplus after an offset, and with `--withdraw-surplus` withdraws the
funder's side's in the same pass (review T32-5).

**The prices promised (L5).** Where one leg is left they are written again from its entry and the counter margins after,
as a match writes them, each on the side of the entry where its side gains (A short: A's below), within the leg's
own limit and not below zero; where several are left they are as they were (the sentinel of a merge). Since review
T32-4: a counter margin whose whole units over the leg's size are past `limit / scale` moves its price to the limit's end
with no product (as the clamp would); where a counter margin's remainder times the scale would pass 64 bits
(`c % z > (2^63 - 1) / scale`), nothing is promised, A's 0 and B's `MARGIN_MAX`, and the net is taken (it was
refused: the 49th merge of the largest fill at the testnet's scale). A novation refuses the sentinel.

**What is written.** The chain of the legs after, the margins after, the position cooldown the later of it and the
position's landing and TWO max delays (L3), the bytes 93..120 as they were, the counter margins and the prices as above,
the count of legs left with the mark as it was, the side cooldowns as they were. It holds at least what it held.

**Rounding.** `m` is exact at the entries; at any other price each side's worth before and after differs by a sompi
at most (`net_random`, 8,000 cases at 40 prices).

**Sizes and stack.** 3,843 bytes compiled (3,660 before review T32, 3,837 before its second round), 12 arguments. A net of two or three legs is
5,280 to 5,392 bytes, of six 5,725; one that ends the position 5,297 to 5,349. The most stack a run asked: 148 of 244.
