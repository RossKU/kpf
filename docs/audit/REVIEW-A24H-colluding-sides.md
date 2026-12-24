# Review A24H: one owner on both sides (25 December 2026)

**Scope.** One class over the library at `da118bb3`: the two keys of a position are one owner's, so no statement on it is
disputed. What of the state such a statement writes is checked by nobody, and what of others can it reach? Every script of
`contracts/` and `contracts/committee/` that writes an object was read; `contracts/legacy/` was not. No script and no tool
code is changed. A24G-1 (the token leg's vault) and the findings of A24E and A24F are known and not counted again.

**(e)** shown at the engine, `crates/kpf-protocol/tests/auditA24H_colluding.rs`; **(r)** by reading. Bytes of a fix are
estimates: nothing was compiled.

## Verdict

**The class is not closed by the fix of A24G-1. Two more doors lead out of it.** The sort's out takes a stranger's side into
a position whose leg a lie wrote (A24H-2, critical), and a reserve counts a note's ask, of any size, among what it owes to
others (A24H-1, high). Everything else a colluding pair writes stays its own: the roots of the 249 form, notes, tickets, orders,
claims, fees and committees held.

| # | Severity | Shown | Who, with what keys | It costs them | The loss |
|---|---|---|---|---|---|
| **A24H-2** | **critical** | e; the loop r | anyone, two keys of its own, against a participant it is matched with in the plain way | fees; the bonds come back | the stranger's whole margin of a one-leg position of 183 bytes whose order carried the mark (the tool's default) |
| **A24H-1** | **high** | e | the owner of a reserve, with a second key of its own | fees; the bond comes back; what is left of its own coins in the reserve waits too | every other side facing that reserve that is due a gain: all of it, its floor too (which promise P1 says nothing takes), held for as long as the owner's second key likes |
| **A24H-3** | low | e | anyone, two keys of its own | fees | a side bought through a tool that does not read the other margin; KPF's own refuses to read the position |
| **A24H-4** | low (outside the class) | e | anyone, once a ticket's trigger holds | nothing: the ticket's fee is theirs | legs closed that the ticket does not name, at a fair price |

## A24H-2 (critical): the sort's out puts a stranger into a position no reader opens

**Where.** `KpfBiOut`. Of P's leg `lp` it holds bytes 0..84 to Q's, and the size, the direction and the entry. It does not hold
the three push bytes at 84, 93 and 102. R, the position of X and Y, keeps P's fixed part. P's root is a stater's word
(`KpfBiState`, a withdrawal: `row.slice(80, 112)`), judged only where somebody disputes.

**Why it matters.** The scripts read the numbers and pass over the push bytes. Every reader of the tool refuses such a leg
(`thin::leg_read`), so R is rebuilt by no loop, no file of it is read, and the builder of an answer writes the leg with its
right bytes, which hash to nothing on the chain.

**The path** (`auditA24H_2_an_out_puts_a_stranger_into_a_position_no_reader_opens`):

1. K and X are one owner. K is long 10 at 10.00 against X in P, and short 10 at 10.02 against Y in Q. Y is honest: K took its
   order, or Y took K's. Both positions carry the mark.
2. X states a withdrawal of 0.1 KAS from P, every number true but the root: the leg with `0x09` for `0x08` at 84. Nobody
   disputes, and it is applied.
3. K, alone, signs the out. Y stands in R against X. Y is not asked and need not be: at every price it is due what it was.
4. X closes its side of R at 9.00 while the market is at 10. This tool cannot dispute it (whoever writes its own transactions
   can). A dispute period later Y's 9.8 KAS are X's, and Y is paid nothing.

