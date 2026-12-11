# Review IR8: rebuild D of the reserve, as built (7 December 2026)

**Scope.** Commit `362f527` (branch `par/ir8`): "Rebuild D of the reserve, built". Read: every script it changed
(`KpfResOpenBilateral`, `KpfResTakeLeg`, `KpfResTakeLegFee`, `KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`,
`KpfResApplyLeftFeeBilateral`, `KpfResCallPayBilateral`, `KpfResWithdrawBilateral`, `KpfBiCloseBothBehind`,
`KpfBiCloseBothLegsBehind`, `KpfBiHandOverBehind`, `KpfOfferTakeBehind`), the scripts of the 249 form that write a
note to a reserve (`KpfBiStateBehind`, `KpfBiAnswerCloseBehind`, `KpfBiNetBehind`, `KpfBiMergeBehind`,
`KpfBiMergeHoldingFeeBehind`), the 171 family's scripts of the same library that read the same reserve state
(`KpfBackedOpen`, `KpfBackedOpenLeg`, `KpfBackedDeposit`, `KpfResCallPay`, `KpfStmtState`), the model
(`crates/kpf-protocol/src/either.rs`: the floors, `apply_fees`, `share_of_claim`, `brought_back`, `reserve_of_parts`),
the builders (`either_build.rs`), the tool's readers of 36..69 (`either_cmds.rs`, `posobj.rs`), against
`docs/DESIGN-RESERVE-SOUND.md` (sections 4 and "As built, rebuild D"), `docs/audit/REVIEW-IR6-reserve-research.md`,
`docs/audit/REVIEW-IR7-reserve-design.md` and `docs/PRINCIPLES.md`, which holds over this page. Engine: the tests of
`crates/kpf-protocol/tests/auditIR8_rebuildD.rs`, through the rusty-kaspa engine as `auditIR7_rebuildD.rs` runs them.
No node, no testnet. Words as the design's: R a reserve, B its owner (a participant), a facing side, the floor, `F`,
`Eu`, `Cr`, `N`, `L` the level.

The promise under test: an honest facing side gets at least its floor whatever R's owner does. It holds on every path
found here. What fails is the call's rule beside it: each claim the lesser of its ask and one multiple of its floor,
never first come.

## Summary

| | Severity | One line | Shown |
|---|---|---|---|
| IR8-1 | high | `KpfResCallPayBilateral` does not check that `croot` is a claim's root: an end note of a leg (kind 33, its side 1 or 2) is paid by the call's pay as a claim counted whole, its whole ask at once, ahead of every claim; its legs never leave R and its floor never leaves `F`. In the test's book D (the owner's colluder) takes 86.1 KAS at once and A has 5 of 30; sized otherwise, the call ends early and anyone spends A's claim with nothing paid | engine |
| IR8-2 | low | The same for the counter claim of an aged sweep (`droot`, free since rebuild D): an end note of the payee reserve, shown as its claim, lets a claim to that payee be written off while a third reserve still owes R (the case review IR4-1 closed) | reading |
| IR8-3 | medium | The 171 family's `KpfBackedOpen` and `KpfBackedOpenLeg`, in the same library, take a reserve of this form: a reserve-backed position with a dispute period of nothing names R, and R's owner and a colluder write a leg into R's row with no floor in `F`, and the 171 time into 85..93, which this form reads as what R is owed | engine |

---

## IR8-1 (high): an end note paid as a claim

