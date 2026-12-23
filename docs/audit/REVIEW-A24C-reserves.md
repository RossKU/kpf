# Review A24C: the reserves and the positions of 249 bytes (24 December 2026)

**Scope.** The library at `1566af1e`: `KpfRes*`, `KpfBackedDeposit`, `KpfBiPayVaultNote`, `KpfOrderMatchBehind*`,
`KpfOrderEndBehind`, `KpfOrderEndHeldOption`, `KpfOfferTakeBehind` and the acts of a position with a side behind
(deposit, the applies of a mark, close by both, hand over, merge, net, give back). The statements and their answers were
read only where a reserve pays by them. No script was changed.

**(e)** shown at the engine in `crates/kpf-protocol/tests/auditA24C_reserves.rs`; **(r)** read; **(c)** computed here.
Bytes of a fix are estimates: nothing was compiled.

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| A24C-4 | high | e | A reserve's owner takes every coin free of its floors, at once and to itself, as the fee of its own ticket. 288.5 of 300 KAS leave at a bond of 0.3; A, due 100, is paid 10 |
| A24C-2 | high | e | A reserve may be opened with any count of what it is owed (84..93). Below nothing, its claims are swept while it is still owed: C, due 50 KAS, is paid 20.6, and the rest is the owner's |
| A24C-1 | high, across two registries | e | `KpfBiPayVaultNote` pays an output its sender picks. One output of tokens pays two vault notes, and the other vault's tokens go to the sender |
| A24C-3 | medium | e | One part paid of a claim keeps a reserve that could pay everything called: it holds 896 KAS and owes 115, and its owner must bring 4,500 to end the call |

## A24C-4 (high): the owner empties its reserve through a ticket's fee

