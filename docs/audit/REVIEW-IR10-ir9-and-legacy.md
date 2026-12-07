# Review IR10: the corrections of review IR9, and the 171 family's move to legacy (7 December 2026)

**Scope.** Two changes on branch `par/ir10` (from `944c2ef`). (1) The corrections of review IR9, commit `8026c3f` (diff
`cd8412e..8026c3f`): `KpfOrderCancelBehind` (the firm order), `KpfResTakeLeg` and `KpfResTakeLegFee` (the counter
margin at the maintenance), the model (`either.rs`: `counter_margin_cap`, `firm_until`, `take_shortfall`), the builders
(`either_build.rs`: `cancel_behind`, `match_behind_fee_adding`), the tool (`either_cmds.rs`; the loop's job `take` in
`bwatch_either.rs`, `bwatch.rs`), against `docs/audit/REVIEW-IR9-exposure.md` and `docs/RESEARCH-RESERVE-EXPOSURE.md`
(sections 0 to 6, "As built, the exposure rule", "As built, the corrections of review IR9"). (2) The move of the 171-byte
family to `contracts/legacy/backed/`, commits `7d7015b` and `d383b23`, merge `944c2ef` (diff `68559d9..944c2ef` less
the part of (1)): every one of the 57 moved scripts read against the objects of the live forms, the live builders, the
183 and 249 libraries and their pins, the shared scripts kept live, the refusals at the command line, the tests moved
behind the feature `legacy`, and the documents. Nothing sent to a node. `docs/PRINCIPLES.md` holds over this page.

Marks: **(m)** measured by the test named; **(c)** computed here; **(e)** estimated; **(r)** by reading. Ten DAA a
second. Words as review IR9's: side A, side B; R a reserve and B its owner (a participant); C a participant acting with
B; D a stranger; the rest (600 DAA), the open time (600), the quiet (20), the firm time (1,200); the gift `G`.

**What holds.** Each IR9 finding is closed as its "As corrected" says, at the scripts where it is a script's (IR9-1, the
firm cancel and the counter margin; IR9-3, the shortfall brought), and at the loop where it is the tool's (Checked 1 to
6 below). What is new here: the jam that `QUIET` closes for R's output stays open through the library's copies, which
every take also spends (IR10-1); the firm order took away the only end an expiry had, and the facing loop still hides an
expired order (IR10-2); and the move to legacy left no live path into a moved script and no moved script able to touch a
live object (section "The 171 family's move").

## Summary

| | Severity | Shown | One line |
|---|---|---|---|
| IR10-1 | high | engine | The jam through the copy. Every match spends the registry's one copy of `KpfOrderMatchBehind` and a copy of `KpfResTakeLeg`. A copy spent a block before the rest's end (`KpfLibCopy`, which anyone may send) turns every take prepared on it into a double spend; C's match, built on the copy written again, lands at the rest's end. `QUIET` holds R's output only. `ir2_3`: C 71.6 (P4 96.52), A 30 (5.08), the ready stranger nothing |
| IR10-2 | medium | engine, CLI | An expired order behind a reserve ends nothing: the firm cancel took away the refund at the expiry, and no script refuses a match after it. The facing loop passes such an order over in silence from its expiry. An order that was no gift while open becomes one no loop takes once the market moves: matched 31,800 DAA after its expiry; a fee book's order matched a day after its expiry with two days of its fee due at its birth (T40-3, T41-8 back for orders behind a reserve) |
| IR10-3 | low | engine | A part filled starts the firm time again. An order of three positions' leasts, told firm two minutes, is held firm 2,420 DAA by two parts of one base unit each |
| IR10-4 | low | reading | What a take brings into a reserve can exceed the new leg's floor where the gate binds; the excess is the reserve's free coins. The loop counts it as spent (right); its line says "back with your floor when the leg ends", and the paper "up to the new leg's floor" |
| IR10-5 | low | reading | The library of the live forms still writes the 57 at its genesis. No hole (every script read against every live object), but a cost: 132 copies at 12 KAS (1,584 KAS) where 75 at 7 KAS (525) would do, about 1,059 KAS put away for good per library |
| IR10-6 | low | reading | The tool's words: `TOLD_FIRM` says an order behind a reserve is "refunded at its expiry", which the script no longer does; `TOLD_WAIT` says a part "waits again" but not that it is firm again |
| IR10-7 | medium | reading | `library copy` is refused as a command of the 171 family, but the live loop's own alarm names it as the remedy for a library of one copy of the dispute's script (review T37-2), it copied the live library's shared scripts before the move (`--lib-unchecked`), and it is the one way to the copies IR10-1 asks for |
| IR10-8 | low | reading | The tests moved behind the feature `legacy` do not pass with it: `either_engine` asks 122 names and the feature makes 148; `thin_model` holds every one of the 75 to be shared or moved, and the feature adds the thin family's 26 |
| IR10-9 | low | reading | The tool still reads the family: the committee's line counts the 171 reserves of `--dir` (`backed_gross_in`) and no 249 position or reserve; any file without a `bilateral` key is called "of the 171-byte family"; `generate_backed` compiles from the pinned kit, so a change of `KpfPriceCite` or `KpfFeePool` needs two writes |
| IR10-10 | low | reading | Documents: "`KpfRes*` without `Bilateral`" takes in the live `KpfResTakeLeg` and `KpfResTakeLegFee`; `docs/README.md` calls `ARCHITECTURE.md` the design that is built; the glossary keeps flags of the family unmarked |

