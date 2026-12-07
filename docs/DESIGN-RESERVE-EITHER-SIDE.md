# Either side behind its reserve: one position, a switch a side (on paper)

> The 171 family this page sets beside its form (side A always in the position, side B always behind a reserve) moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; the form of 249 bytes is the live one (`docs/PRINCIPLES.md`).

Status: written on 4 December 2026 from the committed state `e8d8cff`, to answer the founder's word of that day: "A
position with both sides behind reserves is not designed: let us finish that first, and think about security and the
rest after." Read by one reviewer (RE-1 to RE-13, the section after 9); RE-1 to RE-9 and RE-13 are written into the
body, each marked where it changed it. Section 9 is the first piece, the shape's entry and end, uncalled, as a
builder's list. `PRINCIPLES.md` outranks every page cited here; the earlier papers are taken for their facts, not
their frame.

Short names: PRINCIPLES (`docs/PRINCIPLES.md`), BEHIND (`DESIGN-BOND-BEHIND.md` and its review B1 to B14), PAIRS
(`DESIGN-RESERVE-BEHIND-PAIRS.md` and its review P1 to P12), WHOLE (`DESIGN-WHOLE.md`), SWITCHES
(`DESIGN-SWITCHES.md`), ARCH (`ARCHITECTURE.md`), FORMS (`docs/spec/forms.md`). Numbers are marked (m)
measured or read, with where; (c) computed, with how; (e) estimated. **CHOSEN HERE** marks a choice with its reason.
Script names are proposed after `NAMING-AUDIT.md` 10, with one new qualifier, `Behind`; none is fixed.

Words: side A and side B are places in a position, nothing more. "A side in the position" keeps its margin in the
position's output; "a side behind" keeps it in its own reserve. The reserve's holder is a participant like any other.

## 0. The answer first

1. **Recommended: one position, a switch a side** (candidate (b), section 2). The bilateral position of 183 bytes
   gains two fields: each side's reserve id, or nothing. With both nothing it is the 183-byte position as built,
   and none of its 18 scripts changes. With either filled it is 249 bytes (c: 183 + 2 x 33). Rights follow a side's
   switch, never the letter A or B.
2. **The missing combination is the same layout with both fields filled.** No family of its own.
3. **A side behind keeps no margin in the position.** Its legs are in its reserve's ledger; its maintenance is that
   reserve's requirement; it is never liquidated in the position, only closed by its own key or its reserve's call.
   The output holds, for each side behind, the least of the ledger note its end will write: 1 KAS (RE-8: at 0.2 KAS a
   match of two sides behind with both orders resting is not minable; at 1 KAS it weighs about 100,000 grams).