**Cost.** Fees, and 2,700 DAA (four minutes and a half) between step 2 and step 4 (X's own side time). The bonds and the margins come back.
**Who.** Every participant with a one-leg position of 183 bytes without a holding fee that carries the mark. **By reading**: that
Y's loop only alarms (`bwatch.rs`, `made_of`: "not rebuilt from what the transaction shows"); the loops were not run.

**A second way to the same** (`auditA24H_2_an_out_carries_an_ask_below_nothing`): the out holds X's ask of the other side to be no
more than a bound, not to be nothing or more. An ask below nothing, which the lie of A24H-3 writes, is carried into R, and
`Bilateral::check` refuses to read it. (The test gives P that ask; the lie that writes it is A24H-3's own test.)

**The fix**, in `KpfBiOut`, some 45 bytes:

    require(byte[](lp).slice(84, 85) + byte[](lp).slice(93, 94) + byte[](lp).slice(102, 103) == byte[](0x080808));
    require(iAt(m1, 130 - 9 * kp) >= 0);

Until it is there, `--market-only` orders (no mark) keep a participant out of its reach: Y then signs the out, and its tool
reads R before it does. The tool alone cannot close it for a marked position. That a reader should follow any leg the scripts follow
is worth its own line in the tool, as a second wall.

## A24H-1 (high): a note of 2^63 - 1 keeps every other side from its floor

**Where.** What a close asks of a reserve is the stater's word: `asked >= 0` and no more (`KpfBiStateBehind`,
`KpfBiStateLegsBehind`, `KpfBiStateTokenBehind`; in `KpfBiStateOptionBehind` it is the row's gain). The bond counts no ask of the
stater's own reserve. The payers (`KpfResApplyLeftBilateral` and its four twins) add what is not paid to `owed`, and compute
`held - owed - asked - fl` before anything else. A number past 64 bits fails the script.

**The path** (`auditA24H_1_a_note_past_64_bits_keeps_another_side_from_its_floor`):

1. R, B's, holds 300 KAS behind 10 short against A. B's second key C enters 20 against R.
2. B states the close of its side against C at a true price, and a note that asks 2^63 - 1 sompi. The bond is 2 KAS. Nobody disputes.
3. The note is applied: C has its floor, R is called and owes the rest.
4. A closes at 14, due 40 KAS. Its margin comes back, but its note is taken by no script ("Sum exceeds 64-bit signed integer
   range"). It is not paid its floor of 5 KAS and has no claim.

| The note asks | A, due 40, is paid | C is paid | R holds after |
|---|---|---|---|
| 2^62 | 40.0 (its floor of 5 at once, 35 as a claim) | 261.6 | 0 |
| 2^63 - 1 | **nothing** | 200.5 | 100.3 |

So it takes no more for the liar than the known gift does; it withholds. A's note can be applied again once C's key signs its claim
off (r), so what A is due is a hostage, against about 100 KAS of B's own that wait with it.

**What is known and what is not.** That an owner can give away what its reserve holds free is known and written
(`DESIGN-RESERVE-SOUND.md`, 9). That the floor of another's leg can be kept from it is not: P1 says "nothing the owner signs, no
other leg's note, no lie on another position, no call ... takes it". Review A24C passed the payers' products "for any amount of coins that exists"; an ask is no amount of coins. With both sides behind, the
other side's note keeps its leg, too, in the honest reserve it faces R from (r).

**The fix.** (1) In each payer an ask is no more than its legs can owe: `asked <= 6 x` the legs' worth at their markets' limits (a
gain is at most one, a fee of 1,000 days at a 200th of the limit a day at most five); some 35 bytes a payer. A note past it is not
applied, and its leg stays in the liar's own reserve. (2) In `KpfResTakeLeg` and `KpfResTakeOption`, `owed + 6 x` the rows' gross
at their limits is at most 2^62: some 45 bytes each. (1) alone is not enough: liars' markets with a high limit add up.

## A24H-3 (low): a margin with no coins behind it

`KpfBiState`, `KpfBiStateTokenWithdraw`, `KpfBiStateBehind` and `KpfBiStateLegsBehind` scale a cut by `(N - w) / N`, `N` the notional
the last row says and `w` the piece. `KpfBiStateOption` holds `w <= n`; the other four do not. With `w` above `N` the payment `f` to
the other side is more than its margin. The test ends with A's margin 100 KAS, B's below nothing and 0.2 KAS of coins, and the two
asks below nothing. The scripts that move a side hold the coins to the **sum** of the margins, so
`KpfOfferTakeBilateral` sells A's side for 100 KAS. The tool refuses to read a margin below nothing, and an honest reader sees
the coins; so it is low by itself, but it is what writes the ask of A24H-2's second way.
**Fix**: `require(n > 0); require(w <= n);` in the four, about 8 bytes each.

## A24H-4 (low): a ticket of one leg closes several, 249 bytes

`KpfBiStateBehind` takes `form` of any length and says that "of any other length the form hashes to no fixed part". One does: the
fixed part of several legs is the terms, the root and `push8(34)`, so a form of 131 bytes opens it. Its ticket's close asks no count
of legs (`KpfBiState` asks 1, `KpfBiStateLegsBehind` more than 4 or both sides behind). So a stranger closes both legs through a
ticket on one, for its fee, and the end is RIGHT. This is A24B-2 on the 249 form. **Fix**: `require(form.length == 122);`, 4 bytes.

## Step 1: what is a caller's word

"Script": the script that writes it holds it. "Apply": another script holds it before it takes effect. "Dispute": nobody else
does. Keys, reserves' ids, births, periods and the other side's time are copied from the state shown everywhere, and are left out.

| Script (all its parts) | Field from words | Held by |
|---|---|---|
| `KpfOrderPlace`, `KpfOfferPlaceBilateral`, `KpfResOpenBilateral` | an order, a ticket, an offered side; a reserve's owner, coins, periods | Script (ranges, the owner's signature); the hashes of the terms and `h` name nothing until a match or a taking opens them |
| `KpfOrderMatch`, `...Option`, `...Behind`, `...BehindOption` | size and price | Script (both orders) |
| `KpfResTakeLeg`, `KpfResTakeOption` | the row, the opening's seed, the position | Script (the id's hash; the output of the match) |
| `KpfBiState` withdraw, cut, ticket's cut | the root after (the last row's second chain) | **Dispute** |
| | A's gain, moved between the two margins | **Dispute**; the sum is kept |
| | `N` and the scale, so both asks and `f` | **Dispute**; `w <= N` not held (A24H-3) |
| | the count, the stater's time, what is held, payees | Script |
| `KpfBiState` close, liquidation | up to four payments, to any keys | **Dispute**; their sum within the coins |
| `KpfBiStateOption` | as `KpfBiState`; the base after | **Dispute**; `w <= N` held |
| `KpfBiStateTokenWithdraw` | the root after (A24G-1), gain, `N` | **Dispute** |
| | the units `v` of a part note | **Dispute**; below the leg's units, of the own leg |
| `KpfBiStateToken`, `...TokenBehind` | the units `u` of the vault note; payments | **Dispute**; within the own leg's units; the note's leg and keys Script |
| | (`Behind`) `asked` | **Dispute** (A24H-1) |
| `KpfBiStateBehind`, `...LegsBehind`: mark, part, step, leg out | root after, gain | Apply (each leg's chain and gain computed again) |
| | `N`, so the asks and `f` | **Dispute** (A24H-3) |
| the same: close, liquidation | `asked`; what the note holds; the side's due | **Dispute** (A24H-1); the note's reserve, root, side, payee, key Script |
| `KpfBiStateOptionBehind` | held: the writer's margin and `f`, the scaled base and asks | **Dispute**; the leg Script |
| | written: the mark's gain and root | Apply |
| | written: the close's `asked` | **Dispute** (A24H-1) |
| `KpfBiStateNoPrice`, `...Behind`, `...OptionBehind` | that no price came | **Dispute** (an answer); every output Script |
| `KpfStmtDisputePoint`, `KpfStmtHold`, the answers | the keys paid back or rewarded; F | Script (the sender's own bond) |
| | the leg opened by an answer | Script (the row's chain) |
| `KpfStmtApply`, `KpfStmtVoid`, `KpfBiGiveBackBehind` | none: the statement's hash names all | Script |
| `KpfBiApplyWithdrawBehind`, `...LegsBehind`, `...OptionBehind`, `KpfResSettleBilateral` | the row's place | Script (the row's head) |
| `KpfBiDeposit`, `...Behind`, `KpfBackedDeposit` | the amount | Script (the coins) |
| `KpfBiDepositToken`, `...Behind` | the token leg | Script (the vault's id born here, both signatures) |
| `KpfBiCloseBoth`, `...Behind` | payments of both signers | their signatures; the note asks nothing |
| `KpfBiHandOver`, `...Behind`, `KpfOfferTakeBilateral`, `KpfOfferTakeBehind` | the newcomer, its margin | its signature; the coins hold the margins' sum |
| `KpfBiMerge` and its twins, `KpfBiNet` and its twins | the entry of legs joined | Script; both positions of the same two keys |
| `KpfBiOut` | none said; **copies P's fixed part, ask, margin and time beside a stranger** | the numbers Script; push bytes and the ask's sign by nobody (A24H-2) |
| `KpfBiPayVaultNote` | none: the leg by the note's hash and the vault's id | Script |
| the five payers `KpfResApplyLeft...` | none; **`asked` is the note's word** | not bounded (A24H-1) |
| `KpfResCallPayBilateral`, `KpfResWithdrawBilateral` | the amount withdrawn | Script |
| `KpfPriceWrite`, `KpfPriceWriteExpiry`, `KpfPriceCite`, `KpfDayTable`, `KpfEpochTable` | price, time, band | Script (a quorum's signatures); under the id of the committee named |
| committee, exit, charge, seal, record | the member's own key and stake, a charge | Script (review A24D) |
| `KpfFeeSweep`, `KpfFeePay`, `KpfLibCopy` | how many copies; who pays | Script |

## Step 2: where an undisputed lie goes next

Both keys are the liar's; the committee is honest, or the liar's own in the same registry.

| Reached for | What stops it |
|---|---|
| **Another's vault** | A24G-1's fix: the root after is of the own token leg. Then: a vault's id is in the leg, `KpfBiDepositToken` recomputes it from the outpoint it is born of, so no two legs name one vault; the vault notes of tags 36 and 40 are written of the own leg alone, `u` and `v` within its units. An unmarked root may hold any 144 bytes of a token leg, but no script marks a root without a vault born with it |
| **Rows and floors of a reserve** | A position names a reserve only through a take, which asks the owner's own order (`KpfResTakeLeg`). After it the root of the 249 form is no stater's word: the applies compute every chain again, the options' step computes it from the leg shown, the nets from the legs shown, the merges fold both. So a note takes out of the rows what a take put in |
| **What a reserve owes** | **Not stopped: A24H-1.** Below 64 bits, the known gift of free coins |
| **Another's reserve** | Only as the other side of the position, whose key is then honest |
| **What a reserve is owed (85)** | Moved by payers' notes alone, by what they counted; a lie moves it between two reserves of the liar's |
| **Claims of others** | A claim's root is written by a payer; the end note of a leg is not read as one (`claimRoot`). A sweep by age shows the payee's own claim |
| **Another's ticket or offered side** | Its note holds the key, birth and time of the side; the key is copied by every statement, so a position of two liars' keys never has it |
| **A stranger's side** | `KpfBiOut` alone moves a key that does not sign: **A24H-2**. Its margins, bound of the leg, entry, cooldowns and the ceiling of the ask held |
| **A buyer of a side** | It signs, and its tool reads the state: A24H-3. An odd leg or count is not read. The vault is looked up at the node |
| **The committee's income, the library's copies** | Every script holds its copy and the fee; a pool is of one committee's id. A liar's committee prices the legs that name it and no other: every answer reads the leg's own |
| **A committee's record, a hold** | `KpfStmtHold.void` opens a row of the statement held, so a liar's record voids statements on its own legs |
| **KOB's orders, an executor's fee, a bond** | `alone`: no other script stands beside a payment (the open remarks on it are A24F's) |

**Two positions of one leg's bytes** (same keys, legs and times; r): their notes on a reserve may have one hash. Each is spent once
and takes one leg out of the row, and the row holds the sum, so the order does not matter. **Objects born outside the opening
scripts**: whoever writes `KpfObject` with any state has it under an id of its own; every script asks the registry's id of the note, the
reserve and the ticket. A forged vault under a forged id is named by no leg.

## Step 4: the rule

> **What an undisputed statement writes reaches only the coins its position held, its own vault and what the reserve behind it
> holds free. Any script that puts a word of it into a state another key depends on, or into a number another's payment is
> computed with, checks that word itself.**

How it is kept: *(a)* the scripts that ask both sides' keys, or only the same two keys' positions (closes, merges, nets, additions,
token deposits), need nothing. *(b)* The marks' applies keep it by computing the state again. *(c)* `KpfBiPayVaultNote` keeps it
once A24G-1 is fixed. *(d)* `KpfBiOut` breaks it by three bytes and a sign. *(e)* The payers break it by a sum.

**A cheap rule for the class.** The root is the one word that keeps coming back. The 183 form can keep it as the 249 form does, without
showing the legs at each statement: at a withdrawal nothing is cut and every leg goes on at a new entry, so the root cannot be computed
from the old one. So the place to hold it is where it leaves the two keys: there is one such script today, `KpfBiOut`. A rule for new
scripts follows: **one that writes a key into a state without its signature shows every leg of it and holds each byte.** Binding a vault
or a note to its position in place of a leg's hash (the position has no lasting name; its two births, 18 bytes, change at a merge) costs
more than the 60 bytes of A24G-1's fix and closes no more.

## Not covered

The loops and commands were read, not run, and nothing was seen on a node. A24H-1 was run on `KpfResApplyLeftBilateral`; its four twins
and the case with both sides behind were read. The option forms were read and not attacked at the engine. No walk was
written: the enumeration is by reading, and rests on the scripts' texts, not on their compiled bytes. The fixes were not compiled. The
work in progress on A24E, A24F and A24G-1 was not seen; a fix of A24G-1 that also writes the 0.1 KAS rule of A24G-2 changes nothing here.

## Fixed (25 December 2026)

Decisions 430 to 434 of `docs/DESIGN-RESERVE-SOUND.md`. The sections above are the review as it was written; its tests keep
their attacks and show them refused. Run on the scripts as they were, all six of `auditA24H_colluding.rs` fail, each at its
hole.

| # | What holds it now | Differs from the review's proposal |
|---|---|---|
| A24H-2 | `KpfBiOut`: the push bytes at 84, 93 and 102 of P's leg; X's ask and Y's piece nothing or more | Y's ask too: where Q is the liar's, X is the stranger |
| A24H-1 | the five payers cut an ask to what the legs can come to; the two takes bound the sum | cut, not refused: a refused note would leave its leg in the reserve for good |
| A24H-3 | `n > 0` and `w <= n` in `KpfBiState`, `...Behind`, `...LegsBehind`, `...TokenWithdraw`, and in the two of options | the options' two too |
| A24H-4 | `KpfBiStateBehind`: a form of 122 bytes | |

**Every byte that enters R, the stranger's position.** X's and Y's are the two sides; either of P and Q may be a liar's.

| Bytes of R | From | Checked, or harmless to the stranger |
|---|---|---|
| the terms (90) | P's, shown once | hashed into both states: Q's too, which the stranger guards |
| the leg 0..84: market, committee, scale, limit, their pushes | P's | equal to Q's |
| the leg's pushes at 84, 93, 102 | P's | `0x08` (new) |
| the size, direction, entry | P's | above nothing and at most Q's units, within the leg's bound; 1 or 2 and opposite; above nothing and at most the limit, the change of entry paid in margin (`diff`) |
| the keys and their pushes | X's of P, Y's of Q | copied by every statement; no script writes a moving part without the pushes |
| both margins, the position cooldown, the count | written | held to R's coins and to the pot rule; the later of both, which K's own signature waited for; 1 or 1,001 |
| 93..120: max delay, dispute period, bond rate | P's | equal to Q's |
| X's ask of the other side (9) | P's | nothing or more (new), at most the ceiling at Y's own entry |
| Y's ask | the piece of Q's, written | the same (new) |
| both births (18) | P's and Q's | any 8 bytes are a birth: they choose which ticket fits, and a ticket holds its own side's key |
| both side times (18) | P's and Q's | each binds its own side alone; a statement writes at most its own time and a fixed wait more |

**What is left of Q** (Q'): the same two keys as Q, so nothing of P enters it but the size `u`, held above. Its margins and asks are
Q's less the pieces, its births, times and count Q's.

**Every other place where a key that did not sign enters or stays.** A side enters a position in a match (its owner signed the
order), a hand-over or a taking (it signs), and `KpfBiOut`. It stays, unasked: in the merges, the nets and `KpfBiMergeOption`'s
drop (positions of the same two keys, each guarded by it); in an addition and a deposit of coins (margin and the position
cooldown); in a hand-over and a taking of the other side (the other key, margin and time alone change, and no reserve does without
its signature); in every end of a statement (the state its statement bound); and in a reserve, whose rows hold what the takes
put there. Only the out sets a key beside a state it had no part in.

**Sums past 64 bits, searched again** in the payers, the takes, the nets, `KpfResCallPayBilateral`, `back`, the withdrawal, the
settle and the applies of a mark (r). An owner's or a stranger's word reaches them as an ask (closed), a size, an entry or a fee
(the match's bounds), or coins (as many as there are). `owed`, what is owed to a reserve (85), the asks counted whole (45) and the
basis are sums of asks and entries: the takes' bound holds them. A price stated in a mark is held to no limit: past 64 bits its
apply fails, and `KpfBiGiveBackBehind`, which computes nothing, gives the position back. A colluding pair can move the entries of a row far
past the limit by true coins that go round; to bring another's note near 64 bits its reserve would have to hold floors of
some 2.5 billion KAS. Not closed.

**Tests.** `auditA24H_colluding.rs`: the six, each with a control that is taken. The ask below nothing runs from the lie to the out:
on the old scripts both steps are taken. `a24h/liars.rs` (in `auditA24C_reserves.rs`): two lies of 2^63 - 1, 2^62 and a million KAS
on one reserve, then an honest close, by every payer: one leg either way, two, three, one with a fee, several with a fee, both
sides behind, options. The floors are paid at once and all the rest is a claim. The takes' bound is exact at the engine.
`ask_most` against 400,000 closes and nets at the extremes, counted in 128 bits: the most asked is the bound itself, never more.
The walk of the 249 form with liars who own both sides: ten walks of 120
acts with options and tokens, 101 lies on futures and 4 on written options, 35 reserves called by a futures note, 54 honest asks
of a called reserve, none cut; every position and every note ended.

**The second wall.** Where the loop reads a transaction that spent a position, a statement or a note of its own key and cannot
rebuild what it made, the alarm begins "UNWATCHED, ACT NOW" and says what to do. No test runs it.

**Bytes.** Before the fixes (with those of A24F) and after; `KpfBiStateTokenWithdraw` with those of A24G too.

| Script | Before | After |
|---|---|---|
| `KpfBiOut` | 2,171 | 2,227 |
| `KpfResTakeLeg`, `KpfResTakeOption` | 2,408, 2,165 | 2,562, 2,317 |
| `KpfResApplyLeftOneLeg`, `...NoLeg`, `...TwoLegs`, `...MoreLegs` | 2,465, 1,248, 2,854, 4,306 | 2,517, 1,252, 2,941, 4,573 |
| `KpfResApplyLeftFeeOneLeg`, `...FeeLegs`, `...OptionBilateral` | 2,604, 4,982, 2,279 | 2,649, 5,297, 2,324 |
| `KpfBiStateBehind`: mark, close, ticket's mark, ticket's close | 1,838, 1,511, 2,364, 2,080 | 1,849, 1,515, 2,375, 2,084 |
| `KpfBiStateCut`, `...TicketCut`, `...MarkLegsBehind`, `...TicketLegsBehind`, `...ChangeHeldOption` | 1,751, 2,202, 1,963, 2,972, 2,105 | 7 more each |
| `KpfBiStateWithdrawOption`, `...TicketOption` | 1,753, 2,447 | 4 more each |
| `KpfBiStateTokenTake`, `...TokenCut` | 1,379, 1,793 | 1,434, 1,871 |

A match beside a take is 154 bytes and 154 grams more (8,755 bytes, 12,555 of compute mass). The deepest stack the tests asked, of
244, is as it was for the payers (44, 47, 46), `KpfResTakeLeg` (38) and the state scripts (53 at the most); `KpfResTakeOption` 35 to 36,
the options' payer 44 to 42. `KpfBiOut` asks 49 now; it was not measured before. The library stays at 132 names.

**Run.** All of `kpf-protocol`: 1,190 tests, all pass, the tests of A24G among them. All of `kpf-cli`: 552 pass and one failed, the
recorded sizes of `size_v23_cli`; five sizes were raised by what the scripts grew, and it passes. `kpf-artifacts -- check`: the
pinned artifacts match a fresh compile.