---

## IR10-1 (high): the jam through the library's copy

**Path.** The exposure rule's condition 2 (paper, section 0, point 3, and the table of 5.3): "Otherwise B spends R just
before the rest ends and sends C's match built on R's new output: every other taker's match names the old output and
fails." `QUIET` closes it for R: a take spends R only where R's output stood 20 DAA unspent (`KpfResTakeLeg.sil`, "The
jam"). But a match spends two more outputs that every rival's match names: the copy of `KpfOrderMatchBehind` that runs
it and the copy of `KpfResTakeLeg` that runs the take (each `goesOn()`: the copy is an input, written again with the
oracle fee; `KpfOrderMatchBehind.sil` 96-103, `KpfResTakeLeg.sil` 86-93). The library of the live forms writes one copy
of the match and two of the take (`bilateral_lib_genesis_of`, `copies` 1; the CLI's `library create --form bilateral`
writes one). Nothing asks a copy to be quiet, and anyone may spend one: `KpfLibCopy.copy` spends any copy and writes it
again beside a copy more, with no key and no object (`KpfLibCopy.sil`, `copy`); any match of the registry does too.

So C (or B) sends a spend of the match's copy just before the rest's end, and C's match, built on the copy as that spend
writes it again, is valid at the rest's end with every other. Every match built on the copy as it stood is a double
spend. The shipped loop reads the copy at the node when it sends (`bwatch.rs` 776, `script`: the node's list of outputs,
which shows a spend only once it is in a block): a spend sent a moment before the loop's match is in the mempools first,
so the nodes refuse the loop's match as the second seen, take C's match chained on it, and the loop sends again
`TAKE_WAIT` (20 DAA) on (`bwatch_either.rs` 1232, 1538), after C's match landed. A rival that sees the spend in time and
builds on the new copy races C as an equal; one that built ahead does not.

**Numbers** (m, `auditIR10_ir9::ir10_1_a_copy_spent_before_the_rest_ends_jams_every_prepared_take`). `ir2_3`'s book.

| | B's order | D's crossing order and match | C's crossing order | At 7,599 | At 7,600 | C | A | D |
|---|---|---|---|---|---|---|---|---|
| P1 | long 10 at 20, landed 7,000 | landed 7,300; match built for 7,600 | standing since 6,500 | `KpfLibCopy.copy` of the match's copy (4,896 bytes, 10,677 priority mass, a copy more of 11 KAS put away; 12 KAS at the CLI's library) | D's match a double spend; C's match, on the copy written again, lands (R untouched: its lock time is 7,600 too) | 71.6 | 30 | 0 |
| P4 | long 1 at 1,900 | the same | the same | the same | the same | 96.52 | 5.08 | 0 |