4. **An entry is final, and a reserve is spent only with its owner's leave** (RE-1). A match spends each named reserve
   in the same transaction; the script that spends a reserve, `KpfResTakeLeg`, itself checks the side's own order spent
   beside it (placed and signed by the reserve's owner, naming that reserve, the leg within its price and units), and
   the gate. No statement, no pending leg; no wait of a max delay a reserve between entries (RE-7: its reason in 5.5).
5. **An end writes ledger notes that carry the position's own chain of legs and its own reserve ids.** The stater
   chooses amounts, never which reserve a note names: the path of T31-1 is closed for notes that positions write
   (RE-6: not for notes a reserve's own statements write, 5.3).
6. **One payee rule.** What a side behind receives goes into its reserve; what a side in the position receives goes
   to its key. Between two reserves the winner's legs leave its ledger only with the coins that pay them, outside a
   call; under a call of either, at the payer's note (RE-4). A hand-over's price to a side behind goes into its
   reserve too (RE-5).
7. **Cost** (e): 25 new scripts, 3 of the 75 changed, the 18 bilateral ones untouched. One library with the 94 of
   the holding fee: 119 scripts at 11 KAS a copy, about 1,330 KAS locked (c, section 6). Without the reserve-backed
   position family: about 64 scripts, about 400 KAS.
8. **Unsafe as designed** (section 5, said once): where reserves face reserves one default calls the next (a jump of
   10 % calls two reserves of a chain, 25 % four: c); a lie nobody disputes within 600 DAA takes all a reserve holds,
   for a bond of 1 % of the notional (c); two reserves of one participant move coins between themselves with nobody
   watching. Nothing on chain bounds any of the three today. Testnet only, nothing of worth, until the later pass.
9. The reserve-backed form of 171 bytes keeps serving its objects on the libraries they were made in. Whether a new
   library still carries it is the founder's (section 7, row 3).

## 1. What this rests on (read at `e8d8cff`)

| Fact | Where |
|---|---|
| A bilateral position's moving part is 183 bytes; "the form is the length: 138, 171, 180 and 183 are told apart by it and by nothing else" | FORMS, "A bilateral position" |
| Its fields: keys 0..66, A's and B's margins 66..84, the position cooldown, max delay, dispute period, bond rate, A's and B's asks (counter margins) 120..138, the prices promised 138..156, the count and mark 156..165, the two side cooldowns 165..183 | FORMS |
| A reserve-backed position is 171 bytes: side A's key and margin, side B's key (the reserve's holder), what the position owes, and `push(sid)` at 138..171 | FORMS; `KpfBackedOpen.sil` 113-133 |
| A reserve is 171 bytes: the owner's key, what it holds (66..75), what it owes (75..84), its time (84..93), its basis (121..129, the bounds of fees it pays among it), its call time (130..138), its own id; four rows of 105 bytes, one market each | FORMS; `KpfResApplyLeft.sil` 100-104, 234-240 |
| An entry spends the position and its reserve under one id, both keys sign, the holder first, and writes the reserve's time a max delay on at the least | `KpfBackedOpenLeg.sil` 155-160, 352-354, 386-394 |
| The gate: what the reserve holds less what it owes covers this row's upper requirement at the leg's own entry and the leg's fee bound, or the row is asked no more with the leg; no price, no other row, no basis | `KpfBackedOpenLeg.sil` 315-340; SWITCHES B.5 item 7 (SC-2) |
| The upper requirement: 5.5 % of a row's net and 3.13 % of its gross; the lower level (a call): 4.5 % and 1.75 %. One-sided, 8.63 % and 6.25 %; a row set off whole, 6.26 % and 3.50 % of one side | ARCH 17.8f; c: the default market's 5 % and 0.5 % (`cmarket.rs` 134-142, read in SWITCHES 1) |
| A ledger note: `blake2b(i9(12) + push(sid) + i9(tag) + push(chain of its legs) + push(key) + i9(asked))`; the reserve reads its side as side B of each leg; a gain is paid to `key` as far as the reserve holds, the rest an IOU; a loss is coins the note holds | `KpfResApplyLeft.sil` 110-120, 147-161, 190-252 |
| An IOU holds a key, an amount and three numbers of nothing | `KpfResApplyLeft.sil` 247; BEHIND 1.1 |
| A statement's outputs are one to four entries of 41 bytes; flag 2 is a ledger note under the same id; `KpfStmtState` and `KpfStmtApply` check no note's reserve | `KpfStmtState.sil` 339-351; `KpfStmtApply.sil` header |
| T31-1: an attacker's own reserve-backed position, both keys its own, writes a note that names another's reserve; nothing ties a note's reserve to the position's second key | `DESIGN-STEP1-HARDENING.md` 145 |
| The bilateral end: A's gain moves to A's margin as far as the pot holds; `owed` (what the pot cannot pay A) and `lack` (what A's margin cannot pay B) are paid by nobody | `KpfBiAnswerClose.sil` 257-275 |
| A bilateral close is the side's own and stands where the side is at its maintenance and the tolerance more, or the other side is below its own; a liquidation is the other side's key | `KpfBiAnswerClose.sil` 299-336 |
| A bilateral withdrawal re-enters every leg at the last row's price and moves A's gain into A's margin | `KpfBiState.sil` 235-241; SWITCHES 1 |
| A bilateral statement's bond: twice the lesser margin, and no less than twice the counter margin asked of the stater, at the bond rate; 0.2 KAS at the least | FORMS, "A statement on a bilateral position" |
| The tool's defaults: dispute period 600 DAA, bond rate 1,000 basis points | `bilateral_cmds.rs` 647, 938 |
| Answers that are shown the position take it as `byte[183]`; the row answers take its hash | `KpfBiAnswerClose.sil` 145; `KpfStmtAnswerRow.sil` 151 |
| Orders and bilateral positions enter through anchors of tag 28; reserves and reserve-backed positions through anchors of tag 7 | FORMS, "A bilateral anchor"; `KpfResOpen.sil` 93-94 |
| `KpfOrderMatch`: 3,061 bytes, 25 arguments, 119 of 244 stack places; `KpfBackedOpenLeg`: 3,342 bytes, 239 of 244 | SWITCHES 1 and "As built, B.5" |
| A transaction: a match 4,804 bytes; an entry with a reserve 6,136; a note applied 3,981; a call close 9,521 | SWITCHES "As built, Part B" and "As built, B.5" |
| The library: 75 reserve-backed and 18 bilateral scripts at `e8d8cff` (a nineteenth, the net's fee twin, is being built: 94); at 9 KAS a copy the tool's rule takes 99 scripts at the most | `kpf-protocol/src/thin_artifacts.rs` 149; `kpf-artifacts/src/lib.rs` 292; SWITCHES E.2 |
| An acceptance takes 3.3 to 5.2 s | `LIVE-34.md`, read in PAIRS 2.2 |

## 2. The candidates, compared

**(a) A third family**: a position of two sides each behind its own reserve, beside the two that exist. **(b) One
position, a switch a side**: the 183-byte position where either side may name a reserve and keep nothing in the
position. **(c) The reserve-backed family mirrored**: the 171 bytes as built (A in the position, B behind), a mirror
of it (A behind, B in the position) and a twin with both behind. Two more were weighed. **(d) The reserve-backed
family made symmetric**: its 75 scripts given a second margin, side B's own kinds and a second reserve id.
**(e) The reserve as a top-up**: PAIRS form 2 and the dial of its section 8, where each side keeps a guard in the
position and a reserve refills it.

| | (a) third family | (b) a switch a side | (c) mirrored | (d) the 75 made symmetric | (e) top-up |
|---|---|---|---|---|---|
| Principle 3: the switch is each side's | no: the form decides who may be behind; three position families | **yes**: one field a side | no: four families, one a cell | yes, in the end | no: margin stays in the position |
| Principle 8: a side behind faces anyone; legs with several counterparties | in part: against a side in the position only as side B of the 171 form, which states no close | **yes**: one requirement over every leg, whoever faces it | yes, by four families | yes | no ledger: legs are not counted together |
| Rights | 171-form rights stay one-sided | **symmetric** (the bilateral form's) | one-sided twice | symmetric | bilateral |
| New and changed scripts (e) | about 18 new; the 75 unchanged | **25 new, 3 changed**; the 18 unchanged | about 40 mirror twins and 40 both-behind twins | most of the 75 rewritten (a second margin, side B's kinds, a second id) | 3 new (PAIRS 11) |
| Stack risk (e) | an entry spending two reserves: `KpfBackedOpenLeg` is at 239 of 244 with one | the gate in a script of its own, one copy a reserve (3.4) | as (a), twice | `KpfBackedOpenLeg` cannot take a second reserve | low |
| Library at the tool's rule (c) | 94 + 18: 11 KAS a copy | 94 + 25: 11 KAS a copy | 94 + 80: 16 KAS a copy, about 2,800 KAS | a new genesis of the whole | fits |
| The 171 family | kept, frozen as a form | kept for its objects; a later library may leave it out | grown | replaced | kept |
| Entries | two reserves in a statement (kind 10) signed by both | **a match: final, no signature but the orders'** | statements | statements | as bilateral |

**CHOSEN HERE: (b)**, because it is the only candidate in which where a side keeps its margin is a field of that side
(principle 3) and in which one participant behind one reserve meets any counterparty with full rights (principle 8),
and because it is built from the family with symmetric rights, merges, nets, hand-overs, offers and a watch
already on a node. (d) reaches the same end through the heavier family and its fullest scripts; (a) and (c) multiply
families; (e) is not "behind" in the principles' sense (P2, P4 judged it: a cure loses the race; the dial's waits).

What (b) does not carry over from the 171 family, and why that is the skeleton first (principle 7): options, token
legs, the vault, marks, splits and bids. They are features of a form, to be rebuilt on (b) once the four cells stand.

## 3. The shape recommended

### 3.1 The layout

The 183 bytes as FORMS has them, then two pushes:

| Bytes | At | What |
|---|---|---|
| 0..183 | | the bilateral position as built |
| 183..216 | 184 | `push(sid A)`: the reserve behind side A, or 32 zero bytes where side A is in the position |
| 216..249 | 217 | `push(sid B)`: the same for side B |

- **Both zero is refused**: such a position is written as 183 bytes. Every script that takes 249 asks at least one
  id; every script that takes 183 refuses 249 by its type, as review 48 ran for 180 (ARCH 14.3).
- **A side behind has a margin of nothing** (66..75 or 75..84) and its ask field (120..138) keeps the counter margin
  the other side asked of it, a number the bond reads (3.5). Both prices promised are the sentinels (0 for A,
  `MARGIN_MAX` for B), as a merge writes them: where a side is behind nothing is promised in the position.
  `KpfBiDepositBehind` refuses an addition to a side behind's margin field (RE-13).
- **The output holds the pot and 1 KAS for each side behind** (`BEHIND_LEAST`; 2 KAS with both behind; RE-8). That
  least goes to the ledger note the end writes; it is in no margin and no withdrawal reaches it. Whoever applies the
  note has 0.2 KAS of it (ARCH 15.21) and the rest goes back into that side's reserve.
- **Whether each side takes a side behind** (RE-3) is kept in the count at 157, which only this form's scripts read:
  `n + 1000 m + 10000 kA + 20000 kB`, `kA` (`kB`) 1 where side A's (B's) order took a side behind. A side in the
  position of this form always has it; a side behind may not. A later hand-over reads it.

**CHOSEN HERE: the two ids in the clear, 66 bytes, over one hash of them (33 bytes, the 216 of earlier papers)**,
because nearly every script that reads a 249-byte position must know which side is behind and its id, and showing
two ids as an argument where a hash is kept costs 66 bytes of argument and a hash in every such script.

### 3.2 Where reserves live, and how a side names one

- **Reserves of this form are opened in the bilateral registry**, through its anchors (tag 28), by
  `KpfResOpenBilateral`: `KpfResOpen` taking that anchor's state. The reserve's own scripts (withdrawal, call,
  their answers, IOUs, the call's payment) read the reserve and notes under its id and ask no registry: they serve
  it as they are.
- **Why not one registry of both anchor kinds**: a tag-7 anchor in the bilateral registry would let `KpfBackedOpen`
  open 171-byte positions there, whose statements write notes naming any reserve of the registry (T31-1). Kept
  apart, no 171-byte position can write a note under the bilateral registry's id. The cost: a reserve of the
  reserve-backed registry does not stand behind a 249-byte position; a participant opens a second reserve.
- **A side names a reserve only where that reserve was spent with its owner's leave**: a match of the owner's own
  order (3.4), or a hand-over the owner signs as newcomer (3.8). At each, the side's key equals the reserve's owner
  key (`KpfBackedOpenLeg` holds the same, `mv[33..66] == sm[0..33]`), and the leg's committee, the position's ten
  terms and three periods are the reserve's (the reserve's id hashes them: `KpfResOpen.sil` 140-144). So two
  reserves face each other only where they share a committee, terms and periods.
- No script writes a reserve id into a position otherwise. There is no "open with a reserve named" as
  `KpfBackedOpen` has (`KpfBackedOpen.sil` 14-16: "Nothing is asked of the reserve the position names").

### 3.3 An order says its own side's switch

- **An order of tag 26 is coins only** (RE-3): the bilateral order as built, matched by `KpfOrderMatch` alone, never
  against a side behind. So is every order placed before this form.
- **An order of this form is a new tag, 32**: the same fields and `push(sid)` after the owner (`KpfOrderPlaceBehind`,
  `KpfOrderCancelBehind`). `sid` is the reserve behind the order's side, or 32 zero bytes for a side in the position.
  Its direction says whether it takes a side behind: 1 or 2 not (the other side must be in the position), 21 or 22
  yes. A side in the position of tag 32 always takes one (an order that does not is of tag 26). Its placement is
  signed by its owner, who must be the reserve's owner: the tool refuses otherwise and the take checks it (3.4).
- **What a side behind's order holds**: its tip and, in its margin field, the least of 3.1 for each position it may
  still enter. A match takes one least from it; one that rests keeps a least at the least.
- **What an order asks of the other side**: a counter margin, in basis points, as built. Where the other side is in
  the position it is coins, at the match (`KpfOrderMatch` as built). Where the other side is behind, it is met by the
  other side's reserve passing its gate at the match; the number is kept in the position for the bond. The tool says
  so before a side in the position signs (RE-2).

### 3.4 The entry: a match that spends each reserve behind a side

`KpfOrderMatchBehind` matches two orders, at least one behind, of either book (201 or 210 bytes of terms), and
writes a 249-byte position of one leg. For each side behind, the same transaction spends that side's reserve and a
copy of `KpfResTakeLeg`:

- **`KpfResTakeLeg`** names the reserve (its place in `who`), is shown the reserve's state (171 bytes, rows, ledger),
  the leg and the position's terms and 249 bytes, and checks: the reserve is not called and is the side's (its id at
  the side's field, its owner the side's key); **the owner's leave** (RE-1): an input of this transaction is an order of
  tag 32 whose owner is the reserve's owner and whose `sid` is the reserve's id, of the side's direction, and the leg's
  units and price are within it (its units left and min fill, its limit); the row takes the leg from that side's view
  (units with the sign the reserve's side has; the reserve reads itself as side B of a note, so a reserve behind side
  A takes the leg's direction turned); the gate of `KpfBackedOpenLeg` 315-340 with the fee's bound (3.9); the ledger,
  the gross and the basis written; the position's output carries exactly the state it computed. It writes no reserve
  time: the entry is no statement, so no withdrawal can be stated on a leg that is pending.
- **How the take and the match know each other, without a cycle** (RE-1): the match holds the take's P2SH as a
  constant and asks a copy of it for each side behind. The take holds nothing of the match: it holds the order. An
  order of tag 32 is spent only by a script that rebuilds its tag, `KpfOrderMatchBehind` or `KpfOrderCancelBehind`, and
  the cancel spends no other object of the id beside it. So where the take sees the side's order spent beside the
  reserve, the order is spent by the match, which writes the position the take also checks.
- **`KpfOrderMatchBehind`** checks what `KpfOrderMatch` checks, each order's tag, that a side behind brings no margin
  and one least, and that for each side behind an input with `KpfResTakeLeg`'s script (its P2SH a constant of the
  match, as `KpfBiAnswerPrice` holds `KpfPriceCite`'s) names a reserve, two such inputs naming two reserves. The input
  count of the id is two orders and one reserve a side behind.
- **Both reserves in one transaction**: yes, with two copies of `KpfResTakeLeg` (RE-10): a library holds two, or
  `KpfLibCopy` writes the second. The copies are what every entry of every reserve queues on beside each reserve's
  output. The two takes run as two inputs with two stacks; the match's stack does not carry either gate. A
  transaction of one reserve is about 9,200 bytes and of two about 13,600 (e: the match's 4,804, and a take's copy of
  some 2,800 bytes of script and 1,200 of arguments a reserve). That is above the size measure of `kpf-size-budget`
  (3 kB large), as an entry with a reserve already is (6,136, m).
- **A reserve that is busy**: each reserve is one output, spent once at an acceptance. A match whose reserve was
  spent first is refused and built again from the reserve's new state (its gate read again). A reserve under a
  withdrawal statement takes no entry until the statement ends: its life, 1,300 DAA at the default market (c: 100 +
  2 x 600), about 2 min 10 s. A called reserve takes none. Entries, notes applied and statements all queue on that one
  output: one at an acceptance, 3.3 to 5.2 s (m, LIVE-34). The 171 form allows one entry a max delay a reserve
  (`KpfBackedOpenLeg.sil` 352-353: 100 DAA, about 10 s, c); this form has no such wait, and so loses that wait's
  reason (RE-7, in 5.5).
- **Notes applied after, as the alternative**: the match writes the leg and each reserve takes it later by a note.
  Rejected: the gate is the counterparty's one check at entry, and a gate that fails after the leg is in the position
  leaves a leg nobody's reserve counts (ARCH 14.4's pending leg, the other way round).

### 3.5 Statements, and what maintenance is for a side behind

| Kind (`KpfBiStateBehind`) | A side in the position | A side behind |
|---|---|---|
| 2, a withdrawal | its own margin, down to its floor; **no entry moves and no gain moves**: its due counts its loss and not its gain beyond its margin | none in the position; it withdraws from its reserve (kind 5, as built) |
| 3, a liquidation | stated by the other side's key, where this side is below its maintenance less the tolerance **with its whole gain counted** (RE-2); the fee goes into the other side's reserve | **never**: its maintenance is its reserve's requirement, and below the lower level anyone calls the reserve (kind 11) |
| 4, a close of every leg | its own, **at any time**: at its maintenance and the tolerance more, its whole gain counted, for nothing; below it, for the liquidation fee into the other side's reserve (no margin can be added in the first piece, so a side below its line would otherwise wait on the other side) | its own; no rule of its line in the position (its line is its reserve's call) |
| a close by both (`KpfBiCloseBothBehind`) | both sign | both sign; the script still writes each side behind its note with the position's legs (3.6); refused while that reserve is called (RE-5) |

- **The whole gain** (RE-2): where the other side is behind, the pot is the side's own margin, and capping its gain at
  the pot counts the gain as nothing. A side in the position facing a side behind is measured for its liquidation and
  its close by its margin and its whole gain; the cap stays for what is paid out of the position. So it is never
  liquidated while it wins, and it closes by its own key while it wins.

- **Why a withdrawal moves no entry**: a reserve's basis is the sum of its legs' entries. A withdrawal that struck the
  entries again would leave every basis behind it stale, and the leg's leaving would take off a notional it never added.
  The gain stays where it is until the leg leaves. A mark is a feature, not in the shape.
- **The stater, and what it cannot say**: a close is the side's own key, a liquidation the other side's, as built.
  `KpfBiStateBehind` is shown, for each note of `outs`, its side, its payee and its amount, and rebuilds the note's hash
  with the reserve id and the chain of legs read from the position: no stater writes a note that names another
  reserve or other legs. The amounts are answered at a dispute, as built.
- **The bond**: twice the lesser margin, and no less than twice the counter margin asked of the stater, at the bond
  rate (FORMS). Where a side is behind, the lesser margin is nothing and the counter margin decides: 1 % of the
  notional at the match at the defaults (c: 2 x 5 % x 10 %), 0.2 KAS at the least.
- **The side cooldowns, the parity, the late rule**: as built. `KpfStmtVoid` changes in one place: its late rule pays
  a quarter of the bond into the other side's margin; where the other side is behind, to that side's key, the one
  exception to the payee rule, a small sum (RE-13). Until it changes, its ordinary void serves (half burned).
- **What a side in the position is paid, and when** (RE-2), stated to it before it signs:

| Cell | What the side in the position pays | What it is paid |
|---|---|---|
| it faces a side behind | its loss, out of its margin at the end's application (one dispute period), into a note of the other's reserve | its gain by a note on the other's reserve, applied on that reserve's one output in turn, as far as it holds, the rest a claim |
| (both behind: no side in the position) | each side's loss by a note on its own reserve | each side's gain from the other's reserve, into its own: symmetric |

### 3.6 The end: who pays whom, and the ledger notes

The end's arithmetic is the built one (`KpfBiAnswerClose` 257-275) with the pot made of the margins in the position.
What it calls `owed` (what the pot cannot pay A) and `lack` (what A's margin cannot pay B) are "paid by nobody" today;
here, where the side that owes them is behind, they are what that side's reserve is asked.

| Cell | A side behind that lost | A side behind that won |
|---|---|---|
| A in the position, B behind (B lost: `owed`) | B's note asks `owed`, paid to A's key | |
| the same, A lost | | B's note holds what A's margin pays (its loss and a liquidation's fee), applied into B's reserve; A bust: B's reserve bears the rest, as the 171 form's does |
| A behind, B in the position | mirror of the two rows above (`lack`) | mirror |
| both behind | the loser's note asks the gain, paid **into the winner's reserve** | the winner's legs leave its ledger with those coins (below) |

- **One note an end, its first entry, flag 0** (RE-9): `KpfStmtApply` takes a ledger note only after a first entry,
  so the end writes its one note as "the object going on" (flag 0, any hash under the id), which applies unchanged.
  With one side behind it is that side's note; with both behind, the loser's. Payments to a side in the position
  follow it (flag 1). A tie has a loser by rule: side B's note where A's gain is nothing or more (RE-13).
- **The note's form**: `blake2b(i9(12) + push(sid) + i9(33) + push(root) + i9(side) + push(payee) + push(key) +
  i9(asked))`. `root` is the position's own chain of legs, the one the end already has; `side` says which side the
  reserve backs; `payee` is 32 zero bytes where `asked` is paid to `key`, or the reserve it is paid into; `key`
  is the key paid, or, where a reserve is paid, the key a part payment's claim is to. The end is never shown the
  legs: the payer is (below).
- **The payers for bilateral legs**: `KpfResApplyLeftBilateral` (one leg), `KpfResApplyLeftManyBilateral` (two to
  six), and their twins for a called reserve. Each is shown the legs, holds them to `root`, takes them out of the rows
  from the side the note names, takes each fee bound off the basis (3.9), and pays as `KpfResApplyLeft` does: as far as
  the reserve holds, the rest an IOU.
- **Payee rule. CHOSEN HERE: what a side behind receives goes into its reserve**, because under a call a reserve's
  gains are what pays its other counterparties their share: paid to its holder's key, a called reserve's winning legs
  would leave it while its claims are paid at a share. Where the payee is a reserve, the payer writes, instead of a
  payment to a key, a note under the payee's id that holds the coins paid and carries the same `root` and the
  payee's side: applied by the same payer script (its "the note holds coins" path), it takes the winner's legs out
  and adds the coins in one transaction. What is not paid at once is owed to that reserve in a form of its own (the
  payee's id, the chain and the side beside the amount: an IOU's three numbers hold no chain). Outside a call the
  winner's legs leave with the first payment and the rest is paid later into a note of coins alone
  (`KpfResPayIou`, changed; `KpfResApplyDeposit` applies it). Under a call the payer pays nothing and writes the claim;
  `KpfResCallPay`, changed, writes the winner's note with its share and the legs.
- **Why the winner's legs wait for the coins**: taken out first, the winner's reserve would read low by its gain until
  the loser's reserve pays, and a hedged reserve would be callable at once on every default it faces, whatever the
  share paid later ("calls by timing": with the chain of 5.1, R2 callable for any jump). Kept in, its ledger counts the
  leg at the market until the coins come: the drift of a price over the time a note waits, which the reserve's holder
  ends by applying it. **Under a call of the winner or of the payer** (RE-4), the winner's legs leave at the payer's
  note: calls by timing no longer matter once a reserve is called, and a winner that kept its legs could withdraw
  against a gain it is paid at a share. What is owed to a called reserve is paid into it as it comes and shared again.
- **A claim owed to a reserve voids that reserve's withdrawals**, as an unapplied note does (RE-4).
- **Both behind: one note**. The end writes only the loser's note; it holds both sides' least, one for its own
  application, one for the note its payer writes under the winner's reserve. With nothing owed either way, it pays
  nothing and its payer writes the winner's note of no coins.
- **A withdrawal by the owner while a note is unapplied** is ended by `KpfResVoidWithdrawByNote` today, for notes of
  the 171 form's legs. A twin that reads bilateral legs is needed for these notes (`KpfResVoidWithdrawByNoteBilateral`).

### 3.7 Calls

A call is stated and answered as built (kind 11; `KpfResAnswerCall`). `KpfResCallCloseBehind` closes a 249-byte position
whose side behind is the called reserve, by anyone, in one transaction and by no statement, at the call's price for
each leg's row (ARCH 14.6, unchanged in what it decides):

- **The other side in the position**: its loss goes from its margin into a note held for the called reserve (applied
  as a payment to it, as always); its gain is the called reserve's note asking it, applied under the call as a claim
  and paid at one share once no row has a unit.
- **The other side behind a reserve that is not called**: the called side's loss is the called reserve's note (a claim
  at one share) whose payee is the other reserve; the other reserve's legs leave only when that share is paid (3.6).
  The called side's gain is the other reserve's note asking it, payee the called reserve: paid into it as always, which
  raises the share its other counterparties are paid.
- **Both called**: the price is the earlier call's (RE-13: with "the first close that lands", whoever sends first
  picks between two prices and moves value between the two reserves' claimants); the other reserve's note is a claim
  of that price. Each called reserve pays its claims at its own share.
- **A cycle of called reserves** (RE-4): with the winner's legs leaving at the payer's note under a call, no called
  reserve's rows wait on another's payment, and `KpfResCallPay` runs once each reserve's own legs are out.
- A statement on the position that landed before the call's time stands and is answered as any, as built.

### 3.8 Merge, net, hand-over and offers

- **Merge** (`KpfBiMergeBehind`, and `KpfBiMergeHoldingFeeBehind` for fee legs): two 249-byte positions of the same two
  keys, terms and **the same two ids**. No reserve is shown: the legs are already in both ledgers, whose rows are by
  market. Margins sum (nothing for a side behind); counts and marks as built.
- **Net** (`KpfBiNetBehind`): legs of one direction only, as `KpfBackedNet`; no reserve is shown and the basis does not
  move, which leaves the rounding of the net in it (at most 0.14 KAS on 8,000 random pairs: m, SWITCHES "As built, B.5",
  departure 1). Legs of two directions offset where a side is behind are **not built**: they change that reserve's gross
  and realize a gain; the two close and enter again.
- **Hand-over and the offered side** (`KpfBiHandOverBehind`, `KpfOfferTakeBehind`; `KpfOfferPlaceBilateral` serves as
  it is, since it never reads the position). The switch changes hands: the newcomer brings its margin or its reserve,
  whatever the leaver had.

| Leaver | Newcomer | What the transaction does |
|---|---|---|
| in the position | in the position | as built |
| in the position | behind | the newcomer's reserve takes the leg (`KpfResTakeLeg`); the leaver's margin leaves with the price and gift as built |
| behind | in the position | the newcomer adds at least the counter margin asked of the side; the leaver's reserve's note takes the leg out at its entry, asking nothing |
| behind | behind | the newcomer's reserve takes the leg; the leaver's reserve's note takes it out |

- **A 183-byte position never becomes 249** (RE-3): no hand-over and no offer takes a position of two sides in the
  position and writes one with a side behind. A newcomer behind takes a side only of a 249-byte position whose staying
  side took a side behind (its bit, 3.1), or of a 183 where both sides sign. Every offer on a 183-byte position stays
  coins against coins.
- **One leg** in the shape where a reserve takes or lets go (`KpfResTakeLeg` takes one leg); a merged position is
  handed over by a newcomer in the position, or split by closing.
- **What the side that stays is not asked**, as built, and what changes for it: a newcomer behind replaces coins with a
  rule. Where the staying side's bit says it takes no side behind (3.1), such a hand-over is refused.
- The leaver's reserve lets the leg go at its entry: its equity moves by the leg's unrealized gain or loss, which the
  price between the leaver and the newcomer settles in coins, as an offered side's price and gift do today. **Where
  the leaver is behind, that price and its share of the gift go into its reserve**, a note of coins under its id (the
  "note holds coins" path), never to its key (RE-5). A hand-over of a side behind is refused while its reserve is
  called.

### 3.9 The holding fee under the one rule

- **The number**: one signed fee a unit a day, anchored on the direction (above nothing the long pays the short), as
  both forms have it (SWITCHES B.2, B.5). A reserve that backs side A reads the leg turned (3.4); the sign is anchored
  on the direction, not on the letter, so it reads who pays unchanged.
- **Every fee leg of a 249-byte position has an end**, 30 days at the most from its clock, whichever side pays: B.5's
  item 2, "put on every fee leg so that both directions keep one rule". The leg is 138 bytes (e: the bilateral 129 and
  `push8(end)`). Its row and price answers are twins of the fee twins for that length.
- **The bound, where the payer is behind**: `F(end)` from the clock, added to the payer's reserve's basis by
  `KpfResTakeLeg` and asked by its gate (B.5 items 5 to 7, unchanged), taken off by the payer that applies the leg's
  leaving. Where the payer is in the position its margin bounds it, as in the bilateral form.
- **Paid where the leg leaves** (a close, a liquidation, a call close), for either payee: it is in the end's gain. Not at
  a withdrawal: a side behind has nothing in the position to move it from, and one rule for both payers.
- **After the end** the bound stays until the leg leaves, as B.5 says; B.5's reason it waits ("side B states no close")
  is gone here: a side behind closes its own legs.
- **Two rules until the next library** (RE-13): a 183-byte position's fee legs have no end and a withdrawal moves
  their fee (it enters every leg again); a 249-byte position's have an end and a withdrawal does not. So a fee's end
  depends on the other side's switch, against principle 5. The end goes on the 183's twins at the next library.

### 3.10 The one entrance, the book and the loop (tool)

- **`buy` / `sell --reserve FILE`** means "my side is behind this reserve of mine", whatever the other side chose. The
  tool refuses a reserve whose owner is not the key it signs with. No `--reserve`: my side in the position. Today the
  flag names the reserve of the other side of a 171-byte position (`entrance.rs` 147-207, "that reserve's offers and
  bids"); that sense is renamed (for example `--their-reserve FILE`) or goes with that family to `kpf legacy`.
- **The book** says each line's switch: "in the position, counter margin 5 %" or "behind reserve R, at 2.1 times its
  requirement, its gross G", read from the folder the Indexer keeps; and, where the founder keeps it, "coins only".
- **`executor run`** over 249-byte positions: the watch's duties as built (dispute, answer), and the keeper's: apply
  notes of ends (the 0.2 KAS each pays), call closes of called reserves. A participant behind runs a loop over its
  reserve and every position that names it.
- **`position move --from F --to G --amount KAS`** (section 4), tool only.

### 3.11 What changes in which script

| | Script | From | Bytes (e) | Stack, of 244 (e) |
|---|---|---|---|---|
| new | `KpfResOpenBilateral` | `KpfResOpen` (789) | 800 | low |
| new | `KpfOrderPlaceBehind`, `KpfOrderCancelBehind` | `KpfOrderPlace`, `KpfOrderCancel` | as theirs, a push more | low |
| new | `KpfOrderMatchBehind` | `KpfOrderMatch` (3,061) and its fee twin (3,220) | 3,600 to 3,900 | 140 to 170 |
| new | `KpfResTakeLeg` | `KpfBackedOpenLeg`'s gate and bound (3,342) | 2,500 to 3,000 | **the first to measure**: the part that held 239 |
| new | `KpfBiDepositBehind`, `KpfBiCloseBothBehind` | `KpfBiDeposit` (549), `KpfBiCloseBoth` (420) | 600; 1,100 | low |
| new | `KpfBiStateBehind` | `KpfBiState` (1,952) | 2,200 | as built and a note's hash |
| new | `KpfBiAnswerWithdrawBehind`, `KpfBiAnswerCloseBehind` | `KpfBiAnswerWithdraw` (1,979), `KpfBiAnswerClose` (2,412) | 2,100; 3,100 | about 140 (the close is 118 with 20 arguments, read in PAIRS 11) |
| new | `KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceHoldingFeeBehind`, `KpfBiAnswerRowHoldingFeeEnd` | 1,599; 1,600; 2,894 | 1,650; 1,700; 2,950 | 111 to 152 as theirs |
| new | `KpfBiHandOverBehind`, `KpfOfferTakeBehind` | `KpfBiHandOver` (678), `KpfOfferTakeBilateral` | 1,800; 2,300 | low |
| new | `KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind`, `KpfBiNetBehind` | 2,445; 2,599 (181 places); 3,843 (148) | 2,600; 2,750; 2,500 | the fee merge near 185 |
| new | `KpfResCallCloseBehind` | `KpfResCallClose` (7,665; 93 places) without options | 4,000 to 5,000 | about 100 |
| new | `KpfResApplyLeftBilateral`, `...ManyBilateral`, `...BilateralCalled`, `...ManyBilateralCalled` | 1,892; 5,369; 2,185; 6,076 | 2,100; 5,500 to 6,500; 2,400; 6,200 to 7,200 | as theirs (77 to 109) |
| new | `KpfResApplyDeposit`, `KpfResVoidWithdrawByNoteBilateral` | a payment's few lines; `KpfResVoidWithdrawByNote` | 900; as theirs | low |
| changed | `KpfResPayIou`, `KpfResCallPay` | an IOU or a claim owed to a reserve (its id, the chain, the side) paid into a note under it; under a call, with the legs | some 150 to 250 each | |
| changed | `KpfStmtVoid` | the late rule's branch for a 249-byte position (shown 282 bytes: c, 33 + 249) | some 150 | |

Twenty-five new, three changed (e). The 18 bilateral scripts and 72 of the 75 do not change. About 58,000 bytes of new
script in all (e), each paid only by the transaction that spends its copy.

## 4. Principle 8's last sentence

**Behind: yes, as one requirement.** A participant behind reserve R places its orders with R named. Every match it
meets, against a side in the position or a side behind another reserve, writes a position of its own that names R
for its side, and `KpfResTakeLeg` puts the leg in R's rows. R's requirement is over its rows, whoever each leg faces.
Its withdrawals and its call read every leg. That is principle 8: legs with several counterparties, each its own, not
kept to one way.

What it does not give, plainly:
- **Netting across markets**: none. A requirement is a sum by market (ARCH 17.4; BEHIND 4b: "different markets save
  nothing"); a reserve has four rows, so four markets (FORMS); more markets, a second reserve.
- **A gain against a side behind is a claim**, not coins (WHOLE 3.3). The ledger counts it at the market; the coins
  come when the other reserve pays. Section 5.1 is what that costs.
- **Throughput**: everything behind one reserve queues on its one output (3.4).
- **Terms**: one reserve, one set of terms, periods and committee (3.2). A book of other terms needs another reserve.

**In the position: what "moving margin by its own hand" needs.** Today it is two acts, both built: a withdrawal of the
side's own margin from one position (a statement: it stands its dispute period of 600 DAA and is applied; the side then
states nothing on that position for `2 (max delay + 2 dispute periods) + 1` = 2,601 DAA, about 4 min 20 s at the
defaults: c, FORMS), and an addition to the other (`KpfBiDeposit`: anyone, nobody signs, two in a row and then one a
half max delay). Nothing on chain is missing. The tool lacks one command: **`position move --from F --to G --amount
KAS`**, which states the withdrawal, waits for it to be applied, and adds the coins to G, saying the wait before it
signs. An auto top-up loop over all of a participant's positions is PAIRS form 1, decided to run only where the
participant turns it on (WHOLE, Decided 4), and not built: it is the same command run by a loop. Both are tool only. Moving margin between
positions without the wait is the reserve, which is what being behind is for.

## 5. What is unsafe in the shape, for the later pass

Said plainly: none of what follows is answered by this paper, and nothing on chain bounds any of it today. The shape
is for testnet-10 with nothing of worth.

### 5.1 One default calling the next

A reserve's gain on a leg against another reserve is a claim. Where the payer is called with too little, the claim is
paid at a share, and a winner that is hedged elsewhere falls below its own lower level. In the 171 form a reserve
faces only sides in positions, so a default stops there: the chain is one long. Here it runs through every hedged
reserve that faces a reserve.

The chain, computed (c): one market, the default rates (3.1's levels), each reserve at its upper requirement in coins
with its legs at entry; R1 one-sided, short N to R2; each later reserve long N from the one before and short N to the
next (a row set off whole); the price jumps by `j` before R1's call lands, every call closes at the jumped price, and
claims are paid at one share. R1 holds 8.63 % of N; each later reserve 6.26 %. So R_k pays all while `j <= 8.63 % +
6.26 % (k - 1)`, and a reserve whose share received falls short is called (its one-sided lower level is 6.25 %).

| Jump `j` | R1 pays its claim | R2 pays | R3 pays | Reserves called |
|---|---|---|---|---|
| 2 % | | | | none |
| 5 % | all | | | R1 |
| 10 % | 86.3 % | all | | R1, R2 |
| 15 % | 57.5 % | 99.3 % | all | R1 to R3 |
| 20 % | 43.2 % | 74.5 % | all | R1 to R3 |
| 25 % | 34.5 % | 59.6 % | 84.6 % | R1 to R4 |

- **What bounds it today**: each reserve's holding above its requirement (owners told to hold twice: WHOLE, H8), and
  nothing more. The payout limit (decided: 5 % at once, 2 % an hour; not built) delays payments, it does not stop a
  call. BEHIND's review (B9, B10) and SWITCHES Part D row 1 said the same: "nothing on chain bounds a cascade of
  defaults".
- **Designed out here**: the call that comes of timing alone (3.6). Without it the table's second column would call R2
  at any jump that calls R1.
- **What the later pass must answer**: a rule of exposure from one reserve to another (a gain on a reserve counted in
  the ledger at a discount, or a cap of what one reserve may owe another), or the book's word alone, said so.
- **A liveness limit until the call of 3.7 is built** (RE-4 a): where the winner's legs waited for the coins under a
  call, two called reserves that each beat the other on some position would each wait on the other's payment, and
  `KpfResCallPay` (which pays once no row has a unit) would pay nobody. 3.6 and 3.7 now take the legs out at the payer's
  note under a call; until that is built, a call on a reserve of this form is not built at all (section 9).

### 5.2 A lie nobody disputes, on a position with little or nothing in it

- **What it takes**: a close stated at a false price, undisputed for 600 DAA, writes a note that asks the other side's
  reserve for a false gain; applied, the reserve pays it at once as far as it holds, and its other counterparties hold
  IOUs (`KpfResApplyLeft.sil` 190-232, its twin alike). So: **up to all the victim's reserve holds**, from every
  counterparty of that reserve. Against a side in the position a lie takes the pot, as T29-9 says of the bilateral form.
- **For what**: a bond of twice the counter margin asked of the stater at the bond rate, 1 % of the notional at the
  defaults (c, 3.5), 0.2 KAS at the least, given back where nobody disputes. With both sides behind the liar has
  nothing in the position, and its reserve can have been withdrawn down to its requirement beforehand.
- **What bounds it**: a watch of every position that names the reserve, within 600 DAA; the leg's price limit (a row's
  price is within it), which is weak where the limit is far above the price (markets of the tool: up to 10^14, SWITCHES
  "As built, Part B", departure 3).
- **What the later pass must answer**: the payout limit at the payers; outputs held when stated for this form's
  statements (the step 4 twin of the 171 form), or a cap of each note's ask by its legs; a bond sized for a position
  with nothing in it.

### 5.3 A reserve named by a position it never agreed to (X15, T31-1)

- **Not worse; for this form, closed by the layout, if built as 3.2 and 3.5 say**: a 249-byte position names a reserve
  only where the reserve was spent with its owner's order or signature, and its statements rebuild every note's
  reserve and legs from the position. A 171-byte position cannot write under the bilateral registry's id.
- **What stays** (RE-6): X15's other paths through the reserve itself. `KpfStmtState` takes a ledger note (flag 2, any
  hash under the id) in entries 1 to 3 of any kind, and a reserve's kinds are a call (11, anyone's, checking neither its
  stater nor its outputs: WHOLE Z1) and a withdrawal (5, the owner's). Since anyone may hold a reserve, an attacker opens
  its own in the bilateral registry and writes, undisputed for 600 DAA, a note naming **any reserve of the registry**:
  for 0.2 KAS by a call on its own near-empty reserve, or 1 KAS by its own withdrawal. Applied by the payers, that is
  T31-1 through a reserve. Not worse than the 171 registry today; the new payers add a second note form those outputs
  can forge. The step 4 twin closes both, in both registries.
- And 5.2: the lie through a position the reserve did agree to, which is X13's class.

### 5.4 Two reserves of one participant facing each other

- **Wash entries**: the participant's own orders matched, R1 against R2. They move no coin; they raise both grosses
  (its own cost) and show depth the book cannot tell from a stranger's.
- **A false close between them**, which neither side disputes: R2's coins move to R1, up to all R2 holds (5.2), and
  R2's other counterparties hold IOUs. Only their watches can dispute it, and today's loop watches the positions of its
  own keys (`--keys`, `--watch-for`), not the positions that name a reserve it faces.
- **A true close first**: before R2 is called, its holder closes R2's losing legs against R1 at a true price; R1 is paid
  in full while R2's other counterparties are paid a share later. No rule stops a reserve's holder from paying itself
  first.
- **Nothing ties keys to a participant**: no script can tell two reserves of one holder from two holders.
- **A reserve's owner pays whom it chooses from its reserve's gains** (RE-5), with no second reserve and no lie: by a
  close by both outside a call (the signers set the note's amount), and by its own order at a price off the market
  against a colluder, then a true close. Who is hurt: every other counterparty of that reserve, sides in the position
  among them.

### 5.5 The rest

- **The gate reads one row at the entry's price** (SC-2): a reserve already below its requirement on its other rows
  takes entries; its counterparties rely on the call.
- **A hand-over to a newcomer behind** replaces coins with a rule for the side that stays; only where that side's bit
  says it takes a side behind (3.1, 3.8). The cost of "coins only" as the default (RE-3): sides behind may mostly face
  each other.
- **The payout limit is not built**: a payment leaves a reserve at once.
- **One output a reserve**: at a jump, a reserve whose forty positions all close applies forty notes in turn, about
  160 s (c: forty acceptances of about 4 s); its ledger is stale meanwhile, and `KpfResVoidWithdrawByNoteBilateral` is
  what keeps its holder from withdrawing on it.
- **One committee for both reserves of a position**: a lying quorum reaches both reserves and every reserve of that
  committee, as WHOLE Part 3 says of reserves today.
- **No wait between entries** (RE-7): the 171 form's one entry a max delay a reserve had a reason, "an owner that
  entered a leg of its own in every block would keep its reserve from a call". Here an owner about to be called can
  match its own orders every block (two keys or a second reserve, hedging legs that pass the gate with nothing held),
  each match spending the reserve again and racing the call's statement. Its cost is fees; its gain an option on the
  price coming back. Not kept in the first piece, where a call on such a reserve is not built (section 9).

## 6. The order of building

Each piece leaves the suite of one build (about 1,300 tests) green. New scripts are pinned in a list of their own and
join a library's list only at piece 8, so that no count of the 93 or 94 moves before.

| | Piece | Scripts | Tool only | Green by |
|---|---|---|---|---|
| 0 | This paper read by one reviewer, on paper | none | yes | the review's findings answered on paper |
| 1 | The model (`kpf-protocol`): the 249 bytes, a side's switch, the take and its gate, the end's notes and payees, a note's payers over bilateral legs, the 138-byte fee leg | none | no script | random sequences of entries, ends, calls and hand-overs in the three cells: every reserve's rows, gross and basis back to empty when its legs are gone; what is paid equals what is lost, or is an IOU |
| 2 | Reserves in the bilateral registry; orders of a side behind; the match and the take | 5 new | no | the engine: each cell entered; a gate refused; a reserve spent first refused; the stack of `KpfResTakeLeg` measured first |
| 3 | Statements, ends and notes: the six position twins, the four payers over bilateral legs, the void of a withdrawal by such a note | 11 new, `KpfStmtVoid` changed | no | the engine: every end of every cell applied, its notes applied, its reserves empty; a note naming another reserve refused when stated |
| 4 | Calls, and IOUs and claims owed to a reserve | 2 new (the call close, `KpfResApplyDeposit`), 2 changed | no | the engine: a call close in each cell; both called; the chain of 5.1 at 10 % shown as a number |
| 5 | Merge, net of one direction, hand-over and offers in the four cases; the fee twins | 7 new (3 of them the fee's) | no | the engine |
| 6 | One entrance (`--reserve` as mine, the other sense renamed), the book's lines, `show`, the loop's duties, the Indexer reading reserves in the bilateral registry; `position move` | none | **yes** | `switches_cli.rs` and the loop's tests |
| 7 | One review at the engine, as T38 | none | | its findings |
| 8 | One library; testnet-10 | the 25 joined to a list | | a genesis that fits; each cell entered and ended on a node |

**The library** (c, by the tool's rule, `(n + 2) x 4 x 10^12 / 450,000` sompi a copy at the least, rounded up to whole
KAS; SWITCHES E.2):

| | Scripts | A copy | Locked, with a fee pool |
|---|---|---|---|
| The 94 alone (if not yet on a node) | 94 | 9 KAS | 864 KAS |
| The 94 and this form | 119 | 11 KAS | about 1,330 KAS |
| The bilateral 19, this form's 25, and some 20 of the 75 it uses (the committee's, the library's, the statements', the reserve's) | about 64 (e) | 6 KAS | about 400 KAS |

**The objects of today's reserve-backed family**: an object stays under the library it was made in (SWITCHES "As built,
B.5"), so every 171-byte position, reserve, offer and bid goes on with its scripts. Nothing moves them; no script moves
a position between libraries. From piece 6 the one entrance makes no new 171-byte position where this form serves the
cell; the family's commands stay for its objects. Its features (options, token legs, the vault, marks, splits, bids)
come back on this form one by one, after the cells.

## 7. For the founder to decide

| | Question | Recommended | Its cost | The other way's cost |
|---|---|---|---|---|
| 1 | Which shape | **(b): one position, a switch a side** | 25 new scripts, 3 changed (e); the 171 family a second form until its features are rebuilt | (a): a third family, one-sided rights stay; (c): about 80 twins and four families |
| 2 | Both sides in the position: the 183 bytes kept, or every position 249 | **kept**: twins, no reviewed script reopened | two lengths in code for one switch | one form in the end; the 18 rewritten; 66 bytes more each time a position is shown |
| 3 | The new library | **the 94 and this form** (119), if the holding fee's B.5 is to run on a node | about 1,330 KAS, 11 KAS a copy (c) | without the 171 family, about 400 KAS: B.5's 17 scripts never on a node, options and tokens under a reserve wait |
| 4 | May an order refuse a side behind ("coins only") | **yes, and it is the default** (RE-3): tag 26 is coins only; tag 32's direction 21 or 22 takes a side behind; the position keeps each side's bit in its count | a field; a hand-over to a newcomer behind refused where not taken; sides behind may mostly face each other | strict principle 8; a staying side's coins can become a rule unasked (5.5) |
| 5 | What a side behind keeps in the position | **nothing but its note's least** | a winner's first coins against it come from its reserve, not at once from the position | a guard of its own choosing: PAIRS's dial, whose waits P4 measured (hours to days after a jump) |
| 6 | Where a side behind is paid | **into its reserve** | an IOU that names a reserve; two payers changed; a deposit script | to its key: cheaper; a called reserve's gains leave it while its counterparties are paid a share |
| 7 | Does a hand-over change the switch | **yes**, one leg at a time | the take in a hand-over | the switch fixed for a position's life: leaving behind means closing |

## 8. Not known

1. Every size and stack of section 3.11: nothing was compiled. `KpfResTakeLeg` carries the part of `KpfBackedOpenLeg`
   that stands at 239 of 244; if it passes, the fee's bound moves to the match and is checked by the take.
2. That a script can hold another copy's presence by its P2SH in this way: `KpfBiAnswerPrice` holds `KpfPriceCite`'s
   (the precedent), but a copy that names a reserve for another copy has not been tried.
3. The size and mass of an entry with two reserves (about 13,600 bytes, e), and whether a node relays it.
4. How `KpfStmtApply` treats flag-2 entries of a statement on a 249-byte position: read in its header, not in full.
5. Which of the 75 the lean library needs exactly: the 138-byte forms' answers (`KpfStmtAnswerWithdraw`, `-Close`,
   `-WithdrawTwoLegs`, `KpfStmtVoidWrongKind`) and `KpfResVoidLeft` were not traced to a live object.
6. A reserve's owner key written anew by a withdrawal (T31-8): the side's key and the reserve's owner then differ; the
   side still states, the take refuses new legs. Whether anything else reads the pair was not checked.
7. Whether the Indexer (`bsync.rs`) and the registry's check read reserves in the bilateral registry without change.
8. The working tree's uncommitted changes (the net's fee twin being built; edits to `KpfBackedNet`,
   `KpfBiAnswerRowHoldingFee`, `holding.rs` and others) were not read.
9. The chain of 5.1 is arithmetic on one market and one shape of book; no model of real books, several markets, or a
   jump that lasts beyond the first call was run.

## 9. The first piece: the shape's entry and end, uncalled (a builder's list)

What it is, in its status line and in the tool's help: **the shape's entry and end, uncalled, with part payments to a
key**. All three cells (A behind, B behind, both behind) are entered by a match and ended by a close or a liquidation;
nothing else of this form is built. Ten scripts (the review's nine and the owner's withdrawal of 9.6), one model
(`kpf-protocol/src/either.rs`), the commands of the one entrance. Testnet-10 only. Where this section and the sections above differ, this section is what is built.

### 9.1 Numbers

| Name | Value | What |
|---|---|---|
| `BEHIND_LEAST` (L) | 100,000,000 (1 KAS) | what the position holds for each side behind, and what a side behind's order takes for each match (RE-8) |
| order tag | 32 | an order of this form; tag 26 stays coins only |
| note kind | 33 | a note of this form: `i9(12) + push(sid) + i9(33) + ...`; a claim is one with no leg |
| directions | 1, 2; 21, 22 | long, short; 21 and 22 take a side behind |
| count at 157 | `1 + 10000 kA + 20000 kB` | one leg, no mark; `kA` (`kB`) 1 where side A's (B's) order took a side behind |

### 9.2 The position, 249 bytes

| Bytes | At | What | The match writes |
|---|---|---|---|
| 0..33 | | `push(A key)`: the long order's owner; where A is behind, its reserve's owner | |
| 33..66 | | `push(B key)`: the short's | |
| 66..75 | 67 | A's margin; nothing where A is behind | A's share of its order's margin, or 0 |
| 75..84 | 76 | B's margin; nothing where B is behind | the same |
| 84..93 | 85 | the position cooldown | 0 |
| 93..120 | 94, 103, 112 | the max delay, the dispute period, the bond rate | from the terms (174..201) |
| 120..129 | 121 | A's ask: the counter margin A asked of B, in sompi at the match | `ca` as built |
| 129..138 | 130 | B's ask | `cb` |
| 138..147 | 139 | A's price promised | 0 (sentinel) |
| 147..156 | 148 | B's price promised | `MARGIN_MAX` (sentinel) |
| 156..165 | 157 | the count (9.1) | `1 + 10000 kA + 20000 kB` |
| 165..174 | 166 | A's side cooldown | 0 |
| 174..183 | 175 | B's side cooldown | 0 |
| 183..216 | | `push(sid A)`: A's reserve, or 32 zero bytes | the long order's `sid` |
| 216..249 | | `push(sid B)` | the short's |

At least one id is not zero, and two are not the same. The fixed part is the bilateral one, `blake2b(terms(90) +
push(root))`, `root` the chain of its one leg (`blake2b(32 zero bytes + leg)`, the leg as `KpfOrderMatch` writes it:
the terms' 90..174, the units, 1, the price). The output holds A's margin, B's margin and L for each side behind.

### 9.3 Objects of this form

- **An order**: `blake2b(i9(32) + push(tpl) + push(owner) + push(sid) + i9(direction) + i9(left) + i9(price) +
  i9(margin) + i9(tip) + i9(counterMargin) + i9(marginCap) + i9(minFill) + i9(expiry))`. Its fields are a tag-26
  order's, `sid` the reserve behind its side or 32 zero bytes. For a side behind, `margin` holds the leasts it brings.
- **A note**: `blake2b(i9(12) + push(sid) + i9(33) + push(root) + i9(side) + push(payee) + push(key) + i9(asked))`.
  `root` is the one leg's chain (32 zero bytes: no leg, a claim); `side` 1 or 2 is the side the reserve backs (0 with
  no leg); `payee` is 32 zero bytes (`asked` is paid to `key`) or the reserve `asked` is paid into; `key` is the key
  paid, or the key a claim for the unpaid rest is to; `asked`, 0 or more, is what the reserve pays. What the note's
  output holds beyond the applier's 0.2 KAS (and beyond L where a reserve is paid) goes into the reserve.

### 9.4 The ten scripts

Every entry has `who`, `ageb`, `slotLen` first and goes on as the library's scripts do (`goesOn`), and every script has
its `release`. "The object" is held to the hash of its state from what is shown.

1. **`KpfResOpenBilateral.open(who, ageb, slotLen, terms, moving, committee, s)`**: `KpfResOpen` with the anchor's state
   `blake2b(i9(28))` in the place of 7 and **a dispute period of nothing** (9.6): the owner signs; empty fields; the id
   (of the opening, the committee, the terms, the max delay, a dispute period of nothing and the bond rate); what it
   holds; four empty rows; the reserve under the anchor's id, holding what it holds and 1 KAS.
2. **`KpfOrderPlaceBehind.place(who, ageb, slotLen, tpl, owner, sid, direction, left, price, margin, tip,
   counterMargin, marginCap, minFill, expiry, s)`**: the owner signs. Direction 1, 2, 21 or 22. With `sid` of 32 zero
   bytes: direction 21 or 22, and margin above nothing. With another `sid`: margin at least L. The other ranges as
   `KpfOrderPlace`. The order holds its margin and tip, 0.2 KAS at the least, through a bilateral anchor (tag 28).
3. **`KpfOrderCancelBehind`**: `cancel(..., sid, ..., s)`, the owner signs, paid all at its index; `refund(..., sid,
   ..., f)`, anyone after the expiry (or 90 days idle), the sender keeping one min fill's share of the tip. As
   `KpfOrderCancel`, with the order's state of 9.3. **It is the one object of its id spent, and none stays.**
4. **`KpfOrderMatchBehind(TAKE_SPK, version).match(who, ageb, slotLen, tpl, lk, lsid, lf, sk, ssid, sf, n, x, ta,
   tb)`**: the long order at `who[0]`, the short at `who[1]`; `lf`, `sf` each order's nine numbers after its `sid`,
   pushes of 8 bytes (81 bytes); `ta`, `tb` the inputs of the takes for A and B (read only where that side is behind).
   Checks: each order's state; two keys; the long's direction 1 or 21, the short's 2 or 22; one or two ids not zero,
   two not the same; a side in the position of direction 21 or 22; where A is behind the short takes a side behind
   (22), where B is, the long (21); the two orders under one id and `2 + nb` inputs of it (`nb` the sides behind);
   every range of a placement again; the units, the price, the leg's bound, the terms and periods as `KpfOrderMatch`;
   the shares of a side in the position as built, a side behind bringing no margin and L out of its margin field; the
   counter margins as built, held in coins only of a side in the position; the margin caps as built; **for each side
   behind, its take's input pays to `TAKE_SPK`, is of this library, and its first place names an input of the orders'
   id that is no order; with two, two inputs naming two reserves**; the position at the id's output `nb` (the
   reserves' outputs are first), holding its margins and L a side behind; the rests after it, a side behind's rest
   keeping one least or more in its margin; a used-up order paid at its index from 0.1 KAS.
5. **`KpfResTakeLeg.take(who, ageb, slotLen, tpl, rows, gbook, smoving, seed, moving, s, r, jo, of, n, x)`**: `who`
   names the reserve at its three places; `s` the side it backs; `r` its row; `moving` the position written; `jo` the
   input of the side's order and `of` its nine numbers. Checks: the reserve's state, no second key, its dispute period nothing,
   **not called**; the position's side `s` names this reserve's id, its key is the reserve's owner, its margin is
   nothing; the reserve's id is the hash of `seed`, the leg's committee (`tpl` 123..156), the terms, and the
   position's max delay and bond rate beside a dispute period of nothing (the owner's order chose the position's
   dispute period); **the owner's
   leave: input `jo` is under the reserve's id and holds the order of tag 32 of `tpl`, owner the reserve's owner, `sid`
   the reserve's id, whose direction is side `s`'s (1 or 21 for A, 2 or 22 for B; 21 or 22 where the other side is
   behind), with `n` within its units left and its min fill (or all it has left), and `x` within its limit and the
   market's**; `2 + nb` inputs of the id; the position's output at the id's output `nb` is the object of `moving` with
   the leg of `n` at `x`; the row and the gate of `KpfBackedOpenLeg` 270-340 with no fee's bound, the reserve's units
   `+n` behind A and `-n` behind B and what its legs were entered at moved the same way; the reserve again at the id's
   output 0, or 1 where it backs B and A is behind too, its rows, gross sum and basis written, its time as it was,
   holding at least what it held. Nobody signs: the order is the owner's signature.
6. **`KpfBiStateBehind.state(who, ageb, slotLen, fixed, moving, kind, t0, said, outs, stater, form, ns, asked, s)`**:
   `KpfBiState` of a 249-byte position, kinds 3 and 4 alone. The stater: of kind 4 the side said's key; of kind 3 the
   other side's key, and the side said is in the position (a side behind is never liquidated). The time, the max
   delay, the said's shape, the bond and the stater's time as built. **The outputs: one or two entries; the first is
   flag 0 and is the note rebuilt from the position (the id of side `ns`, which is behind; the root of `form`; side
   `ns`; payee the other side's id; key the other side's key; `asked` 0 or more); the second, where there is one, is
   flag 1 to the key of a side in the position**. They sum to no more than the position holds.
7. **`KpfBiAnswerCloseBehind.answer(...)`**: the arguments of `KpfBiAnswerClose` with the 249 bytes. The verdict is 1
   where the end of 9.5 is the stated one, exactly (`outs`' hash), and the trace has one row whose chain is the root.
8. **`KpfBiAnswerPriceBehind(CITE_SPK, version).answer(...)`**: `KpfBiAnswerPrice` of a 249-byte position: the
   moving part is typed 249 and read only to hash the position. Odd points are `KpfStmtAnswerRow`'s, which takes the
   position's hash and serves as it is; disputes, application and void are as built.
9. **`KpfResApplyLeftBilateral.apply(who, ageb, slotLen, terms, rows, gbook, moving, leg, r, side, payee, key,
   asked)`**: `who` names the reserve at place 0 and the note at 1 and 2. `leg` is 111 bytes or none. Checks: the
   reserve's state, no second key; **called or not** (9.6); the note's state of 9.3 under the reserve's id, the root
   of `leg` (32 zero bytes with none, `side` then 0, `payee` 32 zero bytes); `asked` 0 or more; two inputs of the id.
   With a leg: its row `r` is its market's; the reserve's units in it (`+size` where `side` is long in the leg) leave
   the row's net, the size its gross (not below nothing), its notional at entry what the legs were entered at; an
   empty row written as one; the gross sum less the size. Coins: what the note holds less 0.2 KAS (and less L where a
   reserve is paid) goes into the reserve. Payment: `asked` as far as the reserve holds. With a payee of 32 zero
   bytes, paid to `key` at the output `outputs.length - 1 - 4 j`; with a payee, written as the payee's note at the id's
   output 1 (the payee's id, the same root, the other side, no payee, no key, nothing asked), holding what is paid and
   L. The rest, above nothing, is a claim (a note with no leg, `asked` the rest, to `key`) at the next output of the
   id, 0.2 KAS at the least, and counted in what the reserve owes. A claim applied: counted (`asked` no more than
   what the reserve owes, else spent for nothing), paid as far as the reserve holds (something), what it pays owed no
   more. The reserve goes on at the id's output 0 holding what it held, plus what came in, less what it paid.
10. **`KpfResWithdrawBilateral.withdraw(who, ageb, slotLen, terms, rows, gbook, moving, amount, s)`**: the owner signs;
    the reserve's dispute period is nothing, its rows hold no unit (the gross sum nothing), it owes nothing and is not
    called; `amount` above nothing and no more than it holds goes to the owner's key, and the reserve goes on with the
    rest. At once, by no statement.

### 9.5 The end (`KpfBiAnswerCloseBehind`; the model is `either::ended`)

`G` is A's gain at the price stated (the row's), `m` a side's margin, `gain_s` side `s`'s (`G` for A, `-G` for B),
`w_s` and `e_s` its notional and what it keeps whole in the row. For a side `s` in the position: `mine = m_s +
gain_s` (**whole**, RE-2), `lo = rate_up(w_s, mmr - g) + e_s`, `line = rate_up(w_s, mmr + g) + e_s`,
`avail = max(0, m_s + min(gain_s, 0))`, `fee = min(liq(max(w_A, w_B)), avail)`.

| Statement | Stands where | Fee |
|---|---|---|
| kind 4 by a side in the position | always | `fee` where `mine < line`, else nothing |
| kind 4 by a side behind | always | nothing |
| kind 3 on a side in the position, by the other's key | `mine < lo` | `fee` |
| kind 3 on a side behind | never | |

- **One side behind** (`p` in the position, `q` behind): `asked = max(gain_p, 0)`; `c` = what `p` pays (`min(max(-gain_p,
  0), m_p)` and the fee); `p`'s due `m_p - c`, added to `c` where below 0.1 KAS. Outputs: `[0, q's note (sid q, side q,
  no payee, key p, asked), L + c]`, then `[1, p's key, due]` where the due is 0.1 KAS or more. What `p`'s margin cannot
  pay is borne by `q`'s reserve, as the 171 form's is.
- **Both behind**: `G` at or above nothing: `[0, B's note (sid B, side 2, payee sid A, key A, asked G), 2L]`; below:
  `[0, A's note (sid A, side 1, payee sid B, key B, asked -G), 2L]`.
- **The payee rule of this piece**: a winner in the position is paid to its key from the loser's reserve as far as it
  holds; a winner behind is paid into its reserve, with its leg leaving at that payment; what the loser's reserve does
  not hold is a claim to the winner's key (a stand-in, said in the tool, for the claim owed to a reserve of 3.6).

### 9.6 A reserve of this form takes no statement

- **Why**: in the bilateral registry the one source of an object of any state was a statement on a reserve
  (`KpfStmtState` kinds 5 and 11), whose outputs nobody holds when it is stated: undisputed for 600 DAA, it writes
  under the registry's id a note naming any reserve, or an order "placed" by any key (RE-6, X15). Every other script
  that writes under this registry's id holds what it writes. So a reserve of this form has a dispute period of
  nothing, and `KpfStmtState` refuses every statement on it (`DISPUTE_MIN`): no call and no stated withdrawal is ever
  written of it, and nothing under the registry is written but by a script that holds it. Nobody's reserve is then
  spent or written without its owner's leave: an entry by its owner's order (`KpfResTakeLeg`), an end by the
  position its owner entered (disputable within that position's dispute period), a withdrawal by its owner's key.
- **Its owner's withdrawal**: `KpfResWithdrawBilateral`, at once, while it backs no leg and owes nothing. A part while
  legs are open is not built: it would ask prices, so a statement, which this form does not take. Its owner closes
  its legs (a side behind closes at will) and withdraws.
- **No call**: nothing calls such a reserve. A side facing a reserve that falls short closes by its own key at any
  time (9.5) and is paid as far as the reserve holds, the rest a claim; a side behind facing one does the same. So no
  coin of anyone waits on a call, and no call shares losses: notes and claims are paid first come.
- **The take and the payer** read the reserve as any 171-byte reserve; the payer would apply a called reserve's notes
  as any (none can be called).

### 9.7 Not in this piece, refused

By the tool, in one wording ("is not built (docs/DESIGN-RESERVE-EITHER-SIDE.md, 9.7)"), and by the scripts where one
could be misused: a call on such a reserve (the tool; `KpfStmtState` refuses it, 9.6; the take refuses a called
reserve); a part of a reserve withdrawn while it backs a leg (`KpfResWithdrawBilateral` refuses it); hand-overs and offers (no
script takes a 249-byte position but the five of 9.4 that read it, and none writes 249 from 183); merges and nets;
holding fees (the match reads 201 bytes of terms, no fee book); a withdrawal from the position (kind 2 refused by
`KpfBiStateBehind`); an addition (no script); marks (directions 11 and 12 refused by the placement); a close by both.

### 9.8 Must hold, and the test that shows it

| What | Shown by (crates/kpf-protocol/tests/either_engine.rs unless said; the names as built) |
|---|---|
| RE-1: a stranger's order naming another's reserve is refused by the take; a take shown no order or the other one, of more units or at a price off the order, refused; a match whose take is not one, or two takes of one reserve, refused; a cancel beside another object of the id refused | `owner_leave` |
| RE-2: a side in the position winning 12 % is not liquidated (its end answered wrong), and closes by its own key for nothing | `winner_in_the_position` |
| RE-3: every new script that takes 249 refuses 183, and the reverse; a tag-26 order is refused by the new match, a tag-32 order by `KpfOrderMatch`; a side in the position of direction 1 or 2 refused at its placement | `forms_apart` |
| The three cells entered and ended; both reserves' rows empty after; every coin accounted for | `cells_entered_and_ended`, `random_cycles_at_the_engine`; `either_model.rs` over 4,000 random sequences; at the command line `either_cli.rs` |
| The payee rule: in full into the winner's reserve; in part, a claim to the winner's key | `payee_rule` |
| A called reserve: the take refuses it, the payer applies its notes | `called_reserve` |
| A reserve of this form takes no statement: a call on it refused by `KpfStmtState`; its owner's withdrawal made while it backs nothing, refused while it backs a leg, made once its leg left | `reserve_takes_no_statement` |
| A price answered by a citation, right and wrong; a row by the built `KpfStmtAnswerRow` | `price_answered` |
| RE-8: a match of two sides behind with both orders resting fits a block | `sizes_and_masses` (prints bytes, compute, transient and storage mass, and each script's size and stack) |
| No built script's bytes change | `kpf-artifacts -- check`, and `built_scripts_unchanged` |

## Read against the code (4 December 2026; one reviewer; by reading at `20fc917`, nothing compiled or run; RE-1 to RE-13)

**What follows from it (the writer's choices after the review; the founder's to change):**

- **The shape stands: one position with a switch a side.** Its mechanism changes in five places before anything is
  built.
- **RE-1 (critical): a reserve is spent only with its owner's leave, checked by the script that spends it.** The take
  itself checks the side's order spent in the same transaction, or the owner's signature; the match keeps its check
  of the take. As first written, any reserve of the registry could be written a leg at any price and emptied by a true
  close.
- **RE-2: a side in the position that faces a side behind is measured with its whole gain**, not "as far as the pot":
  as first written it could be liquidated while winning.
- **RE-3: a position of two sides in the position never gains a side behind by a hand-over or an offer.** An order
  says whether it takes a side behind; an order that does not say is coins only, and so is every order placed before.
- **RE-4 and RE-5: under a call, a winner's legs leave at the payer's note, and a claim owed to a reserve voids its
  withdrawals; what a side behind is paid at a hand-over goes into its reserve; a close by both and a hand-over are
  refused while that reserve is called.**
- **The first piece is the shape's entry and end, uncalled** (nine scripts, the review's list), and is called that: a
  call on a reserve that has positions of this form is not built in it.
- Today's family, in which side B is always the side behind, stays until the new form has what it has (options,
  token legs, bids, offers, marks, parts, the holding fee): two forms of one switch, listed as a gap in
  `PRINCIPLES.md` with the condition that retires it.

One reader, on paper. Nothing was executed: no cargo, no test, no node, no network. Everything was read
with `git show` / `git archive` of 20fc917 into a scratch folder (contracts/*.sil, docs, crates/*/src),
never the working tree. No key file and no artifact JSON was opened. Line numbers are at 20fc917; "the paper"
is DESIGN-RESERVE-EITHER-SIDE.md.

Words as PRINCIPLES.md asks: "a side in the position", "a side behind a reserve" (or "a side behind"), "the
reserve's owner" (a participant).

### Summary

| # | Sev. | One line |
|---|---|---|
| RE-1 | critical | `KpfResTakeLeg` as written spends any reserve of the registry with no leave of its owner; the binding is one-way and cannot be made two-way by P2SH constants |
| RE-2 | high | A side in the position facing a side behind has its gain counted only "as far as the pot", i.e. not at all: it cannot close while winning, and the side behind liquidates it (for a fee) while it wins |
| RE-3 | high | "Coins only" has no byte in either layout; a 183-byte position becomes 249 by a hand-over or an offer taken by a newcomer behind, without the staying side's consent; tag-26 orders carry no bit and no default is said |
| RE-4 | high | Pay-into-reserve under calls: a cycle of called reserves never pays anyone (`KpfResCallPay` waits for empty rows); a winner facing a called loser can withdraw against a gain it will be paid only at a share |
| RE-5 | high | A reserve's value leaves to a key with nothing to dispute: a hand-over of a side behind pays its price to the leaver's key while its reserve lets the leg go at entry; a close by both sets the note's amount; neither refused under a call. Not in section 5, and against 3.6's own payee rule |
| RE-6 | medium | 5.3 understates the reserve-statement path: an attacker's own reserve in the bilateral registry writes, by a call (0.2 KAS) or its own withdrawal (1 KAS), a note naming any reserve; 0.5's "T31-1 closed" holds for notes of positions only |
| RE-7 | medium | Dropping "one entry a max delay a reserve" drops its stated reason: an owner entering every block keeps its reserve from a call |
| RE-8 | medium | At 0.2 KAS a side behind, a both-behind match leaving both orders resting weighs about 500,000 grams of storage mass: not minable |
| RE-9 | low | Both-behind end: `KpfStmtApply` refuses a note as the first entry; it must be written as flag 0 (works unchanged). Resolves "Not known" 4 |
| RE-10 | low | A both-behind entry needs two copies of `KpfResTakeLeg` in one transaction; the library numbers count one copy |
| RE-11 | low | Numbers: counts may be 1 to 3 short; the 119 library has 2 scripts of headroom at 11 KAS; the rest of the numbers check |
| RE-12 | low | Retiring the 171 family: what is lost, for whom, and that keeping it is a PRINCIPLES gap (two forms of one switch) |
| RE-13 | low | Small contradictions: the void's late quarter to a side behind's key; fee legs end only in 249 (principle 5); a tie has no loser; two called reserves: the sender picks the price |

Verdict: **build after these changes** (RE-1 to RE-6 written into the paper; RE-7, RE-8 said). Shape (b) is right.
The smallest first piece is at the end.

---

### RE-1 (critical): the take spends any reserve without its owner's leave

**What is wrong.** 3.2 (paper 135-141) says a position names a reserve "only where that reserve was spent with its
owner's leave: a match of the owner's own order (3.4), or a hand-over the owner signs". The mechanism in 3.4
(163-172) does not give it:

- `KpfResTakeLeg` checks that the reserve is not called, that its id is at the side's field and its owner is the
  side's key, the gate, and that "the position's output carries exactly the state it computed". The side's key and
  the side's field are in the position output, which the take itself computes. Nothing in the take asks for an
  order or a signature.
- The binding is one-way: the match holds the take's P2SH (paper 171-172). Nothing holds the match.
- `KpfObject` lets any copy of the library spend an object that the copy names in its `who`
  (`KpfObject.sil` 25-45). So a take copy alone spends the reserve.

**The attack, as written.** Anyone builds one transaction: a victim reserve R, a copy of `KpfResTakeLeg` that names
it, and a 249-byte position output. Side A is the attacker's key, in the position, with a margin. Side B is R's
owner key and R's id. The entry price is the attacker's choice within the market's limit (up to 10^14,
SWITCHES "As built, Part B", departure 3). The gate is passed:

- either at a low entry, where the requirement at the entry is small;
- or by a leg that hedges R's row. `gneed + hb <= gneed0` passes with nothing held (`KpfBackedOpenLeg.sil` 340).

The attacker then closes at a true price. Its gain is a note on R, paid as far as R holds (`KpfResApplyLeft.sil`
190-232, and the bilateral twin alike). No lie is told. Nothing can be disputed. All R holds is taken. This is
worse than T31-1, which needs 600 DAA with no dispute.

**Why "both ways by constant" does not work.** If the take also held the match's P2SH, the match's bytecode would
embed the take's hash and the take's would embed the match's. That is a cycle; neither compiles. The precedent
(`KpfBiAnswerPrice` holds `KpfPriceCite`) is one-way, and the cited script moves no coins.

**Smallest change to the paper.**
- 3.4: the take checks the owner's leave itself. For a match, it is shown the behind order of its side as an input
  of this transaction, held to its hash: the behind tag, owner = R's owner key, sid = R's id, and the leg's price,
  units and direction within the order. For a hand-over or an offer taken (3.8), it checks a signature by R's owner
  key.
- The match keeps the take's P2SH (match → take), so that the gate cannot be skipped. Nothing holds the match.
- 8.1 and piece 2: measure the take's stack with the order's eleven fields or a signature added. This is the
  part that held `KpfBackedOpenLeg` at 239 of 244.

### RE-2 (high): a winning side in the position is held to its own coins

**What is wrong.** The paper's table (193-194) keeps the bilateral rules for a side in the position: a liquidation
"as built", a close "at its maintenance and the tolerance more, its gain counted as far as the pot". As built,
`KpfBiAnswerClose.sil` 259-268 caps `am` (A's margin plus A's gain) at `pot`, the sum of the two margins. Where the
other side is behind, its margin is nothing. So the pot is the side's own margin, and its gain counts for nothing.

**The numbers.** Default market: maintenance 5 %, tolerance 0.5 %, liquidation fee 0.5 % (`cmarket.rs` 134-136).
Take side A long in the position, its margin at the 5 % asked, side B behind. Then:

- **A is liquidated while winning.** Rule: `mine < (mmr - g) x worth`, with `mine` = A's margin
  (`KpfBiAnswerClose.sil` 312-327). `worth` grows with the price. So once the price is 11.1 % above entry
  (5 % < 4.5 % x 1.111), side B states kind 3. A is forced out of a position that is winning 11.1 % of notional.
  It pays 0.5 % of notional as the fee, into B's reserve. Its whole gain becomes a note on B's reserve.
- **A cannot close while winning.** Rule: `mine >= (mmr + g) x worth` or the other side below its own
  (`KpfBiAnswerClose.sil` 328-336). The side behind has no line in the position, and A's measure is 5 % of the
  entry notional against 5.5 % of a growing notional. As built (both in the position), a winning A closes. Here it
  must add margin to close, and keep adding it as the price rises, or be liquidated.
- The mirror cell (A behind, B in the position) hurts the side in the position when it is long, as above. A short
  in the position is spared, because its notional shrinks as it wins.

**More that a side in the position loses facing a side behind** (attack 2).
- Its counter margin ask (say 20 %) is not met in coins. It is replaced by the reserve's one-row gate at the entry
  price, which a hedging leg passes with nothing held (3.3, paper 150-151; `KpfBackedOpenLeg.sil` 340).
- It can never liquidate the other side. Its remedy is a call on the whole reserve: a bond, a trace of four rows,
  and every position of that reserve closed.
- Payment asymmetry, per cell:
  - **In the position vs behind.** The side behind is paid in coins from the pot at the end's application (one
    dispute period). The side in the position is paid by a note on the reserve. That note is applied in turn on one
    output, first come first paid, as far as the reserve holds; the rest is an IOU. Under a call, it is paid at a
    share once every row of that reserve is empty, which RE-4 shows can be never.
  - **Both behind.** Symmetric: each is paid by the other's reserve.

So the side in the position is paid later, less surely and under more conditions than it pays. A rational side in
the position takes a side behind only at a better price, or with "coins only" (RE-3).

**Smallest change.**
- 3.5: "where the other side is behind, a side in the position is measured for liquidation and for its close by its
  margin and its whole gain, not capped by the pot; the cap stays for what is paid". This is one line of
  `KpfBiAnswerCloseBehind`.
- State the payment table above in 3.6.

### RE-3 (high): "coins only" has no place, and a 183-byte position can be made to face a reserve

**What is wrong.**
- **No byte for the bit.** Row 4 of section 7 (501) recommends "one bit, kept by the position". The 249 layout
  (3.1, 104-111) has no byte for it. The 183 layout cannot take one if "none of its 18 scripts changes".
- **183 becomes 249.** The hand-over table (284) lets a side in the position leave to a newcomer behind. That applies
  to 183-byte positions too: `KpfBiHandOverBehind` and `KpfOfferTakeBehind` take a position and write 249.
  `KpfOfferPlaceBilateral` "never reads the position" (277-278). So every offer standing on a 183-byte position
  can be taken by a newcomer behind. The staying side, which entered coins against coins, then faces a reserve and
  RE-2's rules without being asked. The paper says "both sides in the position stays the 183-byte form as built"; in
  effect that form's guarantees change.
- **Orders.** An order of a side in the position "is the bilateral order as built (tag 26)" (145). Tag 26 has no
  bit, so `KpfOrderMatchBehind` matches every such order against a side behind. The paper does not say whether the
  bit is set by default.

**Smallest change.**
- 3.8: a 183-byte position never becomes 249 by a hand-over or an offer. A newcomer behind takes a side only of a
  249-byte position, or of a 183 where both sides sign.
- 3.1: name the bit's bytes (for example a flag in the count at 157, which only the new twins read).
- 3.3: say the default. With RE-2's asymmetry, I recommend that a tag-26 order is coins only and a new direction
  code opts in. That is consistent with principle 8: the bit chooses whom this side faces, not where the other side
  keeps its margin. The cost to say plainly: sides behind may mostly face each other.

### RE-4 (high): the pay-into-reserve rule deadlocks under calls, and overstates a winner

**What is wrong.**
- **(a) A cycle never pays.** Under a call, "the payer pays nothing and writes the claim; `KpfResCallPay`, changed,
  writes the winner's note with its share and the legs" (238-239). The winner's legs leave only with that note
  (3.6, 240-244). `KpfResCallPay` pays a claim only "once no row of the reserve has a unit"
  (`KpfResCallPay.sil` 12-13, check at 125, and `end` at 284).
  - Take two called reserves R1 and R2, where R1 beat R2 on one position and R2 beat R1 on another. Two positions in
    opposite directions at two entry prices do this whenever the price leaves the interval between them. A net of
    two directions is "not built" here (3.8), so such pairs stay.
  - R1's rows hold its winning leg until R2's call pay. R2's call pay waits for R2's rows to be empty, which hold
    R2's winning leg until R1's call pay. Neither pays any claimant, ever. That includes sides in the position
    facing them. Neither call ends, and the coins are locked.
  - Longer cycles R1 → R2 → R3 → R1 do the same. 3.7 "both called" (264-265) speaks of one position only.
- **(b) A winner can withdraw what it will not be paid.** A winner that is not called, facing a called loser, keeps
  the leg "at the market until the coins come". The coins come at a share (34.5 % at a 25 % jump, table 5.1).
  Meanwhile its ledger counts the whole gain. `KpfResVoidWithdrawByNoteBilateral` voids withdrawals by unapplied
  notes. The claim is not a note until `KpfResCallPay` writes one. So the owner withdraws against a gain it will
  receive at a share, and its own counterparties carry the rest.

**Smallest change.**
- 3.6/3.7: under a call of the winner, or of the payer, the winner's legs leave at the payer's note. The rule "wait
  for the coins" exists against calls by timing, which no longer matter once a reserve is called. What is owed to a
  called reserve is paid into it as it comes and re-shared (`KpfResCallPay`'s "written again with what it has been
  paid").
- A claim owed to a reserve voids that reserve's withdrawals, as an unapplied note does.
- Add (a) to 5.1 as a liveness limit until this is built.

### RE-5 (high): a reserve's gains leave to a key, with nothing to dispute

**What is wrong.** 3.6 chooses "what a side behind receives goes into its reserve" (230-234), so that "a called
reserve's winning legs" do not leave it while its counterparties are paid a share. Two paths of the same paper do
exactly that:

- **A hand-over or an offer taken from a side behind.** "The leaver's reserve's note takes the leg out at its entry,
  asking nothing" (285-286). "Its equity moves by the leg's unrealized gain ..., which the price between the leaver
  and the newcomer settles in coins" (292-293). As built, that price is paid to the side's key (FORMS 188-191). So
  the owner sells its reserve's winning legs for coins to its key. Its reserve's equity at the market falls by the
  gain. No withdrawal rule, no statement, nothing to dispute, and nothing refuses it under a call.
- **A close by both** (`KpfBiCloseBothBehind`, 195). "Both sign; the script still writes each side behind its note".
  The note's amount is the signers' (`KpfBiCloseBoth.sil` 3-5: "paid out as the two agreed"). So the owner and any
  counterparty, or its own second key, take the reserve's winning legs out while the reserve receives nothing.
- **An off-market entry.** The owner's own order at an off-market price, against a colluder, then a true close.
  With RE-1 fixed, this is the owner's leave. It is the same class and needs no lie.

Section 5.4 lists only "a false close" and "a true close first" between two reserves of one participant. These
paths need no second reserve and no lie. Who is hurt: every other counterparty of that reserve, including sides in
the position that took it as their counterparty.

**Smallest change.**
- 3.8: a hand-over or an offer of a side behind pays its price and the leaver's share of the gift **into the
  leaver's reserve**: a note of coins under its id, the existing "the note holds coins" path,
  `KpfResApplyLeft.sil` 200-206.
- Refuse a close by both and a hand-over of a side behind while its reserve is called.
- List the rest (a close by both outside a call; an off-market entry) in 5.4 as "a reserve's owner pays whom it
  chooses from its reserve's gains".

### RE-6 (medium): 5.3 understates the path through a reserve's own statements

**What is wrong.** `KpfStmtState` accepts flag 2 (a ledger note under the same id, any hash) in entries 1 to 3 of
any kind (`KpfStmtState.sil` 343-351). Kinds 5 and 11 are both of a reserve (268-292). Since "anyone may hold a
reserve" (principle 4), an attacker opens its own reserve in the bilateral registry (`KpfResOpenBilateral`). Then:

- it states a **call** on its own near-empty reserve: bond 0.2 KAS, `CALL_BOND_MIN`, a hundredth of nothing; or
- its own **withdrawal**: 1 KAS, `DRAW_BOND_MIN`.

The unchecked outputs carry a note naming any reserve of the registry. Undisputed for 600 DAA, it is applied by
`KpfResApplyLeft` or by the new bilateral payers. That is T31-1 itself, an attacker's own object writing a note that
names another's reserve, done through a reserve.

5.3 (430-434) names the call only, and sizes it as "a hundredth of what the stated-on reserve holds", which reads as
the victim's. 0.5 (27-28) says "the path of T31-1 is closed for this form by its layout". That is true of notes
written by 249-byte positions only.

Nothing here is worse than in the 171 registry today, but the new payers add a second note format that the same
outputs can forge.

**Smallest change.**
- 5.3: "any reserve of the bilateral registry, for 0.2 KAS, by a call on a reserve the attacker opens, or 1 KAS by
  its own withdrawal; the step-4 twin closes both".
- 0.5: "closed for notes that positions write".

### RE-7 (medium): the call-blocking reason for one entry a max delay is dropped

**What is wrong.** The paper drops the 171 form's spacing (182-183, "this form has no such wait") because the entry
is no statement. Its recorded reason is a different one: "An entry is its two parties' at will: an owner that
entered a leg of its own in every block would keep its reserve from a call" (`docs/spec/scripts/KpfBackedOpenLeg.md`
125-127; `KpfBackedOpenLeg.sil` 352-353).

Here, a reserve's owner about to be called matches its own orders every block. It holds two keys, or a second
reserve, and uses hedging legs that pass the gate with nothing held. Each match respends the reserve and races the
call statement. The cost is fees and margin. The gain is a free option on the price recovering.

**Smallest change.** Either keep the spacing in the take (`t0 >= reserve time + max delay`, writing the time; about
10 s an entry a reserve), or add it to 5.5 with that reason.

### RE-8 (medium): storage mass at 0.2 KAS a side behind

**What is wrong.** The tool's weight of a covenant output is 4 x 10^12 over its value (`thin_build.rs` 89-93; 2343:
"0.2 KAS: 200,000 of a block's 500,000"). An order of a side behind holds "its tip and the 0.2 KAS" (148). A
both-behind position holds 0.4 KAS (117).

A both-behind match that leaves both orders resting (`KpfOrderMatch.sil` 285-302: a remainder holds at least
`NOTE_MIN`) writes about 200,000 + 200,000 + 100,000 = **500,000 grams**: a block's whole storage mass, above the
tool's 450,000. With one side behind it is about 280,000. The tool already refuses notes under 5 KAS
(`bilateral_cmds.rs` 2845).

**Smallest change.** 3.1/3.3: the least for a side behind is the tool's 5 KAS (a both-behind position then locks
10 KAS outside both reserves), or a both-behind match fills at least one order whole. Say which.

### RE-9 (low): the both-behind end's one note must be the first entry, as flag 0

`KpfStmtApply` takes flag 0 or 1 as the first entry and flag 2 only after it (`KpfStmtApply.sil` 128-145, 163-176).
`KpfBiState` as built allows flag 1 alone after the first (`KpfBiState.sil` 201-204, 258).

A both-behind end that pays no key has only the loser's note. Written as flag 0 ("the object going on", any hash
under the id), it applies unchanged. That resolves "Not known" 4 without a fourth changed script.

