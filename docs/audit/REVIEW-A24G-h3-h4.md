# Review A24G: H3 and H4 as built (24 December 2026)

**Scope.** `git diff 12db6f8d..18d4d0c9`: a side handed over and taken on 183 and 249 bytes by one code, one close by both
behind a reserve, the step of a token position, its answers and the note of a part of the vault; the tool's readers of them, by
reading. No script and no tool code is changed. **(e)** shown at the script engine, `crates/kpf-protocol/tests/auditA24G_h3h4.rs`;
**(m)** by numbers; **(r)** by reading. Bytes are estimates: nothing was compiled.

## Verdict

**Any vault of the library can be emptied by two keys that are no side of its position (A24G-1, critical).** The hole came with
the withdrawal of a token position (T3.1), before H4. H4 adds a second door to it, and a way to lock what is not taken.
Beside it the step, its refusal of a whole and the note of a part do what the paper says, and H3's shared code gives nobody
anything of another form's object.

| # | Severity | Shown | Who, with what keys | It costs them | The loss |
|---|---|---|---|---|---|
| **A24G-1** | **critical** | e | anyone, two keys of its own | fees, a small position and token of its own; both bonds come back | every token in any vault, one vault at a time |
| **A24G-2** | low | e, m | a side facing one that owes beyond its coins, on a pot below about 0.3 KAS | nothing | no close and no whole is RIGHT until somebody adds 0.2 KAS |

## A24G-1 (critical): a position takes another position's vault for its own

**Where.** `KpfBiStateTokenWithdraw`, both parts. The position after gets for its root the last row's second chain,
`row.slice(80, 112)`, as the stater says it. Whether that chain ends with the position's own token leg is judged only by the odd
point of the token row, so only where somebody disputes. Every other output is held "so that one nobody disputes writes nothing
else"; this one is not.

**Why it reaches others.** A false statement on one's own position moves one's own coins, so nobody else watches it: the loop
looks at the positions of its own keys (`bwatch_token.rs`, `watched`). But a vault is bound to nothing except the leg that
names it. `KpfBiPayVaultNote` asks a note under the registry's id, which all positions share, of the leg's hash. It does not ask
whose position wrote it.

**The path** (`auditA24G_1_another_positions_vault_is_taken_whole`):

1. C and F, one owner, hold a position of 2 KAS a side and put two units of a token in it.
2. F states a step on it (or C a withdrawal) whose last row's second chain ends with the **victim's** token leg, 144 bytes that
   are in the clear. The script takes it. Nobody disputes, and it is applied. The attackers' position now carries the victim's leg.
3. C closes at the true prices. This statement is **right**: disputed, its end is answered RIGHT and by no other verdict. Its
   vault note is of the victim's leg, with C as the owner of the units.
4. Anyone pays the note. The victim's vault ends, and its 100,000 units of 100,000 are C's.

**A part of it** (`auditA24G_1_a_part_of_it_taken_locks_the_rest`, H4 alone): at step 3 F states a second step that pays units.
The vault pays F 71,672 and goes on with 28,328. The victim's leg still says 100,000, so no vault note of the victim's is ever
paid: the rest is locked.

**Cost.** Fees and two waits of a dispute period. The first bond was 1.0 KAS, the second 7.9 KAS (a fifth of what the victim's
token counts at its cap), and both come back. The victim's position is not touched, so its loop says nothing until its own note
finds no vault. The vault of a position of 249 bytes has the same state and is paid by the same script (r).

**The fix**, in the one source, some 60 bytes in each part. Both chains and the leg are at hand where the outputs are built:

    require(row.slice(80, 112) == byte[](blake2b(said.slice(said.length - 144, said.length - 112)
        + tl.slice(0, 85) + byte[]((amt - v) as byte[8]) + tl.slice(93, 144))));

It is what the token row's odd point calls right, so no right statement is refused. After it a liar can still write futures legs of
its own making, which reach its own pot alone. No other script writes the marked fixed part from what a stater says: the two
deposits write it with a vault born there, and the hand-over, the taking and the addition keep it as it is (r). **Until then no
token of worth should stand in a vault of this library**, and the watch cannot stand in for the fix: it would have to
judge every token position of the registry.

