# Design: the committee's silence, "no price since S", on the live forms (19 December 2026)

Status: a design on paper by one protocol designer, from `main` at `b3ccd279` (the library of 86 compiled for size,
decisions up to 145 of `docs/DESIGN-OPTIONS.md`). Nothing compiled, run or sent to a node; no script or source changed.
`docs/PRINCIPLES.md` holds over this page. It is to be read once, whole, before any of it is built. It builds what was
decided and never built for the live forms: option a2 of `docs/DESIGN-COMMITTEE-LIMITS.md` 3a (the fallback close),
with b4 (3b), c3 through a2 (3c) and the review's K6 and K7; `docs/DESIGN-WHOLE.md` 2.5, Part 6 question 5 and
decision 6 of 3 December 2026; `docs/DESIGN-OPTIONS.md` 2.8 item 8 and question 7. Decisions continue the numbering
of `docs/DESIGN-OPTIONS.md` from 146 (section 8).

Words are the glossary's: a **statement of no price** is what a side states; the **fallback close** is its application
after Q; a statement of no price is **answered** by a price, which ends it. "Claim" stays the word of a called reserve.
Marks on numbers as in `docs/DESIGN-OPTIONS.md`: **(m)** measured or read, with where; **(e)** estimated; **(c)**
computed here. The reference terms are `docs/ECONOMICS-AS-BUILT.md`'s: maintenance 500 bp, tolerance g 50 bp,
liquidation fee 50 bp, bond rate 1,000 bp, grid and max delay 100 DAA, dispute period 600 DAA, `P_PRICE` 1,800 DAA,
ten DAA a second. A day is 864,000 DAA.

## 0. The answer first

1. **A statement of no price is a statement of kind 6** on the position, written by one of two new state scripts
   (`KpfBiStateNoPrice` for 183 bytes, `KpfBiStateNoPriceBehind` for 249), the change every statement writes, with Q in
   the place of its dispute period. Either side's own key states it, at a grid time t0 at or after its side cooldown,
   with the family's statement bond; the position it binds has the stater's side cooldown written, as every statement's.
2. **S is the statement's t0.** It names one leg of the position (the legs shown, folded to the root) and so one
   committee and market. It is answered by any signed price of that committee and market at a time at or after t0: a
   citation (`KpfPriceCite`, read as `KpfBiAnswerPrice` reads one, the time at or after t0 in place of equal to it) or
   a day note of a day at or after t0. Where the leg named is an option whose day D is at or before t0, it says "no day
   note of D", and only D's day note answers it. The answer is one new script for both forms, `KpfBiAnswerNoPrice`:
   the position back with the stater's side cooldown written, half the bond to whoever answers, half to the other side.
3. **Q** is the terms' tenth number (`quiet_daa`, `--fallback-daa`, the earlier families' fallback period), held to a
   day at the least by the state scripts. The tool's default for a new market becomes 864,000; a market written with
   the tool's default until now holds 20 (`cmarket.rs` 143), so Q is a day there.
4. **The fallback close is `KpfStmtApply`, unchanged**: after Q anyone applies the outputs the statement bound. The
   state script computes them when it is stated, as the family's close at every leg's entry with no liquidation fee:
   each side its margin as it stands; a side behind a reserve, the note of its side asking nothing, so the leg leaves
   the reserve at its entries and its floor is freed; tokens back to their side by the vault note; **every option leg
   unwound**, its premium back to its holder; a holding fee paid from its clock to t0 + Q (it needs no price).
   `KpfStmtDisputePoint` refuses kind 6 as built (line 133). The answers and the mark applies open kinds 2 to 4 alone.
5. **Changed: `KpfStmtVoid` only**, so that a statement of no price landing past its max delay is void as a side's own
   late statement (most of its bond back), not a stranger's.
6. **It is no way to hold a liquidation under a speaking committee**: answered in about 40 s (a price note and a
   citation, `LIVE-26.md`), the stater loses its bond and waits out its side cooldown (2,601 DAA at the reference terms)
   before it states again. Under a silence of a third of the weight, whoever lost since the last strike gains the move
   since it, at most a day's move after the statement: the limit K6 said, said again in section 6.
7. **The members post for statements of no price as for disputes** (K7); the loops answer them at once, apply the
   fallback close after Q, and state one only for an exit their side waits on.
8. **The motivating case** (section 1): four option positions of folder `run/w3/o1/c`, whose day note of DAA
   651,636,000 was never written, would be closed by this design a day and an hour after the day, the premium of 0.5 a
   unit back to the holder. **This design cannot close those four**: their library (the library of 86 of live runs 53
   to 55) is fixed at its genesis (`KpfObject.sil` 5-10), and the 249 option form has no close by both. They leave by a
   close of one key that the other key lets stand, which is the founder's choice (section 4).
9. **Scope** (e): three new scripts (about 5,700 bytes by my reading, 13,700 at four times), one line of `KpfStmtVoid`;
   a library of 89 names, still 9 KAS a copy; a statement of no price about 3.6 to 4.6 kB, its answer by a citation
   about 7.5 kB (and the price note about 6 kB), by a day note about 3 kB, the fallback close about 2.5 kB.
10. **Eighteen decisions** (146 to 163), each with one recommended choice; where this page departs from the earlier
    papers it says why (section 8).

## 1. Why now: the day of 17 December 2026

On 17 December 2026 the market m-o3b (hour 5) had its day at DAA 651,636,000. Its committee has four members, and a
day note needs posts holding 67 % of the weight. Three of the four ran `member run --answer --post-days` on a node of
v2.1.0, and every one of their answer rounds failed at the node's present: a frame of 17 to 20 MB over the websocket's
limit of 16 MiB, on the connection that also listened to the dispute scripts' addresses. Nothing reopened it, and their
day posts for 651,636,000 were never sent (`docs/DESIGN-OPTIONS.md`, decision 137); the one post that came holds less
than the quorum. The signer kept a signature 200 grid times, about half an hour, and a past time is never signed anew
(decision 138), so **the day note of that day will never be written**. Decisions 137 and 138 fixed the transport and
keep a day's signature until its post is seen; they do not bring back a day already lost.