Say it in 3.6. Also say who the "loser" is when nothing is owed either way (245-248).

### RE-10 (low): two copies of the take in one transaction

A both-behind entry spends "a copy of `KpfResTakeLeg`" a reserve (159-160), so two copies in one transaction. A
library of one copy a script (`lib_copy_least(1)`) has one. `KpfLibCopy` writes more after genesis (header 3-7),
11 KAS each.

Say it in 3.4 and 6. Also: the copies are "the operations of it that one block takes", so entries of every reserve
queue on the take's copies, not only on each reserve's output.

### RE-11 (low): the numbers

**Checked and right.**
- Library (by `(n + 2) x 4 x 10^12 / 450,000`, rounded up):
  - 94 scripts: 96 outputs, 8.53 → 9 KAS, 864 KAS.
  - 119: 121 outputs, 10.76 → 11 KAS, 1,331 KAS. The genesis weighs 121 x 3,636 = 440,000.
  - 64: 66 outputs, 5.87 → 6 KAS, 396 KAS.
- Chain table (5.1), recomputed:
  - R1 pays 8.63/j, so 86.3 %, 57.5 %, 43.2 %, 34.5 %.
  - R2 pays 14.89/j: all, 99.3 %, 74.5 %, 59.6 %.
  - R3 pays 21.15/j: 84.6 % at 25 %.
  - Calls: none, R1, R1-R2, R1-R3, R1-R3, R1-R4. R1 is called above a 2.38 % jump (8.63 - 6.25).
- Bond 1 % = 2 x 5 % x 10 %. Cooldown 2,601 DAA. Statement life 1,300 DAA.
- Script count: 25 = 5 + 11 + 2 + 7, as in section 6.

**To correct.**
- **Headroom.** At 11 KAS the rule takes n <= 121. The 119 library has **2 scripts of headroom**, and the 25 are (e).
- **Possibly missing scripts.**
  - The match's fee twin: the bilateral form has `KpfOrderMatch` and `KpfOrderMatchHoldingFee`; 3.11 has one
    `KpfOrderMatchBehind` "from" both.
  - A net twin for fee legs (the 19th, `KpfBiNetHoldingFee`, has none here).
  - Whether one take and one payer read legs of 111 and of 138 bytes.
  - If two of these are new scripts, the library is 12 KAS a copy.
- **13,600 bytes** (e) is plausible: the match's 4,804 plus two takes of about 4,400. Compute mass is about 17,000,
  far under the limits. Transient is about 54,000. Size is not the risk; the stack (RE-1) and storage (RE-8) are.

### RE-12 (low): the retirement of the one-side family

**What the lean set (64) loses, for everyone who would hold them under a reserve.**
- Options: `KpfBackedOpenLegOption`, the eight option payers and row scripts, and the expiry writers.
- Token legs and the vault: `KpfBackedDepositToken`, `KpfBackedAnswerTokenOut`, `KpfBackedPayVaultNote`.
- Marks and splits: `KpfBackedAnswerMark`, `KpfResApplyMark*`, `KpfBackedAnswerSplit`.
- Bids, and offers on the 171 form: seven `KpfBid*`, `KpfOfferPlace`, `KpfOfferTake*`.
- The just-reviewed B.5 holding fee of 17 scripts.

None of these exists in the bilateral form or among the 25. "One by one, after the cells" has no estimate. Options
alone are about ten twins.

**Keeping both.** 1,331 KAS of testnet coin a library is affordable, and it is locked, not spent. The real cost is
two code paths for one switch: the 171 commands kept "for its objects", two loops, two readers. Write it in
PRINCIPLES "gaps" as a gap with a condition to retire (the four features rebuilt on 249), not as a second form.
Note also that RE-11's headroom means the first feature rebuilt on 249 needs a new library anyway.

### RE-13 (low): small contradictions

- 3.5 (207-208): the void's late quarter goes "where the other side is behind, to that side's key", against 0.6's
  one payee rule. It is a small sum; say it is the exception.
- 3.9 (300-302): every fee leg of a 249 position has an end, but a 183 position's fee legs do not, so the fee's end
  depends on the other side's switch (principle 5, "one rule for every combination"). A withdrawal moves the fee in
  183 (it re-enters legs) but not in 249. Say both, or put the end on 183's twins at the next library.
- 3.7 "both called": "the first call close that lands decides the price". The two calls have two prices, and
  whoever sends first picks between them, moving value between the two reserves' claimants. Fix the price to the
  earlier call's.
- 3.1 says a side behind's price promised is the sentinel. Make sure `KpfBiDepositBehind` refuses an addition to a
  side behind's margin field.

---

### Answers to the brief's questions, in short

1. **Built code.**
   - The 12 scripts typed `byte[183]` refuse 249 by their type, and the row answers take the hash, so the 18 are
     untouched as scripts. Their positions' guarantees are not untouched (RE-3).
   - `KpfStmtState` takes only 138 or 171 (`KpfStmtState.sil` 144); bilateral statements are `KpfBiState`'s, and
     the twin is new.
   - `KpfStmtVoid`'s 216 is push(fixed) plus 183 (`KpfStmtVoid.sil` 46-55). A 249 position is shown in 282 bytes
     and falls to the ordinary void (half burned) until the change.
   - Offer notes hash the position shown, with four fields zeroed; a 249 twin works the same.
   - Two reserves and two takes in one transaction fit by bytes and by compute and transient mass. Storage mass
     needs RE-8, the copies RE-10, and the stack is unknown and grows with RE-1.
   - "Final at once": the kind-10 statement protected the reserve's time, against withdrawals racing a pending leg
     and against call-blocking (RE-7). It checked the user's margin at the market, which the orders' agreed price
     and coin counter margins replace.
2. **A side in the position facing a side behind:** worse off on liquidation, close, counter margin and payment
   (RE-2), and exposed without consent (RE-3). The side behind closing at will does not by itself hurt it.
3. **Both behind:** cycles deadlock (RE-4a). A gain is overstated against a called loser (RE-4b). Coins move by a
   hand-over or a close by both (RE-5). A busy reserve delays a note's application or a match but stops no end: a
   statement spends the position only. An owner can delay a call (RE-7).
4. **T31-1:**
   - Closed for notes of positions if `KpfBiStateBehind` rebuilds every flag-2 entry from the position's ids and
     root, and say "every", not "each note".
   - Not closed through a reserve's own statements (RE-6).
   - A lie reaches one reserve a statement (the loser's), not two. Its size is as the paper says, and not worse than
     the 171 form.
5. **Principle 8:**
   - A side behind: yes, one requirement over every leg, within four markets and one set of terms and committee.
   - A side in the position: not "no worse than today" until RE-2 and RE-3 are fixed.
6. **Retirement:** RE-12.
7. **Numbers:** RE-8, RE-10, RE-11.
8. **Order of building:** below.

### Verdict

**Build after these changes:**
1. RE-1: the take holds the owner's leave itself (the behind order as an input, or the owner's signature); the match
   holds the take; the stack is measured with it first.
2. RE-2: a side in the position facing a side behind is measured with its whole gain.
3. RE-3: no 183 becomes 249 by a hand-over or an offer; the bit's bytes; the default said (recommended: tag 26 is
   coins only).
4. RE-4: under a call the winner's legs leave at the payer's note; a claim owed to a reserve voids its withdrawals.
5. RE-5: a side behind's hand-over price goes into its reserve; a close by both and a hand-over refused under a
   call; the rest listed in 5.4.
6. RE-6: 5.3 and 0.5 corrected.
7. RE-7 and RE-8 said, with the least chosen.

### The smallest first piece

**What it is.** Entry and end of all three cells, with no calls, on the engine first and then on testnet-10:

- `KpfResOpenBilateral`, `KpfOrderPlaceBehind`, `KpfOrderCancelBehind`;
- `KpfOrderMatchBehind`, and `KpfResTakeLeg` with RE-1's leave;
- `KpfBiStateBehind` (kinds 3 and 4), `KpfBiAnswerCloseBehind` (with RE-2), `KpfBiAnswerPriceBehind`;
- `KpfResApplyLeftBilateral` (one leg).

That is nine scripts. A winner behind is paid into its reserve only when the loser pays in full, through the existing
"note holds coins" path (`KpfResApplyLeft.sil` 200-206). A partial payment leaves an IOU to the winner's owner key,
said in the piece as a stand-in. `KpfStmtVoid` is unchanged: its ordinary void serves.

**What it would show:**
- the 249 layout;
- the take's stack with the owner's leave (the first unknown);
- the bytes and storage mass of a two-reserve entry on a node;
- an end in each cell, with its note in each reserve and the rows back to empty;
- the payee rule where it is paid in full.

**What it would not show:**
- partial payment to a reserve and the IOU owed to one;
- calls of a reserve with 249 positions. A call on such a reserve freezes it in this piece, so it is testnet only,
  and it is said;
- the deadlock fix and the chain;
- hand-overs, offers, merges, nets, fees;
- the late void's quarter;
- the loop.

**Is it honest to ship as the shape?** Only as "the shape's entry and end, uncalled, with partial payments to a key".
It is not the shape. It is honest if it is called so in its status line and in the tool's help.

## As built, the first piece (4 December 2026)

The shape's entry and end, uncalled, with part payments to a key: section 9 built, on the engine and at the command
line from files, in all three cells. Nothing was sent to a node. Measured numbers are (m), with the test that printed
them.

### What works, and how it was made to work

- **Each side keeps its margin in the position or behind its own reserve**: a 249-byte position (the bilateral 183 and
  each side's reserve id) is entered by `KpfOrderMatchBehind` with one `KpfResTakeLeg` a side behind, and ended by a
  close or a liquidation (`KpfBiStateBehind`, `KpfBiAnswerCloseBehind`, `KpfBiAnswerPriceBehind`), its note applied by
  `KpfResApplyLeftBilateral`; both reserves' rows go back to empty and every coin is counted (m: `either_model.rs`
  over 4,000 random entries and ends, `cells_entered_and_ended` and eight random cycles at the engine, `either_cli.rs`
  from files).
- **A reserve is spent only with its owner's leave** (RE-1): the take checks the side's own order of tag 32 spent
  beside it, placed by the reserve's owner, naming the reserve, the leg within its units and limit. The match holds
  the take's address; the take holds the order, which only the match can spend beside a reserve. So the binding has
  no cycle (m: `owner_leave`, seven refusals).
- **Nobody writes a reserve of this form an object of any state** (the change after the coordinator's word, closing
  RE-6 and X15's path here): such a reserve has a dispute period of nothing, so `KpfStmtState` states nothing on it,
  and every other script that writes under the bilateral registry holds what it writes. Its owner withdraws by a tenth
  script, `KpfResWithdrawBilateral`, at once while it backs no leg and owes nothing (m: `reserve_takes_no_statement`).
- **A side in the position facing a side behind is measured with its whole gain** (RE-2): it is not liquidated while
  it wins and closes by its own key at any time (m: `winner_in_the_position`).
- **A participant who never chose a reserve is as before**: an order of tag 26 is coins only and never meets a side
  behind; no script takes a 183-byte position and writes 249; none of the 18 built bilateral scripts changed
  (m: `forms_apart`, `built_scripts_unchanged`).

### What was built, and where

| What | Where |
|---|---|
| The model: the 249 bytes and their file form, an order of tag 32, the match, each reserve's take with its gate, the end in each cell, the note of kind 33 and its payer, the owner's withdrawal | `crates/kpf-protocol/src/either.rs`; tests `either_model.rs` (eight) |
| The ten scripts, pinned in a list of their own | `contracts/*.sil`; `contracts/artifacts/either/`; `either_artifacts.rs`; `kpf-artifacts` (`generate_either`) |
| Their builders, and their tests at the engine | `either_build.rs`; `either_engine.rs` (eleven) |
| One library of the bilateral family with the ten, a second copy of `KpfResTakeLeg` at a genesis of one copy (RE-10) | `bilateral_build.rs` (`bilateral_lib_names`, `bilateral_lib_genesis_of`, `bilateral_lib_check`, `bilateral_lib_copy_least`, `lib_has_either`) |
| The commands, from the one entrance | `crates/kpf-cli/src/either_cmds.rs`, entered by one call in `lib.rs` (`either_cmds::route`), one line of `entrance.rs` (the book), two switches in `args.rs`; test `either_cli.rs` (two) |

### Sizes, stacks and masses (m)

| Script | Bytes | Deepest stack of 244 |
|---|---|---|
| `KpfResOpenBilateral` | 802 | 45 |
| `KpfOrderPlaceBehind` | 919 | 70 |
| `KpfOrderCancelBehind` | 1,418 | 78 |
| `KpfResTakeLeg` | 2,427 | 147 |
| `KpfOrderMatchBehind` | 3,155 | 128 |
| `KpfBiStateBehind` | 1,688 | 119 |
| `KpfBiAnswerCloseBehind` | 2,871 | 112 |
| `KpfBiAnswerPriceBehind` | 1,599 | 111 |
| `KpfResApplyLeftBilateral` | 2,218 | 115 |
| `KpfResWithdrawBilateral` | 723 | 47 |

- **The take's stack**, the risk the paper named (the gate it copies held `KpfBackedOpenLeg` at 239): 147, with the
  order's leave and the position's output checked beside the gate. The match first compiled at 4,244 bytes and ran at
  242: a helper that takes an order's 81 bytes left a copy of them on the stack at each call (60 copies at its
  deepest). Reading each order's numbers once took it to 3,155 bytes and 128.
- **A match of two sides behind with both orders resting** (RE-8): 13,347 bytes, compute mass 18,767, transient mass
  53,388, storage mass 71,070 of a block's 500,000. Of one side behind, both resting: 9,131 bytes, storage 29,951. An
  end applied: 2,692 bytes. A note applied: 4,339 bytes, compute mass 7,459 (`sizes_and_masses`).
- **The library**: 103 scripts and a second copy each of `KpfPriceCite` and `KpfResTakeLeg`, 105 outputs; with the
  main line's net twin of a holding fee (`KpfBiNetHoldingFee`, merged after this piece) 104 scripts and 106 outputs.
  The tool's rule, `(outputs + 1) x 4 x 10^12 / 450,000` rounded up to whole KAS (the fee pool one more), asks
  **10 KAS a copy** (9.51); a copy must hold that, since a genesis at 9 KAS is one transaction a block takes and at
  8 KAS is not (`fee_library_of_94`, `two3_library`, `offer_library`, their pins moved). About 1,060 KAS locked at
  10 KAS a copy.

### Departures, and why

1. **A reserve of this form takes no statement** (9.6), and its owner withdraws by a tenth script while nothing faces
   it. The paper had the reserve's own scripts serve it as built; a stated withdrawal or call writes outputs nobody
   holds, which is how anyone wrote objects of any state into a registry. A part withdrawn while legs are open, and a
   call, are left for a later piece; neither strands a coin: every side closes by its own key at any time.
2. **The take checks the position's output as well as the order**, so the leg in the reserve's row is the leg in the
   position, and a match's reserves come first among the id's outputs.
3. **The least of a side behind is 1 KAS**, not 0.2 (RE-8). Whoever applies its note has 0.2 KAS; the rest goes into its
   reserve. A side behind's order holds one least a position it may enter, and a resting one keeps one.
4. **A side in the position closes by its own key at any time**, paying the liquidation fee into the other side's
   reserve below its maintenance and the tolerance more. No addition is built in this piece, so a side below its line
   facing an owner who never liquidates would otherwise be held.
5. **One leg a position**; no merge, no net. The end's answer asks one row.
6. **A claim is a note of this form with no leg**, counted in what the reserve owes and applied by the same payer
   whenever the reserve holds something; not the 171 form's IOU. The owner withdraws nothing while it owes a claim.
7. **The statement holds more than `KpfBiState`**: it rebuilds the note (reserve, root, side, payee, key) and holds a
   second entry to the key of the side in the position. A lie nobody disputes can misstate an amount, never who is
   paid nor which reserve pays.
8. **The prices promised are the sentinels in every 249-byte position**; a side's switch of what it faces is in the
   count (10,000 A, 20,000 B) and in its order's direction (21, 22).
9. **No wait between entries** (RE-7): its reason was a call raced by entries, and nothing calls such a reserve.
10. **At the command line**: `buy`/`sell --reserve FILE` with a reserve of this form places the order and matches
    nothing (`order match` matches it); `--reserve` keeps its 171 sense for a reserve of that family's registry, told
    apart by the file.

### Unsafe as built (one list)

- **A lie nobody disputes within the position's dispute period**: a false end on a position takes, from the reserve
  behind its other side, up to all that reserve holds (5.2); the reserve's owner entered that position, and its watch
  is what disputes it.
- **A reserve's owner pays whom it chooses from its reserve's gains** (RE-5): its own order off the market against a
  colluder, then a true close. Two reserves of one participant are not told apart (5.4).
- **Notes and claims are paid first come**, as far as the reserve holds: nothing shares a shortfall among a reserve's
  counterparties.
- **A side in the position is paid later and less surely than it pays** (RE-2's table): its gain is a note applied in
  turn on one output; its counter margin is met by a gate of one row at the entry price.
- **One default calls the next** (5.1) where a winner behind is hedged elsewhere; nothing on chain bounds it.
- **A side in the position that brings only the counter margin asked** (the maintenance, 5 %) is liquidatable after an
  adverse move of 0.52 % (a long entered at 10 first at 9.9476 KAS a unit, a short at 10.0478), for 0.5 % of the
  notional into the other side's reserve: the 183 form's rule, stated by a reserve's owner whose order chose the counter
  margin (T39-8).

### Next, and how

- **A part withdrawn while legs are open, and a call**: a twin of `KpfStmtState` for this reserve whose outputs are
  held when stated (the reserve again, the amount to the owner; the call's reserve and call object), answered by twins
  of `KpfResAnswerWithdraw` and `KpfResAnswerCall` typed for this registry; then the call close of 3.7 and the called
  payers with the winner's legs leaving at the payer's note (RE-4).
- **The rest of the 25 of 3.11**, each a twin of a built script read for 249 bytes: an addition (with RE-13's refusal of a
  side behind's margin), a close by both (refused under a call), a withdrawal from the position, hand-overs and offers
  with RE-3 and RE-5's rules (the leaver behind paid into its reserve), merges and nets of the same two ids, the
  holding fee with its 138-byte leg, the payer of two to six legs, `KpfStmtVoid`'s late branch.
- **The command line**: the refund of an order of tag 32, the void, the lapse and the dismiss, the answers of a row and
  of a price, a deposit; the loop's duties (dispute, apply notes) and the Indexer reading this registry.
- **A review at the engine** (piece 7), then testnet-10.

### What only a node can show

Whether a node relays and a block takes the 13,347-byte entry of two reserves and its masses as measured; how the two
copies of the take and each reserve's one output queue under load; the time each step takes to be accepted.

## As built, the next steps (4 December 2026)

After the first piece, in this order: the loop, the watch and the Indexer follow this form; then an addition, a close
by both and a `buy` or `sell` with a reserve that matches at once; then a part withdrawn by a reserve's owner while
legs are open. Calls, hand-overs, offers, merges, nets and the holding fee on this form come after a review.

### The loop, the watch and the Indexer follow this form

**What works.** A lie on a position with a side behind is disputed by the watch as on any position, and what the
chain holds of this form is rebuilt from it as a bilateral object is:

- **The objects are bilateral objects.** An object of this form is a bilateral object of a kind of its own
  (`BilateralObj::Either`, its first byte 0xE5): a reserve with the seed of its id, an order of tag 32, a position of
  249 bytes, a statement on one with the note its first entry writes, the same disputed, a note of kind 33 with its
  leg or none. Its file is a bilateral object's file (`bilateral_cmds::load` holds it to its script, `write_bilateral`
  writes it), with `either` and, for a reader by eye, its ids, keys and amounts. The command line reads and writes
  the same files, so the loop and the Indexer read what it wrote and it reads what they rebuilt.
- **Rebuilt from the chain** (`bwatch_either.rs`, by `made_of` and `bsync::apply` as every bilateral object): a reserve
  opened (its seed of the anchor it spent), an order placed, a match's position and rests and each reserve that took
  the leg (every copy of the match's transaction read, so that the orders' and the reserves' readers each find every
  output under the id), a statement (its note from the side and the amount the stater said), its dispute, answer,
  lapse and dismiss, the note it wrote when applied, a note applied to its reserve (the reserve after, the payee's note,
  the claim; the note's value the folder's), a withdrawal. A reserve is read from the 90, 420, 69 and 171 bytes a
  script shows (`either::reserve_of_parts`). The Indexer says the objects of this form in its count, and a match is a
  trade line as a bilateral match is.
- **The loop's duties on this form** (`either::duties`, after a bilateral position's): the other side's wrong end, row
  or price disputed on its own coin, the end's dispute answered at once on its change (half the liar's bond to the
  funder); a disputed end answered (the other side's wrong one, the watched keys' right one disputed by another); a
  dispute past its time dismissed, a point nobody answered lapsed (the position again); a statement that stood applied,
  the counterparty's too, never one judged wrong (the verdict kept across rounds); a note that pays a watched key, or
  one into a reserve of theirs, applied to its reserve where the folder holds that reserve's file. A watched key's
  reserve and the reserves its notes and positions name are watched and learnt with them.