**Where.** `contracts/KpfResCallPayBilateral.sil` 165: the claim is held to its hash
`blake2b(i9(NOTE_TAG) + R's id + i9(NOTE_BEHIND) + p33(croot) + i9(paid) + p33(payee) + p33(key) + i9(amount))`, where
`croot` is an argument. Before rebuild D the same line hashed `p33(z32)` there (`362f527~1`, line 142), so only a note
with no leg could pass. Now nothing asks that `croot` is a claim's root (the model's `EitherNote::is_claim` reads its
last eight bytes as nothing; the script never does). An end note of R (written by `KpfBiStateBehind` through
`KpfStmtApply`, by `KpfBiAnswerCloseBehind`, or by `KpfBiNetBehind`) has the same layout: its root the legs' chain, its
side 1 or 2 at the place of `paid`, a key, and what it asks. Lines 187-189 read the chain's bytes 8..16 as the mark
"counted whole" (a hash's eight bytes, not nothing but once in 2^64), so the note is due `amount` whole (190), paid
`min(amount - side, held - F, owed - d1 - d2)` (201-204).

**What follows.**

- The note's holder takes what it asks at once, first come, up to all R holds beyond `F`, wherever R is called and
  owes at least that much in claims (`amount <= owed`, 163). Claims counted whole are then short (R holds nothing
  beyond `F` for them), and every claim's level falls.
- The note never reaches the payer, so its legs never leave R's rows and its floor never leaves `F`: R's rows never
  empty, `F` never resets, and the unsigned sweep (238: no row has a unit) is never allowed again.
- What it is paid enters `d1` (273) but its ask was never in `owed`: what was paid and written off then passes what R
  owes, and the call never ends at 277 (`==`). Chosen in size, the same payment can end the call early instead
  (`d1 + d2 == owed` with a claim still standing): R's `owed` is written nothing, and that claim is then "a claim of more
  than the reserve owes" to the payer's claim path (`KpfResApplyLeftBilateral.sil` 271-273): spent with nothing paid,
  by anyone (engine: the second test below).
- The floor promise holds: the part is taken from beyond `F`, and every open leg's floor is paid at once at its end.

**Numbers (m, `ir8_1_end_note_paid_as_a_claim`).** R 100 KAS (owner B). A long 10 at 10 (floor 5); C short 10 at 20 at
B's price (floor 10, `ir2_3`'s P1); D long 1 at 10 (floor 0.5). C closes at 10: 10 at once, a claim of 90 not counted
whole, R called. A closes at 13: 5 at once, a claim of 25 counted whole. D states a close at 100 (a lie its other side,
B, lets stand): its note asks 90. After C and A, R holds 86.6 (with the notes' coins) and owes 115.

| | D | A | R after |
|---|---|---|---|
| D's note through the payer (the model) | 0.5 at once, a claim of 89.5 not counted whole | 5 + 25 = **30** | |
| D's note shown to the call's pay (the engine) | **86.1 at once** (all R held beyond `F`) | 5 + 0 = **5** (its claim of 25 due nothing; ended by its key) | holds 0.5 (D's floor), 1 unit in its row, called for good: paid 86.1 and written off 115 of 115 owed |

The call ended early (m, `ir8_1_call_ended_early_and_a_claim_spent_by_anyone`): the same book, D's lie at 35 KAS and 2
sompi (it asks 25 KAS and 2 sompi). Its note is paid 25 KAS whole by the call's pay; C, the owner's colluder, ends its
claim by its key (58.19 at the level, the rest written off); paid and written off now equal the 115 R owes, so the call
ends and R owes nothing, with A's claim of 25 (counted whole) standing. Anyone applies it to the payer: spent, nothing
paid. A has 5 of 30; R holds 3.41 KAS and D's unit for good.

**Correction.** In `KpfResCallPayBilateral.pay`: `require(byte[](croot).slice(24, 32) == z8)` (as `is_claim` reads it),
and the same of `droot` (IR8-2): 2 x 13 bytes or so. Better, since a leg chain still ends in eight zero bytes once in 2^64
and a tag leaves no such chance: write a claim's root as a hash with a tag, `blake2b(i9(CLAIM_TAG) + i9(e) + i9(cap) +
i9(N))`, show the three numbers to the payers and the call's pay, and recompute it (about 40 bytes in each of the four
scripts). The model's `share_of_claim` already refuses a note that is not a claim, so the builders follow; add a test
that shows an end note refused at the script.

**As corrected** (7 December 2026; `docs/DESIGN-RESERVE-SOUND.md`, "As built, the corrections of review IR8"):
`KpfResCallPayBilateral` holds `croot` to a claim's (`claimRoot`: bytes 9..16 and 24..32 nothing, as a payer writes it;
a chain of legs is so once in 2^120, not 2^64), 3,095 to 3,148 bytes; `EitherNote::is_claim` reads the same. Both
books above refused at the engine; the payer's path pays A 30 and C and D the same multiple of their floors
(`ir8_1_end_note_refused_as_a_claim`, `ir8_1_call_not_ended_early_the_claim_paid`).

## IR8-2 (low): the counter claim of an aged sweep is not held to be a claim

**Where.** `KpfResCallPayBilateral.sil` 245: the payee's claim to R, shown at place 2 for a sweep at thirty days while
R is still owed (review IR4-1), is held to `blake2b(i9(NOTE_TAG) + p33(payee) + i9(NOTE_BEHIND) + p33(droot) +
i9(dpaid) + R's id + p33(dkey) + i9(damount))`, `droot` an argument since rebuild D (before: `p33(z32)`).

**Path (reading).** R_A is called and owes a claim X to R_B whose part is below a note's least; R_A is owed by a third
reserve R_C (85 above nothing). IR4-1's rule keeps X until R_C pays, since R_C's coins raise X's level. With `droot`
free, an end note of R_B whose payee is R_A (both sides behind; R_B owes R_A on it, not yet applied), its rest
`damount - dpaid` at least what R_A is owed, passes as "R_B's claim to R_A". X is written off thirty days after nothing
moved, before R_C pays; what R_C pays then goes to R_A's other claims or, at the call's end, to its owner. Needs both
notes and R_A untouched thirty days.

**Correction.** As IR8-1: the counter's root held to be a claim's.

**As corrected** (7 December 2026): `droot` held by the same `claimRoot`, in the same 3,148 bytes. An end note of the
payee shown at place 2 refused at the engine; the payee's real claim still lets the claim be swept at thirty days
(`ir8_2_an_end_note_refused_as_the_counter_claim`).

## IR8-3 (medium): the 171 family's opening of a leg takes a reserve of this form

**Where.** The library of a bilateral registry holds the 171 family's 75 scripts beside the 28 of this form
(`bilateral_build::bilateral_lib_names`). A reserve of this form has the 171 reserve's state layout, no second key and
a dispute period of nothing.

- `KpfBackedOpen.sil` 121-122: a reserve-backed position names a reserve by `blake2b(seed + committee + terms +
  mv[93..120])`, its max delay, dispute period and bond rate. Nothing asks the dispute period to be above nothing
  (`KpfStmtState.sil` 190-192 asks 600 DAA of what a statement is stated on; this opening states nothing). A position
  with a dispute period of nothing and R's seed, committee and terms names R.
- `KpfBackedOpenLeg.sil` 147-153: it reads R by the same hash, asks no second key, not called and nothing owed, and no
  dispute period. Both keys sign: the position's side A and its side B, R's owner. It writes the leg into R's row under
  the 171 gate of that row alone (315-340), the ledger's 9..69 copied (346: `F` as it was), and the 171 time
  `t0 + max delay` at R's 85..93 (352-360), which this form reads as what other reserves owe R (`owedTo`).

**Numbers (m, `ir8_3_a_171_leg_enters_a_reserve_of_this_form_with_no_floor`).** R 100 KAS, opened by
`KpfResOpenBilateral`. `KpfBackedOpen` opens a position of A and B (R's owner) naming R, dispute period 0: taken.
`KpfBackedOpenLeg` writes A long 10 at 10 into R: taken. R then keeps 10 units in its row, `F` 0 (rebuild D's take adds
5 KAS for the same leg), and its count of what it is owed reads the 171 time (6,600).

**What follows.** `F` is no longer the floors of R's open legs. While that leg stands R's rows never empty, so `F`
never resets and no claim of a call of R is ever swept unsigned (the claims to keys are ended by their keys; a claim to
a reserve whose part is below a note's least has no key and waits for good, and R stays called). A positive count of
what R is owed also blocks the unsigned sweep of every claim to a key (`KpfResCallPayBilateral.sil` 240-241). The
leg's way out is the 171 family's (its kind-10 statement voided, cancelled or applied, then the 171 position's notes
and payers, which read R's 18..27 as `owed2` and pay with no regard to `F`): not traced here, so whether a coin can
leave R through `F` this way is open (reading). The facing sides of rebuild D's own legs keep their floors in `F`
unless such a payer runs.

**Correction.** Close the door at the reserve, where every script of the 171 family reads it: in `KpfBackedOpen`,
`require(mv.slice(103, 111) != z8)` (a reserve-backed position is answered by statements, which ask 600 DAA), and the same test of `sm.slice(103, 111)` in `KpfBackedOpenLeg` and `KpfBackedOpenLegOption` (about 12 bytes
each). Then run every 171 script of the library on a reserve of this form in one test, as review T39-5 did for
`KpfBackedDeposit`, and list the ones that still take it.

**As corrected** (7 December 2026): `KpfBackedOpen` refuses a dispute period of nothing (684 to 697 bytes);
`KpfBackedOpenLeg` and `KpfBackedOpenLegOption` refuse a reserve whose dispute period is nothing (3,342 to 3,355; 4,421
to 4,434), the builders too. Both doors refused at the engine; a reserve of `KpfResOpen` (600 DAA) still opens a
position and takes its leg (`ir8_3_a_171_position_and_leg_refused_on_a_reserve_of_this_form`,
`ir8_3_a_171_reserve_still_opens_a_position_and_a_leg`). The exit, traced (reading): before this, a coin could leave R
through `F`. The kind-10 statement on a position of a dispute period of nothing stood at once (`KpfStmtApply` asks
`ageb` of the period), undisputed, and its first output writes any state under the registry's id: a ledger note of tag
6 of the 171 leg asking all R holds, which `KpfResApplyLeft` pays `min(ask, held)` with no regard to `F`, or a note
of this form of an honest side's leg, whose floor the payer pays at once out of `F`. The id of a position holds its
periods, so no position of 171 bytes names R now. The other 171 scripts were read, not run, on such a reserve: those
of option rows and expiries ask a path to a tree root at 36..69, which R's level root is not; `KpfStmtState` asks
600 DAA; the payers, voids, IOUs, marks and calls of the 171 family ask an object only a 171 position or statement of R
writes. `KpfBackedDeposit` still takes it, as designed (the owner's addition; review T39-5).

---

## Checked, no finding

- **`F` drifts neither way on the 249 form's own paths.** A take adds `up(w, f) + b`; every payer takes off
  `down(w, f) + b` of the same leg, read from the note whose legs are the position's (merges keep each leg's size and
  entry and turn only its direction, the fee kept so the same key pays: `KpfBiMergeHoldingFeeBehind.sil` 24-26, 219-220;
  a net's two pieces each round down, so their floors with the rest's are at most the leg's). The terms' maintenance is
  read from the reserve's 90 bytes, held to R's id at the take (`KpfResTakeLeg.sil` 114, 134) and to its state at the
  payer. The fee's thirty days: the take's `(s == 1) == (fee > 0)` and the payer's `(longs == 1) == (f > 0)` agree,
  turned or not. Several markets: one `F`, each leg's floor its own. Paths that end a leg: a statement, a liquidation (an
  answer), a net, a close by both (asks 0, its floors released), a hand-over or an offer taken from a leaver behind
  (`KpfBiHandOverBehind.sil` 254-260, asking 0, the side that stays signing), the note forwarded to the other side's
  reserve (key nothing). Each releases the floors once; a note is spent once. A call's end and `back` leave `F` as it
  is. `F` is written nothing only where the ledger's gross is nothing, which the takes and payers keep equal to the
  rows' sum. With IR8-1 and IR8-3 closed this holds.
- **No owner makes another side's floor smaller.** A side's floor is of its own leg's size and entry, which nobody
  changes after entry; the owner's withdrawal keeps `max(keep, F)`; every coin out of R is from beyond `F` (the whole
  path, `held - owed - asked - F >= 0`; the claim paths, `held - F`; the call's pay, `held - F`) or a floor paid with
  its own leg. `held >= F` at every output. The owner's colluder can weigh its claim with floors the owner funds
  (hedged legs count their gross), and gets those floors back at once: this is the design's "gift through a floor"
  (`d_ten_sides_worst_case`), within the accepted worst case.
- **The level never falls** on the 249 form's own paths: a claim written moves its floor from `F` to `Eu` (or its ask,
  at most `L` times its floor, into `Cr`) and pays at most that floor; a leg leaving with nothing asked releases its
  floor; a key's end or a sweep moves at most `L` times the floor into `Cr`; `back` asks `held >= owed + F`. Counted
  claims stay payable: `held - F >= sum of their rests + L F`. Rounding (`lev`) only pays less, and `h <= o` in every
  valid state, so its two products stay within 64 bits (the model's 128-bit branch for `h > o` is never reached).
- **A claim at its final level, the thirty days.** With no row holding a unit `F` is nothing and no claim can be
  written; with nothing owed to R nothing comes in but the owner's addition (`KpfBackedDeposit`, which only raises
  every part). The age is each object's own (`KpfObject.sil` 42-47), so one touch of R restarts the thirty days.
- **Claims of earlier calls.** A claim is written only as R is called, so a claim standing while R is not called is one
  `back` counted whole (`Cr = owed`, its `N` below R's); the payer's claim path pays it whole while R is not called.
- **Readers of 36..69.** `reserve_of_parts` and `reserve_opened_of` read the 32 bytes as written; `posobj` writes a
  reserve whose root is not the option rows' constant with its root, and reads it back; `show` prints `Eu`, `Cr` and `N`
  only of this form. A reserve of a library before rebuild D is not spent by these scripts (each object is held to its
  library), so the constant never meets `Eu`'s reader on chain.
- **The model and the builders follow the scripts** in `apply_fees` (the whole test, the move rule beyond floors, the
  cap test's arguments, the claim's root), `share_of_claim` (the part, the sweep's conditions, the end), `brought_back`
  and `withdrawn`. Differences found: the model asks `is_claim` where the scripts do not (IR8-1, IR8-2).
- **A close by both** asks 0 (`KpfBiCloseBothBehind.sil` 115, `...LegsBehind` 116), and its note still releases the
  floors at the payer. **A newcomer behind** is refused (the branch gone from both scripts; `KpfResTakeHandOver` out of
  the library).
- **Stacks and masses.** Deepest stacks measured at the engine stay below 185 of 244 (IR7's `d_sizes_and_stacks`; here `KpfResTakeLeg` 163,
  `KpfResApplyLeftBilateral` 138); the largest script, `KpfResApplyLeftFeeBilateral`, 8,227 bytes; a match of two sides behind 62,056
  of 100,000 transient mass. Its six-leg note under a call was not built here.
- **Pins.** `cargo run -p kpf-artifacts --jobs 2 -- check`: "pinned artifacts match a fresh compile" (nothing here changes a script).

## Tests added

`crates/kpf-protocol/tests/auditIR8_rebuildD.rs` (entry `[[test]] auditIR8_rebuildD` in
`crates/kpf-protocol/Cargo.toml`), the helpers of `auditIR7_rebuildD.rs` copied. Each test passes where the attack
succeeds at the engine.

- `ir8_1_end_note_paid_as_a_claim`: IR8-1, the book above; the honest path in the model, the attack at the engine,
  A's end by its key, C's end, R called for good.
- `ir8_1_call_ended_early_and_a_claim_spent_by_anyone`: IR8-1, the call ended early by a payment sized to fill what R owes;
  A's claim counted whole then spent by the payer with nothing paid.
- `ir8_3_a_171_leg_enters_a_reserve_of_this_form_with_no_floor`: IR8-3, the 171 opening and entry taken at the engine.

Run: `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR8_rebuildD -- --nocapture`: 3 passed, 0 failed (about 20 s). Deepest stacks
measured here: `KpfResTakeLeg` 163, `KpfResApplyLeftBilateral` 138, `KpfOrderMatchBehind` 128 of 244.

**As corrected** (7 December 2026): the three tests are turned, each passing where the engine refuses the attack beside
the honest path it still takes: `ir8_1_end_note_refused_as_a_claim`, `ir8_1_call_not_ended_early_the_claim_paid`,
`ir8_3_a_171_position_and_leg_refused_on_a_reserve_of_this_form`; two are added, `ir8_2_an_end_note_refused_as_the_counter_claim`
and `ir8_3_a_171_reserve_still_opens_a_position_and_a_leg`. Run: 5 passed, 0 failed (about 25 s).
