# KpfBiMerge

Design: `docs/DESIGN-STEP2-LEGS.md`, 3.2, and its last section (the review, L1 to L10), which holds over the
sections above it. Layouts: `docs/spec/forms.md` (a bilateral position). Of the build with the feature `bilateral` alone: in
no library of the default build.

Two bilateral positions of the same two keys and the same terms become one, at the first's slot: the first's legs and
then the second's side by side, each margin and each counter margin the sum. No price is read and no coin moves between the
margins. The sender's coins pay the fees and the copy's 0.002 KAS; nothing is tipped (a position has no field to pay
one from).

**Who may.** A side signs where its place (`sa` A's, `sb` B's, of the first's keys) holds a signature of the whole,
its last byte 1; 65 bytes of nothing (or a signature of another kind) is no signature. A side's cooldown, in both
positions, is nothing or even unless the OTHER side signs. So: nobody signs where every side cooldown of both is
nothing or even (a statement writes its stater's side cooldown odd, `KpfBiState`, and a hand-over keeps the parity it finds,
`KpfBiHandOver`, so such a position was never stated on); one side's key alone where its own side cooldown is nothing or even
in both, the other side's any (review T32-2: a counterparty's small withdrawal no longer shuts the owner out); both keys
for any side cooldowns (the review's L1). A stater never merges alone what it stated on: a position a false statement of
its own wrote carries its own odd side cooldown, through any hand-over (the parity is kept) and any merge (the later cooldown is
odd where either was). What a false statement of the other side wrote, the signer merges by its own will.

**What is held.** The two are two inputs of one id with no third under it and one output under it. Each state is
its slot's: the first shown by its last leg and the chain before it (`last1`, `prev1`: the review's "Sizes"), the
second by all its legs (`legs2`, 111 bytes a leg, as many as its count says). The keys are the same two, in the
same places or the other way round: then the second is read turned, its sides swapped and each leg's way 3 - way.
Bytes 93..120 (the max delay, the dispute period, the bond rate) are equal. Each count is one leg or more, the two
together six at the most, and the marks equal, 0 or 1 (L9). Without the mark every leg of the second is of the
first's last leg's market, committee, scale and limit: a position without the mark that may be merged is of one
market by induction (every multi-leg position was written by a merge or a net). Each input holds its two margins;
each summed margin is within `MARGIN_MAX`. An input `f` landed at or after both position cooldowns and the four sides'
side cooldowns (R3), and unless both sign two max delays after each position THAT CARRIES A POSITION COOLDOWN landed (review T32-9:
a position no merge, net or addition has touched can be merged at once; review T32-3: a stranger, or one side,
respends a position once in two max delays at the most; both together at will).

**What is written.** The first's keys and periods; the legs' chain going on from the first's with the second's legs
(turned where it is); the margins and counter margins summed (the second's sides swapped where turned); the position cooldown
the later of both and of each position's landing and TWO max delays (L3: a stater has a max delay and more between
two respends); each side's birth, nothing hashed: that side's 9 bytes of the position whose time for that side is later, the first's
on a tie, the second's read at its place, 9 bytes on or back where it is turned (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": a side's ticket follows
the position it acted on last); the count `n1 + n2 + 1000 m`; each side's cooldown the later of its two, made odd where
either was (a stater's cooldown stays a stater's), and 2 more where that side signs: the side's own act ends its
tickets. It holds at least what both held.
The copy goes on.

**No row of leg checks** (the review's "Sizes"): every leg was written by a match or a net within its bound; a
position a lie wrote has its stater's cooldown odd and is merged by both keys alone.

**What a side is left unpaid never grows** (3.2): apart `max(0, x1 - p1) + max(0, x2 - p2)`, together
`max(0, x1 + x2 - p1 - p2)`; a side receives less together only where it is bust in one of them (`merge_never_unpaid`,
200,000 random pairs). **The limit**: a lie nobody disputes on the merged position takes all the two hold under
that key in it (`merge_lie`).

**Sizes and stack.** 2,559 bytes compiled since build BIRTH, each side's birth and time chosen (2,445 before it, 2,336 before review T32, 2,403 before its
second round), 12 arguments. A merge of two positions of one
leg is 4,330 bytes, of three legs and one 4,330, of one and three legs 4,553 (the second's legs are shown). The most
stack a run asked: 172 of 244.

## What the script is, and its entries

`KpfBiMerge` makes one bilateral position of two bilateral positions of the same two keys and the same terms. Their legs
stand side by side, and each margin and each counter margin is the sum. No price is read and no coin moves between
margins. A side's time is odd where it stated, as a statement writes its stater's time odd. Nobody signs where every
side's time is nothing or even. One side signs alone where its own time is nothing or even in both: the other's odd time
is the other's doing. Both keys sign for positions of any times. The legs are of one market, or both positions carry the
mark: every order behind them said that its position may be merged across markets.

Where the second position's keys stand the other way round, it is read turned: its sides swapped and each leg's direction
turned. The one position has the first's keys and periods, the first's legs and then the second's, each margin and each
counter margin summed, the counts summed and the mark, and each side's birth from the position where its time is later,
the first's on a tie, with the later time, odd where either was, and 2 more where that side signs. Nothing is done on it
at will for two max delays after either position landed.

**Entries.**

- `merge(who, ageb, slotLen, terms, last1, prev1, moving1, legs2, moving2, f, sa, sb)`. Anyone sends it. The first
  position is at `who[0]` and the second at `who[1]`. The first is shown by its last leg and the chain before it, the
  second by all its legs. Input `f` landed at or after both position cooldowns and the four sides' times, and two max
  delays after each position landed unless both sign. `sa` is A's signature of the whole and `sb` B's, of the first's
  keys, or 65 bytes of nothing.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**Reads.** Two bilateral positions, their moving parts of 183 bytes. Layouts: `docs/spec/forms.md`.