A cheaper spend of the copy is a match of the owner's own two small orders (fees, two oracle fees, a least that comes
back): it needs only orders that rested.

**What it changes.** Section 5.3's table puts the jam at "one block or more, which decides a race of tenths of a
second", and 5.4's thresholds (P1 0.989, P4 0.734) assume no such edge. Against rivals that prepare their match and
send it at the rest's end, as the shipped loop does, C wins every race it jams; the drain of `ir2_3` then pays the owner
in P4 as before the rule (`G` 96.52 against `W0` 70.8), and in P1 by a hair (71.6 against 70.8). Unlike R's jam it is not the owner's alone: a rival may spend the copy too, and the race
moves to who spends the copy last before the rest's end. `QUIET` on the copies would let anyone stop every match of the
registry by touching one copy every 2 s, so it is not the fix.

**Proposed correction.**

1. More copies, chosen at random: the library of the live forms writes several copies of `KpfOrderMatchBehind`,
   `KpfOrderMatchBehindFee`, `KpfResTakeLeg` and `KpfResTakeLegFee` (or `library copy` is built for it: the script
   `KpfLibCopy` is in its genesis, and the command is refused today), and a taker builds on a copy few others use, or on
   copies of its own made ahead. A jam then costs a spend of every copy a rival may use, each block.
2. The loop reads the copies and R at the moment it sends, and on a refused input builds again at once, not
   `TAKE_WAIT` on.
3. The paper's 5.3 counts the copy as an edge of whoever spends it last before the rest's end, and 5.4's thresholds say
   that they assume rivals that do the same.

## IR10-2 (medium): an expired order behind a reserve ends nothing, and the facing loop hides it

**Path.**

1. **The scripts.** Before `8026c3f` anyone could refund an order of tag 32 at its expiry (`KpfOrderCancelBehind`,
   `refund`: input `f` landed at or after it). The correction made an order that names a reserve refundable only once
   it stood ninety days idle, whatever its expiry (`KpfOrderCancelBehind.sil` 199-210: `expiry > 0 && sid == 0`), so
   that a refund cannot end a jam as a cancel would. No script refuses a match after an expiry (a script bounds the
   present from below only; IR9, Checked 5). So the expiry of an order behind a reserve now ends nothing; only the
   owner's cancel does.
2. **The loop.** The take job passes over an order behind a reserve once its expiry passed and its open time ended
   (`bwatch_either.rs` 1628: `now >= lock + OPEN_DAA && o.expiry > 0 && now >= o.expiry`), with no alarm. IR9's Checked
   5 asked of every tool that "an order is live until refunded or spent"; the loop does not hold to it, and since the
   correction nobody but the owner can make an expired order not live.
3. **The fee book.** Review T40-3 made a fee leg's clock the later order's landing, and T41-8 gave a fee order a day's
   expiry by default "so that nobody matches it late" (`either_cmds.rs` 500-509): the thirty days a reserve that pays
   holds are an amount fixed at the take. Behind a reserve that expiry now ends nothing at the scripts; `order match`
   refuses a match whose clock is more than a day old, but a match built by hand is taken.

**The drain it opens.** B places an order behind R within the loops' band (no gift while anyone may take it), its
expiry 1,200 DAA after it lands (the least the take allows). From then on the facing loops never look at it again. When
the market later moves past its limit in the facing side's favour, the order is a gift that only those who know of it
take: C. The owner chose the price; the market chooses when; no rival loop is in the race. A ladder of such orders
covers either way.

**Numbers.**

- Engine (m, `auditIR10_ir9::ir10_2_an_expired_order_behind_a_reserve_is_matched_long_after`). B's order behind R short
  10 at 10, its expiry 8,200: C's fresh order takes it at 40,000, 31,800 DAA after the expiry; at 13 that is 30 KAS out
  of R. A fee book's order (5,000 a million, B pays), its expiry a day after it lands: matched at 1,735,000, two days
  after it landed, against D's order standing since 6,500; the leg's clock is 7,000, so the leg is born with 2,000 ticks
  (two days) of its fee due, 1 KAS of the 15 KAS (thirty days) R2 holds for it; up to ninety days of it where the order
  stood that long.