**Where.** `KpfBiStateBehind` (ticket's mark: `amount == fee`) and `KpfBiStateLegsBehind` the same; the fee leaves the
reserve in `KpfBiApplyWithdrawBehind`, `KpfBiApplyWithdrawLegsBehind` and `KpfResSettleBilateral` (`fa`), held only to
`held + gain - fee - owed - floors >= 0`. `KpfOfferPlaceBilateral` takes a fee up to `MARGIN_MAX`. The end's answer finds
the amount right because it is the ticket's fee. `KpfResWithdrawBilateral` keeps far more: the most every other side can
gain.

**Who, with what.** The owner B, its reserve's key, a second key of its own, and a small position with a friend.

**How.** R holds 300 KAS behind B's short of 20 at 10 against A. The price is 15, so A is due 100. B's friend enters 2
at 15, the market. B places a ticket on that position whose level is already passed, keeping half, its fee 288.5 KAS.
B's second key states the part at the true price. Disputed, the end is answered RIGHT. Applied, R pays 288.5 KAS to
that key. A closes: asked 100, paid its floor of 10.

**Cost.** The note must hold the fee and 0.2 KAS while it stands, and gets them back. The bond (0.3 KAS here) comes
back. What is left is fees and about a dispute period. **Loss.** Every gain beyond its floor of every side facing R.

**Why it is not the known weakness.** The papers say an owner may give its free coins away by an off-market order
(`DESIGN-RESERVE-SOUND.md`, 9), and the exposure rule makes that a race anyone may win. Here nobody can race and the
owner itself is paid. The note in `exit.rs` ("the script holds no bound") says why a late fee is harmless, not this.

**Fix.** Smallest: a side behind's ticket fee is held to a constant in both state scripts, about 10 bytes each. One KAS
still leaks a KAS a round. Whole: the fee of a side behind is paid out of the ticket's own coins, which already hold it,
and no reserve pays one. That removes `fa` from the three applies and changes the note written again.

Test: `a24c_4_an_owner_empties_its_reserve_through_a_tickets_fee`. The form of several legs was read, not run.

## A24C-2 (high): a reserve opened with a false count of what it is owed

**Where.** `KpfResOpenBilateral` holds every empty number of the moving part but 84..93, and that field is not in the
reserve's id. `KpfResCallPayBilateral` reads it (`iAt(mv, 85) > 0`): a part below 0.2 KAS ends a claim, unsigned, only
where nothing is owed to the reserve.

**Who, with what.** Whoever opens the reserve, with its key. The sweep is anyone's.

**How.** R is opened with -1,000,000 KAS there. R is long against C and short, a hedge, against R2. The price halves: R
owes C 50 KAS and is owed 50 by R2, both called. C is paid what R holds, and its next part, nothing, ends its claim
though R2 still owes R 45. R2 then pays R whole, and R's owner withdraws it.

| R opened with | C is paid | R's owner takes |
|---|---|---|
| 0 | 50 | 15.6 |
| -1,000,000 KAS | 20.6 | 45.0 |

**Loss.** What a claimant is still due when the reserve's rows are empty, as far as the reserve is owed.

Review IR10 (item 7 of its last list) passed on the count above nothing, which only keeps claims of dust waiting. The
count below nothing was not seen. `DESIGN-RESERVE-EITHER-SIDE.md` says the opening "writes nothing there"; it writes
what its owner shows.

**The same hole.** The push bytes at 33, 66, 75, 84 and 129 are not held either. The engine takes such an opening, and
the tool reads no such reserve (`reserve_opened_of` is `None`). By reading, the take and the match copy those bytes, so
a stranger's resting order could be matched against a reserve its loop cannot follow. That last step was not run.

**Fix.** In `open`: `mv.slice(84, 93)` is `0x08` and 8 zero bytes, and the four other push bytes are held. About 20 to
40 bytes. The tool should also refuse to face a reserve whose opening it cannot read.

Tests: `a24c_2_a_reserve_opened_with_a_count_below_nothing_writes_its_claims_off`,
`a24c_2_a_reserve_opened_with_an_odd_push_byte_is_read_by_no_tool`.

## A24C-1 (high, across two registries): one output of tokens pays two vault notes

**Where.** `KpfBiPayVaultNote.pay`: `po` and `qo` are the sender's, and nothing ties them to this vault. The token's
program holds only its sums. The class is Y1 of the board's review and U2 of T18.

**Who, with what.** Anyone, no key, two copies of the script (`KpfLibCopy` writes one for anyone).

**How.** Two vault notes wait that pay one key the same units of one token. The script asks that its note be the only
input of its registry, so the two must be of two registries. One transaction pays both, both naming output 0. A, due 200
tokens, has 100, and the sender has the other 100. **Loss.** The lesser of the two payments, whole. **Cost.** Fees.

By reading, any other script that asks only "an output pays this key these tokens" serves in place of the second note,
in one registry: `KobBid`'s delivery to the same maker is the case to check. Not run.

**Fix.** `require(OpCovInputCount(token) == 1)`: the vault's tokens are the token's one input. About 6 bytes.

Test: `tok::a24c_1_one_output_of_tokens_pays_two_vault_notes`.

## A24C-3 (medium): one part keeps a solvent reserve called

**Where.** `KpfResWithdrawBilateral.back` asks that no part was paid. `KpfResCallPayBilateral` pays by the level, which
counts every open leg's floor.

**Who, with what.** A side facing the reserve with an old leg and a large gain, by its own key.

**How.** C is long 1 at 100. The price goes to 220, and A enters 20 at 220, with no gain yet. R holds 900 KAS. C closes
for 120: the move of its own leg, put on A's, is more than R holds free, so R pays C's floor of 5 and is called. That
much is known, and anyone brings R back. But C takes a part of 15.02 in its next transaction, and `back` is refused for
good. R holds 881 KAS and owes 100. The claim is due 15.02 while A's leg stands.

**Loss.** R's owner withdraws nothing and takes no leg. Anyone may close its sides, and every close in between is paid
its floor and a claim. It ends when A's leg closes, or when 4,500 KAS are brought for a debt of 100. C waits for its
own 100. Review IR1 noted the refusal and that the claims "are then paid whole by the payer": since rebuild D they are
not, while a leg is open.

**Fix.** In `pay`, a claim is counted whole where `held - floors >= owed - paid - written off`, the test `back` already
trusts. About 25 to 40 bytes.

Test: `a24c_3_a_solvent_reserve_is_kept_called_by_one_part`.

## The walk

`walk_with_no_fee` and `walk_with_fees`: three reserves, two markets, up to twelve positions in every cell, with
and without fees, prices moving up to 10 % an act. Eight seeds of 1,500 acts passed (`A24C_ACTS=1500`, 139 s; the
default is 150, 13 s): 1,028 matches (6,430 more refused by the gate), 614 closes by one side, 142 by both, 10
liquidations, 125 marks and 156 parts, 116 marks given back, 262 merges, 97 nets, 67 hand-overs, 1,162 notes, 44 calls,
297 shares, 13 claims ended by their key, 5 reserves brought back. Withdrawals of the most were 6 only.

After each act, for each reserve: its row a market is the sum of the legs of the positions and of the notes not yet
applied; its entries and basis are the legs' within 400 sompi of rounding, and its floors never below theirs;
what it owes is its claims' rests; the two counts of the level are its claims'; what it is owed is the claims to it, the
coins on the way and the notes not yet applied; it holds its floors, and uncalled what it owes too; its output is what
it holds and 1 KAS. Each close with no fee leg is counted again apart from the model. A withdrawal of the most is
followed by nine pairs of prices, and one sompi more is refused at the script. At the end everything is closed and paid,
nothing is stuck, and each owner takes all. No disagreement was found but one of rounding: a net that
splits a short leg leaves the basis a sompi low until a piece leaves.

## Attacked, held

- **Paying for another's position (r).** A take, a payer, a mark, a hand-over and an offer rebuild the reserve's state,
  hold its id to the position's or the note's, and count the inputs of the registry's id, so no second object rides.
- **Paid twice (r).** Keys are paid at four places an input, counted from the last output; orders at their own index.
- **A take without a match (r).** Every script that spends an order of the book counts its id's inputs.
- **A note read as a claim, or the other way (r).** The side's place and the claim's root keep them apart.
- **The owner's withdrawal (e, r).** It keeps the limit's worth of every short unit, options at their strike (K is held
  below the limit), and every fee's thirty days. The walk's prices found no debt beyond it.
- **Option rows (r).** The entry held to the strike's side is the same in the take, the holder's mark and the payer, and
  the premium is in the floor of all three.
- **The level (e, r).** It never fell in the walk, and floors were never touched.
- **Both sides behind (e, r).** The mark and its companion move the same gain, and give back together.
- **Overflow (r).** The payers' products stay within 64 bits for any amount of coins that exists.

## Not covered

- The walk has no option legs, no token legs, no parts or legs out of several legs, no ticket and no offer. Those rows
  were read only.
- Holding fees at the engine over at most a few hundred days, not at the 1,000 days' end.
- Masses and stacks were not measured again; the existing tests hold them.
- The tool's own handling of each finding, and `KobBid` beside a vault note.