**Tested.** `either_watch_cli.rs`: the chain built at the command line (a reserve, two orders, the match with the
take, B's close at 7 KAS while the market is at 10); the Indexer, against a node of a script, rebuilds every object
(the reserve as opened and after its take, the two orders, the position, the statement; the match a trade); A's
delegate, begun from that folder, judges the close WRONG at its price and disputes it; unanswered, the point lapses:
the position again; B's close at the market's price once its time after the lie came is applied by A's delegate when
it stood, and its note applied to A's reserve, which pays B's 10 KAS. `bwatch_either::tests`: a lie on the end itself
(B's note asks 30 KAS where the rule asks nothing) taken by `KpfBiStateBehind`, read from its transaction with its
note, judged WRONG at point 0, its dispute and the answer chained on it taken by the engine, the position again.
`either_model::objects_read_back`: each object's bytes read back to the same object, a reserve from its parts, a
statement's note not its first entry and a note's leg not its root refused.

**Not yet so.** The loop does not liquidate a side in the position of this form, nor answer a row or a price of its
own statement (it alarms, as for a bilateral position); a note whose reserve's file the folder does not hold waits for
it (an alarm says so); a claim waits while its reserve holds nothing (a line says so).

### An addition, a close by both, and a buy that matches at once

**What works.**

- **An addition** (`KpfBiDepositBehind`, 589 bytes, deepest stack 34 of 244): `KpfBiDeposit` of the 249-byte form.
  Anyone adds, nobody signs; the margin of a side in the position is raised and the position holds the addition, its
  time written as a bilateral addition writes it. A side behind is refused at the script: the place of its reserve's
  id holds 32 bytes that are not zero (its reserve backs it, and nothing it keeps in the position is a margin).
- **A close by both** (`KpfBiCloseBothBehind`, 776 bytes, deepest stack 49): `KpfBiCloseBoth` of the 249-byte
  form. The two sides sign every output, and the one object it writes under the id is the note an end writes: of the
  side `ns`, which is behind, its reserve, root, payee and key rebuilt from the position, asking what the two agreed,
  holding a note's least and a side's least more where it pays into the other side's reserve. So the leg leaves each
  reserve behind a side when the note is applied, as after an end; nothing else is written under the id. The tool's
  `position close --both --price X` writes the note an end of a side behind at X writes, with no fee, and the rest to
  the side in the position; both keys sign (`--key`).
- **`buy` and `sell --reserve MINE --dir BOOK` match at once**, as a bilateral `buy` meets a resting order: the best
  resting order of tag 32 in the book that crosses the limit and takes a side behind is met by an order of mine behind
  my reserve at THAT order's limit, its least fill all of it, then the match with my take (and the other side's reserve
  where it is behind too). With a node my order is waited for in a block before its match, and the next crossing order
  is met after; with none, the first alone. Orders of other terms, of tag 26 or that take no side behind, and my own,
  are passed over and said. With no `--dir` my order rests at my limit, and matches nothing.

**Tested.** `either_engine::a_side_in_the_position_adds_margin` (the addition taken, the position holding it; the side
behind refused at the script); `either_engine::a_close_by_both_writes_the_note` (in each cell, the note applied and
every row empty, the winner behind paid into its reserve; a note of another reserve and one below its least refused at
the script); `either_cli::an_addition_a_close_by_both_and_a_buy_that_matches` (B adds 5 KAS, A's side refused; a close
by both refused with one key, made with two: A's note asks nothing, B is paid 15 KAS; then A's `buy` meets B's
resting order at 12 KAS at once, and with no crossing order matches nothing and says so).

**The library**: 106 names, 108 outputs at one copy; still 10 KAS a copy (9.69 KAS at the tool's rule), a
genesis at 9 KAS one a block takes and at 8 KAS not; every pin of the count moved.

### A part withdrawn by the owner while legs are open, and the loop's liquidation

**Retired by review T39** (see "Corrections of review T39" at the end). A withdrawal stated at prices while legs are
open (`KpfResStateBilateral`, 1,071 bytes) and its void by a note or an order that waits for the reserve
(`KpfResVoidWithdrawBilateral`, 1,134 bytes) were built here, and are out of the library: the rule they served counted
a gain that a side in the position could not pay (T39-3), read nothing of the claims a reserve owes (T39-1), was
disputed by the watch at points the liar answers right (T39-2), and let withdrawals back to back hold every note
(T39-4). Their sources are in `contracts/legacy/`. The owner's withdrawal while legs are open is now at once, by
`KpfResWithdrawBilateral`, keeping the worst case of every unit (the corrections).

**What stays: the loop liquidates on this form** (job `liquidate`, the participant's own loop) as on a bilateral
position: the other side, in the position, at the newest grid reading of its market where it stands below its
maintenance less the tolerance with its whole gain counted (`Either::ends_by`), the watched side's time passed, its
bond within `--bond-max`. A side behind is never liquidated in the position. Tested:
`either_watch_cli::the_loop_liquidates_a_side_in_the_position` (nothing at 10 KAS; at 13 KAS A's loop states B's
liquidation).

### Next, and how (after the liquidation)

Each of these is a step of its own, the watch, the Indexer and the tool following it in the same step.

- **Several legs in one position of this form**: built ("Several legs", below).
- **The holding fee on this form**: built ("The holding fee", below). What a reserve that pays holds is thirty days of
  the fee from the leg's clock, not the fee to the payer's next possible end: the owner's withdrawal reads no time, and
  that end is about 70 seconds away.
- **A hand-over and an offered side** under RE-3 and RE-5: twins of `KpfBiHandOver`, `KpfOfferPlaceBilateral` and
  `KpfOfferTakeBilateral` typed for 249 bytes; the incoming side's switch only as the staying side's order bit allows
  (a side that took tag 26 faces only a side in the position); the leaver behind paid into its reserve by a note
  with the leg (the reserve's row loses the leg, the incoming reserve's row gains it by its own take beside its
  owner's order).
- **A reserve below its requirement**: in place of a call, a statement of a shortfall by any counterparty (a twin of
  `KpfResStateBilateral` for kind 11 whose outputs are held: the reserve again, called, and the call's object),
  answered by `KpfResAnswerCall`; under it a winner's legs leave at the payer's note (RE-4), and what it holds is shared
  by the call's rule (`KpfResCallPay`'s pro rata of the 171 family) rather than first come. (No withdrawal holds a
  reserve of this form since review T39: there is none for a claim to void. `KpfResStateBilateral` is retired, in
  `contracts/legacy/`: the shortfall's statement is a twin of it for kind 11 only, its outputs held, and its call's
  bond sized to the stater's stake.)

What the builder of several legs leaves for whoever follows:

- **Every new rule gets its own fixed part, or its own moving length.** An answer whose verdict 0 writes the position
  again, shown a statement of another rule it can rebuild, voids every true statement of it. A position with a fee leg
  is such another rule: give it a mark of its own in its fixed part (as several legs have 34; for example 35 for a
  position with a holding fee, one leg or several), so that neither the no-fee twins nor the fee twins rebuild the
  other's, and twin the statement, the end's and the price's answers, the close by both, the merge, the net and the
  payers for it, or build the fee scripts to take both marks and compute each rule exactly.
- **The fee's bound where the payer is behind** is what `either::kept` counts: built (thirty days of it, in the basis
  the withdrawal now reads).
- **A hand-over of a merged position** moves one row's several legs at once: the incoming reserve takes them by a take
  of several legs (a twin of `KpfResTakeLeg`), or the paper's "a merged position is handed over by a newcomer in the
  position, or split by closing" holds.
- **The library**: 113 names at 11 KAS a copy. The tool's rule asks 12 KAS from 121 names (123 outputs); a genesis at
  11 KAS stays within a block to about 136 outputs.

## Read at the engine (review T39; 4 December 2026; one reviewer; the position with a switch a side at `7b85453`; `auditT39_either.rs` of eight tests, `auditT39_cli.rs` of one)

The owner's leave held: no way was found to spend or write another's reserve, to forge a note, or to touch by a close
of both a reserve neither signer owns; nobody is liquidated while winning, to the sompi at the edge. To correct, all
in the owner's withdrawal while its legs are open: it reads nothing of what the reserve owes on claims (T39-1); the
watch disputes a false withdrawal at the wrong point and loses its bond (T39-2); the rule counts a gain against a side
in the position beyond that side's margin (T39-3); withdrawals stated back to back hold every note of a reserve
(T39-4). Four low findings.

Read at 7b85453 (`git diff 525a00e 7b85453`): docs/DESIGN-RESERVE-EITHER-SIDE.md whole, docs/PRINCIPLES.md, the
thirteen scripts, `either.rs`, `either_build.rs`, `either_cmds.rs`, `bwatch_either.rs`, and the built scripts this form
leans on (`KpfStmtState`, `KpfStmtApply`, `KpfBiState`, `KpfResAnswerWithdraw`, `KpfResAnswerRow`,
`KpfResAnswerPrice`, `KpfBackedDeposit`, `KpfBackedHandOver`, `KpfOfferPlace`, `KpfOfferTake`, `KpfBackedCloseEmpty`,
`KpfResApplyLeft`). No node, no network. Nothing changed but two new test files and their two `[[test]]` entries.

Words as PRINCIPLES.md asks: "a side in the position", "a side behind a reserve", "the reserve's owner".

### Summary

| # | Sev. | One line | Shown |
|---|---|---|---|
| T39-1 | high | The owner withdraws, by a statement, coins its claims are owed: `KpfResStateBilateral` and the built `KpfResAnswerWithdraw` read nothing of what the reserve owes (20.8 KAS taken while B is owed 17.2 KAS) | engine |
| T39-2 | high | The watch disputes a lying withdrawal at the wrong point: a false price at a row's point (1 to 4), false sums at the end (0); the stater answers RIGHT, the watch's bond is lost and the lie stands | engine and command line |
| T39-3 | high | The withdrawal rule counts a gain against a side in the position beyond that side's margin: at the true price, no lie, the owner takes 137.48 of 150 KAS; C's gain of 100 KAS is paid 19.12 KAS | engine |
| T39-4 | medium | Withdrawals stated back to back hold every note of the reserve's counterparties for good: the "pause" (twice the max delay) is spent inside the 600 DAA of the dispute period | engine |
| T39-5 | low | `KpfBackedDeposit` (the owner's addition, a 171 script) writes a reserve of this form; the chain reader rebuilds nothing after it | engine (the script); reading (the reader) |
| T39-6 | low | An order of tag 32 naming another's reserve is placed by anyone and shown in the book as "behind a reserve"; `buy --dir` meets it first, its match fails, and it stops there | reading |
| T39-7 | low | A withdrawal's dispute bond is a tenth of all the reserve holds and owes (1,000 bps at the defaults), whatever the disputer's stake: 30 KAS for a 300 KAS reserve | reading |
| T39-8 | low | The paper's lists are not current: "The owner withdraws nothing while it owes a claim" (Departures 6), "the loop, the watch and the Indexer do not follow this form" (Unsafe as built), "the pause between them" | reading |

What held (checked, no finding): (i) the owner's leave at the take (owner, sid, direction, units, limit, terms; a cancel
beside it; one order for two takes); no script of the 107 writes an object of a state the sender chooses under the
bilateral registry (below); the 171 scripts that could write a reserve of this form either need the owner's signature
or objects that cannot exist under this registry; RE-2 at its boundaries, sompi by sompi, both ways; the library's
genesis rule.

---

### Shown at the engine

#### T39-1 (high): a withdrawal stated while the reserve owes claims

**What happens.** A's reserve holds 12 KAS and backs two legs of one row: A short 10 at 10 against B long in the
position, A long 10 at 10 against C short in the position (20 KAS). At 13 KAS B closes: its note asks 30 KAS; applied,
A's reserve pays 12.8 KAS (what it held and the note's 0.8) and writes B a claim of 17.2 KAS (`owed` 17.2). C closes:
its note brings C's 20 KAS and 0.8 into A's reserve (held 20.8 KAS, no leg open). Then:

- `KpfResWithdrawBilateral` refuses (owes something): as built.
- The same withdrawal stated by `KpfResStateBilateral` (all 20.8 KAS, rows empty) is taken; disputed at its end, the
  built `KpfResAnswerWithdraw` answers RIGHT (a WRONG verdict is refused); applied, the owner is paid 20.8 KAS and its
  bond; the reserve holds nothing and still owes B 17.2 KAS. B's claim cannot be applied ("a claim is applied where the
  reserve pays something").
- The owner orders it: it applies C's note itself and chains its statement on that output, before B's loop sees the
  reserve hold anything. While the statement stands the reserve takes no note and no claim.

**Where.** `contracts/KpfResStateBilateral.sil` 119-122 (checks the second key, the dispute period and the call; reads
`OWED_AT` only for the bond, 159); `contracts/KpfResAnswerWithdraw.sil` 248-251 (`has + sn - basis >= need`: what the
reserve owes is not counted); `crates/kpf-protocol/src/either.rs` 1027-1033 (`withdraw_stated`: no `owed` check);
`crates/kpf-cli/src/either_cmds.rs` 369-377 (the tool states it whenever a leg is open, whatever is owed). The paper's
"Departures" 6 says "The owner withdraws nothing while it owes a claim".

**Test.** `crates/kpf-protocol/tests/auditT39_either.rs`, `t39_1_a_withdrawal_stated_while_claims_are_owed`.

**Smallest fix.** `KpfResStateBilateral`: `require(mv.slice(76, 84) == z8)` (as `KpfResWithdrawBilateral` 89), and
`either::withdraw_stated` the same. (The equity rule of `KpfResAnswerWithdraw`, which serves the 171 family too, also
does not subtract `owed`: to look at there.)

#### T39-2 (high): the watch disputes a lying withdrawal at the wrong point

**What happens.** The points of a withdrawal's statement are 0 its end (`KpfResAnswerWithdraw`), 1 to 4 its rows
(`KpfResAnswerRow`), 5 and up the prices of its list (`KpfResAnswerPrice`, `at >= 5`). The watch of this form
(`judged_withdrawal`) gets two of the three wrong:

1. **A false price.** A's reserve (30 KAS) backs A long 10 at 10; the market is at 10. A states a withdrawal of all 30
   KAS at 13 (within the rule at 13: `draw_max` 30 KAS; beyond it at 10: `draw_max` 21.37 KAS). B's watch, its feed at
   10, prints `WRONG ... (point 1)` and `dispute: the point 1, a bond of 3 KAS`, then "its price is answered by the owner
   with the committee's citation (KpfResAnswerPrice)". At the engine, point 1 is answered RIGHT by `KpfResAnswerRow`
   (the row is right at the price stated; a WRONG verdict is refused); the disputer's bond is lost, a quarter of it to
   the liar. Point 5 would have been answered WRONG by `KpfResAnswerPrice` with the committee's 10.
2. **False sums.** A's reserve (30 KAS) as above, at the true price 10, its trace's last row saying the net and the
   gross are worth nothing. `KpfResAnswerWithdraw` reads the sums from what was said ("No row is read, because the sums
   are the last row's"), so the end is answered RIGHT by the stater; the lie is row 4's (`KpfResAnswerRow`: WRONG). The
   watch judges the end by the model's own trace of the amount and prices it reads (`Reserve::draw_end_right`), finds it
   WRONG at point 0, disputes point 0, and its own answer (built of the honest trace) is not of the statement.

Either way a withdrawal beyond the rule stands although a watch disputed it: up to all the reserve holds leaves it, and
its counterparties' gains become claims. The position's watch (`judged`, `Either::wrong_point`) is right; only the
withdrawal's is wrong.

**Where.** `crates/kpf-cli/src/bwatch_either.rs` 532-535 (point 0 by `draw_end_right` of `Draw::read(said)`), 549
(`i as i64 + 1`: a row's point for a price), 599-601 (the message), 661 and 673-681 (the answer of the honest trace).
`contracts/KpfResAnswerPrice.sil` 198 (`at >= 5`), `contracts/KpfResAnswerWithdraw.sil` 207-224.

**Tests.** `auditT39_either.rs`: `t39_2_a_false_price_disputed_at_a_row_point_stands`,
`t39_2b_a_false_sum_disputed_at_the_end_stands`; `crates/kpf-cli/tests/auditT39_cli.rs`:
`t39_2_the_watch_disputes_a_false_price_at_a_row_point` (the watch, from files).

**Smallest fix.** In `judged_withdrawal`, take `Traced::read(said)` and `Reserve::trace_wrong_point(&t, false, ...)`
for the end and the rows (they judge what was said, as the scripts do), and dispute a price at `4 + e`, `e` the entry
of the list that row's `at` names (one market: point 5); answer the end with `reserve_answer_withdraw_t` of the trace as
said.

#### T39-3 (high): a withdrawal against a gain the other side cannot pay

**What happens.** A's reserve (150 KAS) backs A long 10 at 10 against B short in the position with the least it may
bring (5 KAS: the counter margin asked, the maintenance), and A short 10 at 10 against C long in the position. The
price goes to 20. B's loss is 100 KAS, of which its 5 KAS can be paid; nobody but A's key liquidates B
(`KpfBiStateBehind` 167-171: kind 3 is the other side's key). The row nets to nothing, so the rule asks only the gross
part (12.52 KAS at 20) and counts the long leg's gain at the market against the short's loss. A states a withdrawal of
137.48 KAS at the TRUE price: taken, answered RIGHT at its end, applied. C closes at 20: its note asks 100 KAS; A's
reserve pays 13.32 KAS, a claim of the rest. B's position ends: its 5 KAS and 0.8 come in, and C's claim is paid 5.8.
**C is paid 19.12 KAS of its 100 KAS gain; the reserve held 150 KAS before.** No lie, no off-market price, nothing to
dispute. C closing first does not help: the owner states the withdrawal while C's close stands, and the reserve, a
statement, takes C's note only after the withdrawal is applied. With B a second key of A's, it is a free option: the
price falls, C pays; it rises, C is not paid.

Not in the paper's lists: "a reserve's owner pays whom it chooses" names an off-market order and a close; "a side in
the position is paid ... less surely" names the gate at entry.

**Where.** `contracts/KpfResAnswerWithdraw.sil` 237-251 (the requirement and the equity at the market of the net);
`contracts/KpfResStateBilateral.sil` 150-155; `crates/kpf-protocol/src/reserve.rs` 1549-1559 (`draw_max`). The same
rule answers the 171 family's withdrawals (`KpfStmtState` kind 5); not run there.

**Test.** `auditT39_either.rs`, `t39_3_a_withdrawal_against_a_gain_the_other_side_cannot_pay`.

**Smallest fix.** Until the ledger can say what each leg can collect, no part withdrawn while legs are open: retire
`KpfResStateBilateral` (its owner closes and withdraws with `KpfResWithdrawBilateral`), or let it count no gain (a basis
kept by direction in each row, each direction's loss at the stated price counted, its gain not).

#### T39-4 (medium): withdrawals back to back hold every note

**What happens.** A withdrawal writes the reserve's time `t0 + 2 x max delay` (200 DAA at the defaults); it is applied
after its 600 DAA. At its application the time has passed, so the owner states the next at once, at the grid time of
the application. Three withdrawals of 0.5 KAS stated so are each taken. The reserve is a statement all the time but the
instant between two transactions, which the owner fills by chaining; every note and claim of its counterparties waits
(their ends are applied, their notes are not). Cost to the owner: fees; its bond (a tenth of the reserve) comes back at
each application, the 0.5 KAS to its own key. The paper says "keeps it so but for the pause between them (twice the max
delay)": that pause is inside the dispute period.

**Where.** `contracts/KpfResStateBilateral.sil` 133 and 154; `contracts/KpfStmtApply.sil` 112-116; paper lines
1457-1461.

**Test.** `auditT39_either.rs`, `t39_4_withdrawals_back_to_back_hold_every_note`.

**Smallest fix.** Write the time from the end of the statement's life: `t0 + 2 x (max delay + DISPUTE_MIN)` and as much
again after it (the answer's `next` follows), or build the twin of `KpfResVoidWithdrawByNote` the paper names, so that a
note voids the statement.

#### T39-5 (low): the owner's addition by `KpfBackedDeposit`

`KpfBackedDeposit` takes a reserve of this form (a 171-byte object with no second key) and writes it with what it holds
raised, its owner signing (another key refused). It is the owner's leave, and it is the only addition such a reserve
has (`reserve deposit` is "not built" at the command line, `either_cmds.rs` 96; the tests write a richer reserve "by
hand", `either_engine.rs` 653-655). The chain reader (`bwatch_either.rs` 198-212) rebuilds no reserve after it: the
folder's file goes stale and the loop's notes on that reserve fail at the engine. Test:
`backed_deposit_writes_a_reserve_of_this_form`. Fix: read `KpfBackedDeposit` among a reserve's spenders (`candidates`),
and serve `reserve deposit` with it.

### By reading

#### T39-6 (low): orders naming another's reserve

`KpfOrderPlaceBehind` (118-120) lets anyone place an order of tag 32 naming any reserve; only the take refuses it. The
book lists it as "behind a reserve" (`either_cmds.rs` 634). `buy`/`sell --reserve MINE --dir` passes over orders of
other terms, coins only and its own (716-724), not over an order whose owner is not its reserve's: it places my order at
that order's limit, the match fails at the take, and it stops ("YOUR ORDER RESTS", 790-793) without trying the next
order. One such order at the best price keeps every `buy` from the real ones. Fix: pass over an order whose `sid`'s
reserve (in `--dir`) has another owner, and go on to the next on a failed match.

#### T39-7 (low): the dispute bond of a withdrawal

A withdrawal stated by `KpfResStateBilateral` bonds `(held + owed) x bond rate` (159-161), 1,000 bps at the tool's
default: 3 KAS for 30 KAS, 30 KAS for 300, 1,000 KAS for 10,000. A dispute posts the same. A side in the position with
a 10 KAS stake facing a 10,000 KAS reserve must post 1,000 KAS to dispute a withdrawal that takes its gain; a watch whose
`--bond-max` is below it only alarms. Fix: a withdrawal's bond of the amount withdrawn (or the reserve's requirement),
not of all it holds.

#### T39-8 (low): the paper's lists

- "Departures" 6, "The owner withdraws nothing while it owes a claim": not so since `KpfResStateBilateral` (T39-1).
- "Unsafe as built (one list)", last line, "The loop, the watch and the Indexer do not follow this form": superseded by
  "As built, the next steps"; the list should say instead that the watch judges a withdrawal at the wrong points
  (T39-2).
- "Unsafe as built, and next": the pause (T39-4).
- Missing from the lists: T39-1, T39-2, T39-3, T39-4, T39-7, and that a side in the position that brings only the
  counter margin asked (the maintenance, 5 %) is liquidatable after an adverse move of 0.52 % (the liquidation first
  stands at 9.9476 KAS a unit for a long entered at 10, at 10.0478 for a short), for 0.5 % of the notional into the
  other side's reserve: the 183 form's rule, now stated by a reserve's owner whose order chose the counter margin.

### Checked, no finding

- **(i) The take.** Seven refusals exist (`owner_leave`). Read further: the order is bound to the reserve's owner and id
  and to the whole 201 bytes of terms (so its periods); direction by side (21/22 where the other is behind); `n` within
  units and min fill; `x` within its limit and the market's; the order is under the reserve's id and the id has
  exactly `2 + nb` inputs, so a cancel (one input of its id) cannot run beside a take; an order of tag 32 is rebuilt
  only by the match and the cancel; `KpfOrderMatch` and `KpfOrderMatchHoldingFee` rebuild tag 26; two takes of one
  reserve cannot both find it; the take and the match bind the same output (`OpCovOutputIdx(id, nb)`).
- **(i) Objects of any state under the bilateral registry.** The one writer of a chosen state is `KpfStmtApply` of a
  statement's entries. `KpfStmtState` takes only 138 or 171 bytes with a dispute period of 600 or more: a reserve of
  this form has none and nothing writes one (`KpfBackedDeposit`, `KpfResStateBilateral`, `KpfStmtApply` keep 93..120;
  `KpfBackedHandOver` 105 and `KpfOfferPlace`'s `timeOf` 100 refuse a reserve); no 171-byte position and no tag-7
  anchor stand under this registry. `KpfBiState` kinds 3 and 4 write payments only (258, 203), kind 2 its position;
  `KpfBiStateBehind` and `KpfBiCloseBothBehind` rebuild the note; `KpfResStateBilateral` holds its two outputs;
  `KpfBiCloseBoth` writes nothing under the id. The 171 payers take tags 7 and 8 only (`KpfResApplyLeft` 114,
  `...Many` 127), whose notes cannot be written here. So no note of kind 33 or of the 171 form can be forged: 9.6 holds.
- **(i) A reserve spent by a 171 script.** Those that write a reserve are the owner's (`KpfBackedDeposit`,
  `KpfResPutRowOption`, `KpfResRemoveRowOption`) or need an object that cannot stand here (a 171 note, an IOU, a call, a
  kind-10 statement, a 171 position). `KpfBackedCloseEmpty` needs a chain of 32 zero bytes, which no reserve's fixed
  part is. A reserve's owner key is never rewritten in this form (hand-over and offer refuse a reserve): "Not known" 6
  is closed for it.
- **RE-5, a close by both.** The note's reserve is side `ns`'s, whose key is its owner (the take checked it) and signs:
  two sides take nothing from a reserve neither owns.
- **(ii) RE-2 at its boundaries** (`re2_boundaries_at_the_engine`): around the edge, at four prices a sompi apart, both
  ways (a long in the position facing a short behind, a short facing a long behind), the engine's verdict on a
  liquidation stated by the side behind equals the model's, the other verdict refused, and none stands while the side
  in the position wins. A tag-26 order is matched only by `KpfOrderMatch`; no script turns 183 into 249.
- **Coins.** In T39-1 and T39-3 two legs of one row, notes applied in both orders, claims written and paid: rows, gross
  and basis back to nothing and every payment the model's. Not run: a long random sequence of many legs a reserve.
- **The library** (`library_genesis_masses`, funded by 3,000 KAS): 107 at 9 KAS a copy 484,397 storage mass (110
  outputs, 9,749 bytes), at 10 KAS 436,002; with a fee pool at 9 KAS 488,841, at 10 KAS 440,002; one script more (108)
  with a fee pool at 9 KAS 493,285, at 10 KAS 444,002. The tool's rule asks 10 KAS (9.78) and is honest with some
  50,000 to spare; it asks 10 KAS up to 109 names and 11 KAS from 110. 9 KAS still fits a 108th; it is the change
  output that would tip it (a small change counts `4 x 10^12 / value`).
- **Sizes and stacks**: as pinned in `either_engine::sizes_and_masses` and the paper's tables (the thirteen; the last
  three in "As built, the next steps"). Not measured again.

### Tests added

- `crates/kpf-protocol/tests/auditT39_either.rs` (8): `t39_1_...`, `t39_2_...`, `t39_2b_...`, `t39_3_...`, `t39_4_...`
  (faults as found, "to turn when corrected"), `re2_boundaries_at_the_engine`,
  `backed_deposit_writes_a_reserve_of_this_form`, `library_genesis_masses`.
- `crates/kpf-cli/tests/auditT39_cli.rs` (1): `t39_2_the_watch_disputes_a_false_price_at_a_row_point`.
- Registered in `crates/kpf-protocol/Cargo.toml` and `crates/kpf-cli/Cargo.toml`.
- The whole suite with them (`cargo test --workspace --jobs 2`): **1,341 passed**, 0 failed, 0 ignored (134 suites;
  1,332 before and these 9). Nothing committed.

## Corrections of review T39 (as built, 4 December 2026)

**The answer in one line.** No withdrawal is stated on a reserve of this form any more: its owner withdraws at once,
while it owes nothing, and keeps what every unit it backs is worth at its market's limit. No gain of the reserve is
counted, so nothing it would collect from a side that cannot pay lets a coin out; and since nothing is stated, nothing
is held, judged or disputed.

**Why not the rule of a gain capped at the margin.** A reserve's ledger keeps, a row, the net and the gross units and,
for the reserve, one sum of what its legs were entered at. What a counterparty can truly pay is each leg's other side's
margin, which no row holds; two legs of one direction at two entries already hide one's loss behind the other's gain.
No statement can show every leg a reserve backs and prove it is every one (nothing is read without being spent). So a
gain cannot be counted "as far as that side's margin" from what the ledger holds. What can be counted without any
price is the worst: no price is entered or stated above the market's limit (`KpfOrderMatchBehind`, `KpfStmtAnswerRow`),
so a side facing the reserve gains at most what its units are worth there, a long the units at its entry, a short the
units at the limit. The rule keeps that, and counts no gain. What it costs: on a market whose limit is the price cap
(the testnet market's, 1,000,000 KAS a unit), a reserve with any leg open withdraws nothing in practice; its owner
closes its legs (at will) and withdraws. A market with a limit near its prices lets the owner take what is above it.

| # | What was done | Shown by |
|---|---|---|
| T39-1 | No withdrawal is stated on this form (`KpfResStateBilateral` out of the library); `KpfResWithdrawBilateral` refuses one while the reserve owes, as before | `auditT39_either::t39_1_...` turned: refused while B is owed; the twin out of the library; B's claim paid in full from C's coins |
| T39-2 | No withdrawal is stated, so the watch has none to judge: `judged_withdrawal`, the void job and the reading of a withdrawal stated are gone from the watch and the Indexer; `KpfStmtState` refuses a statement on such a reserve (its dispute period is nothing), as before | `auditT39_either::t39_2_no_withdrawal_is_stated_on_this_form`; `auditT39_cli::t39_2_no_withdrawal_is_stated_for_a_watch_to_judge` (`--t0 --price` unknown, the withdrawal refused, the watch finds nothing) |
| T39-3 | `KpfResWithdrawBilateral` takes a part while legs are open, keeping `sum over rows of worth(gross, the row's limit)`; no gain counted; its ledger's gross sum is its rows' (no unit counted elsewhere). `either::kept`, `either::withdrawn` | `auditT39_either::t39_3_...` turned: the reviewer's 137.48 KAS refused (the model and the script), C paid its 100 KAS in full; `either_engine::a_part_withdrawn_while_legs_are_open` (limit 20 KAS a unit: 100 of 300 KAS taken with a leg open, one sompi more refused, B's gain then paid in full) |
| T39-4 | Nothing is stated, so nothing holds a note: two withdrawals at once back to back, a note applied right after | `auditT39_either::t39_4_withdrawals_hold_no_note` |
| T39-5 | The chain's readers rebuild the reserve after `KpfBackedDeposit`; `reserve deposit --reserve R --amount KAS` serves it (the owner's key) | `bwatch_either::tests::the_owners_addition_is_read`; `either_cli::a_part_withdrawn_while_a_leg_is_open` (B's addition refused, A's made) |
| T39-6 | The book shows an order behind a reserve of another key as not takeable; `buy`/`sell --dir` passes over it (and one whose reserve is not in `--dir`), and goes on to the next order after a failed match | by reading; `either_cli` unchanged where the book is honest |
| T39-7 | Moot: no withdrawal is stated, so no withdrawal's bond | |
| T39-8 | The lists brought to what is built: "Departures" 6 holds again; "Unsafe as built" says the liquidation of a side that brings only the counter margin asked, in place of a line that "As built, the next steps" had overtaken; "A part withdrawn" retired, its section rewritten | this section |

**Sizes.** `KpfResWithdrawBilateral` 723 to 1,290 bytes, its deepest stack 50 of 244 (a loop over the four rows);
no other built script's bytes changed. **The library**: 106 names, 108 outputs at one copy (`KpfResStateBilateral` and
`KpfResVoidWithdrawBilateral` out), 10 KAS a copy (9.69 KAS at the tool's rule); a genesis at 9 KAS is one a block takes
and at 8 KAS is not; every pin of the count moved.

**Unsafe as built, still.** A lie nobody disputes on a position its owner entered; an owner paying whom it chooses from
its gains (an off-market order, a close by both); notes and claims first come; a chain of defaults. The owner's
withdrawal keeps the worst case of the market's limit, which is only as near as the market's limit is.

## Several legs (as built, 4 December 2026)

**What works.** A position of this form holds one to six legs of one market, merged from positions of the same two
keys and the same two reserves, set off two legs at a time, and ended over every leg; each side behind keeps every leg
in its reserve's row, leg by leg, from the entry that took it to the note that takes it out.

- **The fixed part of several legs.** A position of two legs or more is closed by its terms, the root of its legs and a
  mark: `blake2b(terms + push(root) + i9(34))` (`Either::fixed`, `LEGS_TAG`). A position of one leg keeps the bilateral
  form's. Why: the one-leg answer (`KpfBiAnswerCloseBehind`) rebuilds any position whose fixed part is `blake2b(terms
  + push(root))` and calls an end of several rows wrong; shown an end of a merged position, it would void every true
  close of it (the stater's bond lost, the disputer's back), and nobody could end the position. With the mark, no
  script of one leg rebuilds a position of several, and none of several rebuilds one of one. So each has its own
  twins: **`KpfBiStateLegsBehind`** (the statement), **`KpfBiAnswerCloseLegsBehind`** (the end over a trace of n rows,
  two or more, its last row summing every leg; no leg named), **`KpfBiAnswerPriceLegsBehind`** (the price of row i, the
  point 2i), **`KpfBiCloseBothLegsBehind`**; each the one-leg script with the mark in its fixed part. The rows' answer
  (`KpfStmtAnswerRow`), the dispute, the application, the lapse, the void and the addition take the position's hash or
  fixed part as given, and serve both.
- **`KpfBiMergeBehind`**: `KpfBiMerge` of this form. Two positions of the same two keys and the same two reserves (the
  second read turned where its keys stand the other way round: sides, reserves and legs turned), of one market, no
  more than six legs together. The legs stand side by side, the margins (a side behind has none) and the counter
  margins sum, nothing is promised; a side takes a side behind in the one position where it did in both. Who signs,
  and when, as `KpfBiMerge`: nobody where neither side stated, one side's key alone, or both; unless both sign, two
  max delays after a position that carries a position cooldown. No reserve is shown: each leg is already in its
  reserve's row. Each side behind had a least in each position; the one keeps one and the other goes back to that
  side's key (it came from that side's order, not from its reserve).
- **`KpfBiNetBehind`**: two legs of opposite directions set off by the smaller's size `u`, at their own entries. A
  gains what the `u` units owe between the two entries. The units leave each reserve behind a side by a note of kind 33
  whose root is the chain of the two pieces (each leg's `u` units at its entry), as an end's note: of the side behind,
  or of the side that loses where both are behind (paid into the winner's reserve). A side in the position that loses
  pays from its margin into that note (refused where its margin would fall below nothing); one that gains is asked of
  the reserve. Who signs and when as `KpfBiNet`; whoever sends it pays the note's least. One leg or more is left (two
  that cancel whole where they are all: the two close); one left, the position has the fixed part of one leg again.
  Legs of one direction are not joined: their entries' rounding would stay in a reserve's basis. The counter margins
  are kept (the bond stays as it was).
- **`KpfResApplyLeftManyBilateral`**: `KpfResApplyLeftBilateral` of two to six legs of one market: shown the legs,
  their chain the note's root, each leaves the reserve's one row of that market from the side it backs; paid as far
  as the reserve holds, into the payee's reserve by a note with the same legs, the rest a claim (applied by the one-leg
  payer). The many-leg payer at an end and at a net.
- **The model** (`either.rs`): `Either` of one to six legs (`check`, `fixed`, `file_bytes` of every leg, `read_prefix`),
  `ended` over a trace of a row a leg, `ends_by` and `both_at` at one price a leg, `merged`, `netted`, `net_pieces`,
  `turned`, `named` (the twin of a script for a position of several legs), `apply` of a note's legs, `chain_of`. A note
  of this form keeps its legs (`EitherObj::Note { legs }`). **The builders** (`either_build.rs`): `merge_behind`,
  `net_behind`, and the end, the answers, the close by both and the payer choosing the twin by the legs.
- **The watch, the Indexer and the tool.** The chain's readers rebuild a merge (the one position of any two the folder
  holds), a net (the position after and the note of the pieces), the twins' statements and the payer of several legs;
  the loop answers an end of several legs by the twin and applies a note of several legs by its payer. `position merge
  --position P --with Q [--alone | --both]`, `leg net --position P --legs I,J [--alone | --both]`; `position close`,
  `statement answer`, `position close --both` and `reserve apply-note` choose the twin; `show` lists the legs.

**Tested.** `either_engine::several_legs_merged_netted_and_ended`: three positions of A behind and B in the position
(the third with A's key as side B), merged by nobody's signature into two legs and then three (turned), A's second
least back, a forged merge refused; legs 0 and 2 set off by 8 units, A gains 16 KAS from B's margin, two long legs
refused; the note of the two pieces applied by the payer of several legs (A's row 7 units net and gross, 316 KAS held);
B's close at 10 asking 30 KAS stated by the twin, its end answered WRONG by the twin (a RIGHT verdict refused), its
second row's price answered RIGHT by the price's twin; B's true close applied and its note applied: B paid 5 KAS, A's
rows empty; a close by both of the two-leg position by its twin. `bwatch_either::tests::a_merge_and_a_net_are_read`
(taken by the engine, each read from its transaction). `either_cli::several_legs_merged_netted_and_closed` (the
commands, from files: merges, the second refused before the cooldown, the net, the notes applied, the close).

| Script | Bytes | Deepest stack of 244 (m) |
|---|---|---|
| `KpfBiStateLegsBehind` | 1,701 | 121 |
| `KpfBiAnswerCloseLegsBehind` | 2,961 | 121 |
| `KpfBiAnswerPriceLegsBehind` | 1,612 | 113 |
| `KpfBiCloseBothLegsBehind` | 790 | 51 |
| `KpfBiMergeBehind` | 2,902 | 187 |
| `KpfBiNetBehind` | 2,869 | 143 |
| `KpfResApplyLeftManyBilateral` | 3,354 | 117 |

No built script's bytes changed. **The library**: 113 names, 115 outputs at one copy. The tool's rule asks 10.31 KAS,
so **11 KAS a copy**: the rule raises what a copy holds by itself (`bilateral_lib_copy_least`). A genesis at 10 KAS is
still one transaction a block takes (storage mass 460,002) and at 9 KAS is not (511,062); every pin moved. About 1,276
KAS locked at 11 KAS a copy with a fee pool.

**Unsafe as built, of several legs.** Between a net and its note's application the reserve's row still counts the two
pieces (its requirement over-counted, never under). A position's legs were of one market here (a merge across markets
of positions that carry the mark is built since: "Legs of several markets (as built)"). The rounding of a net's pieces leaves at most a sompi a piece in a reserve's basis, high and never low (a short leg leaves rounded up: review T40-2). The liquidation fee of
an end of several legs is the rate of the greater notional of all of them (the 183 form's lower fee of the largest leg
alone is not built).

## The holding fee (as built, 4 December 2026)

**What works.** A position of this form carries a holding fee under the one rule of the bilateral form: one signed
number, a unit a day, agreed at the entry by both orders of a fee book (the 201 bytes of the terms and `k`, 210 bytes:
`--fee-bps` through the tool's one reader `fee_bps_signed`); above nothing the long pays the short. Whoever keeps a
reserve, and whichever side pays, the fee is counted the same way: in the row of every end, to the statement's time,
whole ticks of 864 DAA, the sum rounded up (`HoldingFee::paid_to`, `KpfBiAnswerRowHoldingFee`, built and serving this
form unchanged since it takes the position's hash). It is paid where the leg leaves: in what the end's note asks or
holds, or out of the margin of a side in the position.

- **A leg with a fee is 129 bytes** in a 249-byte position, as in the bilateral form: the 111 bytes, the fee a unit a
  day, its clock. The count carries the bilateral form's flag (`2 MARK`): `n + 2000 + 10000 kA + 20000 kB`. No new
  fixed part: the end of a position with a fee is the end of one without, the fee being in the row's gain, so the
  statement, the end's two answers, the close by both, the addition, the dispute, the application, the lapse and the
  void serve both as built (each takes the root or the position's hash). The scripts that open a leg tell the two
  apart by its length (the price's answer, the payers, the merge, the net); the merge and the net of no fee refuse a
  position under the flag (`KpfBiMergeBehind` asks a count with no flag; `KpfBiNetBehind` reads legs of 111 bytes).
- **The entry**: `KpfOrderMatchBehindFee` (`KpfOrderMatchBehind` of a fee book) writes the leg's fee, the price's
  split product by `k` rounded down and never nothing, and its clock, the later of the two orders' landings, as
  `KpfOrderMatchHoldingFee` does; the leg is an eighth of a leg's bound. For each side behind a copy of
  `KpfResTakeLegFee` takes the leg, with the owner's leave as `KpfResTakeLeg` asks it (two copies in the library: a match
  of two sides behind runs both).
- **What a reserve holds for a fee it pays. CHOSEN HERE: thirty days of the fee from the leg's clock**, held in the
  reserve's basis (what its legs were entered at) from the take to the leaving, as the form with one side behind holds a
  fee leg's bound to its end of thirty days. The take adds it and its gate asks it beside the row's requirement (`has -
  owed >= gneed + bound`, or the leg asks no more of the row with its bound than without); each payer takes it off with
  the leg. A fee the reserve is paid is not counted. Why thirty days and not "the fee to the payer's next possible end"
  (the notes' suggestion): the owner's withdrawal is at once and reads no time (no script can bound the present from
  above: a transaction can always be sent later than its inputs landed), so a bound counted from the present would be
  counted from a landing the owner chooses, as old as it likes; and the next possible end is a dispute period and a
  max delay away, about 70 seconds at the defaults, a thousandth of a day's fee, which would hold nothing. The most a
  fee counts at any end (a million ticks, a thousand days) would be sound and is ten per cent of the notional at 1 bp a
  day and five times it at 50: no reserve would enter. Thirty days is the number the other form holds; it is said to
  both sides before they sign, and it is not an end: the fee counts on after it.
- **The owner's withdrawal counts it** (`KpfResWithdrawBilateral`, changed, and `either::kept`): the reserve keeps its
  basis (each leg's entry, a long leg's above nothing and a short's below, and every bound) and each row's short units
  worth at its market's limit (half its gross less its net). That is, each leg alone at its other side's most: a leg
  the reserve is long, its entry (its other side gains most at a price of nothing); a leg it is short, its worth at the
  limit less its entry; and thirty days of every fee it pays. No gain of the reserve is counted and no leg's loss is set
  against another's gain (review T39). The rule it replaces kept every unit at the limit, so it is never above it: a
  reserve long 10 units at 10 KAS on a market of a limit of 10^6 KAS a unit now keeps 100 KAS where it kept 10^7.
- **The merge** (`KpfBiMergeHoldingFeeBehind`, `KpfBiMergeBehind` of positions of which one carries the flag): each leg
  keeps its fee and its clock (the turn flips a leg's direction and keeps its fee, so the same key pays), both keys sign
  always (the flag says that a fee is there, not who pays it), no reserve is shown (each leg and its bound are already
  in its reserve).
- **The net** (`KpfBiNetHoldingFeeBehind`, `KpfBiNetBehind` under the flag): two legs of opposite directions set off by
  the smaller's size, the fees of the units that cancel paid at the net by `KpfBiNetHoldingFee`'s rules: where both legs
  carry a fee the earlier clock's units pay to the later clock; what the cancelled units still owe each other a day on
  balance is paid from the later clock to `t`, an argument only the side it is paid to signs; each sum rounded against
  its payer unless its payee signs. What A gains so moves as `KpfBiNetBehind` moves its price part, into or out of the
  note of the two pieces, which carry their fees and clocks so that each reserve's payer takes their bounds out.
- **The payer** (`KpfResApplyLeftFeeBilateral`): one to six legs of one market, a leg of 129 bytes where its bit of a
  mask says so, one at the least: `KpfResApplyLeftManyBilateral` with each fee's bound leaving the basis where the side
  the reserve backs pays it. A claim it writes (a note with no leg) is applied by the payer of one leg, as any claim.
- **The price's answer** (`KpfBiAnswerPriceHoldingFeeBehind`): `KpfBiAnswerPriceBehind` with a leg of 129 bytes, of one
  leg or several (the mark in its fixed part chosen by the count).
- **The watch, the Indexer and the tool.** The chain's readers rebuild a fee match (its clock read from the takes beside
  it, which show it as an argument), each fee take, the fee payer's reserve and notes, a fee merge (the one position of
  any two the folder holds) and a fee net (who signed and `t` read from its arguments); the loop judges a fee row at the
  statement's time (`Either::wrong_point_at`) and applies a note of fee legs by the fee's payer. `order place`, `buy`
  and `sell` take `--fee-bps` on this form (a book the market names, unless `--force`), each side told what it pays or
  is paid and, behind a reserve that pays, the thirty days held; `order match` of a fee book uses the twins (it asks each
  order's landing); `show` says each fee leg and what a reserve keeps; `book` says each line's fee; `position merge` and
  `leg net` choose the twins of a position under the flag; `reserve apply-note` chooses the payer by the note's legs.

**Tested.** `either_engine::fee_cells_entered_and_ended` (every cell, either payer, ended by either side: the clock the
later landing, the basis holding the entry and the bound exactly, the fee counted to the end's time and paid in its
note, every reserve empty after its notes); `fee_gate_and_withdrawal` (a reserve that pays refused at the take by a
sompi below the requirement and the bound, taken at it; a reserve that is paid asked the requirement alone; what the
withdrawal keeps, to the sompi, a sompi more refused at the script); `fee_forms_apart` (each match's model refuses the
other book's orders, the no-fee payer cannot open a fee leg, the no-fee merge refuses the flag, the fee merge merges by
both keys); `fee_net_rows_and_prices` (two fee positions merged, the second turned; netted by nobody's signature, the
earlier clock paying to the later; the pieces' note applied with their bounds; a lie in a fee row answered WRONG by the
row's twin and a right verdict refused; a price answered RIGHT through the fee's price twin; the end of the leg left
applied, the reserve empty). `either_cli::a_holding_fee_from_files` (the commands, from files: both orders of a fee book,
the match by the twins, `show`, B's close, the note refused by the no-fee payer and applied by the fee's, the reserve
empty, its basis back to nothing).

| Script | Bytes | Deepest stack of 244 (m) |
|---|---|---|
| `KpfResTakeLegFee` (new) | 2,575 | 154 |
| `KpfOrderMatchBehindFee` (new) | 3,298 | 139 |
| `KpfBiAnswerPriceHoldingFeeBehind` (new) | 1,636 | 112 |
| `KpfResApplyLeftFeeBilateral` (new) | 4,797 | 135 |
| `KpfBiMergeHoldingFeeBehind` (new) | 3,061 | 196 |
| `KpfBiNetHoldingFeeBehind` (new) | 4,545 | 153 |
| `KpfResWithdrawBilateral` (changed) | 1,290 to 1,454 | 50 |

No other built script's bytes changed. **The library**: 119 names, 122 outputs at one copy (second copies of
`KpfPriceCite`, `KpfResTakeLeg` and `KpfResTakeLegFee`); the tool's rule asks 10.93 KAS, so 11 KAS a copy. A genesis of one copy each is one transaction a block takes at 11 KAS (storage mass 443,595 of 500,000; with a committee's fee pool 447,231) and still at 10 KAS (488,002), not at 9.
A library of 113 written before the six twins still reads: of the six, all or none.

**Unsafe as built, of the fee.**
- **A fee beyond thirty days from a leg's clock is not held** by the reserve that pays it: it is paid as far as that
  reserve holds when the leg leaves, first come, and its owner's withdrawal can take what would pay it. The side paid it
  guards it by closing and entering again (a new clock, thirty days held anew); the tool says so before it signs.
- **The fee a reserve is paid is not counted** in what it keeps (the safe side for its other counterparties), so a
  reserve paid a fee keeps no less than one paid none.
- **A net pays the earlier clock's units their fee to the later clock at once** (up to a million ticks): it can be more
  than the thirty days held for them, and is paid out of the reserve as far as it holds.
- **The rounding of a net's pieces** leaves at most thirty sompi of a fee's bound in the basis for good (a day's fee of
  the whole less the piece's and the rest's, rounded down, times thirty): the basis reads high, never low.


### Next, and how (after the holding fee)

Not started here: each is a step as large as the fee's, and its builder had not the room to finish one whole. What the
builder of the fee worked out for them, to build as written or better:

**A hand-over and an offered side** (RE-3, RE-5): built as written, but for what "A hand-over and an offered side"
(below) says. Three new scripts, one leg where a reserve takes (3.8):

| Leaver | Newcomer | The transaction |
|---|---|---|
| in the position | in the position | the key changes, the margin stays (`KpfBiHandOver`'s rule, typed 249) |
| in the position | behind | the leaver's margin back to its key; the newcomer brings a side's least; its reserve takes the leg |
| behind | in the position | the newcomer brings the counter margin asked of the side or more; the leaver's reserve's note (kind 33, the position's root, its side, no payee, its key, asking nothing) holds the side's least and what the leaver is paid |
| behind | behind | both |

- `KpfResTakeHandOver` (from `KpfResTakeLeg`): spends the newcomer's reserve by its owner's signature (its leave, as the
  order is at an entry); shown the terms, the one leg (111 or 129 bytes: a fee leg adds thirty days to the basis where
  the side pays it), the position spent (`before`, at an input `jp` under the id, its count one leg, the side's id not
  this reserve) and the one written (`after`, the id's first output: the side's id this reserve, its key the owner, its
  margin nothing); the reserve's id rebuilt from the leg's committee, the terms and the position's periods; the gate of
  an entry at the leg's entry; the reserve written as the id's last output (after the position and the leaver's note).
  It counts no inputs of the id exactly (the script that spends the position does), only two or more. It holds no
  other script's address, so no cycle: the two below hold its address (`TAKE_SPK`) and find it as the match finds its
  take (`takeAt`).
- `KpfBiHandOverBehind(TAKE_SPK)`: `handOver(who, ageb, slotLen, form(122: terms and root), moving, side, to, toSid,
  margin, paid, ta, f, s, t)`. The fixed part from `form` and the mark of several legs where the count says so; the
  side's places `33 s - 32` (key), `58 + 9 s` (margin), `157 + 9 s` (time), `151 + 33 s` (id); the staying side's bit
  (`count / 10000`, bit 1 for A, bit 2 for B) where `toSid` is not nothing; a newcomer in the position brings `margin`
  of at least the ask at `139 - 9 s`; the time as `KpfBiHandOver` writes it; both sign; the id's inputs `1 + nb`,
  outputs `1 + lb + nb`, the position first; the leaver behind's note at the id's output 1 holding `BEHIND_LEAST +
  paid`, the leaver in the position paid its margin at the output counted from the end; the position written with the
  newcomer's key, margin, time and id, holding what it held less the leaver's margin or least and the newcomer's more.
- `KpfOfferTakeBehind(TAKE_SPK)`: `KpfOfferTakeBilateral` typed 249 with the same four cells: the offer's note hashes
  the 249 bytes with both margins, the position cooldown and the other side's time written as zeros
  (`Either::offer_hash`); the leaver is paid `price + (m - base) + (note - gift)`, to its key, or into its reserve's
  note beside the side's least; a newcomer behind adds nothing, needs `price >= base`, and the leaver's margin leaves
  the position to it. `KpfOfferPlaceBilateral` serves as built (it never reads the position).
- The model (`Either::handed`, `Either::offer_taken`, `Either::offer_hash`, `Either::offered`; the take is `take_fee`
  at the leg's entry), the builders (`hand_over_behind`, `offer_take_behind`, a `Newcomer` with the reserve, its seed,
  its row and the take's copy), the readers (`candidates` for the two on a position and for the take on a reserve, from
  their arguments), the commands (`position hand-over --to KEY [--reserve MINE --take T | --margin KAS] [--paid KAS]`,
  `offer place --position P --side`, `offer take --offer O --position P [--reserve MINE --take T | --delta KAS]`).
- The library: 122 names, 125 outputs at one copy (the take of a hand-over needs no second copy): the tool's rule asks
  11.2 KAS, so 12 KAS a copy; a genesis at 12 KAS is about 418,000 of 500,000 (c: 125 x 4 x 10^12 / 1.2 x 10^9).
- Unsafe, to say: a leaver behind and a newcomer that collude pay the leaver's key beside the transaction and the note
  nothing (5.4's class); a newcomer behind is gated at the leg's entry, not at the market.

**A reserve that cannot pay in full** (RE-4; order and share, never first come): not built; the builder of the
hand-over carried it further ("Next, and how (after the hand-over)", the last section). What the builder of the fee found:
- **The statement must hold its outputs** (review T39: a statement whose outputs are chosen let anyone write anything
  under the registry). So a shortfall is not a statement of free outputs: it is a twin of `KpfStmtState` for kind 11 of
  this registry whose outputs the script writes itself: the reserve again with its call time written (129..138) and
  nothing else of it changed, and the call's object; no note and no order. Its trace is the reserve's rows at the
  committee's prices (answered by `KpfResAnswerRow` and `KpfResAnswerPrice` as for the 171 family), and its end is
  answered by a twin of `KpfResAnswerCall` that reads what the reserve owes (`owed`) and its basis: what it holds less
  what it owes is below the lower level of its rows at those prices, every fee bound counted (the basis holds them).
- **Once called** (the call stood its dispute period): the take refuses it (it does already), the owner's withdrawal
  refuses it (it does already), and the payers apply its notes as claims at one share: a winner's legs leave at the
  payer's note (RE-4), a note that asks the called reserve writes a claim and pays nothing, and the share is paid once
  no row has a unit, by a twin of `KpfResCallPay` that reads the claims of kind 33 (each claim's `asked` counted in the
  reserve's `owed`, which the call's books, `paid1`, `owed2`, `paid2` of the 69 bytes, share as the 171 family does).
  A note that pays into the called reserve (its winner's side) comes in as always and raises the share.
- **Who closes**: every counterparty closes its own legs at any time already (9.5); under the call a close's note of
  the called reserve is a claim. A call close by anyone at the call's prices (3.7's `KpfResCallCloseBehind`) is what
  makes the order "by share": until every leg is out, nothing is paid, so no counterparty is paid first.
- **What the owner is held to**: a claim owed to a reserve (a note into it not yet applied) keeps its owner from
  withdrawing; today `owed` counts claims it owes, not claims owed to it, and the withdrawal already refuses while it
  owes; a claim owed to it needs a number the withdrawal reads, to be placed beside the call's books (paid1, owed2, paid2)
  without taking theirs.

## A hand-over and an offered side (as built, 4 December 2026)

**What works.** A side of a position of this form changes hands, by a hand-over the leaver and the newcomer sign (and,
since review T40, the side that stays wherever the side's backing changes) or by the taking of an
offered side its newcomer signs alone, in each of the four cells of leaver and newcomer. The switch changes hands with
the side: the newcomer brings its margin or its reserve, whatever the leaver had.

| Leaver | Newcomer | What the transaction does |
|---|---|---|
| in the position | in the position | the key changes and the margin stays (a taking adds `delta`), as the 183 form does |
| in the position | behind | the leaver's margin leaves the position to its key; the newcomer brings a side's least; its reserve takes the leg at its entry (`KpfResTakeHandOver`) |
| behind | in the position | the newcomer brings the counter margin the other side asked of the side, or more; the leaver's reserve's note takes the legs out at their entries, asking nothing, and holds the side's least and what the leaver is paid |
| behind | behind | both: the newcomer's reserve takes the leg, the leaver's note takes it out |

- **`KpfResTakeHandOver`**: the take of a hand-over, spent by its owner's signature (its leave, as the order is at an
  entry). It is shown the terms, the one leg (111 bytes, or 129 with a fee: thirty days of the fee held in its basis
  where its side pays it), the position spent at an input of the id (of one leg, its side not behind this reserve) and
  the one written (the id's first output: the side behind this reserve, under the owner's key, with no margin). It
  rebuilds the reserve's id from the leg's committee, the terms and the position's periods, passes the gate of an entry
  at the leg's entry, and writes the reserve as the id's last output. It holds no other script's address and counts no
  inputs of the id exactly; the two below hold its address (`TAKE_SPK`) and count them.
- **`KpfBiHandOverBehind(TAKE_SPK)`**: `KpfBiHandOver` of the 249 bytes, its fixed part from the terms and the root of
  the legs (and the mark of several legs where the count says so), so a leaver in the position hands over a position of
  several legs; a newcomer behind takes one leg (the take holds one). The leaver and the newcomer sign, and, since
  review T40, the side that stays wherever the side's backing changes. The id's inputs are the position
  and the newcomer's reserve where it is behind; its outputs the position, the leaver behind's note, the newcomer's
  reserve.
- **`KpfOfferTakeBehind(TAKE_SPK)`**: `KpfOfferTakeBilateral` of the 249 bytes in the same four cells. The note is
  `KpfOfferPlaceBilateral`'s as built (it never reads the position), its hash of the 249 bytes with both margins, the
  position cooldown and the other side's time written as zeros (`Either::offer_hash`). The leaver is paid the price, the
  margin added since the offer and the note's coins less the gift: at its key where it is in the position, into its
  reserve's note where it is behind. A newcomer behind adds nothing, and takes the side at a price of the base or more:
  the leaver's margin leaves the position to it.
- **RE-3 holds**: no script takes 183 bytes and writes 249 (the three are typed 249); a newcomer behind takes a side
  only where the side that stays took a side behind (its bit of the count), else it is refused at the script; a newcomer
  in the position faces a side behind, so the position keeps one.
- **RE-5 holds**: a leaver behind is paid into its reserve, never to its key: the note of kind 33 of its reserve, the
  position's legs and its side, no payee, asking nothing, applied by the payers as built (one leg, several, fee legs).
- **A fee owed is counted in what a taker is shown**: the leg keeps its clock, so whoever holds the side at the end
  pays or is paid the fee from the clock. `position hand-over` and `offer take` say, for each fee leg, what the newcomer
  pays or is paid a day and what is owed so far (they ask `--daa` or a node where a fee is there).
- **The model** (`either.rs`): `Either::handed`, `offer_hash`, `offered`, `offer_of`, `offer_pay`, `offer_taken`,
  `ask_of`, `stayer_takes_behind`, the newcomer's take being `take_fee` at the leg's entry; **the builders**
  (`either_build.rs`): `hand_over_behind` (and `_as`, a test's forgeries), `offer_take_behind`, a `Newcomer`.
- **The watch, the Indexer and the tool**: the chain's readers rebuild the position after a hand-over or a taking, the
  leaver behind's note (with the position's legs) and the newcomer's reserve after its take; the loop applies the
  leaver's note where its key is watched and the folder holds its reserve, as any note. `position hand-over`, `offer
  place` and `offer take` of a position of this form; `offer cancel` and `offer refund` are the bilateral ones (the note
  is the same object).

**Tested.** `either_engine::hand_overs_in_four_cells` (on one position, one after another: in the position to behind,
B's 60 KAS back to its key and C's reserve short the leg at its entry; behind to in the position, B bringing 50 KAS and
A paid 3 KAS into its reserve by its note, applied, A's rows empty; behind to behind; in the position to in the
position; the end applied, every reserve empty; refused at the take: a newcomer behind a reserve of another key; refused
at the script: a newcomer behind where the side that stays took coins only, a newcomer in the position let in);
`either_engine::offered_sides_in_four_cells` (the four cells on one position, the leaver paid at its key or into its
reserve; a newcomer behind below the base refused); `bwatch_either::tests::hand_overs_and_a_taking_are_read`;
`either_cli::a_hand_over_and_an_offer_from_files`.

| Script | Bytes | Deepest stack of 244 (m) |
|---|---|---|
| `KpfResTakeHandOver` (new) | 2,465 | 165 |
| `KpfBiHandOverBehind` (new) | 1,637 | 93 |
| `KpfOfferTakeBehind` (new) | 1,960 | 119 |

A hand-over to a newcomer behind (the position, the take and the newcomer's reserve): 7,553 bytes, compute mass 14,353,
storage mass 26,993. A taking by a newcomer behind of a side behind (the leaver's note as well): 8,152 bytes, compute
mass 14,062, storage mass 25,506 (`either_engine`, the two tests above). No built script's bytes changed.

**The library**: 122 names, 125 outputs at one copy (second copies of `KpfPriceCite`, `KpfResTakeLeg` and
`KpfResTakeLegFee`; the take of a hand-over runs once a transaction, so one copy). The tool's rule asks 11.2 KAS, so
**12 KAS a copy**; a genesis of one copy each (126 outputs with its change, 11,141 bytes) is one transaction a block takes
at 12 KAS (storage mass 416,628 of 500,000; with a committee's fee pool 419,961) and still at 11 KAS (454,503; 458,139),
not at 10 KAS (the builder refuses it: its storage mass is above a block's) (m: `auditT39_either::library_genesis_masses`).
So one genesis still serves; the test fixtures that wrote it at 10 KAS a copy now write it at 11. About 1,500 KAS locked at 12 KAS a copy with a fee pool. A
library of 119 written before the three still reads: of the three, all or none.

**Unsafe as built, of a hand-over and an offer.** (Review T40-1 found the worst of it: the side that stays lost, unasked,
what the leaver owed since the entry; corrected in "Corrections of review T40": it signs, or the plain form settles first.)
- A leaver behind and a newcomer that collude pay the leaver's key beside the transaction and its reserve's note
  nothing (5.4's class): the price a hand-over says is the two's.
- A newcomer behind is gated at the leg's entry, not at the market: its reserve takes a leg whose loss may already be
  large, and its other counterparties rely on its requirement at that entry.
- A newcomer in the position after a side behind brings the counter margin asked at the match, not one at the market.
- The leaver's note is applied in turn on its reserve's one output, as every note: until it is, the reserve's row
  counts the leg.

### Next, and how (after the hand-over)

Not started here: the builder of the hand-over had not the room to finish the next step whole, and left it unstarted
rather than half-built. What it worked out, read against the built scripts, for whoever builds it:

**A reserve of this form that cannot pay in full** (RE-4: claims at one share, never first come). Six scripts and two
numbers; the statement holds its outputs (review T39 removed one whose outputs the stater chose; that is not reopened).
*Built, items 1 to 6, as "A reserve that cannot pay in full (as built)" below says, with three changes: no twin of
`KpfResAnswerCall` (the basis holds what is owed on claims instead), one payer a form with a called branch in place of
called twins, and the built `KpfResCallPay.end` for the end; item 7 is the next step.*

1. **`KpfResStateShortBilateral`**, the statement of a shortfall: `KpfStmtState`'s kind 11 for a reserve of a bilateral
   registry, by anyone, with a bond. The reserve's dispute period is nothing (that is what keeps `KpfStmtState` off it),
   so the statement's own period is a constant of the twin (`DISPUTE_MIN`, 600 DAA) written into the statement's state,
   and its max delay the reserve's. **Its outputs are the script's, not the stater's**: one entry, flag 0, the reserve
   again with its call time written (129..138, the statement's `t0`) holding the terms' least keeper's fee less, and the
   call's object (`blake2b(i9(12) + push(sid) + i9(11) + i9(t0) + push(prices))`, as `KpfResAnswerCall` 270 writes
   it), the outputs' hash rebuilt in the script from the reserve shown. No note and no order is written, so nothing
   under the registry is of a state the stater picked. The built `KpfStmtDisputePoint`, `KpfStmtApply` and `KpfStmtVoid`
   serve the statement as they serve any (they read its state, not the reserve's period).
2. **Its answers**: the rows by `KpfResAnswerRow` and the prices by `KpfResAnswerPrice` as built (both take kind 11 and
   the statement's period as arguments, not the reserve's); point 0 by **`KpfResAnswerCallBilateral`**, `KpfResAnswerCall`
   with what the reserve owes counted (`held - owed + sn - basis` below the lower level, the basis holding every fee's
   bound) and its outputs those the statement holds. Unsafe to say: the call counts the reserve's gains at the market,
   so a gain a side in the position cannot pay delays a call (T39-3's class, the side that delays it, not a theft).
3. **Once called** the take, the take of a hand-over and the withdrawal refuse it already (each reads 129..138). What
   changes is the payers: **`KpfResApplyLeftBilateralCalled`** (and its twins of several legs and of fee legs, or a
   branch of each payer where the reserve's call time is not nothing): a note that asks the called reserve writes its
   whole `asked` as a claim and pays nothing (no first come); a note that pays into it comes in as always. **RE-4**: the
   winner's legs leave at the payer's note under a call of either: the payee's note is written with the legs and the
   coins paid now (nothing, under the payer's call), and its `asked` field carries what is still owed it, so the payee's
   own payer takes the legs out at once and records the rest as owed to it (item 6).
4. **`KpfResCallCloseBehind`**: closes a position whose side behind is the called reserve, by anyone and by no
   statement, at the call's prices (the call's object lists them; each leg's price note cited at the call's time, as
   `KpfResCallClose` cites, without options). The other side in the position: its loss from its margin into a note held
   for the called reserve, its gain a claim. The other side behind a reserve not called: a note of the called reserve,
   payee the other reserve, a claim of the gain; or the other reserve's note paying into the called one. Both called:
   the earlier call's prices (RE-13). It writes the position's notes as an end does; nothing else under the id.
5. **`KpfResCallPayBilateral`**: once no row of the called reserve has a unit (its gross sum nothing), pays each claim
   of kind 33 its share, `asked x paid1 / owed2` rounded down, as `KpfResCallPay` does with the call's books (`paid1`,
   `owed2`, `paid2` of the 69 bytes: each claim written under a call adds its `asked` to `owed2`); a claim to a reserve
   is paid into it by a note of coins alone, which its payer applies as any note with no leg and no ask.
6. **What the owner is held to** (RE-4): a claim owed to a reserve keeps its owner from withdrawing. The number goes
   where nothing of this form is kept today: the 32 bytes of the option rows' root in the 69 bytes (a reserve of this
   form has no option rows; its root is always the opened one) are not it, since a hash cannot be counted. Two places
   serve: the reserve's time (84..93), which no script of this form reads or writes (the takes keep it, the withdrawal
   is at once, nothing states on such a reserve), or one push of 8 more in the books (`owedTo`, 78 bytes), which every
   script that rebuilds a reserve's state must then take (a new library: its reserves are not a library of 122's).
   The first is the smaller change: counted up by a payer that takes the legs out under a payer's call (3), down by a
   share paid into it (5), and `KpfResWithdrawBilateral` refuses while it is not nothing; the field's name in the model
   and the forms page changes with it. This, and the payers' called branch, are why the step was not begun as a part of
   the hand-over.
7. **The tool, the watch and the Indexer**: `reserve call --reserve R` (the statement, with the trace at the feed's
   prices), the watch disputing a wrong call at the right point (T39-2's lesson: judge what was said, point 0 the end,
   1 to 4 the rows, 5 on the prices), `reserve call-close --position P`, `reserve call-pay --reserve R --claims ...`;
   the readers of the six; the loop's duties: dispute, apply, close a called reserve's positions, pay the share.

**Legs of several markets in one position of this form** (built: "Legs of several markets (as built)", the last
section; the bilateral form's rule for two markets, DESIGN-STEP2-LEGS
3.4): a mark in the order (directions 11 and 12 of the bilateral form, refused then by `KpfOrderPlaceBehind`), a
position marked only where both orders are, a merge of two marked positions of other markets (`KpfBiMergeBehind`
asks one market today), an end priced by one price note of one grid time a market, and payers that take legs out of
up to four rows (`KpfResApplyLeftManyBilateral` reads one market's row today). A reserve has four rows, so four
markets; the requirement is a sum by market, with no netting across them.

**What only a node can show**: whether a node relays the 7,553 and 8,152-byte transactions of a hand-over and a taking
with a newcomer behind, and how the take of a hand-over's one copy queues under load beside the two copies of the take.

## A reserve that cannot pay in full (as built, 4 December 2026)

*Replaced by "The call, written again" (the last sections): the call stated by one party with prices for a whole
reserve, and its close at those prices, are out of the library. Kept as the record of what was built and reviewed.*

**What works.** A reserve of this form whose equity is below the lower level of its rows is called by anyone, with a
bond; once the call stood its dispute period, a note that asks the reserve pays nothing and its whole ask is a claim;
every position of the reserve is closed by anyone at the call's price; once no row has a unit, every claim is paid the
same share of all the reserve held for its claims, never first come. A winner's legs leave at the payer's note under a
call of either (RE-4), and what is owed to a reserve is paid into it and counted there. Built in the order "what ends a
state before what makes it": the payers' called branch, the call's close and its pay were written before the statement.

- **The statement, its outputs the script's** (`KpfResStateShortBilateral`). It is kind 11, as any call. Its outputs
  are written by the script itself, never chosen by the stater (review T39 is not reopened): the reserve again, called
  at the statement's time and holding the terms' least fee of a keeper less; the call, under the reserve's id, holding
  the list of its prices; that fee to the stater where the reserve holds it. Its dispute period is a constant of the
  script (600 DAA), the reserve's own being nothing; its bond is `KpfStmtState`'s of a call. A reserve called already,
  or of the other form (a dispute period not nothing), is refused at the script.
- **Its answers are the built ones.** The outputs are exactly what `KpfResAnswerCall` computes, so point 0 is answered
  by `KpfResAnswerCall`, the rows by `KpfResAnswerRow` and the prices by `KpfResAnswerPrice`; the application, the
  dispute, the lapse and the void are the built ones. **CHOSEN HERE: no twin of the answer of a call.** Any script that
  answers a kind-11 statement on a 171-byte object can answer this one, and `KpfResAnswerCall` takes a verdict of
  "wrong" whenever its own rule says so; a twin with another rule would let whoever answers pick the verdict. So the
  rule is the built one, and what the notes asked of a twin (that what the reserve owes on claims be counted) is put in
  the one number that rule reads: **a reserve of this form holds in its basis what it still owes on claims** (what it
  owes less what a call has paid them). The payers add a claim to the basis as they write it and take a payment off;
  the call's pay takes its part off; the built end of a call (`KpfResCallPay.end`, which serves as it is) then leaves a
  basis of nothing. The withdrawal is unchanged: it refuses while anything is owed.
- **Under the call** (`KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral`,
  changed): a note that asks the called reserve pays nothing and writes its whole ask as a claim; one that brings coins
  into it comes in as always (the winner's side of a called reserve raises its share). A claim of a called reserve is not
  applied by the payer at all: its share is the call's pay's.
- **A claim owed to a reserve** (RE-4, and the end of the stand-in "a claim to the winner's key"): where the payee is a
  reserve, the payer's note to it carries no key and asks what is still owed it, so the payee's own payer takes the
  winner's legs out at once and counts what it is owed; the rest is a claim of the payer naming that payee. When a claim
  to a reserve is paid (by the payer while the reserve is not called, or by the call's share), it is paid into the payee
  by a note of coins with no key and no leg, whose ask the payee's payer takes off what it is owed. Outside a call it is
  the same: the winner's legs leave with the first payment, and the rest is owed to its reserve, not to its key.
- **What claims owe a reserve keeps its owner from withdrawing.** The number is kept where a reserve of this form keeps
  its time (84..93). Read against the code: nothing of this form reads that field otherwise (the takes, the take of a
  hand-over, the payers and the withdrawal copied it untouched; `KpfResOpenBilateral` writes nothing there;
  `KpfBackedDeposit` keeps it for a reserve; `KpfResAnswerCall` copies it into the called reserve). The payers count it
  up by a note with no key and legs and down by a note of coins; `KpfResWithdrawBilateral` refuses a withdrawal while it
  is not nothing. **CHOSEN HERE: the owner may write it off** (`KpfResWithdrawBilateral.forgo`, its signature): a reserve
  owed by a reserve that never pays in full would otherwise keep its owner from its coins for good. What a reserve is
  owed is counted as nothing by the withdrawal either way (no gain is counted, review T39), so neither the block nor its
  write-off holds or frees a coin of anyone else; a share paid after a write-off still comes in.
- **The call's close** (`KpfResCallCloseBehind`): any position of this form a side of which is behind the called
  reserve, at rest, of one leg or several (the mark of several in its fixed part), with or without a holding fee
  (counted to the call's time, as an end's row counts it), with the other side in the position or behind a reserve of
  its own. Anyone closes it, by no statement and in one transaction with the call, which is written again as it is. It
  writes what an end at the call's price writes, with no fee: the note of the side behind, or of the side that loses
  where both are behind, and the due of a side in the position to its key. Nobody is paid for closing it (principle 5).
- **The call's pay** (`KpfResCallPayBilateral`): once no row of the called reserve has a unit (no note can ask it more),
  a claim of this form is paid `asked x W / owed` rounded down, W what the reserve holds and has paid its claims (with the
  171 family's scaling above 3,000,000,000 sompi owed), less what it was paid. A claim's side's place, nothing for a
  claim, holds what a call has paid of it, so a share paid again after more came in pays the difference, and a claim
  paid is due nothing more while nothing comes in. To a key at its output; to a reserve by a note of coins.
- **The model** (`either.rs`): `short_stated` (the rule), `short_said` (what the script takes), `SHORT_DISPUTE`,
  `Either::call_closed`, `Either::end_of_gain`, `share_paid`, `SharePaid`, `claim_of`, `owed_to`, `forgone`,
  `called_of`, `apply_fees` of a called reserve and of notes with no key; the objects `EitherObj::Call`,
  `CallPointed` and `Called`. **The builders** (`either_build.rs`): `state_short`, `call_close_behind`,
  `call_pay_behind`, `forgo_behind` (and their `_as` forgeries); the dispute, the answers, the application and the end
  of a call are the built builders of the 171 family (`thin_build::point_dispute`, `answer_call_t`, `stated_apply`,
  `end_call`).

**Tested.** `either_engine::a_called_reserve_pays_by_share` (a book of three, R short against B and C in the position
and W behind its reserve, called at 140 %: closed by anyone, every note applied, every claim paid its exact share or a
rounding below it, every sompi R held for its claims gone to them but rounding, a second payment of a claim refused at
the script, a side in the position that won paid its whole margin at the close, what R owes W's reserve counted there,
W's owner refused its withdrawal until it writes it off; then four random books of two to four legs, mixed directions,
counterparties of each kind, what R holds 9 % to 16 % of the gross, called at 100 % to 150 % of the entry or where a
call is first due if that is higher:
where R held enough, every claim whole and the call ended by the built end); `a_call_closes_every_form` (two legs
merged, a leg with a holding fee R pays counted to the call's time, both sides behind: each close the model's end at the
call's price, a sompi more refused, a close naming the reserve that is not called refused); `a_call_answered` (a
reserve wrongly said short answered wrong at point 0, the reserve again; the same reserve owing a claim of 296 KAS, short
by it alone, answered right; a call on a called reserve and on a reserve of the other form refused at the script);
`called_reserve` and `payee_rule` (the called payer pays nothing first; a claim of a called reserve refused by the payer;
a claim owed to the winner's reserve, counted there, the withdrawal refused, paid in, the withdrawal made).

| Script | Bytes | Deepest stack of 244 (m) |
|---|---|---|
| `KpfResStateShortBilateral` (new) | 1,264 | 105 |
| `KpfResCallCloseBehind` (new) | 4,952 | 112 |
| `KpfResCallPayBilateral` (new) | 1,591 | 115 |
| `KpfResApplyLeftBilateral` (changed) | 2,218 to 2,642 | 116 |
| `KpfResApplyLeftManyBilateral` (changed) | 3,354 to 3,485 | 136 |
| `KpfResApplyLeftFeeBilateral` (changed) | 4,797 to 4,927 | 123 (in these runs) |
| `KpfResWithdrawBilateral` (changed: the block and `forgo`) | 1,454 to 1,855 | 50 (`forgo` 29) |

A call close: 6,663 to 6,826 bytes, compute mass 9,333 to 9,956, storage mass 86,080 to 123,356 (`a_call_closes_every_form`,
printed). No other built script's bytes changed. **The library**: 125 names, 128 outputs at one copy (the three new scripts
run once a transaction: one copy each). The tool's rule asks 11.47 KAS, so 12 KAS a copy, as before; a genesis of one copy
each is still one transaction a block takes at 11 KAS and not at 10 (the pins `fee_library_of_94`, `two3_library`,
`offer_library`, `library_genesis_masses` moved to 125). A library of 122 written before the three still reads: of the
three, all or none. A library written before this step holds the payers and the withdrawal as they were, whose bytes
differ: the tool does not read it as this library (none was sent to a node).

**Unsafe as built, of a call.**
- **A note applied before the call lands is paid first come**, as far as the reserve holds: the share begins at the
  call's application. A reserve whose counterparties' watches state the call late pays its first notes in full.
- **The call counts the reserve's gains at the market** (the built rule): a gain a side in the position cannot pay
  delays a call (T39-3's class: the side that delays it, not a theft).
- **A close by both and a hand-over of a side behind are not refused under a call** (RE-5): no script that writes them
  reads the reserve. Under a call a close by both sets what the note asks or brings, and the reserve's owner can give
  its winning legs away from its claimants. Next: the called payer refuses a note written after the call by any script
  but an end and the call's close (a mark in the note), or the two scripts show the reserve.
- **Both called**: corrected since (review T41-4): where both sides are behind the close shows the other side's reserve
  and the earlier call's prices close the position.
- **No band for legs entered just before the call** (the 171 family's young legs): the owner's own order chose their
  price.
- **The keeper's fee to the caller** is the built rule of `KpfResAnswerCall`: an Executor's pay for work anyone may do
  (principle 5 as written; review T41-7), paid out of what the called reserve holds for its creditors; a statement
  without it would be answered wrong by that script.
- **A chain of defaults** (5.1) is unbounded, counted by review T41-3: a hedged reserve is called by its
  counterparty's call (its gain on the called reserve is a claim, counted as nothing), and its own counterparty in the
  position, which faced only the hedged reserve, was paid 27.2 KAS of 50. Under the call a reserve owed by a called
  reserve waits on its share, and its owner on a write-off.
- **A call is only as safe as the watches that read and dispute it** (review T41-2, corrected: every reader rebuilds a
  call from the bytes it said, and the script holds what no answer reads to one form); a call nobody disputes within its
  600 DAA stands, whatever it says.

### Next, and how (after a reserve that cannot pay in full)

This step was split where every called reserve has its close, its notes' payers and its pay (a share below a note's
least was left that no script paid: review T41-6, corrected since by the claim's key ending its claim). What was not
yet built at the split, in the order to build it (the first is built: "The call at
the command line, in the watch and in the Indexer", below):

- **The call at the command line, in the watch and in the Indexer** (built after review T40). The commands: `reserve call --reserve R --price X`
  (`eb::state_short`, refused where no call is due), `statement dispute`/`answer`/`apply` of a call's file (the built
  builders of the 171 family), `reserve call-close --position P --call C`, `reserve call-pay --reserve R --claim C`,
  `reserve call-end --reserve R --call C` (`thin_build::end_call`), `reserve forgo --reserve R`. The readers (the
  `candidates` of `bwatch_either.rs`, which the Indexer uses): a reserve spent by the statement (`EitherObj::Call` from
  its arguments: `short_said` of the prices its trace says), the call disputed (`CallPointed`), applied (the reserve
  called and `Called`, from `Reserve::called_at`), answered or voided (the reserve again), a position and the call spent
  by a close (the note and the call again, from `call_closed`), a reserve and a claim spent by the pay (`share_paid`),
  the end, the write-off. The loop's duties: a wrong call on a watched reserve disputed at the right point (T39-2: judge
  what was said, `Reserve::trace_wrong_point`, point 0 the end, 1 to 4 the rows, 5 on the prices); a call that stood
  applied; every position of a called reserve the folder holds closed; every claim of a watched key or reserve paid its
  share once the rows are empty; the call ended where it can be.
- **The loop's call duties run by a test of the loop**: built ("The loop's duties on a call, run from the chain").
- **Legs of several markets in one position of this form**: built ("Legs of several markets (as built)").

## The call at the command line, in the watch and in the Indexer (as built, 5 December 2026)

*Replaced by "The call, written again": a reserve of this form is called by the note it cannot pay; `reserve call`,
`call-close` and `call-end` of this form are refused.*

The second part of "A reserve that cannot pay in full": what the chain holds of a call is rebuilt from it, the loop
does its duties on it, and the commands make each step from files.

- **The objects.** A call stated (`EitherObj::Call`: the reserve as it binds it, the seed of its id, the statement and
  its trace), the same disputed (`CallPointed`), and the call itself (`Called`: its reserve, its time and its list of
  prices, rebuilt by `either::called_of`), each a bilateral object of this form with a file of its own.
- **The readers** (`bwatch_either::candidates`, which the Indexer and the watch share): a reserve spent by the statement
  (the call, from its arguments: `short_said` of the prices its trace says), the call disputed, applied (the reserve
  called and the call, `Reserve::called_at`), answered or voided (the reserve again or the call again); a position spent
  by a call's close (its note, from `call_closed`, and the call again); a reserve and a claim spent by the call's pay
  (`share_paid`: the reserve after, the note of coins to a payee reserve, the claim again); the built end of the call
  (the reserve not called); the write-off (`forgone`). `named` and `watched` follow a call to the reserve it is of.
- **The loop's duties** (`call_duties`, after the other objects'): a call on a reserve the watched keys own or face,
  judged as it was said (review T39-2: point 0 the end and 1 to 4 the rows exactly, its prices against the loop's feed
  beyond the tolerance and the margin), disputed at its first wrong point; a disputed point 0 answered by the built
  `KpfResAnswerCall` where the call is wrong and not the watched keys', or right and theirs; a call that stood applied;
  a position of a called reserve closed at the call's price, one a round a call (each close writes the call again); a
  claim of a watched key or reserve paid its share once no row of its reserve has a unit, one a round a reserve; the
  call ended where every claim is whole.
- **The commands** (the existing names, no new one): `reserve call --reserve R --price X [--t0 T]` (refused where no
  call is due), `statement dispute`, `statement answer` (point 0) and `statement apply` of the call's file, `reserve
  call-close --position P --call C`, `reserve apply-note` (a note to a called reserve, a claim; and a claim of a called
  reserve paid its share by `KpfResCallPayBilateral`), `reserve call-end --reserve R --call C`, `reserve withdraw
  --forgo` (the write-off). The help says each.

**Tested.** `either_cli::a_call_from_files` (A's reserve of 12 KAS short 10 at 10 against B in the position: a call at
the entry's price refused, at 13 KAS stated and applied, the position closed at the call's price, B's 20 KAS back to its
key, the note applied as a claim of 30 KAS with nothing paid first, the claim paid its share at B's key);
`bwatch_either::tests::a_call_its_close_and_a_share_are_read` (the statement, a close and a share, each taken by the
engine and read back from its transaction).

**Not yet so.** The answers of a call's rows and prices are the built scripts', not the command line's (as for a
position's): the loop alarms the stater whose row or price is disputed.

### The loop's duties on a call, run from the chain (as built, 5 December 2026)

A test of the loop in which every object a loop meets is the Indexer's, rebuilt from the transactions, and every
transaction a loop makes goes into the chain before the next round (`either_watch_cli`: `Chain`, `Rounds`).

- **What the test found, and what was done.** (1) A loop that watched never applied a right call: the application was
  the other branch of the judgment, which every call in time takes. Now a call is judged where it is another's and in
  time, disputed where wrong (never applied), and applied once it stood where it is judged right or is the watched
  keys' own. (2) Nobody's loop lapsed a call's point nobody answered: now the loop lapses it past the period (the reserve
  again, the stater's bond lost, half to the disputer) or dismisses a dispute that landed late (the call again), for a
  call it faces, states or disputed. (3) An owner's loop did not follow its own reserve's call (`watched` and the duties
  knew a reserve only through a position or note of the watched keys): a reserve the watched keys own is now among those
  they follow, so its loop learns the call and ends it. (4) `reserve call --force` states a call the rule does not make
  due (the script judges nothing), answered wrong at point 0; the tool says so.
- **Tested.** `either_watch_cli::the_loop_on_a_call_from_the_chain` (A's reserve of 36 KAS short 10 at 10 against B in
  the position: a forced call at 10 judged WRONG at point 0 by B's delegate, disputed, answered, the reserve again; a
  call at 13 while the feed reads 10 disputed at its price, unanswered, lapsed by the loop, the reserve again; at 13 with
  the feed at 13 applied once it stood, the position closed at its price, the note a claim of 30 KAS, the claim paid
  whole, the call ended by A's delegate). `a_hand_over_read_and_a_note_that_waits` (a hand-over of a side behind to a
  newcomer in the position, the side that stays signing, read by the Indexer: the position after and the leaver's note;
  A's delegate says the note waits on a folder without A's reserve, and applies it from the whole folder: A's rows empty,
  the 3 KAS paid in).
- No script changed; the library is as before.

## Read at the engine (review T40; 4 December 2026; one reviewer; several legs, the holding fee, the hand-over and the offered side at `29f5ce8`; `auditT40_either.rs` of four tests)

The two lines held: no reserve is spent or written without its owner's signature, and a participant who never chose a
reserve is as before. The withdrawal's rule as corrected keeps the right count; the mark of several legs keeps the
one-leg scripts and their twins apart in both directions; over 6,240 random steps every coin is accounted for and
every reserve's rows equal what it backs. To correct: the side that stays is not asked where the other side's backing
is replaced by a hand-over or a taking, and the new backing is measured at the leg's entry and not at the market, so
a losing side hands itself to a key of its own and leaves (T40-1, high: the side that stays was paid 5 KAS of 50 owed).
Three low findings.

One reviewer, at the engine, 4 December 2026. Read: docs/PRINCIPLES.md; docs/DESIGN-RESERVE-EITHER-SIDE.md whole
(section 9, "Corrections of review T39", "Several legs", "The holding fee", "A hand-over and an offered side" and every
"Unsafe as built"); `git diff 6198047 29f5ce8 -- contracts crates` for the sixteen new scripts and the changed
`KpfResWithdrawBilateral`; `either.rs` (the take, the payers, `kept`, the end, merge, net, hand-over, offer),
`either_build.rs` (merge, net, hand-over, offer, withdrawal), `bwatch_either.rs` (the readers of the hand-over, the
offer, the merge and the take). No node, no network. Nothing changed but one new test file and its `[[test]]` entry.

Words as PRINCIPLES.md asks: "a side in the position", "a side behind a reserve", "side A", "side B", "the reserve's
owner".

### Summary

| # | Sev. | One line | Shown |
|---|---|---|---|
| T40-1 | high | A hand-over (leaver and newcomer sign) or the taking of an offered side (the newcomer signs alone) replaces the leaving side's backing with one gated at the leg's entry, or with the counter margin asked at the match, and the side that stays is never asked: a losing side hands itself to its own second key and walks away with its margin or its reserve, and the side that stays is paid 5 KAS (or 9.8 KAS) of the 50 KAS it was owed | engine (two cells) |
| T40-2 | low | A net's rounding reads a reserve's basis LOW (a sompi a piece the reserve is short): rows empty, basis -1 sompi at the engine; -2 to +4 sompi over the random sequence. The paper's "reads high, never low" is of the fee's bound only | engine and model |
| T40-3 | low | A fee leg's clock is the later of the two orders' landings: a match held back by whoever matches backdates it, and on this form the thirty days held are an amount fixed at the take, so a leg matched more than thirty days after its later order landed is owed beyond what is held from its first block | reading |
| T40-4 | low | The paper's words: "by a hand-over both keys sign" reads as the position's two keys (it is the leaver's and the newcomer's); "Unsafe as built" names the gate at the entry, not that the side that stays loses through it unasked | reading |

The two things that are not "later" held: (i) nobody's reserve is spent or written without its owner's leave (the
take of a hand-over asks its owner's signature of the whole transaction, SIGHASH_ALL, so it cannot be replayed on
another position, price or leg; no script of the sixteen writes a reserve otherwise); (ii) a participant who never chose
a reserve is as before (every new script is typed 249; a newcomer behind is refused where the side that stays took
coins only, at the script). T40-1 is a loss of a participant who did choose to face a reserve (its order of direction
21 or 22), through a transaction it does not sign.

---

### Shown at the engine

#### T40-1 (high): the side that stays is not asked, and the leaving side's backing is replaced at the entry

**What happens.** Two of the four cells, each with the leaver's own second key as newcomer (C):

1. **Behind to in the position, by a hand-over** (`t40_1_a_losing_side_behind_handed_to_its_own_key_in_the_position`).
   A's reserve (300 KAS) backs A long 10 at 10 against B behind its reserve (300 KAS). The price falls to 5. B's close
   at 5 would have A's reserve pay B's reserve 50 KAS, in full (the model's end and payer). Instead A hands side A to C
   in the position: `KpfBiHandOverBehind` takes A's and C's signatures; C brings the counter margin B asked at the
   match, 5 KAS (5 % of the notional at the entry). A's note takes the leg out of A's reserve asking nothing; once
   applied, A's reserve backs nothing, `kept` is 0, and A's owner withdraws all 300.8 KAS at once
   (`KpfResWithdrawBilateral`, at the engine). B liquidates C at 5: B's reserve is paid C's 5 KAS. **B is paid 5 KAS
   of the 50 KAS it was owed; A has left 45 KAS of its loss on B.** No lie, nothing to dispute, nothing B signs.
2. **In the position to behind, by an offered side** (`t40_1b_a_losing_side_in_the_position_offered_to_a_reserve_gated_at_entry`).
   A is long 10 at 10 in the position with 60 KAS against B behind its reserve (300 KAS; B's order took a side behind,
   so a newcomer behind may come in on A's side). The price falls to 5: B's close would pay B's reserve 50 KAS of A's
   margin and A 10 KAS. A offers side A at its base (60 KAS). C takes it behind a reserve of 9 KAS:
   `KpfResTakeHandOver` gates it at the leg's entry (8.63 KAS asked: 5.5 % net and 3.13 % gross of 100 KAS at 10;
   8 KAS refused, 8.63 taken), not at the market where the leg already lost 50 KAS. `KpfOfferTakeBehind` takes C's
   signature alone; **A is paid its 60 KAS back** (and the note's coins). B closes at 5: C's reserve pays 9.8 KAS into
   B's reserve and writes **B a claim of 40.2 KAS on a reserve that holds nothing**. A and C together are about 40 KAS
   better off than A's close would have left A (60 KAS back where 10 were due, less C's 9 KAS and a least).

The third cell with a change of backing, behind to behind, is the same (the newcomer's reserve gated at the entry, the
leaver's note asking nothing). Only the cell in the position to in the position keeps what the side that stays faced
(the margin stays, as in the 183-byte form). A fee the leaver owes so far goes with the leg (its clock is kept): it is
left on the newcomer, and so escapes with the leaver the same way.

Why this is not the 183 form's rule: there a hand-over or a taking keeps the leaver's margin in the position, so the
side that stays faces the same coins whoever holds the other side. Here the leaver's margin leaves the position, or its
reserve's leg leaves by a note that asks nothing, and the coins that replace them are counted at the entry. It also
undoes step A: the corrected withdrawal keeps the worst case of every leg the reserve backs, and the hand-over takes
the leg out of the reserve without paying it, after which the withdrawal is of everything.

The paper's "Unsafe as built, of a hand-over and an offer" says "a newcomer behind is gated at the leg's entry ... its
other counterparties rely on its requirement at that entry" and "a newcomer in the position after a side behind brings
the counter margin asked at the match": the causes, not that the side that stays loses through a transaction it does
not sign, nor that a losing leaver escapes by its own second key.

**Where (29f5ce8).** `contracts/KpfBiHandOverBehind.sil` 202-204 (the leaver's and the newcomer's signatures only),
173-179 (a newcomer in the position after a side behind: the ask at 139 - 9 s), 228-238 (the leaver behind's note
asking nothing; a leaver in the position paid its margin back); `contracts/KpfOfferTakeBehind.sil` 9 ("the side that
stays is not asked"), 199-206 (a newcomer behind adds nothing, price at the base or more, the leaver's margin out; a
newcomer in the position after a side behind brings the ask), 226-227 (the newcomer alone signs), 250-254;
`contracts/KpfResTakeHandOver.sil` 219-237 (the gate priced at the leg's entry `e`); `crates/kpf-protocol/src/either.rs`
1446-1469 (`newcomer_ok`), 1506-1526 (`handed`), 1574-1604 (`offer_taken`).

**Tests.** `crates/kpf-protocol/tests/auditT40_either.rs`: `t40_1_a_losing_side_behind_handed_to_its_own_key_in_the_position`,
`t40_1b_a_losing_side_in_the_position_offered_to_a_reserve_gated_at_entry` (faults as found, "to turn when corrected").

**Smallest fix.** Ask the side that stays wherever the leaving side's backing changes: in `KpfBiHandOverBehind`, where
`lb == 1 || nb == 1`, a third signature, the other side's key (`mv.slice(33 * o - 32, 33 * o)`, `o = 3 - side`); in `KpfOfferTakeBehind`,
refuse `lb == 1 || nb == 1` (a taking alone is of the cell in the position to in the position, where the margin
stays). The cells stay open by a hand-over the three sign. (Keeping them open unasked needs the price: the newcomer's
reserve gated, and a newcomer in the position held to its maintenance, at a cited price with the leg's loss there
counted, and a leaver behind's note asking its loss at that price; larger.) The watch could then say to the side that
stays what it signs (the newcomer's reserve's holdings against the leg's loss at the feed).

#### T40-2 (low): a net's rounding reads the basis low

**What happens** (`t40_2_a_net_leaves_the_basis_a_sompi_low`). A's reserve backs A long 0.75 at 10 and A short 1.5 at
10.00000001 against B in the position (two positions, the second's keys the other way round, merged by nobody). Its
basis is 7.5 KAS less 15.00000001 KAS (`worth` rounds down: 1,500,000,001 sompi). The net of 0.75 units takes out each
piece at its own entry, 750,000,000 sompi each (the short piece's 0.75 x 10.00000001 rounds down); B's close takes out
the rest of the short, 750,000,000. Every row is empty and **the basis is -1 sompi**. A take adds `floor(s e)` and the
payers remove `floor(u e) + floor((s - u) e)`, which is less or equal: for a leg the reserve is long the basis reads
high, for one it is short, low. Over the random sequence of E (136 nets) a reserve's basis read from -2 to +4 sompi
against what it backs. What it costs: `kept` a sompi a short piece below each leg's worst case. The paper's "Unsafe as
built, of several legs" says "at most a sompi a piece" with no sign; "the basis reads high, never low" is said of the
fee's bound alone (which is right: the bound is a long count, removed by pieces rounded down).

**Where.** `contracts/KpfBiNetBehind.sil` 158-162 (the pieces, each leg's `u` at its entry);
`contracts/KpfResApplyLeftManyBilateral.sil` 136-143 and 179, `contracts/KpfResApplyLeftBilateral.sil` (the same
`worth` removed); `crates/kpf-protocol/src/either.rs` 498-501 (`basis_as`), 589 (`leave_fee`).

**Test.** `auditT40_either.rs`: `t40_2_a_net_leaves_the_basis_a_sompi_low` (as found, "to turn when corrected"); the
bounds in `e_one_long_random_sequence_in_the_model`.

**Smallest fix.** Words: "a sompi a piece, either way" in the paper (the amounts do not matter). If the basis is to
read never low: the payer removes a short
piece's worth rounded up (`ceil(u e / sc)`), which leaves a long reading where the take rounded down; or the net
refuses a cut whose pieces round (`worth(u) + worth(s - u) != worth(s)`), which can stop a net the two cannot change.

---

### Shown in the model (E): one long random sequence

`e_one_long_random_sequence_in_the_model`: 24 seeds x 260 steps (6,240 steps): 1,319 entries (726 A behind, 452 B
behind, 141 both), 347 merges, 136 nets, 183 hand-overs in the four cells (113 in to in, 20 in to behind, 19 behind to
in, 31 behind to behind), 949 closes and 23 liquidations at random prices from 5 to 20, notes applied in random order
(payee notes and claims), 182 withdrawals to what `kept` allows; then everything closed and every note and claim
applied. After every step: every coin accounted for (reserves, positions, notes; what came in and left to keys); each
reserve's net and gross units and what it owes equal exactly what the positions and the unapplied notes back (a payee
note's legs counted in the payee's row until written); its basis within two sompi a net. At the end every row empty;
a claim waits only on a reserve that holds nothing. **No finding but T40-2.** The hand-over's coins checked each time:
what the newcomer brings (a side's least behind, the ask or more after a side behind, what it pays a leaver behind)
equals the position's change plus the leaver's note plus what the leaver is paid. Not run: fee legs at random (the fee's
own tests cover the bound), and at the engine (the model's equality with the scripts is the builders' and the other
tests' claim).

---

### By reading

#### T40-3 (low): a fee leg's clock can be backdated by holding the match

`KpfOrderMatchBehindFee` 358-359 writes the leg's clock as the later of the two orders' landings (as
`KpfOrderMatchHoldingFee` does in the 183 form). Whoever matches chooses when: two crossing orders matched D days after
the later landed start owing D days of fee at the first block. On this form the reserve that pays holds thirty days of
the fee, an amount fixed at the take (`KpfResTakeLegFee`, `bound_of`), not thirty days from the take: for D above 30
the leg is owed beyond what is held from its first block, and the owner's `kept` does not count it. Numbers: a fee of
1 bp a day on 100 KAS (0.01 KAS a day), D = 90: 0.9 KAS owed at the entry, 0.3 KAS held. The payer's guard is its
order's expiry (an order that cannot be matched late). Fix: the tool gives a fee order behind a reserve an expiry by
default and says the backdating before it signs (not checked here whether it does).

#### T40-4 (low): the paper's words of the hand-over

- "A side of a position of this form changes hands, by a hand-over both keys sign" (paper, "A hand-over and an offered
  side"): the two keys are the leaver's and the newcomer's (`KpfBiHandOverBehind` 203-204), not the position's; read
  with principle 2 it says the side that stays agrees.
- "Unsafe as built, of a hand-over and an offer" should say T40-1 as a loss of the side that stays, unasked, and that a
  losing leaver escapes by its own second key (5.4's class names only two reserves of one participant facing each
  other).
- "Next, and how (after the holding fee)" still says the newcomer "brings the counter margin asked of the side or more"
  as a rule, where the as-built section lists it as unsafe.

---

### Checked, no finding

- **A. The owner's withdrawal (1,454 bytes).** `keep = basis + sum over rows of short units at the row's limit`
  (`KpfResWithdrawBilateral` 99-117) is the sum of each leg's worst alone (a leg it is long: its entry; short: the limit
  less its entry) and every fee bound it pays; each leg's worst can be paid in turn (the price at 0 for one, then at the
  limit for another), so the sum, not the max, is the right count, and it is what is kept. The row's limit and scale are
  the leg's (the take holds the row's head to the leg's 66..84). Long legs, short legs, netted rows, legs facing
  different counterparties: covered by the sum. After a net and before its note: the pieces are still counted (over).
  After an end stated and before its note: the leg is still counted. After a part payment: `owed` is not nothing,
  refused. Two withdrawals in a block: serial on one output. `g - nt` is always even (each take moves both by a size).
  What leaves the books without paying is T40-1 (a leaver's note asking nothing), not the withdrawal.
- **B. Several legs.** The mark separates the twins: `KpfBiStateBehind` 127-128 binds `blake2b(form)` and
  `KpfBiStateLegsBehind` 133 `blake2b(form + i9(34))`, the same in the close by both and the end's and price's answers;
  every writer keeps the mark with the count (`KpfBiNetBehind` 262-265 drops it at one leg left; the hand-over and the
  taking choose it by `count % 1000`). A position that goes back to one leg by a net is a one-leg position again (the
  one-leg scripts take it, the twins refuse it). The rows' and the prices' answers are typed by the leg (`byte[111]`,
  `byte[129]`), so neither twin answers the other's leg. Merge and net leave every reserve's books exactly what it backs
  (E). The second least goes back once, from the second position, to that side's key. Who signs a merge and a net is
  `KpfBiMerge`'s and `KpfBiNet`'s rule; a merge by nobody voids the offers of both positions and makes a one-leg
  position one a newcomer behind cannot take (the 183 form's merge does the first too). The liquidation fee over several
  legs (the greater of the two notionals) is as the paper says.
- **C. The holding fee.** The bound is added where the side the reserve backs pays (`KpfResTakeLegFee`,
  `KpfResTakeHandOver` 205-217) and removed by the payers by the same rule; the turn of a merge keeps who pays (the
  direction and the side both flip). The pieces of a fee net round the bound down, so it reads high (up to thirty sompi
  a piece). A net's `t` is at or after the later clock and not after the input shown (`bilateral::net_fees`), signed
  by the side paid. "Beyond thirty days not held": the uncovered part is only the fee beyond thirty days at a leg's
  worst price (a long payer at a price of nothing), since `kept` holds the leg's whole worst case beside the bound;
  documented. A net paying the earlier clock's fee to the later clock at once is fee truly owed; it is paid first come
  from a reserve whose `kept` still counted both pieces' worst cases.
- **D. A hand-over and an offered side.** The take's leave is the owner's SIGHASH_ALL signature (`KpfResTakeHandOver`
  131), so it binds this transaction's position, leg, price and outputs; the take checks the position before (one leg,
  its side not this reserve) and after (its side this reserve, this owner, no margin) and the reserve's id of the leg's
  committee and the position's periods; the spenders count the id's inputs and outputs exactly and find the take by its
  address. RE-3: every script typed 249, the staying side's bit read at the script. RE-5: the leaver behind's note
  carries the position's legs and side, so the leaver's reserve counts the leg until it is applied (anyone applies it)
  and loses it by no other way (E). The offer's hash leaves out only the two margins, the position cooldown and the
  other side's time: a merge, a net or a hand-over of the other side voids it; the leaver's margin below the base is
  refused.
- **F. The watch and the Indexer.** The end of several legs and of fee legs is judged as the scripts judge what was
  said (`Either::end_right` from the rows said, then `rows_wrong_point` or `rows_wrong_point_fee` at the statement's
  time; points 2i - 1 the rows, 2i the prices, as the twins answer them). The readers rebuild a hand-over and a taking
  from the copy's arguments and the folder's position (its landing), the newcomer's reserve from the take's, a merge
  from any two positions the folder holds (its state does not depend on who signed). Nothing tells the side that stays
  of a hand-over or a taking (see T40-1's fix); its loop's liquidation then takes only the newcomer's margin.

### Tests added

- `crates/kpf-protocol/tests/auditT40_either.rs` (4): `t40_1_a_losing_side_behind_handed_to_its_own_key_in_the_position`,
  `t40_1b_a_losing_side_in_the_position_offered_to_a_reserve_gated_at_entry`, `t40_2_a_net_leaves_the_basis_a_sompi_low`
  (faults as found, "to turn when corrected"), `e_one_long_random_sequence_in_the_model`.
- Registered in `crates/kpf-protocol/Cargo.toml`. No CLI test (F by reading). Nothing committed.
- The whole suite with them (`cargo test --workspace --jobs 2`): **1,357 passed**, 0 failed, 0 ignored (135 suites;
  1,353 before and these 4).

## Corrections of review T40 (as built, 5 December 2026)

| # | What was done | Shown by |
|---|---|---|
| T40-1 | **Both ways, so that "any counterparty" holds.** (a) At once, with the side that stays: `KpfBiHandOverBehind` and `KpfOfferTakeBehind` ask a third signature, the other side's key (`u`), wherever the side's backing changes (a leaver behind a reserve, or a newcomer behind one); the cell in the position to in the position, where the margin itself stays, is as before. The tool says what the side that stays signs: who backs the other side after, with what, and with `--mark X` what the leaving side owes or is owed at the market since the entry, which the change does not settle. (b) Without the side that stays, the change of backing is the plain form, two steps of scripts this form already has: the leaver closes its legs by its own key at a price of the grid (an end, disputed where it is not the market's, which pays the side that stays all it is owed), and the newcomer enters at the market against a resting order. No new script: `position hand-over` without the side that stays' key refuses and says the two steps, and with `--close-at X --t0 T` states the first (`position close`); `offer take` refuses and says them | `auditT40_either::t40_1_...` and `t40_1b_...` turned: each refused at the script without the side that stays' signature, taken with it; the plain form (the leaver's close at 5) pays B's reserve the 50 KAS in full in each cell; `either_cli::a_hand_over_and_an_offer_from_files` (each refused without A's key, made with it, what A signs said) |
| T40-2 | A leg the reserve is short of leaves the basis rounded up (the three payers, `either::basis_out`): a leg left in pieces leaves the basis high by a sompi a piece at the most, never low | `auditT40_either::t40_2_...` turned: the basis 1 sompi high after the net and the end |
| T40-3 | **CHOSEN HERE: the tool's bound.** No script sees the present (a transaction can be sent later than its inputs landed), so neither the match nor the take can bound the clock's age. `order match` of a fee book reads the present (`--daa` or a node, else refused) and refuses where the later order landed more than a day (864,000 DAA) before it: the thirty days a reserve that pays holds are then twenty-nine at the least from the leg's first block. Each side places its order again | `either_cli::a_holding_fee_from_files` (the match given the present) |
| T40-4 | The words: "by a hand-over both keys sign" is now the leaver, the newcomer and, where the side's backing changes, the side that stays; "Unsafe as built, of a hand-over and an offer" says what is left of T40-1 | this section, "A hand-over and an offered side" |

**Sizes.** `KpfBiHandOverBehind` 1,637 to 1,710 bytes, `KpfOfferTakeBehind` 1,960 to 2,033 (the third signature);
`KpfResApplyLeftBilateral` 2,642 to 2,660, `KpfResApplyLeftManyBilateral` 3,485 to 3,599, `KpfResApplyLeftFeeBilateral`
4,927 to 5,095 (the rounding, in loops of six). No other built script's bytes changed. The library is as before: 125
names, 128 outputs, 12 KAS a copy.

**Unsafe as built, still, of a hand-over.** Where the side that stays signs, it signs a backing measured at the leg's
entry: the tool shows the market's reading beside it, and nothing on chain does. A leaver and a newcomer that collude
still pay the leaver's key beside the transaction (5.4's class). The fee a leg owes so far goes with the leg to whoever
holds the side.

## Legs of several markets (as built, 5 December 2026)

**What works.** A position of this form holds legs of up to four markets of one committee, by the bilateral form's rule
for two markets (DESIGN-STEP2-LEGS 3.1 to 3.4): every order behind it carried the mark. A participant behind its reserve
is so netted with one counterparty across markets in one position (principle 8), while its reserve keeps each market in
a row of its own and asks the sum of the rows' requirements (no netting across markets in the requirement).

- **The mark in the order.** An order of tag 32 carries the mark in its direction, 10 more: 11 and 12, 31 and 32
  where it takes a side behind (`KpfOrderPlaceBehind`, `EitherOrder::marked`). The tool marks by default, as it marks an
  order of tag 26, and `--market-only` places one without it (`order place`, `buy`, `sell`); it says which before the
  order is placed. A take (`KpfResTakeLeg`, `KpfResTakeLegFee`) reads the side's way as the direction's last digit, so
  the owner's leave holds with or without the mark.
- **A position marked only where both orders are.** `KpfOrderMatchBehind` and `KpfOrderMatchBehindFee` write the count
  `1 + 1000 m + 2000 f + 10000 kA + 20000 kB`, `m` 1 where both orders carry the mark; the count's place of 1000 is the
  mark and its place of 2000 the flag of a holding fee, as in the bilateral form. Only a match writes a mark of 1; a
  merge, a net, an addition, a hand-over and a taking carry it.
- **A merge across markets.** `KpfBiMergeBehind` and `KpfBiMergeHoldingFeeBehind` merge two positions of equal marks;
  without the mark the legs are of the first's last leg's market, with it of any market. `KpfBiNetHoldingFeeBehind` reads
  the flag with or without the mark. A net sets off two legs of one head (market, committee, scale, limit) only, as
  built: legs of two markets are never set off.
- **One price a market at one grid time.** A statement on a position of several markets is made at a price a leg, each
  its market's at the statement's `t0` (`eb::end_behind_at`, `position close|liquidate --prices X,Y,...`, `position
  close --both --prices`); `--price X` alone is refused where the legs are of several markets. The end's answers, the
  rows' and the prices' are the built ones: each row is its leg's, each price answered by its market's committee note
  (`KpfBiAnswerPriceLegsBehind` reads leg i's market).
- **The payers take legs out of several rows.** `KpfResApplyLeftManyBilateral` and `KpfResApplyLeftFeeBilateral` are
  shown, in place of one row, the row of each leg two bits a leg (the first leg's lowest), and take each leg out of its
  own market's row, a row left with nothing written empty; an `r` with bits beyond the legs refused (no more
  than two bits a leg). The one-leg payer is as built (one row is the same number).
- **The call's close at a price a market.** `KpfResCallCloseBehind` is shown, in place of one entry of the call's list,
  the entry of each leg's market two bits a leg, and prices each leg at its own market's price of the call (no later
  day, above nothing); `Either::call_closed` returns them.
- **The withdrawal's rule and the gate** count each market's row as built: the owner's withdrawal keeps its basis and
  each row's short units at that row's limit, and a take's gate reads the row of its leg's market.
- **The loop, the Indexer and the tool.** The chain's readers rebuild a match, a merge, an end, a call's close and a
  payment through the model, which follows the mark (`Either::check`: one market unless marked; `merged`,
  `merged_fee`, `apply_fees`, `call_closed`). The loop judges a price a leg against its market's feed, as built, and
  liquidates at a price a market: the newest grid reading of the first leg's market and each other market's reading at
  that grid time, or nothing this round where one is missing. `show` names each leg's market.

**Tested.** `either_engine::legs_of_several_markets` (two markets of one committee: A behind its reserve and B in the
position enter a position in each from marked orders, A's reserve keeping each market in its own row; a match of one
unmarked order makes an unmarked position, refused by the merge with a marked one; the two merged across markets by
nobody's signature; B's close at 12 KAS in the first market and 18 in the second, the end the rule's, applied, and its
note leaving both rows of A's reserve by the payer of several legs, A's rows empty and B's 30 KAS in; C's reserve behind
two markets merged, called at 12 and 25 KAS: the call's close the end at each market's price, a sompi less refused and
both legs at the first market's price refused at the script, its note a claim of 45 KAS under the call, C's rows empty).
`either_cli::legs_of_two_markets_from_files` (the commands: marked orders by default and one `--market-only`, the merge
across markets, the unmarked position's merge refused, `position close --price` refused on two markets and `--prices
12,18` stated, applied, the note leaving both rows; the third position closed alone, the rows empty).
`either_watch_cli::the_loop_liquidates_at_a_price_a_market` (no liquidation with a reading of one market alone; at 13
and 20 KAS A's loop states B's liquidation at both prices). Every earlier test of this form passes with the tool's
orders now marked.

| Script (changed) | Bytes, before and after | Deepest stack of 244 (m) |
|---|---|---|
| `KpfOrderPlaceBehind` | 919 to 916 | 70 |
| `KpfOrderMatchBehind` | 3,155 to 3,178 | 128 |
| `KpfOrderMatchBehindFee` | 3,298 to 3,317 | 139 |
| `KpfResTakeLeg` | 2,427 to 2,425 | 147 |
| `KpfResTakeLegFee` | 2,575 to 2,573 | 154 |
| `KpfBiMergeBehind` | 2,902 to 2,970 | 188 |
| `KpfBiMergeHoldingFeeBehind` | 3,061 to 3,111 | 197 |
| `KpfBiNetHoldingFeeBehind` | 4,545 to 4,547 | 153 |
| `KpfResApplyLeftManyBilateral` | 3,599 to 4,907 | 121 |
| `KpfResApplyLeftFeeBilateral` | 5,095 to 6,397 | 124 |
| `KpfResCallCloseBehind` | 4,952 to 5,530 | 114 |

The payers grew by the row written once a leg (six unrolled), the call's close by an entry read once a leg. A call close
of two legs: 7,404 bytes, compute mass 10,534, storage mass 123,356
(`sizes_and_masses`, `a_call_closes_every_form`, printed). No other built script's bytes changed. **The library**: 125
names, 128 outputs at one copy, 12 KAS a copy, as before (the genesis writes the same outputs: its mass does not change
with the scripts' sizes); a library written before this step holds these eleven as they were, and the tool does not read
it as this library.

**Unsafe as built, of several markets.**
- **A loss in one market is carried by a gain in another** within the one position (F13 of the bilateral form, accepted
  there with the mark): a side in the position is liquidated on the whole, and a winner in one market is paid less where
  the same counterparty lost more in another. Said to both sides before they sign (the mark's line).
- **The end's answers are the built ones**: each price is answered by its own market's committee note, one note a market
  at one grid time; a statement whose markets' notes do not all exist at that time can only be answered for the ones
  that do (the stater picks a grid time where they do).
- **The loop's liquidation needs every market's reading at one grid time**: a market whose feed lags delays it.
- **The gate reads one row** (SC-2, as before): a reserve already short in another market's row takes entries.

### Next, and how (after several markets)

- **Short pages of this form's scripts** (step (l) of the brief): one page a script or a group of twins under
  `docs/spec/scripts/`, and `docs/spec/forms.md`'s layout of the 249 bytes, the notes of kind 33 and the reserve of this
  form (its basis' three uses, its bytes 84..93), from the scripts' headers and this paper.
- **A review at the engine** of the call and several markets (as T40 was of the steps before), then testnet-10.

**What only a node can show**: whether a node relays a call close of several markets (7,404 bytes) and a note of six
legs applied by the grown payers (about 6,400 bytes of script), and their masses as measured.

## Read at the engine (review T41; 5 December 2026; one reviewer; a reserve that cannot pay in full and the corrections of review T40, at `787620e`; `auditT41_either.rs` of eight tests, `auditT41_cli.rs` of two)

The scripts of a call do what the paper says: the door review T39 closed stays shut, every form closes at the call's
price, nobody is paid twice, the staying side signs wherever a backing changes, the basis is never low. To correct:
**a call nobody disputes takes a healthy reserve whole (T41-2, critical)**: the script does not judge a trace's rows,
and a call that differs by one byte no script reads is not rebuilt by the watch or the Indexer, so it is never
disputed; a counterparty called a reserve of 300 KAS at ten times the market and was paid all it held. And the tool
answers and lapses point 0 of a call alone (T41-1, high): a disputed row or price of a call waits for ever, and the
reserve with it. Two medium findings (one default calls the next, counted; of two calls' prices the first closer
chooses) and five low.

### Read at the engine (review T41; 5 December 2026; one reviewer; a reserve that cannot pay in full, its call at the command line, and the corrections of review T40, at `787620e`; `auditT41_either.rs` of eight tests, `auditT41_cli.rs` of two)

Read: docs/PRINCIPLES.md; docs/DESIGN-RESERVE-EITHER-SIDE.md whole (section 9, every "As built", every "Unsafe as
built", "Next, and how", reviews T39 and T40 and their corrections); `git diff f168acf 787620e -- contracts crates`
(the three new scripts, the three payers and the withdrawal changed, the hand-over and the taking, `either.rs`,
`either_build.rs`, `bwatch_either.rs`, `either_cmds.rs`); the built scripts a call of this form runs through
(`KpfStmtState`, `KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDisputePoint`, `KpfStmtVoidWrongKind`, `KpfResAnswerCall`,
`KpfResAnswerRow`, `KpfResAnswerRowOption`, `KpfResAnswerPrice`, `KpfResCallPay`, `KpfResCallVoidOpenLeg`,
`KpfBackedDeposit`); `bsync.rs` (how a candidate is matched to an output). No node, no network. Nothing changed but two
new test files and their `[[test]]` entries. Nothing committed.

Words as PRINCIPLES.md asks: a side in the position, a side behind a reserve, side A, side B, the reserve's owner.

#### Summary

The scripts of a call hold what the paper says of them, but the call is only as safe as the watch that disputes a
wrong one, and the watch cannot read every call the script takes, nor finish a dispute it starts.

| # | Sev. | One line | Shown |
|---|---|---|---|
| T41-2 | **critical** | A call whose trace differs from what the reader recomputes in a byte that no script reads (an empty row's price place) is taken by the script and is never rebuilt by the watch or the Indexer (`bwatch_either.rs` 386-389 rebuilds the statement from the prices, not from the bytes said), so nobody disputes it: B, a side in the position of 10 units at the market, calls A's healthy reserve of 300 KAS at 100 KAS a unit (ten times the market), applies it after 600 DAA, closes its own position at the call's price and is paid all 300.7 KAS the reserve held | engine |
| T41-1 | high | The loop and the command line handle point 0 of a call alone: a dispute of a row (1-4) or a price (5+) is answered by nobody and lapsed by nobody. A right call disputed by the owner at a row is escaped (a lapse by hand pays the owner its bond and half the caller's); a healthy reserve called at a false price by the stock `reserve call` is disputed by its watch at point 5 and then stays a disputed point for good (every note, entry, withdrawal and addition waits) | engine and command line |
| T41-3 | medium | One default calls the next (5.1), counted: a hedged reserve that met every gate is called because its gain on a called reserve becomes a claim; its counterparty in the position, which faced only the hedged reserve, is paid 27.2 KAS of 50 | engine |
| T41-4 | medium | A position of two called reserves closes at the price of whichever call the first closer shows; between two calls at 15 and 10 the choice is 50 KAS (|15 - 10| x 10 units), the paper's "the earlier call" not enforced | engine |
| T41-5 | low | What claims owe a reserve (84..93) stays above nothing when the note of coins that pays it is applied before the note of legs that counted it: W, paid all 50 KAS, counts 29.2 KAS owed and withdraws nothing until it writes off what it is not owed | engine |
| T41-6 | low | A claim whose share is below a ledger note's least (0.2 KAS) is never paid while nothing more comes in, and the call ends only where every claim is whole: those coins stay in a reserve called for good, which no script can take | engine |
| T41-7 | low | The keeper's fee to the caller is an Executor's pay for work anyone may do (principle 5 as written), not a role paid; the paper calls it against principle 5. Its size (the terms' least, 0.1 KAS) is no incentive to call a reserve that is not short, and paid from the creditors' pool | reading |
| T41-8 | low | T40-3's bound is the tool's alone: `order place` writes a fee order with no expiry by default, and any other client matches two resting fee orders a month late | reading |
| T41-9 | low | The paper's words: "Unsafe as built, of a call" does not say T41-1, T41-2 or T41-6; it calls the keeper's fee "a role paid"; "nothing is left that no script can end" is not so (T41-6) | reading |

The two things that are not "later":

- **(i) Nobody's reserve is spent or written without its owner's leave, except by the rules a call gives everyone
  alike.** Broken by T41-2: the call that takes A's reserve is not the rule's (the reserve is not short at the market),
  and it stands because no tool can read it, not because a rule allowed it. Every script of the step holds what it
  writes otherwise: the statement's outputs are the script's (T39's door is shut in every direction checked: kinds
  other than 11, `KpfStmtState`, `KpfStmtVoidWrongKind`, `KpfResCallVoidOpenLeg`, `KpfResAnswerRowOption`), the
  payers, the close, the pay and `forgo` touch no reserve but by their rules or the owner's signature.
- **(ii) A participant who never chose a reserve is no worse off.** Held: every new script is typed 249 or reads a
  reserve of a dispute period of nothing; a side that took an order of tag 26 never meets a reserve of this form.
  T41-3 and T41-2 are losses of participants who chose to face a reserve.

---

#### Shown at the engine

##### T41-2 (critical): a call the watch cannot read takes a healthy reserve

**What happens** (`auditT41_either::t41_2_a_call_the_reader_cannot_rebuild_takes_a_healthy_reserve`). A's reserve R
holds 300 KAS and backs A short 10 at 10 against B long in the position with 20 KAS. The market is at 10; R is far
above its lower level. B states a call on R at 100 KAS a unit with `KpfResStateShortBilateral`. Its trace is the one
the model computes at 100 (`short_said`), but for one byte nothing reads: the price place of the fourth row, a row of
no market, written 3 in place of 0 (`KpfResAnswerRow` 233-239 reads no price of such a row; nor does
`trace_row_judged`). By the scripts the trace is right at every point but the price (point 5).

- The script takes it: it checks the trace's shape and writes its own outputs (the reserve called, the call holding
  the list said, the keeper's fee to B); the outputs are those `KpfResAnswerCall` computes from the list, which is
  untouched.
- The watch and the Indexer cannot rebuild it. `bwatch_either.rs` 386-389 reads the prices from the bytes said
  (`Draw::read`) and rebuilds the statement by `short_said`, whose trace (and so its `arg`) is the honest one; `bsync.rs`
  443 matches a candidate to an output by its hash; the forged statement's output matches nothing and is left unread
  (the Indexer's line says "NOT rebuilt: output(s) ... under the registry", 496-497, and the reserve's file goes to
  `spent`). The test asserts the rebuilt statement's hash differs from the one written, and that the honest one is
  what the reader makes. No `EitherObj::Call` is made, so
  `call_duties` judges nothing and disputes nothing; `statement dispute` at the command line needs the call's file,
  which nothing writes.
- Undisputed for its 600 DAA (about a minute at ten blocks a second), it is applied (`KpfStmtApply`, the built
  builder): R is called at 100, and B has its bond back and the keeper's fee (0.1 KAS).
- B closes its own position at the call's price (`KpfResCallCloseBehind`): B's gain at 100 is 900 KAS, a claim on R;
  B's margin of 20 KAS back to its key. R's rows are empty; B's claim is paid its share: **all 300.7 KAS R held**.
  At the market B's position was worth nothing.

Who can do it: anyone who has, or can take, a position against R (a resting order of R's is taken by anyone). A
stranger with no position can still close every position of R at a false price, moving R's coins to its
counterparties. The same forgery on a reserve that is short lets the caller choose the call's price for every close
(any price, not the tolerance's).

Why it was not caught: review T39 removed a statement whose outputs were the stater's; here the outputs are the
script's, but the trace is the stater's, and the only defence of a trace is a watch that reads it. A trace is free in
every byte no script reads (and any byte the reader recomputes rather than reads).

**Where (787620e).** `crates/kpf-cli/src/bwatch_either.rs` 386-389 (the call rebuilt from its prices by `short_said`);
`crates/kpf-cli/src/bsync.rs` 442-446 (a candidate matched by its hash, the rest unread);
`contracts/KpfResStateShortBilateral.sil` 128-138 (the trace's shape alone), 175 (`blake2b(sd)` bound as said);
`contracts/KpfResAnswerRow.sil` 233-239 (a row of no market reads no price place).

**Smallest fix.** The reader builds the statement from the bytes said, as the script does: `arg = blake2b(said)`, the
outputs from the list said (`blake2b(sd[16..16+56 ne])`, as `KpfResStateShortBilateral` 153-154 and
`KpfResAnswerCall` 271-272 compute them, whatever the rows say; a list may also carry an entry of a market no row
has, which the script writes into the call and `called_at` does not), the bond and the rest from the reserve; then
`judged_call` judges what was said (it already reads `said`), and the loop's application (802-808) names the call by
the list said, not by `called_at`. Where the reader cannot rebuild an output that spends a
reserve the keys own or face, the loop alarms loudly, not silently. Then T41-1 must be fixed too, or the forged call is
disputed and then waits for good. Beside the tool: the script could hold the trace's free bytes to one form (a row of no
market at place 0 and price place 0), so that two readers cannot differ on them.

##### T41-1 (high): a call's rows and prices are answered and lapsed by nobody

**What happens.**

1. **A right call escaped** (`auditT41_either::t41_1_a_right_call_disputed_at_its_row_lapses_unanswered`). R (A's
   reserve, 12 KAS) is short 10 at 10 against B in the position; C calls it at 13 KAS, the rule's call (bond 1.2 KAS).
   A disputes point 1, the first row, which is the rule's. The built `KpfResAnswerRow` answers it RIGHT (the test
   sends it: the call stands again). Unanswered, `KpfStmtDisputePoint.lapse` after the dispute period writes R again,
   **not called**, and pays A 1.8 KAS (its bond and half of C's; 0.6 KAS burned). First come is back for every note on
   R. Anyone may dispute: a creditor that wants first come does the same and applies its note at the lapse.
2. **A wrong row waits** (`t41_1b_a_wrong_row_is_disputed_and_waits`). A call whose end is the rule's as said and whose
   first row is not: the watch's judgment is right (point 0 would be answered RIGHT, and `trace_wrong_point` gives 1:
   review T39-2's lesson holds); the built answer of the row is WRONG and writes the reserve again. No tool sends it.
3. **At the command line** (`auditT41_cli::t41_1_a_call_disputed_at_a_row_is_answered_and_lapsed_by_nobody`): the
   control first (A disputes point 0 of C's right call; C's loop answers it RIGHT within the period); then A disputes
   point 1: `statement answer` refuses ("the answer of a row or a price of a call at the command line ... is not
   built"), `statement lapse` refuses ("is not built"), and the loops of C (the caller), B (the reserve's creditor, its
   position in the folder) and A (the disputer) send nothing and say nothing ("no alarm") at DAA 30,500, 31,200 and
   40,000.
4. **A healthy reserve frozen by the stock command** (`auditT41_cli::t41_1c_a_healthy_reserve_called_at_a_false_price_waits_for_good`):
   R holds 300 KAS, the market is at 10; `reserve call --price 100` is taken (a call is due at the price said); A's
   loop judges it and disputes point 5, the price (the right point); then at DAA 30,500, 31,200, 40,000 and 900,000 no
   loop answers or lapses it and `statement lapse` refuses. While it waits, every note asking R (a counterparty's
   gain), every entry, every withdrawal and every addition of R waits. The caller's cost is one bond, held; it ends the
   freeze when it likes by answering its own price WRONG by hand (half of its bond back).

**Where (787620e).** `crates/kpf-cli/src/bwatch_either.rs` 815 (`CallPointed ... if watch && q.point == 0`: no other
point answered, none lapsed; the position's lapse, 644-663, is not the call's); `crates/kpf-cli/src/either_cmds.rs`
1349-1350 (the answer of a row or a price refused), 126 (lapse, void, dismiss refused for every statement of this form).

**Smallest fix.** In `call_duties`: answer a disputed row by `reserve_answer_row_t` and a price by
`reserve_answer_price_t` (a citation of the call's time), RIGHT where the call is the rule's and the keys stated it or
face its reserve (the creditors lose by a lapse), WRONG where it is not; lapse a point the watched keys disputed once
its period has passed (`point_lapse`), and dismiss a late one; void a call that landed out of its time
(`stated_void`). At the command line, `statement answer --point N` and `statement lapse` of a call's file. The builders
exist (`thin_build` 2291, 4538, 4616, 1865).

##### T41-3 (medium): one default calls the next, counted

**What happens** (`t41_3_one_default_calls_the_next`). X (A's reserve, 10 KAS) short 10 at 10 against Y (W's reserve,
15 KAS) long, both behind; Y short 10 at 10 against Z (C) long in the position with 30 KAS. Y is hedged (net nothing,
gross 20 units) and met every gate. The price goes to 15.

| Step | Numbers |
|---|---|
| X called at 15 (keeper's fee 0.1 KAS); its position with Y closed at the call's price | X's note asks 50 KAS for Y; X pays nothing (called); Y's long leg leaves Y with 50 KAS owed to it, counted at 84..93 and nowhere else |
| Y, hedged a moment before, is now short 10 with no gain counted | Y's equity at 15: 15.8 - 149.25 + 100 < its lower level: a call is due |
| X's share (all it held) paid into Y first | 10.7 KAS into Y; 39.3 KAS of X's debt to Y unpaid for good |
| Y called at 15; its position with Z closed at the call's price | Z's margin 30 KAS back; Z's gain of 50 KAS a claim on Y |
| Y's share to Z | **27.2 KAS of 50**: Z, who faced only a hedged reserve, loses 22.8 KAS; Y's owner loses all 15 KAS |

The paper lists it (5.1, "nothing on chain bounds it"). What the count adds: the gate and the call measure a reserve
with every claim owed to it counted as nothing, so a hedged reserve's equity falls by its whole gain on the defaulter
the moment the defaulter is called, before any share is known, and its own call follows at once. A claim owed to a
reserve could be counted in its equity at what the defaulter's share will pay (at least nothing; at most the claim
once the defaulter's rows are empty and its share is known), which would at least wait for the first share before
calling the second.

**Where.** `contracts/KpfResAnswerCall.sil` 250-252 (equity `held + sn - basis`, nothing owed to the reserve counted);
`KpfResApplyLeftBilateral.sil` 203-210 (the leg leaves at the payer's note, its gain counted only at 85).

**Smallest fix.** Words first: "Unsafe as built, of a call" counts it (a hedged reserve is called by its counterparty's
call, its counterparties paid its share of the first's). Then: the call of a reserve owed by a called reserve waits for
that call's share (a reserve whose 84..93 is not nothing is not called while the reserve that owes it has rows), or the
share owed to it is counted.

##### T41-4 (medium): two calls, and the first closer chooses the price

**What happens** (`t41_4_two_calls_the_first_closer_chooses_the_price`). X long 10 at 10 (A's reserve) against Y short
(W's reserve), both behind; X called at 15, Y later at 10. The close shown X's call writes Y's note asking 50 KAS for
X; the close shown Y's call writes B's note asking nothing. The engine takes both. Whoever sends first moves 50 KAS
between the two reserves' creditors; the loop of each reserve's creditors closes by the call it faces
(`call_duties`, 831-844), so it is a race.

**Where.** `contracts/KpfResCallCloseBehind.sil` 123-134 (side `s` chosen by the closer, the call of that side's
reserve; the other's not read).

**Smallest fix.** Where both sides are behind, the close shows the other reserve as well (its call time, 130..138) and
takes the earlier call, or the call of the reserve not called where one is not; or it is refused where the other
reserve is called later and closed only by the earlier call.

##### T41-5 (low): what is owed to a reserve stays counted once paid

**What happens** (`t41_5_what_is_owed_to_a_reserve_stays_counted_once_paid`). R (A's, 20 KAS) short 10 at 10 against
W's reserve long, both behind; W closes at 15. R pays 20.8 KAS into W's note of legs, which asks the 29.2 KAS still
owed, and writes W a claim of 29.2 KAS. A adds 40 KAS; the claim is applied and pays 29.2 KAS into W's note of coins.
Applied legs first, the count goes 29.2 then 0. Applied coins first (anyone applies in any order), the payer floors the
count at nothing, then the note of legs adds 29.2: W has had all of its 50 KAS (and its least) and counts 29.2 KAS owed
to it. Its owner's withdrawal is refused at the script; `forgo` then withdrawal works.

**Where.** `contracts/KpfResApplyLeftBilateral.sil` 206-210 (`if (asked > owedTo) { owedTo = 0; }` then `+ asked`);
the same in `KpfResApplyLeftManyBilateral.sil` 200 and `KpfResApplyLeftFeeBilateral.sil` 219 on.

**Smallest fix.** Let the count go below nothing (a note of coins that comes first leaves it negative, and the note of
legs brings it back), and the withdrawal refuse only above nothing; or the note of coins names the claim it pays and is
applied after the note of legs (the payer refuses coins while the claim's legs note is unapplied: it cannot see it, so
the first is the smaller change). The loop could apply notes of legs before notes of coins.

##### T41-6 (low): a share below a note's least waits for good

**What happens** (`t41_6_a_share_below_a_least_waits_for_good`). A called reserve with empty rows owing ten claims of
5 KAS and holding 1.5 KAS (3 %): each share is 0.15 KAS, below a ledger note's least; `KpfResCallPayBilateral` refuses
it, the model too, and the built end refuses while what is paid is not what is owed. The 1.5 KAS stay in a reserve
called for good, which no script can take, unless more comes in. With a recovery of r, a claim below 0.2 / r KAS is
never paid (r = 7 %, a price gap from 10 to 20 on a reserve holding its gate: claims below 2.9 KAS).

**Where.** `contracts/KpfResCallPayBilateral.sil` 150-153; `contracts/KpfResCallPay.sil` 304-309 (the end).

**Smallest fix.** A part below the least is paid where the claim is spent with it (its key paid the part and the
claim's own 0.2 KAS, an output of 0.2 KAS or more), the rest written off by the claim's key's signature; or the end
takes a claim's last part as whole once no row has a unit and nothing can come in.

---

#### Shown in the model

##### T40-2's correction over random legs with fees (no finding)

`t41_e_the_basis_never_low_with_fees_in_the_model`: 400 reserves, each one to four legs (long and short, a fee the
side pays, is paid, or none), each leg left in two to five pieces: about a thousand legs, 3,500 pieces. After every leg
has left, the basis is never below nothing and at most 31 sompi a piece high (a sompi of the entry's rounding and thirty
of a fee's bound); the highest seen was 220 sompi over four legs. The correction holds where the paper says.

---

#### By reading

##### T41-7 (low): the keeper's fee is an Executor's pay, not a role's

`KpfResAnswerCall` 254-258 (and `KpfResStateShortBilateral` 140-148, which must write the same) pay the caller the
terms' least fee of a keeper out of what the called reserve holds. The caller is anyone; calling a reserve that is short
is work anyone may do. That is principle 5 as written ("an Executor is paid for work anyone may do: a keeper's fee"),
not a role paid; the paper's "a role paid, against principle 5" is the wrong words. Two remarks: it is paid out of the
creditors' pool (every sompi of a short reserve is theirs), while the close and the share, work anyone may do as well,
are paid nothing; and at 0.1 KAS against a bond of at least 0.2 KAS (or a hundredth of what the reserve holds) and two
transactions, it invites no call of a reserve that is not short; calling one that is barely short is the rule's call,
and early calls are better for its creditors. The size question is T41-2's: a forged call earns the fee and gives the
bond back.

##### T41-8 (low): T40-3's bound is the tool's alone

The match of a fee book is sent by anyone. `order match` refuses an order that landed more than a day before the present
(`either_cmds.rs` 548-553), but `order place` writes a fee order with no expiry unless `--expiry` is given
(`either_cmds.rs` 384, `int_or(a, "expiry", 0)`), so any other client (the side paid the fee, among others) matches
two resting fee orders a month later, starting the leg owing a month of the fee at its first block, beyond the thirty
days the paying reserve holds. Numbers: T40-3's (1 bp a day on 100 KAS, 90 days: 0.9 KAS owed at the entry, 0.3 held).
Fix: `order place` gives a fee order an expiry of a day by default and says so.

##### T41-9 (low): the paper's words

"Unsafe as built, of a call" should say T41-1 (no tool answers a row or a price of a call, or lapses one), T41-2 (until
fixed), T41-6, and count T41-3; "Departures"/"Next, and how (after a reserve that cannot pay in full)" says "This step
was split where nothing is left that no script can end", which T41-6 contradicts; the keeper's fee is not "a role
paid" (T41-7).

---

#### Checked, no finding

- **A1, the door of review T39.** `KpfResStateShortBilateral` writes kind 11 alone, its outputs exactly those
  `KpfResAnswerCall` computes (the same preconditions: nothing said for an amount, `t0` above nothing, not called, the
  keeper's fee, the call's hold; the same `due2` bytes), so no output of a call is the stater's. `KpfStmtState`
  refuses a reserve of a dispute period of nothing; `KpfStmtVoidWrongKind` is of kind 1; `KpfResCallVoidOpenLeg` of
  kind 10; `KpfResAnswerRowOption` answers a point 101 on a call with no option row RIGHT (the disputer's bond lost).
  `KpfStmtApply` and `KpfStmtVoid` hold the statement to its time (`landed - t0 <= maxDelay`, the reserve's 100 DAA).
- **A1, the price of a wrong call answered at point 0.** The caller's bond (`max(0.2 KAS, held / 100,
  min(pot x rate, 100 keeper fees))`: 1.2 KAS on 12 KAS, 3 KAS on 300 KAS) is lost; the reserve is held from the
  statement's landing to the answer, two transactions of the watch. While a call is stated (600 DAA) every note,
  entry, withdrawal and addition of the reserve waits; ends of its positions do not (their notes do). The longer price
  is T41-1's.
- **A2, under the call.** A note that asks the called reserve pays nothing and writes its whole ask as a claim, counted
  in `owed` and the basis; a claim is applied by no payer under a call; the pay needs no unit in any row
  (`gb[1..9]`), after which no note can ask more (a note of legs would take the gross below nothing); `W = held +
  paid1` shares every claim the same rate, a claim paid twice refused, a claim of more than is owed refused. The bond
  goes back at the application; the keeper's fee is from `held`; the call's hold from the output's carrier and back at
  the end. A share into a reserve comes by a note of coins its payer counts off 84..93.
- **A2, first come before the call lands** (listed by the paper; numbers): R holds 30 KAS and owes B, C and W 30 KAS
  each. With the call each is paid 10. A side whose note stood applies it before a call is stated (the call's
  statement and the note's payer spend the same output, first sent first): it is paid 30, the other two 0, 20 KAS
  above its share; at most all the reserve holds. The window closes when a call lands (the statement holds the
  reserve for 600 DAA) and opens again at a lapse (T41-1).
- **A2, the owner's moves before a call.** The withdrawal keeps every leg's worst case and refuses while anything is
  owed: nothing leaves a reserve with legs that are losing. `forgo` writes off a number no rule counts (`kept` counts
  nothing owed to the reserve): it frees no coin of anyone. A close by both and a hand-over of a side behind (with the
  side that stays signing, which may be the owner's second key) move a winning leg away from the reserve's creditors:
  the paper lists both (RE-5, 5.4's class).
- **A3, every form at the call's price.** One leg, several (the mark), a fee leg counted to the call's time, a side in
  the position (its loss into the note up to its margin, its gain a claim, its margin back), the other side behind a
  reserve not called (the loser's note, paid by that reserve as far as it holds, not made short by the call unless it
  is T41-3's case). `either_engine::a_call_closes_every_form` and T41-3 run them.
- **A4, 84..93.** Read as a number by the three payers (owed to) and the withdrawal (refused while not nothing); copied
  untouched by the takes, the take of a hand-over, `KpfBackedDeposit` (105, kept for a reserve), `KpfResAnswerCall`
  (`mv.slice(75, 130)`), `KpfResCallPay.end` (`mv.slice(84, 130)`), `KpfResCallPayBilateral` (`mv.slice(75, 121)`),
  `forgo` (written nothing). `KpfResAnswerWithdraw` 261 reads it as a time, but no withdrawal is stated on this form.
  `forgo`: the owner's SIGHASH_ALL signature, the one output of its id, no other field changed.
- **A5, the basis's three meanings.** Entries (signed), fee bounds, claims owed less paid: each payer adds a claim as
  written and takes off what it pays; the call's pay takes its part off; the end leaves the rounding of T40-2 (high).
  No sequence was found that takes a bound off as a claim or counts a claim twice; the withdrawal refuses while
  anything is owed, so its rule never reads the claims' part.
- **B, the corrections of T40.** `KpfBiHandOverBehind` 211 and `KpfOfferTakeBehind` ask the side that stays where
  `lb + nb > 0`, its key at `35 - at` (B's for side A, A's for side B); the cell in the position to in the position
  keeps the margin (`nm = m`, a taking adds `delta`), so no backing changes there; a hand-over of several legs by a
  leaver in the position is the in-to-in cell or asks the stayer; an offer placed before the correction is taken only in
  that cell or with the stayer; under a call a leaver behind's note asks nothing and is applied as any (the stayer's
  signature does not protect the called reserve's creditors: the paper's RE-5 line). The plain form's two steps leave the
  side that stays facing the leaver until the leaver's close is applied, and its end is at the market (disputed
  otherwise): no exposure beyond any position's. T40-2: the payers round a short leg's worth up (shown above).
- **C, the readers.** A call stated with the honest trace, its dispute, application, close, share, end and write-off
  are rebuilt (`a_call_its_close_and_a_share_are_read`); a call stated otherwise is T41-2.
- **D, sizes.** As the paper's tables: `KpfResStateShortBilateral` 1,264, `KpfResCallCloseBehind` 4,952,
  `KpfResCallPayBilateral` 1,591, the payers 2,660, 3,599 and 5,095, the withdrawal 1,855, the hand-over 1,710, the
  taking 2,033 bytes (manifest at 787620e). The library of 125 names, 128 script outputs and the change (129):
  storage mass 465,411 at 11 KAS a copy (469,047 with a committee's fee pool) and 426,627 at 12 KAS (429,960), of a
  block's 500,000 (m: `auditT39_either::library_genesis_masses`): one transaction a block takes at both, as the paper
  says; at 11 KAS with a fee pool about eight more outputs fit (126 names and a pool: 472,683), at 12 KAS about twenty.
  The stacks of the new scripts as the paper's table (105, 112, 115 of 244; the payers 116 to 136).

#### Tests added

- `crates/kpf-protocol/tests/auditT41_either.rs` (8): `t41_2_a_call_the_reader_cannot_rebuild_takes_a_healthy_reserve`,
  `t41_1_a_right_call_disputed_at_its_row_lapses_unanswered`, `t41_1b_a_wrong_row_is_disputed_and_waits`,
  `t41_3_one_default_calls_the_next`, `t41_4_two_calls_the_first_closer_chooses_the_price`,
  `t41_5_what_is_owed_to_a_reserve_stays_counted_once_paid`, `t41_6_a_share_below_a_least_waits_for_good` (faults as
  found, "to turn when corrected"), `t41_e_the_basis_never_low_with_fees_in_the_model`.
- `crates/kpf-cli/tests/auditT41_cli.rs` (2): `t41_1_a_call_disputed_at_a_row_is_answered_and_lapsed_by_nobody`,
  `t41_1c_a_healthy_reserve_called_at_a_false_price_waits_for_good` (the loop's call duties run by a test of the loop for
  the first time: it disputes the right point and answers point 0, and does nothing more).
- Registered in both `Cargo.toml` files. Nothing committed.
- The whole suite with them (`cargo test --workspace --jobs 2`): **1,372 passed**, 0 failed, 0 ignored (137 suites;
  1,362 before and these 10).

## Corrections of review T41 (as built, 5 December 2026)

**The answer in one line.** Every reader now rebuilds a call from the bytes it said, as the script took them, and the
script holds every byte no answer reads to one form: a call the script takes is a call every watch reads, judges and
disputes at its first wrong point; and the loop and the command line answer, lapse and dismiss every point of a call,
so no disputed call waits for good.

| # | What was done | Shown by |
|---|---|---|
| T41-2 (critical) | (a) The readers build a call's statement from the bytes said (`either::short_read`: `arg = blake2b(said)`, the outputs from the list said, as `KpfResStateShortBilateral` writes them, whatever the rows say), and its application's call from the list said (`either::call_applied`), in the watch, the Indexer and the command line; no reader rebuilds it from its prices any more. The other readers of a statement of this form and of the bilateral form already bind `blake2b(said)`. An output under the registry that no reader rebuilds is said every round, by `registry sync` and by a loop that keeps a registry's folder. (b) `KpfResStateShortBilateral` leaves no byte unjudged: a trace row that adds nothing to the worth of the gross units names the first entry (its price's place, which no answer reads, is 0); each entry is of no later day; the entries stand in the list's order, no market twice (two prices of one market would let whoever closes choose). Every other byte is read by an answer: the amount, the list's length and the four rows by the script; each row's place, its price's place where it adds, and its three sums by `KpfResAnswerRow`; each price, its order and day by `KpfResAnswerPrice`; the end by `KpfResAnswerCall`. (c) Every byte of a right call changed, one at a time | `auditT41_either::t41_2_...` turned (the free byte refused at the script and by the model; the call at 100 with the rule's trace read, judged at its price, disputed, lapsed: the reserve again, the caller's bond lost); `t41_2c_every_byte_of_a_call_is_refused_or_read_and_convicted` (240 bytes: 56 refused at the script, 183 read and convicted, the end or a row answered WRONG at the engine or the price lapsed unanswerable, 1 the rule's own call at a price within the tolerance) |
| T41-1 (high) | The loop answers a disputed row of a call by `KpfResAnswerRow` within the period (RIGHT where it is the rule's and the watched keys stated the call or face its reserve and did not dispute it; WRONG where it is not and the call is another's), as it answered the end; it lapses any point of a call it states, faces or disputed once the period is past, dismisses a dispute that landed late, voids a call that landed out of its time, and says to the stater and the creditors every round that a disputed price waits for the committee's note of its market at the call's time. At the command line: `statement answer --point N` of a call (a row by `KpfResAnswerRow`; a price by `KpfResAnswerPrice` with `--price-note` and `--node`, or with none where the entry is out of its order or of a later day), `statement lapse`, `dismiss` and `void` of a call's file | `auditT41_cli::t41_1_...` turned (the row answered RIGHT at the command line; the caller's and the creditor's loops answer it within the period, the disputer's does not; past it any of them lapses it); `t41_1c_...` turned (the price disputed by the owner's loop; past the period the loop lapses it, and the command line too); `either_watch_cli::the_loop_on_a_call_from_the_chain` |
| T41-4 (medium) | Where both sides are behind, `KpfResCallCloseBehind` shows the other side's reserve (place 2 of `who`, its 171 bytes and its head), writes it again as it is, and refuses where that reserve was called earlier (at one time, side A's reserve's call closes): the earlier call's prices close the position, whoever sends it. The model (`Either::closed_by_earlier`), the builder, the loop (the other reserve from its folder), the readers (the reserve again) and `reserve call-close --reserve OTHER` | `auditT41_either::t41_4_...` turned (the close by the earlier call taken, the later refused by the model and at the script, one showing no reserve refused); `either_engine::a_call_closes_every_form` (both behind: the other reserve shown, one not shown refused) |
| T41-3 (medium) | Words: "Unsafe as built, of a call" counts it. Next, how: a claim a reserve is owed by a called reserve counted in its equity at what that reserve's share will pay (nothing until the called reserve's rows are empty and its share is known, then the share), so that the second call waits for the first's share and counts it; or a reserve whose count at 84..93 is not nothing is not called while the reserve that owes it has rows. Not built (hardening) | the paper |
| T41-5 (low) | The count of what claims owe a reserve (84..93) may go below nothing: a note of coins applied before the note of legs that counted its claim leaves it below, and the note of legs brings it back; the withdrawal refuses only where it is above nothing (`KpfResApplyLeftBilateral`, `KpfResWithdrawBilateral`, `either::apply_fees`, `withdrawn`) | `auditT41_either::t41_5_...` turned (in either order W ends owed nothing, and withdraws) |
| T41-6 (low) | A claim's key may end its claim (`KpfResCallPayBilateral.pay` with its signature): its part now, however small, paid with the claim's own coins, the claim spent and its rest written off, what the reserve owes and its basis that much less; so the claims of a called reserve can always be paid out and its call ended by the built end. `reserve apply-note --note CLAIM --reserve R --end`; the loop says when a part is below a note's least and its key may end it | `auditT41_either::t41_6_...` turned (a part of 0.15 KAS taken with the claim's 0.2 KAS; ten claims ended leave the reserve owing what it paid, emptied but for rounding) |
| T41-7 (low) | Words: the keeper's fee is an Executor's pay for work anyone may do (principle 5 as written), paid from the creditors' pool | the paper |
| T41-8 (low) | `order place` of a fee order gives it an expiry a day after the present (`--daa` or a node) unless `--expiry` says otherwise, and says so; where the present is not known it says the order has none | the command line |
| T41-9 (low) | The lists brought to what is built: "Unsafe as built, of a call", the split's sentence | the paper |

**Sizes** (m). `KpfResStateShortBilateral` 1,264 to 3,254 bytes (the list's order read market by market, unrolled), its
deepest stack 106 of 244; `KpfResCallCloseBehind` 5,530 to 5,808, 117; `KpfResCallPayBilateral` 1,591 to 1,710, 118;
`KpfResApplyLeftBilateral` 2,660 to 2,647, 116; `KpfResWithdrawBilateral` 1,855 to 1,854, 50. A call close of both sides
behind with the other reserve shown: 8,079 bytes, compute mass 11,219. No other built script's bytes changed. **The
library**: 125 names, 128 outputs, 12 KAS a copy, as before; a library written before these corrections holds the five
as they were, and the tool does not read it as this library.

**Unsafe as built, still, of a call.** A call nobody disputes within its 600 DAA stands: the watches must run. A
disputed price is answered with the committee's note of that market at the call's time, which the loop does not hold
(the stater sends it); unanswered, it lapses. One default still calls the next (T41-3). The keeper's fee comes out of
the creditors' pool.

**Next, and how.** The short pages of this form's scripts (`docs/spec/scripts/`) and `docs/spec/forms.md`'s layout of
the 249 bytes; then a review at the engine of several markets and these corrections; then testnet-10.

## The pages of this form's scripts (as built, 5 December 2026)

A reader of the scripts' archive now meets this form's pages beside the earlier families': `docs/spec/scripts/`, twelve
pages for the 31 scripts (one a script or a group of twins, listed in that folder's README), written from the scripts'
headers and this paper, each with its measured size and deepest stack; and `docs/spec/forms.md`, "A position with a
switch a side (249 bytes)": the moving part and its count, an order of tag 32, a note of kind 33, a reserve of a
bilateral registry (its bytes 84..93, its basis of three uses, its call time) and a call's trace. Words only.

**Next, and how.** A review at the engine of legs of several markets and the corrections of review T41; then testnet-10,
where a node shows whether it relays the transactions measured here (a call close of both sides behind with the other
reserve shown, 8,079 bytes; a call statement whose script is now 3,254 bytes; a note of six legs applied by the payers
grown to 4,907 and 6,397 bytes).

## Read at the engine (review T42; 5 December 2026; one reviewer; legs of several markets and the corrections of review T41, at `e9dcf5f`; `auditT42_either.rs` of six tests, `auditT42_cli.rs` of one)

The corrections of review T41 hold: every reader rebuilds a call from the bytes said, and no transaction was found
that the scripts accept and a reader does not rebuild. With legs in several markets each reserve's rows equal what it
backs, market by market, over 3,840 random steps. To correct: **a false call that no loop disputes (T42-1,
critical)**: a call that lists first a market no row of the reserve has is read, and the loop stops judging at that
entry for want of a feed and disputes nothing; a reserve of 300 KAS was paid out whole. A right call disputed at its
price lapses unless a person answers within a minute (T42-3, high); a row of units worth nothing can make every call
on a reserve impossible (T42-2, medium). It is the third reading that finds a way for a call, said by one party with
prices for a whole reserve, to take or to free a reserve: what follows is a correction of the call's shape, not of its
cases. No library of this form is made on a node before it.

### Read at the engine (review T42; 5 December 2026; one reviewer; the position with a switch a side at `e9dcf5f`: legs of several markets, the loop's duties on a call, the corrections of review T41, the pages of its scripts; `auditT42_either.rs` of six tests, `auditT42_cli.rs` of one)

Read: docs/PRINCIPLES.md; docs/DESIGN-RESERVE-EITHER-SIDE.md whole (section 9 and every "As built" since, every "Unsafe
as built", reviews T39 to T41 and their corrections); `git diff 1498dc5 e9dcf5f -- contracts crates` (the eleven
scripts of several markets, the five of the corrections, `either.rs`, `either_build.rs`, `bwatch_either.rs`,
`either_cmds.rs` and their tests); the built scripts a call and a payer run through (`KpfResAnswerRow`,
`KpfBackedDeposit`, `KpfBiNetBehind`, `KpfBiNetHoldingFeeBehind`); the readers (`bwatch_either::candidates`,
`from_args`, `stated`, `applied`, `share_of`; `bsync.rs` 480-500 and 725-752); `reserve.rs` (`traced`, `Traced::read`,
`Draw::read`, `trace_wrong_point`, `trace_row_judged`); the twelve pages of `docs/spec/scripts/` and the new section of
`docs/spec/forms.md`. No node, no network. Nothing changed but two new test files and their `[[test]]` entries.
Nothing committed.

Words as PRINCIPLES.md asks: a side in the position, a side behind a reserve, side A, side B, the reserve's owner.

#### Summary

The corrections of review T41 hold where they were made: every reader now rebuilds a call from the bytes it said,
the script holds each byte to one form, the rows of a call are answered and every point lapsed, the earlier of two
calls closes, the count of what claims owe a reserve may go below nothing, and a claim's key ends its own claim and no
other. Legs of several markets keep each reserve's rows equal to what it backs, market by market, over 3,840 random
steps of three markets; the payers' map of rows cannot be forged. To correct: **the loop reads a call it cannot judge,
and then disputes nothing (T42-1, critical)**: an entry of a market no row has, put first in the list, hides a false
price of the reserve's own market from every loop, and a healthy reserve of 300 KAS is taken whole as in T41-2. And a
call that is the rule's cannot stand on a reserve with a dust row in a later market (T42-2, medium) and is lapsed for
profit by whoever disputes its price (T42-3, high), so an insolvent reserve can escape the call.

| # | Sev. | One line | Shown |
|---|---|---|---|
| T42-1 | **critical** | A call whose list carries first an entry of a market no row has (32 bytes of 0xff) is taken by the script and read by the reader, its end and rows the rule's as said; the loop judges prices in list order and returns `Err` at the first entry without a feed log (`bwatch_either.rs` 758-760), so it only alarms and disputes nothing, every round: B calls A's healthy reserve of 300 KAS at ten times the market, it stands, B closes at 100 and is paid all 300.7 KAS | engine and command line |
| T42-3 | high | A call that is the rule's, disputed at its price, lapses unless someone answers it by hand within 600 DAA with the committee's note and a node: no loop answers a price (`bwatch_either.rs` 876-881). The owner gains half the caller's bond each round (0.6 KAS on a reserve of 12 KAS) and is never called; a creditor whose note stood does the same and is paid first come | engine |
| T42-2 | medium | A row with units whose gross is worth nothing at the call's price (one sub-unit, a market below 1 KAS a whole unit) must name the first entry by the script (`KpfResStateShortBilateral.sil` 171-177) and its own market's by `KpfResAnswerRow` (241-254): where its market is not first in the list, no call can stand. Anyone makes such a row by matching a resting order of the owner of min fill nothing. By reading, a leg in a market its committee does not price does the same for good | engine |
| T42-4 | low (listed) | The gate reads one row (SC-2), counted across markets: 100 KAS takes three one-sided legs of 1,150 KAS notional, its upper requirement 297.7 KAS and its lower level 215.6 KAS, a call due at the very entry prices; in random sequences 31 of 1,129 takes left the reserve short | model |
| T42-5 | low | The model sets off two legs of two markets (`Either::netted`, `netted_fee`: no check of one head) that the scripts refuse (`KpfBiNetBehind` 143, `KpfBiNetHoldingFeeBehind` 162); `leg net` builds such a net and the engine refuses it at the dry run | engine and model |
| T42-6 | low | The tool's `show` of a called reserve says "a call on such a reserve is not built: it shares nothing" (`either_cmds.rs` 758), false since "A reserve that cannot pay in full" | reading |
| T42-7 | low | The words: the paper's "a call the script takes is a call every watch reads, judges and disputes at its first wrong point" (Corrections of review T41) is false (T42-1); the page `KpfResStateShortBilateral.md` says the call holds "the list of a price a row" (an entry of no row's market is taken); `forms.md` and that page state the empty-row rule without T42-2; "Unsafe as built, of a call" does not say T42-1 to T42-3 | reading |
| T42-8 | low | The loop's liquidation over several markets takes another market's price from `lines` (its reading at `t0`, or at `t0` and a grid either side once the log has passed `t0`), states the first at `t0`, and does nothing and says nothing where a market's log is missing (`bwatch_either.rs` 995): the reserve behind waits, the side in the position falls further, and the reserve bears it | reading |

The two things that are not "later":

- **(i) A call that is not the rule's must always be readable and disputable to a WRONG answer.** Readable: held (no
  form the scripts accept was found that a reader does not rebuild, by reading and by the tests below). Disputable by
  a loop: broken by T42-1 (a human disputing within 600 DAA, about a minute, after an alarm is the only defence). Every
  reserve is otherwise spent or written only with its owner's leave or by the rules a call gives everyone alike
  (checked: the call close writes the other side's reserve again as it is; a claim's key ends its own claim alone).
- **(ii) A participant who never chose a reserve is no worse off.** Held: every changed script is typed 249 or reads a
  reserve of a dispute period of nothing; an order of tag 26 never meets this form; the mark is written only where both
  orders carry it. T42-1 to T42-4 are losses of participants who chose to face a reserve.

---

#### Shown at the engine

##### T42-1 (critical): a call the loop reads but does not judge takes a healthy reserve

**What happens** (`auditT42_either::t42_1_a_first_entry_of_a_market_no_row_has_hides_a_false_price`,
`auditT42_cli::t42_1_a_call_with_a_first_entry_no_loop_has_a_log_of_is_not_disputed`). A's reserve R holds 300 KAS
and backs A short 10 at 10 against B long in the position with 20 KAS; the market is at 10. B states a call on R at
100 KAS a unit whose list is two entries: first, a market no row of R has, its id 32 bytes of 0xff (every one of its
four numbers the least, so it stands first in the list's order), at 10 KAS; second, R's market at 100. R's row names
the second entry; the empty rows name the first, as the script asks.

- The script takes it: the list is in its order, no market twice, of no later day; every empty row names the first
  entry. The reader rebuilds it (`short_read`: the statement is the output written; the call object is rebuilt too):
  T41-2's correction holds. Its end and its four rows are the rule's at the prices said (`trace_wrong_point` with the
  prices said finds nothing below point 5). At the market's prices its one wrong point is R's price, point 6.
- The loop judges the end and the rows exactly, then the prices entry by entry in the list's order, and gives up at
  the first entry whose market has no feed log: `return Err("the market ffffffffffffffff has no log of its own ...:
  the call's price is not judged (no blind dispute)")` (`bwatch_either.rs` 758-760). The error is an alarm; nothing is
  disputed. A's own loop, its feed the log of R's market (the only market R trades), said at DAA 30,460, 30,990 and
  31,200 (within the period, at its last time to dispute, after it): `ALARM: a call on a reserve you own or face (...):
  the market ffffffffffffffff has no log of its own ...`, no transaction. The control in the same test: the stock call
  at 100 with no extra entry is disputed by A's loop at point 5.
- No log can cover it: the stater picks the market id, and a market nobody trades has no log anywhere. A real market
  of the committee that the watcher does not follow serves as well (a participant behind a reserve of one market has
  no reason to keep another's log), first in the order where its id sorts first.
- Undisputed for its 600 DAA it is applied by anyone (`KpfStmtApply`): R called at 100. B closes its own position at
  the call's price: its gain of 900 KAS a claim, its 20 KAS back; the claim is paid its share: **30,070,000,000 sompi,
  all R held**. B's bond came back at the application, with the keeper's fee. At the market B's position was worth
  nothing.
- Once applied, the loops of R's owner and creditors (`keep`) close R's positions at the call's price and pay the
  shares: the loop that would not judge the call acts on it.

Who can do it: anyone who has, or takes, a position against R (a resting order of R's is taken by anyone). Same
outcome as T41-2, through the judge in place of the reader.

**Where (e9dcf5f).** `crates/kpf-cli/src/bwatch_either.rs` 751-774 (`judged_call`: the first entry without a log
ends the judgment, before the entries after it are judged); the same shape for a position's legs at 500-504 (`judged`:
a leg of a market without a log ends the judgment of every leg after it, a position of several markets);
`contracts/KpfResStateShortBilateral.sil` 156-177 (an entry need not be any row's market); `crates/kpf-protocol/src/
either.rs` `short_read` (the same).

**Smallest fix.** In `judged_call`, judge every entry whose market is a market of a row of the reserve with units, in
any order, and dispute the first wrong; skip an entry of a market no such row has (its price reaches no leg of the
reserve: a call close reads an entry only by a leg's market); return `Err` only where a row's own market has no log or
no reading and nothing judged is wrong. The same in `judged` (a position's legs). Beside the tool, in the script before
a library: every entry of the list is named by a trace row that adds (its price place), so that the list is the rows'
markets and an entry of no row is refused; then a forged entry needs a row naming it, which `KpfResAnswerRow` convicts
exactly.

##### T42-3 (high): a right call is lapsed by whoever disputes its price

**What happens** (`auditT42_either::t42_3_a_right_call_disputed_at_its_price_lapses_for_the_owner`). R (A's, 12 KAS)
is short 10 at 10 against B in the position; at 13 KAS a call is due. Twice: C states the rule's call at 13 (its trace
right at every point at the market's price; bond 1.2 KAS); A, the owner, disputes its price (point 5); nobody answers;
the point lapses: R again, not called; A paid its bond and half of C's, 1.8 KAS (0.6 burned). Over the two rounds A
gained 1.2 KAS and C lost 2.4 KAS; R stayed short and uncalled, and between rounds its notes are paid first come.

- The answer of a price needs the committee's price note of that market at the call's time with a node's witness
  (`statement answer --point N --price-note NOTE --node URL`), within 600 DAA (about a minute). No loop sends it: the
  loop tells the stater and the creditors every round (`bwatch_either.rs` 876-881) and lapses the point when the
  period is past.
- Who gains by a lapse, each way. **A right call disputed at its price by the owner**: the owner (+0.6 KAS a round on
  12 KAS; the bond is the greater of 0.2 KAS and a hundredth of what the reserve holds, and the cap of a hundred keeper
  fees), and every creditor whose note is applied first after it (first come); the caller pays. **A wrong call
  disputed at its price by a creditor**: the creditor (+half the caller's bond) and the reserve's owner (not called):
  the right outcome. **A right call disputed at its price by a creditor whose note stood**: that creditor, twice: half
  the bond, and first come (R holds 30 KAS owing three creditors 30 each: by the call each is paid 10; a creditor that
  lapses the call and applies its note first is paid 30, 20 above its share).
- So a lapse is a way to keep a short reserve uncalled for ever, and not at the price of a bond: the disputer is paid,
  the callers pay, as long as nobody answers prices by hand within a minute.

**Where (e9dcf5f).** `crates/kpf-cli/src/bwatch_either.rs` 876-881 (a disputed price: an alarm, no answer);
`crates/kpf-cli/src/either_cmds.rs` 1405-1425 (the answer of a price at the command line, by hand); the paper's
"Unsafe as built, still, of a call" says the note is the stater's to send, not what a lapse gains.

**Smallest fix.** The loop of the stater and of every creditor answers a disputed price of a call it judges right,
with the committee's note of that market at the call's time (the loop's `--node` and a price writer: the notes the
committee publishes for the grid), as it answers a row; and the paper counts the rest ("a disputed price unanswered in
a minute lapses, to the disputer's gain"). Beside it, a longer dispute period for a call's price points.

##### T42-2 (medium): a dust row in a later market keeps a reserve from any call

**What happens** (`auditT42_either::t42_2_a_dust_leg_in_a_later_market_keeps_a_reserve_from_any_call`). Two markets
of one committee, X first in a list's order and Y after it. R (A's reserve, 12 KAS) is short 10 at 10 in X against B
in the position. A's resting order behind R in Y is long 10 at 0.5 KAS, its min fill nothing (the tool's default); C
matches one sub-unit of it (10^-8 of a unit). R's row of Y: net and gross one sub-unit, worth nothing at the scale of
10^8 and any price below 1 KAS a whole unit. At 13 KAS in X a call of R is due (`call_due`), and:

- the rule's trace (`short_said`) names Y's own entry for Y's row, and that row adds nothing to the gross worth: the
  script refuses it (171-177: a row that adds nothing names the first entry) and so does the reader (`short_read`);
- the only form the script takes, Y's row naming the first entry (X's), is wrong at that row by `KpfResAnswerRow`
  (241-254: a row with units names an entry of its own market): disputed there by the owner, answered WRONG at the
  engine, R again, the caller's bond lost.

So no call of R can stand while the dust row stands. Who gains: the owner (its losing legs stay open; nothing shares
its shortfall) and the first creditor to apply its note (first come). Who makes it: anyone, against a resting order of
the owner of min fill nothing in a cheap market whose id sorts after one the reserve trades; or the owner itself.

By reading, a second path to the same, for good: a leg in a market its committee does not price (a market id of the
committee's that no feed serves). Every call names that row's market in its list; its price there has no committee
note to answer it; the owner disputes it and the call lapses (T42-3), with no answer possible even by hand. The take
asks no price, so the owner enters such a leg against its own second key.

**Where (e9dcf5f).** `contracts/KpfResStateShortBilateral.sil` 171-177 (the rule by the worth, not by the row);
`contracts/KpfResAnswerRow.sil` 233-254 (by the row); `crates/kpf-protocol/src/reserve.rs` 2023-2025 (`traced`: a row
with units names its market's entry); `crates/kpf-protocol/src/either.rs` `short_read` (the script's rule).

**Smallest fix.** Hold the empty rows to one form by what `KpfResAnswerRow` reads, not by the worth: show the
statement the rows and the ledger (as `KpfResAnswerRow` is shown them, in place of `books`) and ask price place 0 of a
row of no market or no unit; or drop the rule for rows (the list's order and day rules stay): since T41-2 every reader
reads the bytes said, and a free place byte of an empty row is a nonce, no lie. For the second path: a take refuses a
market the committee does not list (the committee's table of markets), or the call skips a row whose market had no
note at the call's time (counted at its limit, its worst).

##### Checked at the engine, no finding

- **B, the payers' map of rows** (`t42_b_the_payers_row_map_forged`). A's reserve backs A long 5 at 10 in X (row 0) and
  short 5 at 10 in Y (row 1) against B in the position, merged across markets by nobody's signature; B closes at 10 in
  both. The note applied with the map swapped (each leg out of the other market's row; the books written as the script
  would write them, net 10 and gross 0 in X, net -10 and gross 0 in Y, so that only the market's check can refuse it),
  with both legs in row 0, and with a bit beyond the legs: each refused at the script. The true map taken. A market
  has one row at the most (the take refuses a second row of a market), so the map is forced.

##### T42-5 (low): the model nets two markets

**What happens** (`t42_b_...`, its first part, and `t42_e_...`). `Either::netted` (and `netted_fee` through
`netted_by`) sets off two legs of opposite directions of two markets, A's long 5 in X against its short 3 in Y, at
their entries: the builder `net_behind` builds it and the engine refuses it (`KpfBiNetBehind` 143: the two legs' 84
bytes of head equal). In the random sequences the model took 143 such nets, none made. The readers are not hurt (they
rebuild only what a script took), but `leg net --legs I,J` of a position of several markets builds a transaction the
engine refuses at the dry run, and a model-based sequence counts nets no script takes.

**Where.** `crates/kpf-protocol/src/either.rs` 1699 (`netted_by`: no head check). **Fix**: one line,
`Bilateral::head_of(&la) != Bilateral::head_of(&lb)` refused.

#### Shown in the model

##### B: rows by market over three markets (no finding)

`t42_e_rows_by_market_over_three_markets_in_the_model`: sixteen sequences of 240 steps over three markets of one
committee, orders marked nine times in ten, three reserves and two participants in the position: 1,013 entries in
every cell, 389 merges across markets (only of marked positions) and 92 within one, 27 nets (one market each), 532
ends at a price a market, notes applied in any order. After every step every coin is accounted for and each reserve's
row of each market equals what the positions and notes back in that market; no market has two rows; each payer's map
names each leg's own row; at the end every row is empty.

##### T42-4 (low, listed: the gate reads one row), with numbers

`t42_4_the_gate_reads_one_row_across_markets`: a reserve of 100 KAS takes one-sided legs of 115 units at 10 KAS (a
notional of 1,150 KAS) in three markets, each passing its row's gate (99.245 KAS of 100). Its upper requirement after
each: 99.2, 198.5, 297.7 KAS; its lower level about 215.6 KAS; a call is due at the very prices it entered at. Every side
in the position that entered was told its counter margin was met by the gate. In the random sequences 31 of 1,129 takes
left the reserve with a call due at the entries' prices. The paper lists it (SC-2); with the mark the three can stand
in one position against one counterparty. A gate over every row needs a price for each, which the take does not have:
the paper's "next" is the place for it (a gate at each row's worst, as the withdrawal counts it, or the counterparty
told the reserve's whole requirement against what it holds, by the tool, before it signs).

---

#### By reading

##### T42-6 (low): the tool says a call is not built

`either_cmds.rs` 758, `show` of a reserve: `CALLED (a call on such a reserve is not built: it shares nothing)`. A call
is built and shares. Fix: "CALLED at DAA T: its notes are claims, paid one share once no row has a unit".

##### T42-7 (low): the words

- The paper, "Corrections of review T41", the answer in one line: "a call the script takes is a call every watch
  reads, judges and disputes at its first wrong point" is not so (T42-1).
- `docs/spec/scripts/KpfResStateShortBilateral.md`: "the call (..., the list of a price a row)": the list is the
  stater's, up to four entries in order, and an entry of a market no row has is taken (T42-1).
- `forms.md` ("A call of such a reserve") and that page: "a row that adds nothing to the gross worth names the first
  entry" is the rule as built; with T42-2 it should say that a row with units whose worth is nothing is caught by it.
- "Unsafe as built, still, of a call" says the note of a disputed price is the stater's to send; it should count T42-3
  (who gains by a lapse), T42-2 and T42-1 until corrected.
- The pages read otherwise true against the scripts (the bytes, the count, the takes' leave, the merges' marks, the
  payers' rows, the call's close and pay, the withdrawal's rule), and no sentence reads as a party clearing for
  others: the keeper's fee is said as an Executor's pay for work anyone may do; `python tools/check-words.py`: 0 lines.

##### T42-8 (low): the loop's liquidation over several markets

`liquidate` (`bwatch_either.rs` 978-1003) states at the newest grid time `t0` of the first leg's market, and for each
other market takes `lines(...).first()`: its reading at `t0`, or, once the log has passed `t0` without one, a reading
a grid either side, stated as the price at `t0`. Answered by the committee's note of `t0`, a price a grid away can be
beyond the tolerance (the liquidator's bond). Where a market's log has no reading the loop returns with nothing said:
the reserve behind waits while the side in the position falls further below its line, and the reserve bears it. Fix:
state only readings of `t0` itself, and say which market holds the liquidation back.

##### Checked, no finding

- **A, the class of T41-2 over every statement and note.** Each reader binds what its script binds: a position's
  statement by `blake2b(said)` and the outputs read as bytes (`stated`: `PosWithdraw::read` asks exactly the shape
  `KpfBiStateBehind` 151-156 asks); a call by `short_read` (the script's form, the list said); a note applied by the
  reserve's parts and the legs shown (`applied`; the model leaves each leg by its market's row, the one map the script
  takes, `t42_b_...`); a call's close by the model at the one entry each leg's market has (no market twice since T41-2);
  the pay and the end of a claim by its arguments (`share_of`: the end read from the signature's last byte, as the
  script reads it); merges from every pair the folder holds; hand-overs, takings and takes from their arguments; the
  other reserve at a close written again as it is. No accepted form was found that a reader does not rebuild; the gap
  is the judgment (T42-1). Pairs of mutations of a call: the list's strict order refuses a market twice and a swap of
  entries whatever the rows say; an empty row's place byte is read by `KpfResAnswerRow` (place = `at - 1`) and its price
  byte held to 0; what is left free is a whole entry (T42-1), not a byte. An output the readers cannot rebuild is said
  every sync and every round of a loop that keeps the folder (`bsync.rs` 497, 733-746, persisted as `unrebuilt`): it
  does not go quiet, though it does not say what the output is.
- **T41-1.** The loop answers a disputed row of a call RIGHT or WRONG as built, lapses a point past its period,
  dismisses a late dispute, voids a late call; the command line has each. What it does not answer is a price (T42-3).
- **T41-4.** Where both sides are behind, the close shows the other reserve and refuses where it was called earlier;
  while the other reserve is under a statement it is no output, so no close by the later call can land before the
  earlier call ends: the earlier's prices hold. Liveness only: a both-behind position waits while the other reserve is
  under any statement.
- **T41-5.** The count goes below nothing and the withdrawal refuses only above; the withdrawal counts no gain, so a
  count below nothing frees no coin of anyone (the legs still counted at their worst).
- **T41-6.** `KpfResCallPayBilateral.pay` with SIGHASH_ALL checks the signature against the claim's own key (from the
  claim's hashed state), asks no payee, pays that key at its output, writes off only that claim's rest (`amount - paid -
  p`). A claim's key cannot end another's claim or take its coins.
- **B, the mark.** The placement takes 1, 2, 11, 12, 21, 22, 31, 32 (negative numbers fail `% 10`); the match writes
  the mark only where both carry it (`(ld / 10) % 2 * (sd / 10) % 2`); the take reads the way from the last digit; both
  merges ask equal marks, so a merge across markets needs every order behind both positions marked (consent by each
  order's owner, a side behind's being its reserve's owner); a newcomer by a hand-over signs the position it takes.
  Legs of one committee: each reserve's id holds its committee, and both positions name the same reserves.
- **C, the loop's call duties.** A watching loop applies a call it judged right or its keys' own once it stood; an
  owner's loop follows its own reserve's call. `reserve call --force` sends a call the rule does not make due, which the
  script takes and every loop answers WRONG at point 0 (the forcer's half bond): it is the stock path to what any
  builder can send. The loop never states a call. It applies a wrong call only where its own key stated it (judged by
  nobody, `!w.me.contains(&st.stater_key)`), or once someone else applied it (T42-1's last point).
- **D, sizes.** As the paper's tables (m, this run): `KpfResStateShortBilateral` 3,254 bytes, `KpfResCallCloseBehind`
  5,808, `KpfResCallPayBilateral` 1,710, `KpfResApplyLeftManyBilateral` 4,907, `KpfResApplyLeftFeeBilateral` 6,397; a
  call close of one leg one side behind 7,795 bytes (compute mass 10,925, storage 86,080), of two legs 7,888 (11,018;
  123,356), of both sides behind with the other reserve shown 8,079 (11,219; 103,165); a match of two sides behind
  13,366 bytes (storage 69,978); an end applied 2,692 (storage 53,743); a note applied 4,768 (compute 7,888). The
  library of 125 names: 129 outputs, 11,402 bytes, storage mass 426,627 at 12 KAS a copy (429,960 with a fee pool) and
  465,411 at 11 (469,047), of a block's 500,000. The mempool of the engine's node checks each mass against the block's
  limits (`check_transaction_limits.rs`), so every transaction an end or a payment needs fits, its copies at 12 KAS
  being inputs and outputs of the same value; the six-leg fee payer's transaction was not built here (its script 6,397
  bytes and some 1,700 of arguments: about 9 kB, compute mass near 13,000, e).

#### Tests added

- `crates/kpf-protocol/tests/auditT42_either.rs` (6): `t42_1_a_first_entry_of_a_market_no_row_has_hides_a_false_price`,
  `t42_2_a_dust_leg_in_a_later_market_keeps_a_reserve_from_any_call`,
  `t42_3_a_right_call_disputed_at_its_price_lapses_for_the_owner` (faults as found, "to turn when corrected"),
  `t42_b_the_payers_row_map_forged` (with T42-5 as found), `t42_e_rows_by_market_over_three_markets_in_the_model`,
  `t42_4_the_gate_reads_one_row_across_markets`.
- `crates/kpf-cli/tests/auditT42_cli.rs` (1): `t42_1_a_call_with_a_first_entry_no_loop_has_a_log_of_is_not_disputed`.
- Registered in both `Cargo.toml` files. Nothing committed.
- The whole suite with them (`cargo test --workspace --jobs 2`): **1,385 passed**, 0 failed, 0 ignored (139 suites;
  1,378 before and these 7).

#### The library

As the code stands: not yet. T42-2 and the script half of T42-1 are bytes of `KpfResStateShortBilateral` (and
perhaps `KpfResAnswerRow`), so a library made now freezes a call that cannot stand on a reserve with a dust row and a
list that may carry a market of no row; correct those two scripts first, then make it (T42-1's loop half and T42-3 are
the tool's and can follow).

## The call, written again (on paper, 5 December 2026)

**The answer in one line.** Nobody says a price for a whole reserve. A reserve is called by a fact its payer reads (a
note asks more than the coins it holds free of its claims); its positions are then ended one by one, each at its own
price under its own two sides' watch, by either side or by anyone; its claims are paid one share once its rows are
empty; what is below a note's least is swept by rule; so every called reserve ends, and a reserve brought whole is
uncalled by the same kind of fact.

**Why the call said by one party goes.** Three readings in a row (T41-2, T42-1, T42-3, with T42-2) found a way for one
statement with prices for a whole reserve to take or to free that reserve: a call must be read, judged and disputed by
a watch of every market the reserve trades, and answered at its price with a committee note, all within one dispute
period (about a minute), and every way a watch fails at that moves a whole reserve. No form of such a statement was
found whose every failure is bounded by one position. With a fact in its place there is no statement to read: the only
prices said are those of the ends of single positions, each under the watch of the two sides it moves, as every end
already is.

**What is kept as built**: the payers' called branch (a note asking a called reserve pays nothing and its whole ask is
a claim; a note of coins comes in); the share rule of `KpfResCallPayBilateral`; a claim's key ending its claim
(T41-6); the takes refusing a called reserve; the withdrawal refusing while called or owing; the basis holding what is
still owed; the count of what claims owe a reserve (84..93, T41-5).

**What goes** (to `contracts/legacy/`, out of the library and of the list of this form): `KpfResStateShortBilateral` (a
call stated) and `KpfResCallCloseBehind` (a close at a call's prices). With them the model's call (`short_*`,
`call_list`, `call_applied`, `call_closed`, `closed_by_earlier`, `called_of`, `SHORT_DISPUTE`), its objects
(`EitherObj::Call`, `CallPointed`, `Called`), its builders (`state_short`, `call_close_behind`), the commands
`reserve call`, `reserve call-close` and `reserve call-end`, and the loop's duties on a stated call. `KpfResAnswerCall`,
`KpfResAnswerRow`, `KpfResAnswerPrice` and `KpfResCallPay` stay for the reserve-backed family; nothing of this form
runs them.

### 1. Called by a fact (`KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral`)

The payer reads three numbers of the reserve it writes: `held` (66..75, the note's own coins already in), `owed`
(75..84, what its claims ask), and `free = held - owed`.

| The note | The reserve not called | The reserve called |
|---|---|---|
| asks `a` of the reserve (paid to a key, or into a payee reserve), `a <= free` | `a` paid at once, as built | |
| asks `a`, `a > free` | **nothing paid; the whole `a` a claim; the reserve written called** | nothing paid; the whole `a` a claim (as built) |
| asks nothing | nothing paid, no claim | the same |
| brings coins (no key) | in, as built | in, as built |
| a claim (no leg, a key) | paid whole: the rule below holds it | refused: its share is `KpfResCallPayBilateral`'s (as built) |

- **The call place (130..138) is written 1**: a mark, not a time. Nothing of this form reads a call's time any more;
  the readers take it from the transaction.
- **The rule every script keeps: a reserve not called holds at least what it owes** (`held >= owed`). A payer pays a
  note only from `free`; a claim paid lowers both; a note of coins and the owner's addition raise `held`; the takes and
  the take of a hand-over write neither; the withdrawal refuses while anything is owed; the share, the sweep and the
  end (3) run only while called; `back` (4) uncalls only where the rule holds. So a claim of a reserve not called is
  always paid whole, and no note is paid ahead of a claim.
- **What the payer judges is the reserve's own numbers**: no price, no statement, nothing to dispute. The note is the
  end of one position (its price stood that position's dispute period under its two sides' watch), a close by both (both
  signed), a hand-over's or a net's note, or the note a payer writes to a payee reserve.

### 2. Its positions, ended one by one (`KpfBiStateBehind`, `KpfBiStateLegsBehind`, `KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind`)

- **Either side ends its position by its own key, as built**: a close of kind 4 at any time; a side in the position
  liquidated by the other side's key below its line (kind 3). Their notes are claims while the reserve is called.
- **Anyone closes a position a side of which is behind a called reserve**: a close of kind 4 of that side whose stater
  is not that side's key. The stater signs and holds the bond of that side's close (twice the counter margin asked of
  the side at the bond rate, 0.2 KAS at the least). The same transaction spends the side's reserve and writes it again
  as it was: `who` names the position at place 0 and the reserve at places 1 and 2; the reserve is shown by its fixed
  hash and its 171 bytes, is under the position's id, its id is the side's, its call place is not nothing; its output is
  the id's second, its script the input's and its value no less. In every other byte the statement is the side's own
  close: the note rebuilt from the position, the side's time written, a trace row a leg priced at `t0`, two inputs and
  two outputs of the id where it is one and one. A stranger states no liquidation and closes no side in the position.
- **Its answers are the built answers of an end, the stater's rule widened by one case**: a close of a side behind is
  taken whoever its stater is (its rule has no fee and no line, so its end is the same whoever states it); a close of a
  side in the position stays its own key's. The statement scripts are the only writers of such a statement and refuse a
  stranger on a reserve not called. Rows and prices by the built answers (`KpfStmtAnswerRow`,
  `KpfBiAnswerRowHoldingFee`, `KpfBiAnswerPrice*Behind`: kind 4, unchanged).
- **Who disputes it**: the two sides of that one position, as for any end. A price that raises the counterparty's gain
  hurts the called reserve's claimants (its owner's watch, and the loop of every claimant, section 5); one that lowers
  it hurts the counterparty (its own watch). No price beyond that position's legs is said.

### 3. Claims paid, swept and ended (`KpfResCallPayBilateral`)

- **The share, as built**: once no row of the called reserve has a unit, a claim of `amount`, paid `paid_c`, is due
  `e = amount x W / owed` rounded down, `W = held + paid` (`paid` at 10..18 of the ledger's 69 bytes, what the call has
  paid its claims); its part `p = e - paid_c`, within what the reserve holds and what is still owed.
- **What a claim writes off is counted apart** (at 28..36 of the ledger, the place the reserve-backed family keeps its
  second class, nothing in this form), never taken off `owed`. So a claim ended early leaves every other claim's share
  as it was. (As built after T41-6 the write-off lowered `owed`, which raised the share of every claim paid after it:
  three claims of 50 KAS on 75 KAS, the first ended at its 25, were paid 30 and 20, by the order they were sent.) Still
  owed is `owed - paid - written off`, which the basis holds.
- **The sweep**: where a claim's part now is below a note's least (0.2 KAS) and does not make it whole, anyone ends it,
  signing nothing, if nothing is owed to the reserve (84..93 at nothing or below): its part (nothing or more) and the
  claim's own coins go to its key, or into its payee reserve by a note of coins holding the part and a note's least and
  asking the part and the rest, so that the payee's count of what it is owed falls by the whole claim; the rest is
  written off. With its rows empty and nothing owed to it, nothing comes into the reserve by any rule, so the share is
  final. Its key may still end it first (T41-6).
- **The call ends with its last claim**: where, after a payment, what was paid and what was written off equal what is
  owed, the reserve is written not called, owing nothing, both counts nothing. What it still holds (rounding, or more
  than its claims asked) is its owner's, withdrawn as any. `KpfResCallPay.end` is not used by this form (it spends a
  call object, which this form no longer has).

### 4. Brought back (`KpfResWithdrawBilateral.back`)

Anyone, signing nothing: a called reserve of which nothing was paid by share and nothing written off (both counts
nothing), holding at least what it owes, is written not called. Its claims stay and are paid whole by the payer (the
rule of 1 holds). This is the owner's way to keep its positions: an addition (`KpfBackedDeposit`, as built), then
`back`. Once a share has been paid, its rows are empty and its last claim ends the call (3).

### 5. The loop, the Indexer and the commands

- **The readers**: a payer's application that calls the reserve (the reserve after, as any application); a stranger's
  close (the statement as any end's; the reserve again); a share, a sweep, a claim ended (the reserve after, called or
  not); `back`.
- **The loop's duties**: a note is applied as before (and may call its reserve); for a called reserve the watched keys
  own, are owed by or face, each of its positions the folder holds is closed (by the side's own key where a watched key
  is a side, else by the stranger's close), at the grid time `t0` of the newest reading of its first leg's market and
  only at readings of `t0` itself (a market with none holds it back, said); a stranger's close of a position whose
  reserve the watched keys own or are owed by is judged at its price as any end and disputed where wrong; once no row
  of a called reserve has a unit, every claim of a watched key or reserve is paid its share, and one below a least
  swept where nothing is owed to the reserve; `back` is sent where it holds, for a reserve the watched keys own.
- **The commands**: `position close --position P --side S --price X --reserve R` (a stranger's close where R is that
  side's called reserve; without `--reserve`, the side's own as built), `reserve apply-note --note CLAIM --reserve R`
  (a share, or the sweep where the part is below a least), `reserve back --reserve R`. `reserve call`, `call-close` and
  `call-end` are refused with one line: a reserve of this form is called by the note it cannot pay.
- **`show`** of a called reserve: "CALLED: a note asked more than it held free of its claims; its notes are claims,
  paid one share once no row has a unit" (T42-6).

### 6. What it costs, said plainly

- **No early warning.** A reserve is called when a note finds it short, not when its equity falls below a level. Until
  then it pays every note whole, first come, and it keeps taking legs that pass the take's gate. Its counterparties'
  protection is the gate at entry and their own close at will (every side may close at any time).
- **An earlier trigger by a fact: none cheap.** The one fact with a price is an end that stood, and its note does not
  carry its price (carrying it changes the note's form in every script that writes one), and that price is of one
  market of the reserve. The earlier check is the take's gate: today one row at the entry's price (SC-2, T42-4). What
  the gate can read is every row's units and no price but the leg's: a gate over every row needs each row to keep what
  its legs were entered at (in a futures row of this form its last number, nothing today), the takes adding it and the
  payers taking it off; then the gate asks the whole reserve's upper requirement at each row's own entries. Its price is
  six scripts and a loop of four rows in each take (Next, and how).
- **One default calls the next** (5.1, T41-3), counted the same: a hedged reserve's gain on a called reserve is a claim
  owed to it, not coins it holds free, so its other counterparty's note finds it short. It is called later than by a
  statement (at that note, not at once), with the same shares.
- **A called reserve's owner may not watch**: its residual is often nothing, so a close that favours a counterparty is
  its claimants' to dispute; their loops watch the positions of a reserve they are owed by (5).
- **A disputed price lapses unless its stater answers it with the committee's note** (T42-3's class, for every end and
  not only these): a side that disputes every close of its position at the price keeps the position open while nobody
  answers by hand, and so keeps a called reserve's rows from emptying. The loop answers rows, not prices (Next, and
  how: the loop's price writer).
- **A leg in a market its committee does not price** (T42-2's second path) cannot end against a side that disputes its
  price, so a called reserve with such a leg is never emptied. The take does not know the committee's markets (Next,
  and how).
- **One output a reserve**: a stranger's close spends the called reserve and writes it again, so the closes of one
  called reserve queue on its output with its notes.

### 7. Tests to build

| What | Where |
|---|---|
| Called by the note it cannot pay, and not before; a claim of a reserve not called paid whole; `back`; the sweep; the end with the last claim; write-offs never change another claim's share (random, any order) | `either_model.rs` |
| A healthy reserve is called by nobody, at any cost: random sequences in which an adversary sends any transaction the model's transitions take (ends at the market and lies that the watch voids, closes by strangers, notes and claims applied in any order, additions, new legs through the gate) | `either_model.rs`, and at the engine `either_engine::a_healthy_reserve_is_never_called` (each door: a stranger's close of a reserve not called, of another reserve, a statement on the reserve, a forged claim) |
| A short reserve is called by its note, whoever applies it and whenever; its positions closed one by one by strangers and by sides, each disputable by the side it would hurt (a false price disputed and answered WRONG, both ways); every sompi it held to its claims by share; nobody paid twice or first | `either_engine::a_short_reserve_is_called_by_its_note`, `a_stranger_closes_a_called_reserves_positions` (one leg, several, a fee leg, both behind), `a_called_reserve_pays_by_share` (random books) |
| T41 and T42's audit tests turned in place | `auditT41_either.rs`, `auditT42_either.rs`, `auditT41_cli.rs`, `auditT42_cli.rs` |
| At the command line and in the loop | `either_cli::a_call_from_files`, `either_watch_cli::the_loop_on_a_call_from_the_chain` |

## The call, written again (as built, 5 December 2026)

**The answer in one line.** Built as the section above says: nobody states a price for a whole reserve; a payer reads
the fact that calls a reserve; its positions end one by one, by their sides or by anyone; its claims are paid one share,
swept and ended; a reserve made whole is brought back. The class of T41-2, T42-1, T42-2 and T42-3 has no statement left
to act through: the scripts that stated a call and closed at its prices are out of the library.

**What works, and where.**

- **Called by a fact** (`KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral`;
  `either::apply_fees`, `CALLED`): a note asking more than `held - owed` (its own coins in) pays nothing, its whole ask
  is a claim and the call place is written 1. A note asking no more is paid whole. The same mark is written where the
  payer of a claim pays it in part, which the rule of 1 leaves unreachable (a reserve not called holds what it owes).
- **Anyone's close** (`KpfBiStateBehind`, `KpfBiStateLegsBehind`; `Either::closed_by_anyone`, `either_build::
  close_by_anyone`, `state_behind_shown`): where the stater is not the side's key, kind 4 of a side behind, the reserve
  at places 1 and 2 of `who`, shown by its fixed hash and 171 bytes, its id the side's, of a bilateral registry, called,
  written again as the id's second output (its script the input's, its value no less). The end's answers
  (`KpfBiAnswerCloseBehind`, `KpfBiAnswerCloseLegsBehind`) take a close of a side behind whoever states it; a close of a
  side in the position stays its own key's. The readers take the stater the statement names.
- **The pay** (`KpfResCallPayBilateral`; `share_paid`, `share_ended`, `SharePaid::by_key`): what a claim writes off is
  counted at 28..36 of the ledger, never off `owed`; an unsigned part below a note's least that does not make the claim
  whole sweeps it where 84..93 is nothing or below (to a reserve, a note of coins asking the part and the rest); the
  payment that makes `paid + written off == owed` writes the reserve not called, owing nothing, both counts nothing.
- **Brought back** (`KpfResWithdrawBilateral.back`; `either::brought_back`, `either_build::back_behind`): anyone,
  signing nothing, where the reserve is called, both counts nothing and it holds what its claims ask.
- **Retired**: `KpfResStateShortBilateral`, `KpfResCallCloseBehind` (`contracts/legacy/`); the model's call
  (`short_*`, `call_list`, `call_applied`, `call_closed`, `closed_by_earlier`, `called_of`, `SHORT_DISPUTE`), its
  objects (`EitherObj::Call`, `CallPointed`, `Called`), its builders, its commands and the loop's duties on a stated
  call. `reserve call`, `call-close` and `call-end` of this form are refused in one line.
- **The loop, the Indexer, the commands** (`bwatch_either::call_duties`, `close_called`, `prices_at`, `reading_at`,
  `closed_by_anyone_of`; `either_cmds::state` with `--reserve`, `back`, `note_apply`): a note that calls its reserve
  is applied as any; the loops of a called reserve's owner, counterparties and claimants close its positions one a
  round (the side's own close where a watched key is that side's, else anyone's close by the funder); claimants judge
  the statements on its positions as sides do; claims are paid their share, then swept; an owner's called reserve made
  whole is brought back. `show` says "CALLED: a note asked more than it held free of its claims" (T42-6).
- **T42-8**: an end the loop states (a liquidation, a close of a called reserve's position) prices each leg at a reading
  of the one grid time itself; a market with none holds the end back and is said (`prices_at`).
- **T42-1's lesson for a position's legs**: the loop judges every leg whose market has a reading, whatever order the
  legs stand in, disputes the first wrong, and says a market with no log or reading only where nothing judged is wrong
  (`judged`). A close states one price a leg of its own position, so no entry of another market can stand before them.
- **T42-5**: `Either::netted` refuses two legs of two markets, as the scripts do.
- **T42-7**: the paper, `docs/spec/forms.md` and the script pages say the call as built.

**Tested** (each turned or new test in its file): `either_model.rs` (`called_by_its_note`,
`a_healthy_reserve_is_never_called` over 600 random books, `shares_whatever_the_order` over 800 random sets of claims,
`the_sweep`, `a_stranger_closes_a_called_reserves_position`); `either_engine.rs` (`a_called_reserve_pays_by_share` over
random books, `a_stranger_closes_a_called_reserves_positions`, `a_short_reserve_is_called_by_its_note`,
`a_healthy_reserve_is_never_called` and `..._at_random` over three random books, `legs_of_several_markets`,
`payee_rule`); `auditT41_either.rs` and
`auditT42_either.rs` turned; `bwatch_either::tests::a_call_its_close_and_a_share_are_read`; `either_cli::
a_call_from_files`; `either_watch_cli::the_loop_on_a_call_from_the_chain`; `auditT41_cli.rs`, `auditT42_cli.rs` turned.

**Sizes, stacks and masses (m)** (`either_engine.rs`: `sizes_and_masses`, the deepest stack each script asked over its
tests; `auditT39_either::library_genesis_masses`).

| Script | Bytes (before) | Deepest stack of 244 |
|---|---|---|
| `KpfBiStateBehind` | 1,964 (1,688) | 123 |
| `KpfBiStateLegsBehind` | 1,979 (1,701) | 125 |
| `KpfBiAnswerCloseBehind` | 2,871 (2,871) | 112 |
| `KpfBiAnswerCloseLegsBehind` | 2,961 (2,961) | 121 |
| `KpfResApplyLeftBilateral` | 2,692 (2,647) | 116 |
| `KpfResApplyLeftManyBilateral` | 4,926 (4,907) | 125 |
| `KpfResApplyLeftFeeBilateral` | 6,416 (6,397) | 128 |
| `KpfResCallPayBilateral` | 1,843 (1,710) | 128 |
| `KpfResWithdrawBilateral` | 2,326 (1,854) | 50 (`back` below it) |

Anyone's close, the called reserve shown: 4,115 to 4,162 bytes of one leg, 4,290 of two, compute mass 7,885 to 8,060, storage mass 4,061 to 17,742 (`a_stranger_closes_a_called_reserves_positions`, `a_called_reserve_pays_by_share`, printed). **The library**: 123 names, 126 outputs at one copy (`KpfResStateShortBilateral` and `KpfResCallCloseBehind`
out); the tool's rule asks 11.29 KAS, so 12 KAS a copy, as before. A genesis of one copy each: 11,228 bytes, storage mass 419,961 at 12 KAS a copy (423,294 with a committee's fee pool) and 458,139 at 11 KAS (461,775), of a block's 500,000; one script more fits at both. Every pin of the count moved (`two3_library`,
`offer_library`, `fee_library_of_94`, `library_genesis_masses`, the steps' and the command line's). A library written
before this step holds the payers, the statements, the answers, the pay and the withdrawal as they were: the tool does
not read it as this library (none was sent to a node).

**Departures, and why.**

1. **The call's mark is 1**, written also where a payer would pay a claim in part (unreachable: a reserve not called
   holds what it owes). One rule in one place of each payer: any rest above nothing marks the reserve called.
2. **The end's answers did not grow**: a close of a side behind is taken whoever states it, a check moved inside the
   branch of a side in the position. The statement scripts are the only writers of such a statement and refuse a
   stranger on a reserve not called.
3. **The loop's claimants judge the statements on a called reserve's positions** (`theirs`: the watched keys are a side,
   the stater, or owed by a called reserve the position names), so a close that favours one claimant is every other's
   to dispute.
4. **The key's end of a claim stays for a claim to a key**; the sweep, unsigned, serves both a key and a reserve.

**Unsafe as built (one list, of this form).**

- **No early warning.** A reserve is called when a note finds it short. Until then it pays every note whole, first come,
  and takes legs its gate passes, reading one row at the entry's price (T42-4, SC-2): a reserve of 100 KAS can take three
  one-sided legs of three markets that leave it short at their very entries. Its counterparties' protection is the gate
  and their own close at will.
- **A disputed price lapses unless its stater answers it with the committee's note**, for every end: the loop answers
  rows, not prices. A side that disputes every close of a called reserve's position at its price keeps that position
  open, its reserve's rows unemptied and its claims unpaid, while nobody answers by hand within a dispute period, and
  gains half each stater's bond.
- **A leg in a market its committee does not price** (T42-2's second path) ends against no side that disputes its price:
  a called reserve with one is never emptied.
- **A called reserve's owner may not watch**; its claimants' loops judge the closes of its positions (departure 3).
- **One default calls the next** (5.1, T41-3), counted the same: called later (at the note that finds the hedged
  reserve short), with the same shares.
- **A lie nobody disputes within a position's dispute period** (5.2) asks the other side's reserve what it likes, and
  calls it where it asks more than it holds.
- **A reserve's owner pays whom it chooses** (RE-5, 5.4): a close by both and a hand-over of a side behind are not
  refused under a call; a close by both sets the size of a claim.
- **The sweep writes off for good**: an owner's addition after it reaches no swept claim (it raises the share of the
  claims not yet swept).
- **One output a reserve**: anyone's close spends the called reserve and writes it again, so its closes, notes and pays
  queue on that one output.

**Next, and how.**

- **T42-4, the take's gate over every row.** What a take can read is every row's units and the leg's price alone. A gate
  over the whole reserve needs each row to keep what its legs were entered at: in a futures row of this form its last
  number (96..105, nothing today), the takes (`KpfResTakeLeg`, `KpfResTakeLegFee`, `KpfResTakeHandOver`) adding the
  leg's notional at entry, the three payers taking each leg's off (written nothing where the row's gross is nothing, so
  an empty row is written empty). The gate then asks `held - owed >= sum over rows of up(net worth at entry, mmr) +
  up(gross worth at entry, gross rate)`, the row of the leg at the leg's price as today. Six scripts and a loop of four
  rows in each take; the model's `take` and `leave` first; the stack of `KpfResTakeLeg` (147) the first to measure.
- **The loop answers a disputed price of its own statement** with the committee's note of that market at its time
  (a price writer in the loop, `price write` then `statement answer --price-note`), as it answers a row.
- **A take refuses a market its committee does not list** (the committee's table of markets), or a called reserve's
  call counts a row whose market had no note at its time at its limit.
- **A review at the engine** of the call written again; then testnet-10.

**What only a node can show.** Whether a node relays anyone's close with the called reserve shown (about 4,100 to 4,300 bytes
at the engine) and how the closes, notes and pays of one called reserve queue on its one output under load.