- Command line (m, `auditIR10_cli::ir10_2_the_loop_passes_over_an_expired_order_still_matched`). B's order long 10 at
  20, its expiry 32,200, landed at 31,000. A's loop at 31,600 with the market at 20: nothing placed. At 32,300 with the
  market at 10 (the order 100 % off it): "no alarm", nothing placed. `show` of the order: "its expiry, DAA 32200, ends
  nothing"; C's crossing order and `order match --daa 32400` build the match.

**Proposed correction.**

1. Script: give the expiry an end again. `refund` of an order that names a reserve passes at its expiry on the firm
   cancel's terms (the reserve shown and written again as it was, its output `2 x QUIET` unspent); the take already holds
   the expiry at least 1,200 DAA after the landing, so no refund comes before the firm time. Then anyone ends an
   expired order (for a part of its tip), and a facing loop may refund one it no longer judges.
2. Tool, with or without 1: the take job keeps an order behind a reserve in view until it is spent, whatever its
   expiry, as `show` already says; or, with 1, refunds it once expired.
3. Tool: `order place --reserve --expiry` says what `show` says (the expiry ends nothing until 1 is built).

## IR10-3 (low): a part starts the firm time again

**Path.** A part filled writes what rests of the order as a new output (`KpfOrderMatchBehind.sil`, "The long order");
the firm cancel counts from that output's landing (`firm` in `KpfOrderCancelBehind.sil`; `firm_until`). So each part
starts both the rest and the firm time again. An order behind a reserve takes parts only where it brings a least for
each (`order place --positions N`); `buy`/`sell --reserve` place an order of one position taken whole, so the default
is not open to it.

**Numbers** (m, `ir10_3_each_part_starts_the_firm_time_again`). B's order behind R long 10 at 10, three leasts, any part.
D takes one base unit at 7,600: what rests is firm until 8,810 (refused at 8,200 and 8,809, taken at 8,810). D takes one
base unit again at 8,210: firm until 9,420. A third part is refused (what rests keeps a least, so it is taken whole).
The quote told firm for two minutes stands four; each part is a position of one base unit for D, at B's own limit.

**What it changes.** A stranger extends the owner's free option by a part each 600 DAA, N - 1 times. The owner's way
out is a match of its own at the next rest's end, which races every taker. With a min fill (the paper's "taking in
parts", a tenth of what is left) the parts are dearer.

**Proposed correction.** Say it (`TOLD_WAIT`: "a part filled is firm again for two minutes from its landing"), or keep
the first landing in the order's state for the firm time (the paper set that aside: it changes the order's form).

## IR10-4 (low): what a take brings can exceed the new leg's floor

**Path** (r). `take_shortfall` (`either.rs` 837) is `max(gate, floors) - (held - owed)`. Where R has other rows, the
gate over every row can bind above the floors, and the coins brought are then more than the new leg's floor. At the
leg's end the facing side is paid what it is owed, its floor at once; what was brought beyond the floor stays in R as
free coins of its owner's. The loop weighs this right: it counts the gain no further than R's free coins with what it
brings, less what it brings (`bwatch_either.rs` 1563-1572). But it tells "bringing X KAS into the reserve for its take
(back with your floor when the leg ends)" (1601), and the paper "The coins brought go into R up to the new leg's floor
and come back with that floor when the leg ends" (IR9-3, as corrected). Neither is so where the gate binds; and where R
is called before the loop's close, the brought coins are shared as any of R's.

**Proposed correction.** Tell what is brought beyond the floor as given to the reserve, and the paper the same.

## IR10-5 (low): the 57 at the live library's genesis

**No hole** (r, every one of the 57 read against every object of the live forms). In an honest bilateral registry no
moved script spends a live object or writes one a live script accepts. Three facts hold it:

- **No way in.** A bilateral registry's genesis writes anchors of state `blake2b(i9(28))` (`bilateral_build.rs` 514,
  checked 532-533); `KpfResOpen`, `KpfBackedOpen` and `KpfBidPlace` ask anchors of `blake2b(i9(7))` (95, 83, 103). So no
  171 position, bid or reserve of the family is ever made in such a registry, and every script of the family that reads
  two objects asks them under one id.