Folder `run/w3/o1/c` holds four option positions of that day (`docs/LIVE-54.md`, `docs/LIVE-55.md`): calls at K 42
written at 0.5 a unit, the writer (B, `live30-b2`) behind 249-form reserves, the holder (A, `live30-b1`) in the
position: the cell O3b. What each can do now:

| Way out | Why not, or how |
|---|---|
| A close at the day by either side's key (kind 4) | Its row's ended price is answered by D's day note alone (`KpfBiAnswerPriceOption.sil` 199-202). Disputed, its price point lapses with both bonds back and the position comes back: the other side holds every close for fees. Undisputed, it is applied at the price stated |
| A close by both | `KpfBiCloseBothBehind` opens a futures fixed part (`form` of 122 bytes, lines 101-102); an option position's fixed part begins with `push8(38) + push8(base)`, so no form of 122 bytes hashes to it |
| A hand-over or a sale of a side | `KpfBiHandOverBehind` (line 141) and `KpfOfferTakeBehind` (line 145) take a `form` of 122 bytes too; none is built at the command line for this form (`docs/DESIGN-OPTIONS.md`, "As built, O3b", "Not built") |
| An addition | `KpfBiDepositBehind` takes it (the fixed part unopened); it ends nothing |
| A fallback close | Not built for the live forms: only the thin family had one (`contracts/legacy/positions/KpfTExit.sil`, `KpfTExitEnd.sil`, `KpfTExitRefute.sil`, `kpf legacy`) |

So the four stay open until one side's close is let stand by the other key. Both keys are the operator's on
testnet-10; between two participants it would be a silence that one side can turn into a hold with no end, which is
what option a2 was decided against.

## 2. What was decided, and what is there to build on

### 2.1 Decided before

| Where | Decided | Here |
|---|---|---|
| C 3a (`DESIGN-COMMITTEE-LIMITS.md`) | a2 in both forms: a side states "no price since S" with a bond; anyone ends it by a citation of the position's committee and market for a time at or after S, half the bond to whoever ends it and half to the other party; unended for Q, each side its margin as it stands (entries as last struck); Q a day at the least; the stater's time written | followed (decisions 147 to 153) |
| C 3b | b4: a statement of a position loses no bond where no citation comes; a reserve's does | followed: no dispute of a statement of no price exists, so no lapse; an answer by a price is a statement found WRONG |
| C 3c | c3 through a2: no second committee; a citation shown before Q always ends it; what was paid is not undone | followed (decisions 157, 163) |
| C review K6, K7 | the owner of a reserve states it too; a third of the weight moves value by a silence, said as a limit; members sign for its answers; one that lands before its S is ended | followed (147, 148, 158; section 6.1) |
| `DESIGN-WHOLE.md` 2.5 | either party states it; a kind of the stating twin that `KpfStmtDisputePoint` does not take; any time at or after S; Q a term, a day at the least, held by the scripts; settled at the last strike, an option's premium as the day's "none" | followed but for where it is stated (146) |
| `DESIGN-WHOLE.md` Part 6, 5; decided 6 | **built, in both forms, a day or more; with the limit said** | this page |
| `DESIGN-OPTIONS.md` 2.8, 8; question 7 | no rule ends an option worthless where no day note stands; the general fallback, when built, unwinds an option leg (its premium back to its holder, each side its margin otherwise as it stands); a fallback day refused | followed (154, 163) |

### 2.2 What the live library has that this uses

| Piece | As built (m) |
|---|---|
| The statement's change | `blake2b(push8(10) + push(position) + push8(kind) + push8(t0) + push(blake2b(said)) + push(blake2b(outs)) + push8(bond) + push(stater) + push8(period) + push8(max delay) + push8(held))`; the position it binds has the stater's side cooldown at `t0 + 2 (max delay + 2 dispute periods) + 1` (`KpfBiState.sil` 343-352) |
| `KpfStmtApply` | applies a change of **any kind** once it is as old as the period its change binds (`KpfStmtApply.sil` 105-115), writing its one to four entries (flag 0 the object going on, or a note, at its place; flag 1 a payment; flag 2 a note under the id) and the stater's bond back |
| `KpfStmtDisputePoint` | disputes kinds 2 to 15 **but 6** (`KpfStmtDisputePoint.sil` 129-133) |
| `KpfStmtVoid` | voids a change of any kind that landed before t0 or past its max delay; kinds 2 to 4 shown their bound position, of a side's own key late, most of the bond back (lines 174-255) |
| Every other script that opens a change | the answers, the three mark applies and `KpfResSettleBilateral` take kinds 2 to 4, or 2 and 3, or a mark's kind 2 alone (read in each) |
| `KpfPriceCite` | proves that a chain block within the finality depth (about twelve hours) accepted a price note written under the library's id; its head of 177 bytes is read by the price answers |
| `KpfDayNote` | the committee's day note, spent by `read` beside an answer and written again as it was (`KpfBiAnswerPriceOption.sil` 199-202) |
| The terms (90 bytes) | ten numbers: term, maintenance, tolerance (at 19), liquidation fee, keeper fee, carrier, idle, grace, max delay (at 73), **the fallback period at 82** (`cross.rs`, `XTerms`); no live script reads 82; `CMarket::testnet` writes 20 (`cmarket.rs` 143) |
| The families' ends | their outputs at a price and a fee: `KpfBiAnswerClose`, `KpfBiAnswerCloseBehind` (note of a side behind, leasts, the side in the position's due, lines 348-427), `KpfBiAnswerCloseLegsBehind`, `KpfBiAnswerCloseToken`, `KpfBiAnswerCloseTokenBehind` (the vault note), `KpfBiAnswerCloseOption`, `KpfBiAnswerCloseOptionLegs`, `KpfBiAnswerCloseOptionBehind` (O3a's note of no legs, O3b's note asking the reserve) |
| The payers | `KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral`, `KpfResApplyLeftOptionBilateral`, `KpfBiPayVaultNote`: they apply a close's note whatever price it was stated at |

