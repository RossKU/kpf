# KpfTPass2

Design: `docs/DESIGN-BILATERAL-STEP2.md`, 3; as built: its section 11. Layouts: `docs/spec/forms.md`. Of the build
with the feature `two` alone.

A side of an account of two handed to a newcomer, the key alone changing (`KpfTPass`'s twin for 183 bytes).

**Who signs.** The side's key (`s`) and the newcomer `to` (`t`), each the whole transaction (65 bytes,
`SIGHASH_ALL`). The side that stays is not asked: the pot, the entry and the cushions are those that were, so its
due is at every price (tested at 2,000).

**What is held.** The account's state is the slot's (an account under a statement is another object, refused by
its state); the side is 1 or 2; `to` is neither key of the account (the other side's would make an account of one
owner, the leaver's own would move only the time at will); the account's input holds at least its two margins
(2.7); an input `f` landed at or after the time at will, and the time written is the later of it and the account's
landing and the lateness; one input and one output under the id, the output holding at least the input, its state
the account with `to` at the side's place and the time at will written, every other byte as it was (the margins,
the leg and its entry, both cushions, both prices, the count, both times: the newcomer inherits the side's time).

**What is paid** (the price the two agree) is plain coins in the same transaction, which both sign or neither. The
newcomer funds the fee and the copy's 0.002 KAS; it signs first (`two-pass --partial`), the leaver last and lands
it (`two-cosign`).

**A race** (found at the engine, `two2_pass_raced`; the paper's section 11). Once the time at will has come, an
addition by the other side to its own margin is taken against the same output as a hand-over: whichever lands first
spends it, and the two sign again; a second addition moves the time at will a lateness on. The adder's coins stay
its margin: it pays fees alone. An exit (a close alone, a step) is not held to the time at will.

**Sizes.** 665 bytes compiled (estimate 750). A hand-over is 1,908 bytes, of storage mass 14,774. 10 arguments;
the most a run asked of the stack was 40 of 244.