- **No collision of layouts.** Preimages differ by length (a 171 moving part makes 204 bytes, 180 makes 213, 183 makes
  216, 249 makes 282) or by their first push (objects with a fixed part 0x20, notes, orders, statements, disputes 0x08);
  the live notes are 168 bytes, of kind 33 after the reserve's id, the family's 120 to 135 bytes of kinds 6 to 15, each
  script holding its kind.
- **What reads a 249 reserve** (same codec, dispute period nothing): `KpfBackedDeposit` (shared: the designed addition,
  only `held` rises); the family's payers, marks, IOUs and voids (`KpfResApplyLeft*`, `KpfResApplyMark*`,
  `KpfResPayIou`, `KpfResVoidLeft*`, `KpfResCallPay`, `KpfBackedPayOwed.apply`, `KpfBackedMerge`), each only beside a
  note, call or 171 position that only a family script writes, which needs a family object first: none exists; the
  option rows' and expiries' scripts (`KpfResPutRowOption` 251, `KpfResRemoveRowOption` 199, `KpfResWriteExpiry`
  242/319, `KpfBackedExpireLeg` 266) ask a tree path to R's 37..69, which on this form holds numbers, not a hash; the
  family's statements on a reserve come only from `KpfStmtState` (192: 600 DAA), which a dispute period of nothing
  fails. IR8's one-line reasons hold, the second one only by this closure: the payers themselves accept R.

**A cost.** A library's copies each hold the least that keeps its genesis within the mass (`bilateral_lib_copy_least`):
with the 57, 132 outputs at 12 KAS, 1,584 KAS; without them, 75 at 7 KAS, 525 KAS (c). About 1,059 KAS of a mainnet
genesis would stay in copies that no command uses and no rule pays back (a sweep keeps each copy at its floor).

**Defence in depth** (not a finding). The family's readers of a reserve could refuse a dispute period of nothing as
IR8-3's three do (`require(mv.slice(103, 111) != z8)`), so that a registry built by hand with anchors of both kinds
gives them nothing either; the next library, without the 57, makes it moot.

## IR10-6 (low): the tool's words

- `TOLD_FIRM` (`either_cmds.rs` 568), printed by `order cancel`: "an order behind a reserve is firm: it is cancelled, or
  refunded at its expiry, no sooner than 1,200 DAA". The script refunds it only once ninety days idle (IR10-2). `show`
  says it right ("its expiry ... ends nothing"). (m, `auditIR10_cli`.)
- `TOLD_WAIT` (565): "A part filled, or a new price, waits again", not that it is firm again (IR10-3).

## The 171 family's move

What the move says (commit `7d7015b`): the 57 scripts and their artifacts move byte for byte; the default library's
manifest loses the 57 and nothing else; the library of the live forms and its registry are as before; every command and
flag of the family answers one REFUSED line; tests of the family alone go behind the feature `legacy`. Each was read.

**Checked, no finding.**