## 3. The rule

### 3.1 The statement of no price

- **Who.** Either side's own key: on 183 bytes side A or side B; on 249 bytes a side in the position or a side behind
  its reserve (whose key is its reserve's owner's). No stranger, no ticket (exit note), no delegate. A participant with
  a side behind a reserve states it on its own positions (K6).
- **When.** t0 is a grid time (`t0 % 100 == 0`), at or after the stater's side cooldown; the transaction's lock time is
  t0 or later, so it lands at or after t0 and within the max delay or it is void. A position under a statement or
  another statement of no price is spent and takes none.
- **S** is t0 (decision 148): any signed price of the named market at a time at or after t0 answers it. It never lands
  before its S, so the first form's `early` entry has no work.
- **What it names.** `said` is 90 bytes: the side (8), the place k of one leg (8), the day asked (8), and that leg's
  `push(market) + push(committee)` (66). The state script is shown every leg, folded from 32 zero bytes to the root
  (111, 129, 138 or 144 bytes each, by a mask), and holds `said` to leg k. The day asked is the leg's D where leg k is
  an option whose D is at or before t0 ("no day note of D"), and nothing otherwise ("no price since t0").
- **Q** = the greater of the terms' bytes 82..90 and 864,000. It is written in the change's place of the dispute
  period, so `KpfStmtApply` waits Q; the position's own dispute period still counts the stater's side cooldown.
- **The bond** is the family's statement bond for the stater, as each family's state script counts it: twice the
  greatest of the lesser margin and the counter margin asked of the stater, with an option position's base, at the
  bond rate, 0.2 KAS at the least; on O3b a holder's statement counts the premium it asks of the writer's reserve
  among those numbers, as `docs/DESIGN-OPTIONS.md` decision 99 counts an ask, whole (it is fixed at the match), and
  shows no reserve. Examples from the papers: 1.2 KAS on margins of 6 (`LIVE-34.md`), 3 KAS on P183-O, 3.15 KAS on
  P249-W (the base of 15.75).
- **The outputs** are bound when it is stated (`outs`, section 3.3), so that nothing can be disputed of it.
- **The object** is the position's, under the hash of the change, holding what the position held and the bond.

### 3.2 What answers it

