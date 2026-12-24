# Review A24C: the reserves and the positions of 249 bytes (24 December 2026)

**Fixed the same day**: "The fixes, as built", below, with those of review A24B. The sections before it are the review as
it was written; its tests keep their attacks under the names the fixes' table gives.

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

## The fixes, as built (24 December 2026)

| Finding | What closes it | Tests |
|---|---|---|
| A24C-4 | A24C-F1: the fee of a ticket of a side behind is the ticket's own coins; no reserve pays one, at a part, a leg out or a close | `a24c_4_a_tickets_fee_is_the_tickets_own_coins`, `a24c_4_a_tickets_close_brings_the_reserve_all_it_won`, `a24c_4_a_failed_execution_costs_a_ticket_its_fee_once`; the walk |
| A24C-2 | A24C-F2: `open` compares the moving part whole with an empty reserve's | `a24c_2_a_reserve_is_opened_empty_byte_for_byte` (83 bytes, one by one) |
| A24C-1, A24B-1 | A24C-F3: each output of tokens at its object's place, and the vault note paid beside nothing but a plain coin | `a24c_1_a_vault_note_is_paid_alone`, `a24b_1_two_vault_notes_paid_by_one_output_refused`, `a24b_1_a_vault_note_fills_no_bid_of_its_owner` |
| A24C-3 | A24C-F4: `back` counts every claim whole after a part too | `a24c_3_a_solvent_reserve_pays_its_claims_whole_in_any_order`, `a24c_3_a_reserve_short_by_a_sompi_is_not_brought_back` |
| A24B-3 | A24C-F5: every script that pays a key that does not sign, at an output counted from the last, stands alone | `a24b_3_a_close_and_a_bids_refund_share_no_output`, `a24b_3_every_payment_counted_from_the_last_stands_alone`; `refused_beside_a_stranger`, below |
| A24B-2 | A24C-F6: a ticket closes a token position of one futures leg alone | `a24b_2_a_ticket_closes_a_token_position_of_its_one_leg_alone` |

### A24C-F1. A ticket's fee is its owner's own coins

**The review saw half of it.** A *close* through a ticket of a side behind paid its fee out of the end's note: what the
other side lost and the side's least, down to 0.2 KAS. So an owner whose reserve won on one leg took the winnings to a
key of its own, while the reserve owed others. With both sides behind the note's ask fell by the fee too.

**The rule.** The fee is paid out of the owner's own coins: its margin or its due where it is in the position, its
ticket's coins where it is behind. The statement of a ticket of a side behind holds the fee beside the position's coins
(`held` counts it), the ticket is written again that much less, and the end pays the stater out of it. The three applies
and the two close answers lost their fee; the end is any close's.

**A failed execution** (void, wrong, lapsed, given back) leaves the fee in the position, never the sender's. The next
execution takes what a position holds beyond its margins and its leasts before it takes of the ticket. So failures cost
a ticket one fee in all, and nobody drains a stop by failing it.

**Not on the 183 form, nor for a side in the position on the 249 form.** There the fee leaves the side's own margin or due,
which its own floor holds, and a failed execution moves nothing. To move it to the ticket would change three state
sources and seven ends, and would give those sides the cost of a failure they do not have (review IR14-1).

The tool's bound of 0.8 KAS on such a fee is gone; the bound of a late execution's cost stays.

### A24C-F2. An empty reserve, byte for byte

Its owner chooses its key, what it holds, its max delay and its bond rate. Every other byte of the 171 is compared. The
script is 25 bytes shorter.

### A24C-F3 and A24C-F5. One payment, one output

**The rule.** An output answers two payments only where two scripts ask it. So a script that pays a key that does not sign
takes no input it does not know: each is an object of its id, a copy of the library, a committee's note it holds to its
script (three scripts), or a plain coin of a key, the coins last and four at the most. The script counts the inputs of
the two ids and reads the length of the last ones' scripts (36 with its version: a key's; 37: a script's). This holds
against any covenant, not KOB's alone, and against KPF's own objects of another registry. **73 to 77 bytes a script**, 94
and 85 in the two that take a day note, 153 in `KpfStmtHold` (two entries). One script fewer: the vault note takes
exactly five inputs, and is 9 bytes shorter, as its two places are no more said.

**At the engine.** `OBuilt::refused_beside_a_stranger` makes the last coin of a transaction an output of a script that
anybody satisfies, under another covenant's id, changes nothing else, and asks that each of the 44 sources in it refuses.
Thirty test files run it on every transaction they take. Among them each of the 44 was refused so at least once, the
void's three payments and the thaw's one of `KpfStmtHold` too (asked again by review A24D).