## A24G-2 (low): a step can leave a pot that no end can pay

A step that pays tokens takes the note's 0.2 KAS out of the stater's coins and asks only that nothing falls below zero. A pot of
0.26 KAS becomes 0.06 (`auditA24G_2_...`). An end is RIGHT only with an entry of 0.1 KAS or more, so neither side can close or
liquidate; the tokens wait inside. The way out is `position deposit`, 0.2 KAS by anyone, and the test shows it. The stater need
not do it: with such a pot the whole is right too. **Fix**: in the cut, where `v > 0`, `require(am + bm - f >= PAY_MIN)`, about 10
bytes; or the tool says "add 0.2 KAS first" where it now says that the close is refused.

## What held

**The step (m, e).** The rules of the whole and of the step were written again from the scripts in 128 bits, apart from the
builders' model. Over a grid of small positions (2 to 6 units, five sets of rates with the liquidation rate a point about the
maintenance and the tolerance, tokens of 1 to 40 units, a unit's count a sompi about `floor(g N)`, coins a sompi about each edge):
119,198 sides below their line. 4,827 wholes were refused, and each had a step that is stated and RIGHT. Every seventh position
was given to the builders' model, which said the same of the refusal, of the least cut and of the step. Where neither
a step nor a payable whole is there (13,360), the pot is below 0.1 KAS before anything is stated: that is A24G-2's state, not a
gap of the rule.

- Refused means a step is there (r): nothing at all does not restore, the deepest cut does, so some cut restores with one unit less
  not doing so, whatever the liquidation rate is; its fee, its need and its units are no more than the deepest cut's.
- Numbers of a stater past 64 bits (r): the piece, the token's worth at its cap and `v` are computed where the step is stated, so
  what would fail an answer fails there. What only the rows say is judged at the rows, whose answers read no cut out of range.
- A kind 3 with a cut has one script that judges its end, one without has the other. No other script states a cut on the marked
  fixed part, and `KpfBiStateToken` holds the cut to nothing.

**The note of a part (e, r).** Its tag is no other object's. It is paid once, to the key and in the units of the step; notes wait for
one another by the amount. Units sent to the vault's id by a stranger change nothing: the payment asks a holding of the vault's
exact amount. An unpaid note holds up no act on the position. Nobody can hold the vault: anyone pays any note.

**The walk (e).** 400 random lives of a token position (`auditA24G_walk`), each a chain of steps, additions, withdrawals, hand-overs and the notes of parts, to a close or a whole: 534 steps (62 in tokens), 509 withdrawals, 793 hand-overs, 42 notes paid. The margins, the leg's units and what each note of a part owes are counted by the walk itself in 128 bits, apart from the builders; at every turn they equal the position and the vault at the node, no coin is made or lost (what is below 0.1 KAS, a fee, is the apply's sender's), and at the end each key has the units it was owed.

**H3 (r).** `KpfBiHandOver` and `KpfOfferTakeBilateral` open a state of `push(fixed) + moving` of exactly 183 or 249 bytes; no
other object has a preimage of that shape, and an offer's hash is of the moving part's whole length, so a form's offer
is not the other's. The side sold must have no reserve and the other one must have one; both reserves, the fixed part, the counts and
the other side's margin and time go on as they were. A position stated, disputed or frozen is another state. One whose reserve is called is sold as any other; the buyer's tool is to look (decision 405). A second
offer names the leaver's key and dies with the first taking. In `KpfBiCloseBothBehind` a token's preimage has `0x08` where the
root's push is read; the note asks 0 whatever is said, and an option's holder has the note of no legs.

**Limits.** From the builder's tables and the tests' stack count: the deepest stack 63 of 244, the heaviest storage 282,294 of
500,000 grams, an answer below 5 kB against a reward of 0.1 KAS at the least.

**Known findings.** A24F-6 and A24F-8 (a side facing a reserve bought unjudged) now reach options and tokens on 249 bytes, as those
sides can be sold. A24E-E1 (a held copy of an answer) now also stops the answer of a step, whose copy is one. No other is made worse.

