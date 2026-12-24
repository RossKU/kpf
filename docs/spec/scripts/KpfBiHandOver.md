# KpfBiHandOver

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 3; as built: its section 11; the cooldown it waits for: its section 13 (review
T29-2). Layouts: `docs/spec/forms.md`. Of the build with the feature `bilateral` alone.

A side of a bilateral position handed to a newcomer, the key alone changing (`KpfBackedHandOver`'s twin for 183 bytes).

**Who signs.** The side's key (`s`) and the newcomer `to` (`t`), each the whole transaction (65 bytes,
`SIGHASH_ALL`). The side that stays is not asked: the pot, the entry and the counter margins are those that were, so its
due is at every price (tested at 2,000).

**What is held.** The position's state is the slot's (a position under a statement is another object, refused by
its state); the side is 1 or 2; `to` is neither key of the position (the other side's would make a position of one
owner, the leaver's own would move only its side cooldown); the position's input holds at least its two margins (2.7); an
input `f` landed at or after the side's own cooldown (at 166 for A, 175 for B), and the cooldown written there is the later
of it and the position's landing and the max delay; one input and one output under the id, the output holding at
least the input, its state the position with `to` at the side's place and the side's cooldown written, every other byte
as it was (the margins, the leg and its entry, both counter margins, both prices, the count, the other side's cooldown, the
position cooldown: the newcomer inherits the side's cooldown).

**The side cooldown** (review T29-2). A hand-over costs no bond, so it waits for a time, or a side would be handed over in every
block between two of its own keys and the other side's statements, a liquidation among them, would race a new output in
every block (the reserve-backed form's N1 and F104). That time was the position cooldown, which anyone's addition moves: two
additions of 0.2 KAS a max delay, by the other side to its own margin, held a hand-over off without end. It is now
the side's own cooldown, which only the side moves (its statements and its hand-overs): a side is handed over twice in a
row at the most, then a max delay between two, and no addition holds it off. What it costs: a side that has stated
hands over no earlier than its statement's time (two lives of a statement after it at the most); a newcomer of a
position that landed less than a max delay ago states from a max delay after that landing. The other side's cooldown is
not touched, so the one that stays states and liquidates as before.

**What is paid** (the price the two agree) is plain coins in the same transaction, which both sign or neither. The
newcomer funds the fee and the copy's 0.002 KAS; it signs first (`position hand-over --partial`), the leaver last and lands
it (`key sign`).

**A race** (found at the engine, `two2_pass_raced`; the paper's section 11; corrected by review T29-2). An addition
by the other side to its own margin is taken against the same output as a hand-over: whichever lands first spends
it, and the two sign again. A second addition moves the position cooldown a max delay on, which holds the third addition
and not the hand-over: the hand-over signed again lands in that max delay, in which nothing more is added. The
adder's coins stay its margin, and move no bond (review T29-1).

**Sizes.** 678 bytes compiled (665 before review T29; estimate 750). A hand-over is 1,921 bytes, of storage mass
14,774. 10 arguments; the most a run asked of the stack was 41 of 244.

## Several legs (docs/DESIGN-STEP2-LEGS.md, the review's L1)

**The parity kept.** The cooldown written is the later of the side's and the position's landing and the max delay, one
DAA more where that would change the parity of the side's cooldown: a side that stated keeps an odd cooldown, one that never
did an even one, so that anyone merges a position handed over and only both keys one a statement bound. A side of n
legs is handed over whole, the summed counter margins with it. 701 bytes compiled (678 before); the most stack a run asked:
41 of 244.

## Both forms (docs/DESIGN-H3-H4.md, 2.1)

The moving part is of 183 or of 249 bytes, and its length is the form: the two states are hashes of 216 and 282 bytes. Of
249 bytes the side handed over is in the position (its reserve's id 32 zero bytes) and the other is behind its reserve (its
id is not), and the position holds 1 KAS beside its margins. So a side behind, and a position of both sides behind, are
refused. What backs the leg does not change, so the side behind does not sign. The fixed part is a hash, so futures of any
number of legs, with a holding fee or without, options and a token's side are handed alike, and whatever stands in the
fixed part stays. `KpfOfferTakeBilateral` takes an offered side of both forms by the same rules.

**What it does not see**: the reserve the newcomer would face (called, what it holds free), the option's day, the vault's
tokens, the registry's and the library's genesis. The newcomer's tool reads them before it signs.
