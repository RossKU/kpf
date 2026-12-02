# KpfTGather2

Design: `docs/DESIGN-STEP2-LEGS.md`, 3.2, and its last section (the review, L1 to L10), which holds over the
sections above it. Layouts: `docs/spec/forms.md` (an account of two). Of the build with the feature `two` alone: in
no library of the default build.

Two accounts of two of the same two keys and the same terms become one, at the first's slot: the first's legs and
then the second's side by side, each margin and each cushion the sum. No price is read and no coin moves between the
margins. The sender's coins pay the fees and the copy's 0.002 KAS; nothing is tipped (an account has no field to pay
one from).

**Who may.** Nobody signs where every side's time of both is nothing or even: a statement writes its stater's time
odd (`KpfTChange2`) and a hand-over keeps the parity it finds (`KpfTPass2`), so such an account was never stated on.
Where a side stated (a take is a statement), A's and B's keys of the first both sign the whole (`sa`, `sb`): the
review's L1, so that a side that took a gain and later sells still has its two accounts made one. `sa` whose last
byte is not 1 (the tool sends 65 bytes of nothing) is the nobody path.

**What is held.** The two are two inputs of one id with no third under it and one output under it. Each state is
its slot's: the first shown by its last leg and the chain before it (`last1`, `prev1`: the review's "Sizes"), the
second by all its legs (`legs2`, 111 bytes a leg, as many as its count says). The keys are the same two, in the
same places or the other way round: then the second is read turned, its sides swapped and each leg's way 3 - way.
Bytes 93..120 (the lateness, the dispute period, the bond rate) are equal. Each count is one leg or more, the two
together six at the most, and the marks equal, 0 or 1 (L9). Without the mark every leg of the second is of the
first's last leg's market, committee, scale and limit: an account without the mark that may be gathered is of one
market by induction (every multi-leg account was written by a gather or a net). Each input holds its two margins;
each summed margin is within `MARGIN_MAX`. An input `f` landed at or after both times at will and the four sides'
times (R3).

**What is written.** The first's keys and periods; the legs' chain going on from the first's with the second's legs
(turned where it is); the margins and cushions summed (the second's sides swapped where turned); the time at will
the later of both and of each account's landing and TWO latenesses (L3: a stater has a lateness and more between
two respends); no price promised (A's 0, B's `MARGIN_MAX`); the count `n1 + n2 + 1000 m`; each side's time the
later of its two, made odd where either was (a stater's time stays a stater's). It holds at least what both held.
The copy goes on.

**No row of leg checks** (the review's "Sizes"): every leg was written by a match or a net within its bound; an
account a lie wrote has its stater's time odd and is gathered by both keys alone.

**What a side is left unpaid never grows** (3.2): apart `max(0, x1 - p1) + max(0, x2 - p2)`, together
`max(0, x1 + x2 - p1 - p2)`; a side receives less together only where it is bust in one of them (`gather_never_unpaid`,
200,000 random pairs). **The limit**: a lie nobody disputes on the gathered account takes all the two hold under
that key in it (`gather_lie`).

**Sizes and stack.** 2,336 bytes compiled, 12 arguments. A gather of two accounts of one leg is 4,263 bytes, of five
legs and one 4,263, of one and three legs 4,486 (the second's legs are shown). The most stack a run asked: 170 of 244.