## Not covered

The loops and the commands were read, not run; nothing was seen on a node. H3 on 249 bytes was read here and not run again: the
authors' `auditO3_options_249` and `either_engine` do. Positions of two to five futures legs were read and not walked. The token's own
program was taken as KOB's reference. The fix was not compiled.

## Fixed (25 December 2026)

Both findings are fixed in `KpfBiStateTokenWithdraw.sil`, the one source of the step and the withdrawal of a token position,
compiled into `KpfBiStateTokenTake` and `KpfBiStateTokenCut`. No other script, and no reserve payer, is touched. The artifacts
were regenerated (`cargo run -p kpf-artifacts -- write`); `cargo test -p kpf-artifacts` agrees the pins are a fresh compile.

**A24G-1.** The token row is the last row of every trace. Both parts now require its second chain — the chain the position goes
on with as its root — to be `blake2b(the chain before it + the position's own token leg)`, the leg taken from the form (so held
by the fixed part) with the units that stay (all but the `v` that a step pays out). This is exactly what
`KpfBiAnswerPriceToken`'s token-row point already asks, so no right statement is refused; a stater can no longer put another
position's leg in the root, and the later close that would pay that vault is never reached. Where the token leg leaves, the root
is the chain before the token row instead: that chain carries no token leg (the plain position it becomes has none and names no
vault), so a chain forged there reaches only the two parties' own pot, and the vault note the leaving writes is of the form's own
leg, every unit back to the token side's own key. About 55 bytes in `KpfBiStateTokenTake` and the same in `KpfBiStateTokenCut`.

**A24G-2.** A step now requires the two margins after it to be a payment's least (0.1 KAS) together (`require(am + bm - f >=
PAY_MIN)` in the cut; the builder's `step_outs` returns none for a thinner step, so the loop states the whole instead). A
position too thin for that is liquidated whole, which pays the pot as one entry. No side below its line is left unendable: over
119,198 small positions below their line (the grid of `auditA24G_no_gap_exhaustive`), every refused whole has a step the
statement takes, and no position with a pot of a payment's least or more is left with neither a step nor a payable whole (the 80
that are, are dust of a pot below a payment, which no match, step or withdrawal reaches — each of those keeps at least that).
About 10 bytes in `KpfBiStateTokenCut`.

**Bytes and stack.** `KpfBiStateTokenTake` 1,379 to 1,434; `KpfBiStateTokenCut` 1,793 to 1,864; the two vault payers unchanged.
The deepest stack is unmoved (the requires add no depth beyond the hash they build). The genesis and the copy counts are as
before: the two are of `EXIT_COPIES` (`KpfBiStateTokenCut`) and the library's one-copy scripts.

**Tests** (`auditA24G_*`, all pass; the holes now shown closed, with controls):

- `auditA24G_1_another_positions_vault_is_closed`: a step of F's and a withdrawal of C's whose root carries the victim's token
  leg are refused at the engine; the control is a genuine step ending in the position's own leg, taken and its part note paid.
- `auditA24G_1_a_part_of_it_is_refused`: a step whose root carries the victim's leg, which would write the note of a part of the
  victim's vault, is refused; the control writes and pays the note of a part of its own vault.
- `auditA24G_1_the_out_path_reaches_no_vault`: a genuine token-leg-leaving withdrawal pays every unit of its own leg back to its
  own key; a forged token-row chain in that path is refused by the same pin.
- `auditA24G_2_a_step_that_thins_the_pot_is_refused`: the thinning step is refused, the under-line side is liquidated whole
  (its end RIGHT), and a healthy step still passes and keeps the pot at a payment's least.
- `auditA24G_no_gap_exhaustive`: the rules written again in 128 bits over the grid; every refused whole has a step, and no
  reachable gap.
- `auditA24G_walk`: 400 random lives (steps, part notes, additions, withdrawals, hand-overs, ends); coins and units counted
  apart; every turn agrees with the chain, no coin made or lost, each key owed its units at the end.

All of `kpf-protocol` and the token tests of `kpf-cli` (`token_cli`, `token249_cli`, `token_loop_cli`) pass with the fix.