**The cost.** Such an act shares its transaction with nothing else, and is funded by at most four coins of keys (the
tool's most already).

**The places** (all sources; "alone" is the rule above):

| Pays | Where | Held by |
|---|---|---|
| the 24 answers, `KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDisputePoint` (lapse, dismiss), `KpfStmtHold` (void, thaw), the three applies of a mark, `KpfBiGiveBackBehind` | from the last, 4 an object | alone |
| `KpfBiNet`, `KpfBiNetHoldingFee`, `KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind`, `KpfOfferTakeBilateral`, `KpfOfferTakeBehind` | the same | alone |
| `KpfResApplyLeft*` (4), `KpfResCallPayBilateral` | the same | alone |
| `KpfBiPayVaultNote` | the vault's place, then the note's | alone, five inputs |
| `KpfFeePay` | from output 3 | its four inputs are fixed (as before) |
| `KpfResWithdrawBilateral.withdraw` | from the last | the payee signs the whole transaction |
| `KpfOrderCancel`, `KpfOrderEndBehind`, `KpfOrderEndHeldOption`, `KpfOfferPlaceBilateral` (cancel, refund), what an order used up gives back in the matches | its own input's index | the index is one input's; no script here or of KOB's asks coins at another input's index (read) |
| `KpfBiDepositToken`, `KpfBiDepositTokenBehind` (`vo`, `co`, the sender's) | named by the sender | the vault's id is of that one output, and the tokens are that id's: no other script asks them |
| the committee's burns | from the last, by its own index | the index is one input's |

**KOB, by reading.** `KobAsk` pays its maker at its own index. `KobBid` delivers at its own index and refunds at
`outputs - 1 - self`. The router's intents pay coins at their own index and tokens at it and the next. So the refund is
the one that met a payment counted from the last, and the bid's delivery and the router's tokens the ones that could
meet a vault note's.

### A24C-F4. Every claim whole at once

**The choice.** The review's fix counts one claim whole, in `pay`, where the reserve is solvent at that moment. While it
stays solvent every claim is paid whole in any order. But a new note between two payments may end that, and then the
claim paid first has all and the other the level's part of what is left: first come. `back` has no such order: it
counts all claims of the call whole in one act.

**The conservation argument.** Let H be what the reserve holds, F its floors, and O what its claims are still owed: what
they ask, less what was paid and written off. `back` asks H - F >= O. Paying a claim p lowers H and O by p, so the test
stays true whatever the order, and the last claim leaves H - O. F is not touched, so every open leg keeps its floor.
After it the counts say so: 45 is O and what was paid, 37 is nothing, so the level of a later claim is over H - F - O,
what is left beyond the claims. That is what `back` did already where no part was paid; a part paid changes H and O alike.

**What it does not promise.** `back` counts the floors of the open legs and no gain of theirs, before these fixes as after.
So a leg that closes after it has its floor whole, and beyond that what the claims before it leave. A dispute can hold a
close back meanwhile: an answer RIGHT waits 1,200 DAA and a lapse 1,800 (decisions 352 and 353), at the cost of a bond
where the close is right. In `a24c_3_what_a_later_close_is_left_by_back` R holds 900 KAS and owes gains of 120 and 1,000:
the first has all of its 120 where it is counted whole before the other's note lands, and some 20 where it is not; the
other has its floor of 220 at once either way, and 781.6 against 881.6 in all. Until now one could keep a claim from being counted whole by paying it a part
first, which is the lock of A24C-3 seen from the other side; it held only while nobody brought the reserve back sooner,
which the claimant could do in the block of its own note. To count open legs at more than their floors needs their price,
and no script says one for a whole reserve. Nothing here has an age: no wait of a statement closes `back`, and what a
note that lands later adds to the debt is counted with it.

**What it writes.** Where nothing was paid: not called, as before. Where a part was: still called, because a claim paid in
part is read by `KpfResCallPayBilateral` alone; the last claim paid ends the call. It asks that some claim is not counted
whole yet, so that nobody writes the same again. 43 bytes.

### A24C-F6. A ticket of a token position

`KpfBiStateToken` takes a ticket where the position has one futures leg and the token leg. 15 bytes.

## The three searches

**1. What a reserve pays without a market price or an open race.** Every script that writes a reserve or a note to it was
read again.

- *Fees*: the ticket's, at a part and at a close (closed, F1). A holding fee is the resting order's number, which stood a
  minute in the clear, within 500 bp a day.
- *Premiums*: a written option's comes in, out of the match; its order stood in the clear.
- *Bonds*: the stater's coins, in and out of the statement; a reserve pays none.
- *Marks, parts, steps*: the gain at the committee's price; the amount is the position's. A step's fee goes to the
  reserve's owner's key, out of the other side's margin.
- *Notes*: a close asks the gain at a disputable price; a net the difference of two entries; a close by both, a
  hand-over and an offer taken ask nothing, the last two where the reserve keeps what a withdrawal keeps.
- *A close of no price* asks the holding fees and an option's premium back, computed whole, and only stands where the
  committee is silent.
- *Claims and give-backs*: a claim is paid its part to its own key; a give-back writes the reserve as it was.
- *Left as it is*: with a friend on the other side, a close by both may let a gain of the reserve go. No rule counts a
  reserve's gain for anybody (`DESIGN-RESERVE-SOUND.md`, 4.3), so nobody is promised it (CS31).

**2. What is born from numbers its maker shows.**

| Object | Born by | What holds its fields |
|---|---|---|
| a reserve | `KpfResOpenBilateral` | byte for byte but four of its owner's (F2). Its ten terms are in its id, and a take holds them to the orders' |
| an order | `KpfOrderPlace` | every number to a range, written again as numbers; the terms by their hash (whole where behind); the seed is free, and only names its birth |
| what rests of an order | the matches | computed from the order |
| a position | the four matches | the terms both orders' keys signed the hash of, ranges held again, all else computed. The terms' push bytes are as both signed them |
| a ticket, an offer | `KpfOfferPlaceBilateral` | numbers to ranges; `h` and `to` are free and fit a position or nothing |
| a statement | the state scripts | the position shown; `outs` rebuilt or answered; `said` held in length and push bytes, its rows answered |
| a dispute, a hold | `KpfStmtDisputePoint`, `KpfStmtHold` | the statement's hash; the key and the point are free, and a point of no row is answered wrong |
| a note, a claim | the applies, the nets, the payers | computed whole; a claim's root is told from a leg's chain by fifteen bytes of nothing |
| a vault, a vault note | the deposits, the ends | the vault's id recomputed, the token's program held to its template; the note computed |
| a price note | `KpfPriceWrite` | the attest beside it; the band may be written wider than the prices, which proves less both ways |
| an epoch table, a day table, a day note | `roll`, `attest` | the committee's own state and pinned templates (these were read less closely) |
| anything at all | a registry's or a library's genesis | **no script**: whoever makes a registry may write objects under it. The tool reads a registry from its genesis; a registry not checked is not to be faced |

**3. One payment a note**: the table of A24C-F3 and F5.

## Bytes

The library's 132 scripts: 336,826 bytes with the fixes of audit A24A, **340,910** with these (4,084 more, 1.2 %), still at 13
KAS a copy.

| Script | Before | After |
|---|---|---|
| `KpfResOpenBilateral` | 592 | 567 |
| `KpfBiPayVaultNote` | 819 | 810 |
| `KpfResWithdrawUncall` | 471 | 514 |
| `KpfBiStateToken` | 1,813 | 1,828 |
| `KpfBiStateTicketMarkBehind`, `KpfBiStateTicketCloseBehind`, `KpfBiStateTicketLegsBehind` | 2,257; 1,969; 2,848 | 2,362; 2,080; 2,963 |
| `KpfBiAnswerWithdrawBehind` | 2,572 | 2,692 |
| `KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind` | 2,260; 2,994 | 2,309; 3,043 |
| `KpfBiApplyWithdrawBehind`, `...TwoLegsBehind`, `...MoreLegsBehind` | 3,322; 4,915; 7,573 | 3,361; 4,956; 7,614 |
| `KpfResSettleBilateral` | 1,736 | 1,708 |
| `KpfStmtHold` | 1,925 | 2,078 |
| the other scripts that stand alone | | 73 to 77 more each, two of them 94 and 85 |

An answer, an apply or a claim's payment is 76 bytes and 76 grams heavier, 0.000076 KAS at the relay floor
(`docs/SIZE-V23.md`). A new library must be made: one written before keeps the holes.

## The walk, again

Parts and closes through a side's ticket by a stranger, with fees of 0.1 to 3.1 KAS, were added. What each execution takes of
the ticket and what the statement holds are counted apart, and at each apply the reserve moves by the leg's gain alone.
Eight seeds of 1,500 acts passed (184 s): 1,307 matches, 561 closes by one side and 158 by a ticket, 160 by both, 12
liquidations, 110 marks, 94 parts and 72 by a ticket (30 more given back), 393 merges, 153 nets, 929 notes, 42 calls,
160 shares, 24 reserves brought back. **No option leg and no token leg was added**: the options and the tokens of the 183
form have the walks of review A24B, and those of the 249 form have none.

**The whole workspace**, once after the last change of code, with the fixes of audits A24A and A24D merged: 234 suites, 1,960
passed, 0 failed, 0 ignored. The long walk above ran before that merge; at its 150 acts it is in the whole run. Nothing of
this has run on a node.
