# KpfTPass2

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 3; as built: its section 11; the time it waits for: its section 13 (review
T29-2). Layouts: `docs/spec/forms.md`. Of the build with the feature `two` alone.

A side of an account of two handed to a newcomer, the key alone changing (`KpfTPass`'s twin for 183 bytes).

**Who signs.** The side's key (`s`) and the newcomer `to` (`t`), each the whole transaction (65 bytes,
`SIGHASH_ALL`). The side that stays is not asked: the pot, the entry and the cushions are those that were, so its
due is at every price (tested at 2,000).

**What is held.** The account's state is the slot's (an account under a statement is another object, refused by
its state); the side is 1 or 2; `to` is neither key of the account (the other side's would make an account of one
owner, the leaver's own would move only its time); the account's input holds at least its two margins (2.7); an
input `f` landed at or after the side's own time (at 166 for A, 175 for B), and the time written there is the later
of it and the account's landing and the lateness; one input and one output under the id, the output holding at
least the input, its state the account with `to` at the side's place and the side's time written, every other byte
as it was (the margins, the leg and its entry, both cushions, both prices, the count, the other side's time, the
time at will: the newcomer inherits the side's time).

**The time** (review T29-2). A hand-over costs no bond, so it waits for a time, or a side would be handed on in every
block between two of its own keys and the other side's statements, a step among them, would race a new output in
every block (the covered form's N1 and F104). That time was the time at will, which anyone's addition moves: two
additions of 0.2 KAS a lateness, by the other side to its own margin, held a hand-over off without end. It is now
the side's own time, which only the side moves (its statements and its hand-overs): a side is handed on twice in a
row at the most, then a lateness between two, and no addition holds it off. What it costs: a side that has stated
hands on no earlier than its statement's time (two lives of a statement after it at the most); a newcomer of an
account that landed less than a lateness ago states from a lateness after that landing. The other side's time is
not touched, so the one that stays states and steps as before.

**What is paid** (the price the two agree) is plain coins in the same transaction, which both sign or neither. The
newcomer funds the fee and the copy's 0.002 KAS; it signs first (`two-pass --partial`), the leaver last and lands
it (`two-cosign`).

**A race** (found at the engine, `two2_pass_raced`; the paper's section 11; corrected by review T29-2). An addition
by the other side to its own margin is taken against the same output as a hand-over: whichever lands first spends
it, and the two sign again. A second addition moves the time at will a lateness on, which holds the third addition
and not the hand-over: the hand-over signed again lands in that lateness, in which nothing more is added. The
adder's coins stay its margin, and move no bond (review T29-1).

**Sizes.** 678 bytes compiled (665 before review T29; estimate 750). A hand-over is 1,921 bytes, of storage mass
14,774. 10 arguments; the most a run asked of the stack was 41 of 244.

## Several legs (docs/DESIGN-STEP2-LEGS.md, the review's L1)

**The parity kept.** The time written is the later of the side's and the account's landing and the lateness, one
DAA more where that would change the parity of the side's time: a side that stated keeps an odd time, one that never
did an even one, so that anyone gathers an account handed on and only both keys one a statement bound. A side of n
legs is handed on whole, the summed cushions with it. 701 bytes compiled (678 before); the most stack a run asked:
41 of 244.