- **Nothing live reaches a moved script** (r). None of the 57 names appears in a live builder, the loops, the sync or
  the commands but in `reserve_cmds.rs`, which only refused commands reach (and IR10-9). The 96 builders of
  `thin_build.rs` that build with the 57 have no live caller; what live code takes from the family's modules is shared
  and pure (`reserve_id`, `reserve_seed`, `rate_up`, `rate_down`, the reserve's codec, the statement wrappers).
- **The refusals** (r). `REFUSED_171` (`kpf-cli/src/lib.rs` 235) holds the 32 commands that left `COMMANDS` and no
  other; files and flags of the family are refused where they are read (`show`, the position verbs, `leg net`, the
  statements, offers, reserves, `library create` with no form, `executor run --reserve`, `--position`, `--statement`,
  `key sign`, `book --reserve`, `book --form reserve-backed`, `registry sync` and the loop's `--sync-dir` of the default
  library, `price write --statement`, `legacy exec-run`). `buy`/`sell --reserve` has one sense: the side behind the
  buyer's own 249 reserve (`either_cmds.rs` 190, 476-478, `trade`). No `--form` default leads to the family.
- **The pins** (r). The 57 sources and the 57 artifacts move at 100 % similarity, their sums unchanged; the default
  manifest's other 47 entries are byte for byte; the order of the 75 in `SCRIPTS` is the same; `contracts/artifacts/
  bilateral`, `either` and `committee` do not change in `68559d9..d383b23`, and the merge's `either/` is IR9's.
  `kpf-artifacts` checks the legacy artifacts too (`generate_backed` in `generate`, compared by `check`). The pins of
  the library's genesis (its id and mass, the registry's id, the digests of the first 94 and of all 122 scripts) are new
  in `either_engine` with the move: nothing at `68559d9` pinned them, so "as before" rests on the 122 artifacts being
  unchanged, which they are but for the five of IR9 (three scripts and the two matches that hold the take's address).
- **The shared scripts kept live** (r). `KpfObject`, `KpfPriceNote`, `KpfFeePool`, `KpfPriceWrite`, `KpfPriceCite`,
  `KpfPriceWriteExpiry`, the statement machinery, `KpfLibCopy`, `KpfFeeSweep`, `KpfFeePay` and `KpfBackedDeposit` are
  in the live manifest and the live library, unchanged; no source of theirs changed in the move. The paths the live forms
  take through them (a statement stated, disputed, answered by a row, lapsed, dismissed, voided and applied; a reserve's
  addition; a price written and cited) are all still run by default tests: `bilateral_step2`, `auditT29_bilateral`,
  `bilateral_fee`, `auditIR2_econ`, `stmt_void_refund`, `auditT35_void`, `auditT39_either`, `either_engine`,
  `exposure`, `auditIR9_exposure`, `indexer_cli` (a reorganization). What only the feature runs now: the family's
  objects, and the dispute point's burn of kinds 5 and above, which no live kind reaches (`KpfStmtDisputePoint.sil`
  187). `KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose` and `KpfStmtAnswerPrice` are run by default only on the thin
  family's objects; no live form uses them.
- **Three kinds of position** (r). `README.md`, `contracts/README.md`, `docs/PRINCIPLES.md`, `docs/spec/forms.md` and
  the main help say three kinds; nothing says four.
- **The 57 at the genesis** (IR10-5): no hole now; a cost.

## IR10-7 (medium): `library copy` refused for the live library

**Path.** The move put `library copy`, `library check` and `library status` among the 32 refused commands
(`kpf-cli/src/lib.rs` 240), and `docs/PRINCIPLES.md` says "they took the default library alone". They did not: before
the move `library copy --lib-unchecked <id> --copy <script>` copied any of the 75 shared scripts of any library
(`tcmds.rs` at `68559d9`, `lib_of` and `lib_copy_once`), and `docs/LIVE-36.md` (163, 225) records it on the bilateral
library. The live loop still says, where the node lists one copy of `KpfStmtDisputePoint`: "whoever keeps it busy ...
delays every dispute ... Copy it (`library copy`)" (`bwatch.rs` 2948-2950; review T37-2). The command it names answers
REFUSED. (The live library's genesis writes four copies of that script, `FOUR_COPIES`; a library written before them, or
one whose copies are all held busy, is the alarm's case.) And no command ever copied the scripts of the 249 form: the
live library holds one copy of each match and two of each take, which IR10-1 jams.

**Failure.** A library whose dispute copies are kept busy (T37-2), or whose match and take copies are jammed (IR10-1),
has no remedy at the command line; the script `KpfLibCopy` is in its genesis and works (m: `ir10_1_*` spends one).
Rated with IR10-1, whose first correction it blocks.

**Proposed correction.** Build `library copy` (and `library status`) for the library of the live forms, of every script
of it but the two that collect; fix the alarm's words and PRINCIPLES' line until then.

## IR10-8 (low): the tests behind the feature `legacy` do not pass with it

**Path** (r). Under the feature `SCRIPTS` holds 101 names (the thin family's 26 with the 75, `thin_artifacts.rs` 111).
`either_engine::the_library_of_the_live_forms_is_the_one_before_the_171_family_moved` asks `bilateral_lib_names()` to be
122 (`either_engine.rs` 955): 148 with the feature. `thin_model` holds each of `SCRIPTS` to be shared exactly where the
live manifest holds it (`thin_model.rs` 66): `KpfTAdd` is in the live manifest and not shared. The move reports the
default run only. So the 136 tests and 28 files moved behind the feature are not known to pass, and two default tests
fail where the feature is on.

**Proposed correction.** Run the suite with the feature once, and gate or widen the two counts; or say that the
feature's run is not kept.

## IR10-9 (low): the tool still reads the family

- The committee's line (`bilateral_cmds.rs` 2864-2868, `line_of`), read by `order place`, `buy`/`sell`, `offer place`,
  `offer take` and `book` with `--committee` and `--dir`, adds 6.92 % of the gross of every 171 reserve file in `--dir`
  (`reserve_cmds.rs` 1960, `backed_gross_in`, not behind the feature), and counts no 249 position or reserve (729 keeps
  bilateral positions alone; that predates the move). An old folder raises the line and refuses an order; a folder of
  the live forms leaves the 249 form out of it.
- `form_of` (`kpf-cli/src/lib.rs` 280-287) calls every file without a `bilateral` key "of the 171-byte family": `show`
  of a market's file, or `buy --reserve` given a position's file, is answered with that line (r).
- `generate_backed` (`kpf-artifacts/src/lib.rs` 298-305) takes `KpfPriceCite`'s address and the fee pool's script from
  the pinned kit, where the generator used the fresh compile before the move: after a change of either, one `write`
  leaves `KpfResAnswerPrice` and `KpfResWriteExpiry` stale and a second is needed.

## IR10-10 (low): documents

- `docs/README.md` 61 and `docs/spec/scripts/README.md` 21 name the family as "`KpfRes*` without `Bilateral`", which
  takes in the live `KpfResTakeLeg` and `KpfResTakeLegFee` (`contracts/README.md` 37 lists it right).
- `docs/README.md` 9-11 calls `ARCHITECTURE.md` "the design that is built" with "an offer and a bid matched by anyone";
  its own first lines now say it is the family's, moved to legacy.
- `docs/GLOSSARY.md` keeps flags and words of the family unmarked (104, 150, 156, 198, 219, 221-228: "both forms",
  `market risk`, `--sync-dir` "of a reserve-backed registry", `--fee-bps` on `leg open` and `bid place`), against its
  own lines 22-28; `docs/DESIGN-STEP3-OFFERED.md` 322, 326, 697 describe the reserve-backed line with no pointer.

---

## Checked, no finding

1. **IR9-1, the firm order** (m, `auditIR9_exposure`; r). `firm` asks the reserve's state of the order's owner, of a
   dispute period of nothing and of the order's `sid` (`rshown` 32..65, 135..143, 170..203 are the reserve's moving part's
   0..33, 103..111, 138..171), its output written again with its script and no less value, the order's landing and
   1,200 and R's landing and 40. The count `OpCovInputCount(id) == 1 + nr` and `OpCovOutputCount(id) == nr` leave no room
   for a take beside it (a take asks three or four objects of the id). An order of no reserve is cancelled at once;
   `named` holds its third place to the order and shows nothing. The refund of an order that names a reserve asks
   ninety days (`ageb`, held by `KpfObject`). A 249 reserve never ends (`KpfResWithdrawBilateral` and
   `KpfResCallPayBilateral` write it again every time), and a called one is still shown (`firm` does not ask "not
   called"), so no order is left without a reserve to show. Only the owner signs a cancel, so only the owner can add
   coins to R through it (`>=`): its own coins, not counted in `held`.
2. **The interplay of the rest, the quiet and the firm time** (r). A take is valid from the later of the order's landing
   and 600 and R's and 20; a cancel from the later of the order's and 1,200 and R's and 40; the take holds an expiry at
   least 1,200 after the landing. Whatever spends R (an addition, a note, another order's take or cancel, a statement
   that shows R) moves both: every take keeps 20 DAA before the cancel. A jam of R compresses the open time to those 20
   DAA at a moment the owner chooses; while it lasts nobody takes, the owner's friend included (IR9's
   `ir9_1_a_jam_of_the_reserve_does_not_end_in_a_cancel`).
3. **IR9-1, the counter margin** (m, `ir9_1_the_standing_book_takes_any_reserves_order`). `iAt(f, 46) <= iAt(t, 10)`
   in both takes; the match floors every ask at the maintenance and every margin cap too, so every order of the book
   that can match at all accepts a reserve's order. It does not make the taker liquidatable at once: a taker at exactly
   the maintenance (A long 10 at 10 with 5 KAS) is refused liquidation at 10 and at 9.96 and liquidated at 9.90, the
   tolerance of 50 basis points inside the trigger (m, `ir10_4_the_maintenance_and_the_fee_shortfall_hold`). What it
   costs: a reserve can no longer ask a facing side more margin than the maintenance; the founder's default for
   question 4 of section 12 was twice the floor's rate, and the narrowing is said in "As built, the corrections of
   review IR9" but has no founder's word of its own on record.
4. **IR9-3, the shortfall and fee rounding** (m, `ir10_4_*`). A fee book's take where R pays the fee, with remainders in
   the leg's worth, its floor and its fee (7.00000013 units at 10.00000003, the book at 5,000): `take_shortfall` asks
   1.00000008 KAS, the match bringing it passes the scripts, one sompi less is refused by the builder. The model's
   `floor_in` and `bound_of` round as the script does (`up(wl, fb)`, `wof(n, |fee|, sc) * 30`); payers take `floor_out`,
   rounded down, so `F` stays high by a sompi a piece at most, and is written nothing when the gross is nothing.
5. **The floor and the call.** The firm cancel writes R again as it was (`F` at the ledger's 19..27, what it owes, its
   claims); a take adds `up(wl, fb)` with the fee's thirty days where R pays, as before. The calls' pay
   (`min(ask, the same multiple of the floor)`) is not touched by `8026c3f`.
6. **IR9-2, -4, -5, -6 at the loop** (m, `auditIR9_exposure_cli`; r). A fee book's order is taken by the fee twins; an
   unfed market is named each round; a take is sized within one budget; the crossing order is placed `TAKE_LEAD` before
   the rest's end and cancelled once the order is no longer off; a reading older than 150 DAA is no present; the resend
   waits the quiet; the position taken is closed at the next grid time. A front-runner that matches the loop's crossing
   order with an order behind a reserve of its own, before the rest's end, gives the loop that reserve's coins instead of
   R's: the loop's gain is still paid, by whoever took its order (r).
7. **A note on an opening, passed on** (r, outside this scope). `KpfResOpenBilateral` asks nothing of the moving part's
   84..93, which the 249 form reads as what other reserves owe R (`owedTo`). An owner that opens R with a count above
   nothing keeps the thirty-day sweep of claims to reserves (`KpfResCallPayBilateral.sil` 253) from ever passing on R:
   such a claim below a note's least then waits for good and R stays called. Only claims to reserves, and parts below
   0.2 KAS, are touched.

## Tests added

- `crates/kpf-protocol/tests/auditIR10_ir9.rs` (4 tests, engine). Each passes on the code as it is; where it shows a
  defect it asserts the present behaviour, said in its comment:
  - `ir10_1_a_copy_spent_before_the_rest_ends_jams_every_prepared_take` (IR10-1, defect)
  - `ir10_2_an_expired_order_behind_a_reserve_is_matched_long_after` (IR10-2, defect)
  - `ir10_3_each_part_starts_the_firm_time_again` (IR10-3, defect)
  - `ir10_4_the_maintenance_and_the_fee_shortfall_hold` (checked 3 and 4)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR10_ir9`: 4 passed.
- `crates/kpf-cli/tests/auditIR10_cli.rs` (1 test, command line, no node):
  - `ir10_2_the_loop_passes_over_an_expired_order_still_matched` (IR10-2 and IR10-6, defect)

  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR10_cli`: 1 passed.
- `[[test]]` entries added to both crates' `Cargo.toml`. No script, model, builder, tool code or existing test changed.
  `CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace`: 1,008 passed, 0 failed, in 128 binaries (1,003 at `944c2ef`
  and the five above). The feature `legacy` was not run (IR10-8 is by reading).