| The leg named | Answered by (any one, of the leg's committee and market) | Not by |
|---|---|---|
| a futures leg (111 or 129 bytes) | a citation of a time at or after t0; a day note of a day at or after t0 | a citation before t0; another market or committee; a note under another library |
| an option leg whose D is after t0 | the same | the same |
| an option leg whose D is at or before t0 ("no day note of D") | **D's day note alone** | a citation of any time; a day note of another day |
| a token leg | not named: its market is the futures legs' (the token is margin) | |

- **The citation** is a copy of `KpfPriceCite` spent by `cite` at place 1 of `who`, held to `CITE_SPK` and the
  library's id, its head's committee and market the leg's, its time at or after t0. The band, the spread and the price
  are not read: no price is judged, and that the quorum signed is all the answer asks (decision 152).
- **The day note** is an output under the leg's committee's id whose script holds `blake2b(push8(39) + push(committee)
  + push(market) + push8(day) + push8(p) + push8(spread) + push8(lo) + push8(hi))`, spent by `read` and written again.
- **What it pays.** The position again as the statement bound it (the stater's side cooldown written), holding the
  bond less; half the bond (rounded down) to the key the answer names, the rest to the other side's key. Whoever
  answers may be the other side, an Executor, or the stater itself, which then keeps half (section 6.2).
- **When.** At any time until the fallback close lands. Before Q nothing else spends it; from Q the answer and the
  fallback close race and the first to land holds (decision 157).

### 3.3 The fallback close, family by family

The rule (decisions 153 to 155): **what the family's close would pay at every leg's entry with no liquidation fee**,
with every option leg unwound (its premium `x n` back to its holder, `n` its units now, no more than the writer has
where it pays) and every holding fee leg's fee from its clock to t0 + Q, signed as the leg's direction says, no more
than its payer has where it pays. The end's own rules hold: a due below 0.1 KAS goes to the other side, a note holds its
leasts, the vault note holds its 1 KAS. Call `G` A's gain so computed (the premiums and the fees; nothing else moves).

| Family (form) | The outputs bound (`outs`) | What a reserve does when its note is applied |
|---|---|---|
| Futures, both in the position, 1 to 6 legs, with fee legs or not (183) | A paid its margin and G, B its margin less G | none |
| Token, both in the position (183, mark 35) | A's due and B's due as above, then the vault note (flag 2) paying every unit to the token side's key | none |
| Options, both in the position, one leg (O1) or several (O2) (183, mark 38) | as futures, G the premiums: a leg A holds (code 3, 5) adds `x n` to A, a leg A wrote (4, 6) takes it; ended legs too | none |
| Futures, one side behind, one leg (249) | the note of the side behind (kind 33) asking the side in the position's gain where the side behind owes it, else holding the leasts and what the side in the position owes; the side in the position paid the rest at its key | `KpfResApplyLeftBilateral`: the leg leaves the row at its entry, its floor freed, the ask paid as any note's |
| Futures, both behind (249) | the note of the side that owes G (B's where G is nothing or more), asking it into the other reserve, holding both leasts | the payers as a close's note: both rows lose the leg at its entry |
| Futures, several legs behind (249, mark 34), fee legs | the note as `KpfBiAnswerCloseLegsBehind` writes it at those numbers | `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral` (the fee's thirty days held leave the basis) |
| Token, one side behind (249, mark 35) | the note of the side behind asking G or nothing, the side in the position's due, the vault note to the token side's key | the reserve's payers, as a close's note of that form |
| O3a: holder behind, writer in the position | the holder's note of no legs bringing `x n` (no more than the writer's margin) into the holder's reserve; the writer paid the rest at its key | `KpfResApplyLeftBilateral`: coins in, asking nothing |
| O3b: writer behind, holder in the position | the note of the writer's reserve asking `x n` for the holder's key; the holder paid its margin (its least and every gain it marked) at its key | `KpfResApplyLeftOptionBilateral`: the option leaves its row at e, its floor paid at once, the rest whole where free, else a claim and the reserve called |

- **At the entries.** A mark or a withdrawal that stood moved each leg's entry to its price and the gain into a margin
  or a reserve; that is the last strike. Nothing between the last strike and the fallback close is priced.
- **An option unwound.** "A silence pays neither side the payoff" (`DESIGN-OPTIONS.md` 2.8, 8): the holder has its
  premium back and the writer is free; what the holder marked out of the option before the silence (O3b's mark, a
  withdrawal of no amount on 183 bytes) stays in its margin as the last strike left it. The rule reads `x` and `n` from
  the leg (`x n` at the leg's scale, rounded down, as the match counted the premium; `n` after any step), so no number
  comes from outside the position. An option already past its day with no day note is unwound the same way.
- **The reserve.** A reserve of the 249 form takes no statement and is not held by a silence: its owner still deposits
  and withdraws what it does not owe at its market's limit (no price is read). A statement of no price holds the leg's
  row and floor in it until the fallback close's note is applied; the note frees them. Futures ask it nothing; O3b asks
  it the premium, which its option floor (5 % of `(K + x) n`, 2.125 KAS a unit at K 42 and x 0.5) covers wherever `x`
  is below a nineteenth of K. A called reserve pays it as any note: its floor at once, a claim for the rest.
- **The bond** goes back to the stater in the same transaction (`KpfStmtApply` pays it after the entries).

### 3.4 How it fits the statement machinery

| Script | On a change of kind 6 | Change |
|---|---|---|
| `KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`, `KpfBiStateToken`, `KpfBiStateTokenBehind`, `KpfBiStateTokenWithdraw`, `KpfBiStateOption`, `KpfBiStateOptionBehind` | write kinds 2 to 4 alone; a position under a statement of no price is spent, so none states on it | none |
| `KpfBiStateNoPrice`, `KpfBiStateNoPriceBehind` | write it | new |
| `KpfStmtDisputePoint` | refuses it (`kind != 6`) | none |
| the answers of points (`KpfBiAnswer*`, `KpfStmtAnswerRow`) | open a disputed point (tag 11) alone, of kinds 2 to 4 | none |
| `KpfBiAnswerNoPrice` | answers it by a price | new |
| `KpfStmtApply` | applies it from Q, the period its change binds | none |
| `KpfStmtVoid` | voids it where it landed past its max delay | one condition (decision 156) |
| `KpfBiApplyWithdrawBehind`, `KpfBiApplyWithdrawLegsBehind`, `KpfBiApplyWithdrawOptionBehind`, `KpfResSettleBilateral` | refuse it (kinds 2 and 3, or kind 2 and flag 3) | none |

**b4.** A statement of no price has no point to dispute, so it never lapses. Answered by a price, it is a statement
found WRONG: the stater loses its bond, half to whoever answered and half to the other side (`DESIGN-WHOLE.md` 2.1,
row 4). Unanswered for Q, its bond comes back. A void costs it what a side's late statement costs.

**No hold of a liquidation under a speaking committee.** Side B, below its line, states one at t0 before A's
liquidation lands. A's loop asks the members' posts of a time at or after t0, writes the price note and cites it: about
40 s after the statement (m, `LIVE-26.md`: 4.7 s of signatures, 20 s for the note with its block, 11.5 s for the
answer). The position comes back with B's side cooldown at t0 + 2,601 (c); A states its liquidation at once, and B can
state nothing, a statement of no price included, until its cooldown. B has bought about 40 s in every 260 s at the most,
for its bond each time, half of it paid to A. Today's statements give the same hold for fees
(`DESIGN-COMMITTEE-LIMITS.md` 1.3: one life in two); this one costs the bond.

### 3.5 Where two sources meet

1. Before Q only an answer (or a void) spends a statement of no price: **a price shown before Q always ends it.**
2. From Q the answer and the fallback close race; the first to land holds. A script reads no upper bound of time, so
   an answer is not refused after Q; it loses only to a fallback close that landed first.
3. **What was applied is not undone.** A price note or a day note written after the fallback close (decision 138's
   reposts can write a day note up to thirty days after its day) changes nothing; the position is gone.
4. A statement of no price ended by a price brings the position back as it was, with the stater's side cooldown: its
   exits then ask prices as before. Where the silence comes back, a new statement of no price begins a new Q.
5. **An option across its day.** One stated before D on an unended option is answered by any price at or after t0. If
   the committee is silent through D and comes back later without D's note, the first is answered and the position comes
   back with an ended option and no day note: a second statement of no price, "no day note of D", then waits its own Q.
   A statement of an unended option is not held to D's note, else a writer below its line could state one a day before
   D and hold its liquidation until the day under a speaking committee.

## 4. The motivating case under this rule

Had these scripts stood in their library on 17 December 2026:

1. D at 651,636,000. No day note by D + 36,000 (an hour): A's loop states "no day note of D" on each of the four
   (`KpfBiStateNoPriceBehind`, the leg named, the bond as O3b's: twice the greatest of the base and the premium asked,
   at 1,000 bp).
2. The fourth member's post stands alone; three of four never post that day; no day note is written. Nobody can answer.
3. At the statement's landing + 864,000 any loop applies each (`KpfStmtApply`): the note of B's reserve asking `0.5 n`
   for A's key; A paid its margin; A's bond back.
4. B's loop applies the notes (`KpfResApplyLeftOptionBilateral`, as decision 112's loop does): each call leaves its row
   at its entry, and its floor of 2.125 KAS a unit pays the ask at once, 0.5 a unit to A; the rest of the floor stays
   in B's reserve, free.

What it moves (c, a call never marked; the market was near 43.9 half a day before the day, `LIVE-55.md`, the day's own
price unknown): A has 0.5 a unit back where a day note near 43.9 would have paid about 1.9; the silence takes about 1.4
a unit from A and leaves it with B. A call A marked keeps what the mark moved into its margin, and has the premium back
beside it.

**Can this design close the four of folder c? No.** A library is every script copy under one covenant id, written at
its genesis; `KpfObject` holds the library's id (`LIB`), and a new operation is a new library (`KpfObject.sil` 5-10).
The four live in the library of 86 of live runs 53 to 55, written before the library compiled for size (decisions 139
to 145, itself a new library). No script of this page can spend them. What remains (the founder's choice, outside this
design): A's close at the day stated at each leg's entry plus 0.5 (42.5 where never marked), which B's key lets stand
(B's loop not judging those four), applied after its dispute period, its note applied to B's reserve. It pays what the
fallback close would: a call closed at `e + x` gains `x n` from e. Whether `position close` takes a price by hand at
the day, where the loop reads the day note, is to be read in the tool before it is tried. Or they are left open as the
run's record.

## 5. Duties

### 5.1 The loops (`executor run --dir`, each side's, an Executor's for others)

| Duty | Job | What |
|---|---|---|
| Answer the other side's statement of no price, and any in the registry it watches | `watch` (always) | at once where a price at or after t0 can be had: ask the members' posts of t0 or the newest grid time, write the price note (roll the committee where no epoch table holds the time), cite it, `KpfBiAnswerNoPrice`; for "no day note of D", show D's note where it stands, else wait and say the time left |
| Apply the fallback close | `apply` (always) | from the statement's landing + Q, either side's loop, the stater's first; write the notes' files |
| Apply the notes to a reserve | the reserve owner's loop, as decision 112 | as a close's notes |
| State one of its own side | `no-price` (on by default) | only for an exit its side waits on: a close its participant asked, an option's close at the day, or a statement of its own whose price point lapsed unanswered; and only after `--no-price-after` (36,000 DAA by default) with no price of that market seen (no note, no member's post, no day note of a time in that span). Never to hold off a liquidation of its own side |
| Say it | every round | the position's statement of no price, what the fallback close pays, the first DAA it can be applied, what answers it |
| Pay and refund | as built | a statement of no price writes the stater's side cooldown, so its tickets end as after any statement of its key; the loop refunds them |

### 5.2 The members (`member run --answer`)

1. **Post for a statement of no price as for a dispute** (K7): read it by the copies of the two state scripts listed
   under the library's id (decision 134), take its committee and market from `said`, and post the kept signature of t0,
   else of the newest grid time it signed (any time at or after t0 answers it).
2. **For "no day note of D"**, post the kept signature of D where it still holds one (decision 138), as each round does.
3. Nothing more is paid them than now: each answer's copy gains the oracle fee (0.002 KAS) as every operation's.

### 5.3 The tool's words

At `order place`, `buy`, `sell`, a match and `position show`, beside the committee's stake and quorum
(`DESIGN-WHOLE.md` Part 4): "If a third of this committee's weight stops signing this market, either side may state
that no price came since a time. Unanswered for Q (a day here), the position is paid as its last strike left it:
futures at their entries, an option's premium back to its holder. Whoever lost since the last strike gains by it, so
mark often." `position no-price` prints the fallback close, the bond, Q and what answers it before it is sent.

## 6. Attacks and limits

### 6.1 A third of the weight moves a day's move (K6)

A third of the weight (five seats of fifteen, or two of four) that stops signing a market cannot be charged: a
charge judges a signed price, not a silence (`DESIGN-COMMITTEE-LIMITS.md` K2). With this design such a third, with an
accomplice that is a side, moves value: the accomplice is behind since the last strike, the third goes silent, the
accomplice states a statement of no price, and Q later it is paid as of the last strike. What it moves is the price's
move between the last strike and what the price would have been, which the honest side bounds by striking often.

| | Measure |
|---|---|
| A day's move on the path (m, `DESIGN-WHOLE.md` Part 6, 5) | 2.2 % at the middle, 5.4 % at the most: 22 % and 54 % of a margin of a tenth |
| The hold before the fallback close | the loop's wait (an hour) and Q (a day): about 25 hours |
| An option | the payoff at the day less the premium, either way (section 4: about 1.4 a unit) |
| Without this design | the same third holds every priced exit for as long as it is silent, for good if it never comes back |

**Said as a limit**: "A third of the committee's weight that stops signing can move to the side that lost since the last
strike what the price moved since; nobody can charge it for that."

### 6.2 False statements of no price

- **Under a speaking committee**: answered in about 40 s; the stater loses its bond (half to whoever answers, half to
  the other side) and waits its side cooldown (section 3.4). Repeated: about 40 s of hold in every 260 s, a bond each.
- **The stater answers its own** (with a price it fetched): it keeps half, the other side has half. It still loses
  half a bond and its cooldown; this is the same race every built answer has (`DESIGN-WHOLE.md` 2.1, row 4).
- **Another key copies an answer at the node** and names itself: as for every built answer, the first to land is paid.
- **Nobody watching**: a false statement nobody answers within Q is applied. Q is a day against a dispute period of a
  minute, so one round of any loop or Executor in a day answers it; a watch with a gap of a day is a gap here as
  everywhere (`DESIGN-WHOLE.md` Part 7).
- **Members that do not post for it** (K7): in a market nobody disputes, a member that posts only for disputes leaves a
  false statement unanswered. The members' duty (5.2) is built and run before the scripts are written to a library.
- **A name of a market that is not a leg**: refused, the leg folded to the root. A made-up market would be answered by
  nobody and stand.
- **A stranger**: cannot state one; cannot hold a position by it.

### 6.3 A late day note, a late citation

Section 3.5. A day note written within Q answers "no day note of D" and costs its stater the bond; the loop waits an
hour after D before stating it, and members repost a missed day each round (decision 138), so a day note that comes
after an hour is the rare case, and then the position closes at the day as built. After the fallback close nothing is
undone.

### 6.4 Reorganizations

A statement of no price, its answer and its fallback close are transactions like any: a reorganization that undoes one
gives back what it spent, and the loops find it by the outputs (decision 131) and act again. A statement re-accepted at
a later landing can be past its max delay and void, as any statement; its Q counts from its landing again. A citation
proves a chain block in the node's selected chain; a note whose block left the chain is cited again once accepted. A
fallback close undone reopens the race of 3.5.

### 6.5 Fees

(e, at the relay floor of the runs: about 100 sompi a gram of compute mass.) A statement of no price about 0.007 KAS; an
answer by a citation about 0.012 KAS with the price note's 0.006 and the members' posts (0.002 to 0.004 each); by a day
note about 0.006; the fallback close about 0.005; a note applied to a reserve 0.005 to 0.009 (m, as a close's). An
honest stater under a true silence pays fees alone.

### 6.6 What the design does not protect

1. **K6**: a third of the weight, which nobody can charge, moves the move since the last strike (6.1).
2. **A silence shorter than Q** holds every priced exit as today; the fallback close ends a hold only after Q and the
   loop's wait.
3. **A lie of two thirds**: not this page's (`DESIGN-COMMITTEE-LIMITS.md` part 2).
4. **An ended option with its day note beside a leg of a silent market** (an O2 position across markets): the fallback
   close unwinds the option too, where its day note would have paid its payoff.
5. **The holder's time value**: an unwound option returns its premium, never what the option was worth at the silence.
6. **A called reserve's claimants** wait for a side's statement of no price; nobody else may state one.
7. **Positions in a library written before these scripts**, the four of folder c among them.
8. **Nobody watching for a day** (6.2).
9. **The members are paid nothing for answering** but the copy's fee (`DESIGN-WHOLE.md`, "Not known" 9).

## 7. Scripts, sizes, the command line, tests, the live run

### 7.1 Scripts

Sizes (e): my reading, and the copied part plus four times the new part (`docs/DESIGN-MARK-LIVE.md` 3.9's rule),
against the library compiled for size (`docs/SIZE-V23.md`, m).

| Script | New or changed | From (bytes, m) | What it adds | Mine | Four times |
|---|---|---|---|---|---|
| `KpfBiStateNoPrice` | new | `KpfBiState` 2,743 (its head: the object, the stater, its cooldown, the bond, the change) | 183 bytes; `fam` 0 futures, 1 token (`push8(35)` before the terms), 2 options (`push8(38) + push8(base)`); the legs folded by a mask; leg k into `said`, the day asked; Q's floor; G of the premiums and the fees; the outputs: two payments, and the vault note of a token position | 1,900 | 5,200 |
| `KpfBiStateNoPriceBehind` | new | `KpfBiStateBehind` 3,137 and `KpfBiAnswerCloseBehind`'s outputs (lines 348-427) | 249 bytes; one leg, several (`push8(34)` after the root), both behind, fee legs, token behind, O3a, O3b; the notes at G with no fee; the bond with O3b's premium asked | 2,700 | 6,300 |
| `KpfBiAnswerNoPrice` | new | `KpfBiAnswerPriceOption` 1,938 (the citation's head, the day note) | the change of kind 6 opened, the position of 183 or 249 bytes and its keys; a citation at or after t0, a day note at or after t0, or D's; the position back; the two halves | 1,100 | 2,000 |
| `KpfStmtVoid` | changed | 1,180 | kind 6 read as kinds 2 to 4, the late window from the position's own dispute period in `shown` (at 33 + 103), not Q | +40 | +160 |
| `KpfStmtApply`, `KpfStmtDisputePoint`, the answers, the payers, `KpfPriceCite`, `KpfDayNote` | unchanged | | | 0 | 0 |
| **The three and the line** | | | | **5,740** | **13,660** |

The library: 89 names and 99 outputs (c: (89 + 10) x 4 x 10^12 / 450,000 = 8.8 KAS), **9 KAS a copy** as now; 270,483
bytes with the object becomes about 276,200 (+2.1 %) by my reading, 284,100 (+5.0 %) at four times. Stacks: each to be
held within 230 of 244; not measured (`KpfBiAnswerClose`, which folds the legs the same way, asked 121 places:
`docs/DESIGN-LAYOUT-W3.md` 8).

### 7.2 Transactions (e), beside `docs/SIZE-V23.md`'s (m)

| Transaction | Bytes (e) | Beside (m) |
|---|---|---|
| A statement of no price, 183, one leg | 3,600 | a futures mark stated, 5,068 |
| The same, six legs or options | 4,300 | |
| A statement of no price, 249, one leg or O3b | 4,300 to 4,600 | an option's close at the day stated, 4,895 |
| Its answer by a citation | 7,500 | an unended option's price answered with a citation, about 8,600 (DESIGN-OPTIONS 7) |
| The price note it cites, written | 5,800 to 6,100 | `KpfPriceWrite`'s note (m) |
| Its answer by a day note | 3,000 | an ended price answered from the day note, 4,530 (an answer of a point carries more) |
| The fallback close applied (`KpfStmtApply`) | 2,300 to 2,700 | an option's close applied, 2,293 |
| Its note applied to a reserve | as built | 4,478 (an option's note, `reserve apply-note`) |

Every one is above the founder's 1 kB, most above 3 kB, as every operation of the live forms: the measure is matter H,
left to the last phase.

### 7.3 The command line

| Command | What |
|---|---|
| `position no-price --side a\|b [--leg K] [--reserve R.json]` | states it at the next grid time; prints the fallback close (each due, each note, the premiums, the fees to t0 + Q), the bond, Q, the first DAA it can be applied, what answers it; refuses where the stater's cooldown has not come, where a leg's price was seen at or after the time it would state, or (unless `--force`) where no exit of the side waits |
| `statement answer` of a statement of no price | `--price-note FILE` (a note at or after t0; without it the tool asks the posts, writes the note and cites it, as for a disputed price), or `--day-note FILE`; `--rkey KEY` (whom half the bond pays) |
| `statement apply` | as built: takes a statement of kind 6 from Q, writes the notes' files |
| `reserve apply-note` | as built |
| `market create --fallback-daa N` | default 864,000 (now 20); a market above thirty days refused unless forced |
| `position show`, `book`, `order place`, `buy`, `sell` | 5.3's sentence, the market's Q |
| `member run --answer` | posts for statements of no price (5.2) |
| `executor run` | 5.1's duties; `--jobs no-price`, `--no-price-after DAA` |
| `registry sync`, the Indexer | read the two state scripts, the answer and `KpfStmtApply` of kind 6: a statement of no price, its end, its fallback close; the Indexer shows "fallback close at the last strike" |

### 7.4 Tests to write

At the engine (`crates/kpf-protocol/tests/auditS1_no_price.rs`):

| What | Shown by |
|---|---|
| Each family's statement taken with its outputs to the sompi (183 futures of one and six legs, a fee leg; 183 token; O1, O2; 249 A behind, B behind, both; several legs behind; a fee leg behind; token behind; O3a; O3b), the bond to the sompi, the stater's cooldown written, Q written, Q's floor read where the terms say 20 | `state_*` |
| Refused: a stranger's key, a ticket, before the stater's cooldown, t0 off the grid, a lock time before t0, a leg not folded to the root, k past the count, `said` not leg k, the day asked not D where D is at or before t0 or not nothing where it is after, an output a sompi off, a bond a sompi less, a period other than Q; the honest forgery taken, so each refusal is of one thing | `state_refused` |
| The answer: a citation of t0 and of a later time taken; one before t0, of another market, another committee or another library refused; a day note of a later day taken; for "no day note of D" D's day note alone; the halves paid and the position back with the cooldown; a change of another kind refused | `answer_*` |
| The built scripts on kind 6: `KpfStmtDisputePoint` refuses it; every answer of a point and every mark apply refuses it; `KpfStmtApply` refuses it before Q and takes it from Q; `KpfStmtVoid` voids it late, most of the bond back | `built_scripts` |
| The fallback close's notes applied by the built payers (each family's), the vault note paid by `KpfBiPayVaultNote`, O3b's premium paid from the floor and, on a called reserve, the rest a claim | `apply_*` |
| The race at Q: an answer and the fallback close both valid, the first to land holds; an answer before Q always | `race` |
| Sizes, stacks (within 230 of 244), masses of every transaction of 7.2 | `sizes_and_masses` |

At the command line (`crates/kpf-cli/tests/no_price_cli.rs`, `no_price_loop_cli.rs`): `position no-price` and its
refusals; `statement answer` by a citation and by a day note; `statement apply` from Q; the loop answering the other
side's at once, stating its own after `--no-price-after` for a close it waits on and never for a liquidation of its own
side, applying from Q; `member run` posting for one (`posts_cli.rs`); `registry sync` and the Indexer reading the three.

### 7.5 The live run on testnet-10

On a node of v2.3.0 with `--utxoindex --covenant-index` (the readers of decisions 128 to 138), a new library of 89, a
committee of its own of four members on the operator's keys (so that stopping it stops no other run), a market of it
whose day falls in the run. **Q cannot be shortened on the node** (the scripts' floor), so a fallback close takes a day
and the loop's hour.

| Step | What runs | What it shows |
|---|---|---|
| 1 | 183 futures; B's `position no-price --force` by hand under a speaking committee; A's loop | answered by a citation within a minute; the halves; B's cooldown; A's liquidation stated after it; B refused before its cooldown |
| 2 | 183 futures and 249 futures with B behind, marked; the members stopped; A's `position close` waits | A's loop states it after an hour; a day later applied; each margin as it stood; the note applied, the row out at its entry, the floor freed |
| 3 | an O1 position, an O3a and an O3b of a day that falls while three of the four members run without `--post-days` | each holder's loop states "no day note of D" an hour after D; a day later the fallback closes: premiums back; O3b's note paid from the floor |
| 4 | the same, the three members signing D (`--post-days`) but their day posts held back past the statement of no price and sent within Q (how, chosen at the run: a past time is never signed anew, so the signer must run at D) | D's note written; the statements answered by it; the positions closed at the day as built |
| 5 | a token position of 249 bytes | its fallback close; the vault note paid |

Folder c: see section 4. The run does not touch it unless the founder chooses its by-hand close first.

### 7.6 The order of building

1. This page read once by a reviewer; the decisions taken.
2. The three scripts and `KpfStmtVoid`'s line, their model and builders, the engine's tests; the stacks measured.
3. The members' posts (5.2), the loop's duties, the commands, the readers; their tests.
4. The new library; the live run of 7.5.

## 8. Decisions (146 to 163), each with its recommended choice

146. **The form.** A statement of kind 6 (the change every statement writes, Q in the place of the dispute period),
     written by two new state scripts by form. Weighed: a kind 6 in each of the eight family state scripts, as C 3a
     and `DESIGN-WHOLE.md` 2.5 said ("a kind of the stating twin"): every withdrawal, close and liquidation of every
     family would carry the fallback's code, some 500 bytes each, for an operation that runs only under a silence; the
     twin `KpfTChangeC` they named was never built, and `KpfStmtState` is not in the live library. A new object tag
     (40) was weighed too: it needs its own apply and void, where kind 6 takes `KpfStmtApply` as built. **Recommended:
     kind 6 by two new scripts.**
147. **Who and when.** Either side's own key, at a grid time at or after its side cooldown, the lock time at or after
     t0; no stranger, ticket or delegate; the bound position with the stater's side cooldown written as every
     statement's. A participant behind a reserve states it on its own positions (K6). **Recommended: as said.**
148. **S is t0.** The first form's `since` was free and its `early` entry ended one that landed before it; with the lock
     time at or after t0 nothing lands before S, and a stater gains nothing by an S earlier than its t0 (more times
     answer it). **Recommended: S = t0, no `early`.**
149. **One leg named, the legs shown.** The first form asked a price of every market (one citation each); here one leg's
     market, folded to the root, so one citation answers it: a position of several markets is unpriceable where any one
     is silent, so naming that one is enough. An ended option (D at or before t0) is named as "no day note of D".
     **Recommended: as said.**
150. **Q.** The terms' tenth number, the earlier families' fallback period, raised to a day by the state scripts; the
     tool's default for a new market a day; a market of more than thirty days refused by the tool unless forced.
     **Recommended: as said.**
151. **The bond.** The family's statement bond for the stater; O3b's premium asked counted whole, no reserve shown;
     back at the fallback close; answered, half to whoever answers and half to the other side's key (the stater may be
     the one that answers, and keeps half). Weighed: the first form's pot at the bond rate (the family's number is what
     every statement of the stater posts); all of it to the other side (nobody else would answer). **Recommended: as
     said.**
152. **What answers it.** A citation of the leg's committee and market at a time at or after t0, its band and spread not
     read; a day note of a day at or after t0; for "no day note of D", D's day note alone. **Recommended: as said.**
153. **The fallback close is `KpfStmtApply`**, the outputs bound when stated: the family's close at every leg's entry,
     no liquidation fee, the end's rules of leasts, small dues and notes. **Recommended: as said.**
154. **Options unwound**, ended or not: `x n` from the writer to the holder, no more than the writer has where it pays;
     what a holder marked stays its own. Weighed: the payoff at the last strike with the premium kept by the writer,
     which ends an unmarked option worthless and was refused (`DESIGN-OPTIONS.md` 2.8, 8). **Recommended: unwound.**
155. **The holding fee** from its clock to t0 + Q, signed, no more than its payer has. The papers said "as last struck";
     a fee is one number both sides agreed and needs no price, and leaving it out pays its payer the silence and Q (500
     bp a day of the notional at the most). **Recommended: paid to t0 + Q.**
156. **`KpfStmtVoid`**: kind 6 read as kinds 2 to 4 (a side's own late statement, most of the bond back), its window
     from the position's dispute period shown, not Q. Weighed: unchanged, a late statement of no price losing its whole
     bond as a stranger's; it lands in 3 to 5 s against a max delay of 10 s, but a queue at the node is no fault of its
     stater's. **Recommended: the line changed.**
157. **Where two sources meet**: before Q only an answer or a void; from Q the first to land; nothing applied is undone;
     a later note changes nothing. **Recommended: as C 3c and D9.**
158. **The members post for it as for a dispute** (K7): t0's signature, else the newest; D's where kept. **Recommended:
     yes, built and run before the scripts go into a library.**
159. **The loops**: answer at once and apply from Q always; state one of its own side only for an exit it waits on,
     after an hour with no price of the market (`--no-price-after`), never to hold off a liquidation of its own side.
     Weighed: off by default (a participant then waits a day longer, by hand, under every silence); after six hours (the
     exit later by five hours under a true silence, against one bond lost where the committee comes back between one and
     six hours). **Recommended: on, an hour.**
160. **The tool's words**: 5.3's sentence at every order and position, with the market's Q. **Recommended: yes.**
161. **The library**: a new library of 89 names at 9 KAS a copy; a library written before it gets no statement of no
     price. **Recommended: yes.**
162. **The four positions of folder c**: not closed by this design. Recommended: **the founder chooses** between A's
     close at the day at each leg's entry plus 0.5, which B's key lets stand (the same payout as the unwind), and
     leaving them open as the run's record.
163. **Not built with it**: a second committee (C 3c), a fallback day (`DESIGN-OPTIONS.md` 2.8, 8), a statement of no
     price by a stranger, through a ticket or of a called reserve's positions by anyone, a cover. **Recommended: none
     of them.**

## 9. Not known

1. Every byte and stack here: nothing was compiled. The doubt is `KpfBiStateNoPriceBehind`, which carries the outputs of
   five cells; it may want splitting by cell (one entry a script is also the size lever `docs/SIZE-V23.md` names).
2. How soon members post for a statement of no price on a node, and how soon a note of the newest grid time is written.
3. How often a committee that misses a day comes back within Q, which is what an honest statement of "no day note of D"
   risks its bond on.
4. Whether `position close` at the day takes a price given by hand (section 4).
5. Whether a market's participants mark often enough to keep the last strike near: the move K6 gives away is the move
   since it.
6. The node's relay of an answer of about 7.5 kB and of a statement of no price showing six legs.

## 10. For the reviewer: places to attack first

1. **Kind 6 through `KpfStmtApply`**: is there any script of the library, or of a library that shares its copies, that
   opens a change of kind 6 and does something with it this page does not list (section 3.4)?
2. **The outputs bound at stating**: with no dispute of a statement of no price, a wrong output stands. Is each family's
   computation in 3.3 complete (the leasts, the small dues, the vault note, the fee legs' signs, O3a's cap at the
   writer's margin, both behind)?
3. **The leg named**: can a stater name a market nobody will price (a leg of a dead market it merged in on purpose,
   across markets with the mark) and so make any position settle at its last strike?
4. **Q in the period's place**: does anything read the change's period as the position's own (the stater's cooldown,
   `KpfStmtVoid`'s window, a reader of the tool)?
5. **The holder's unwind after marks** (O3b): is "its marks and the premium" a transfer the paper should bound?
6. **The race at Q**: can a side that sees the price turn against it hold the answer back until the fallback close lands
   (the answer is anyone's, so it would have to keep every watcher out for a day)?
7. **The members' duty**: what does a member that serves many markets read and post, and at what cost a day?
