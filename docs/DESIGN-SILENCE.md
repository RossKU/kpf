# Design: the committee's silence, "no price since S", on the live forms (19 December 2026)

Status: BUILT, the sections "As built" (19 December 2026) and "As built, the leftovers" (20 December 2026; the live run
of 7.5 waits). Written as a design on paper
by one protocol designer, from `main` at `b3ccd279` (the library of 86 compiled for size, decisions up to 145 of
`docs/DESIGN-OPTIONS.md`); the sections before "As built" are that paper with its review's amendments.
`docs/PRINCIPLES.md` holds over this page. It is to be read once, whole, before any of it is built. It builds what was
decided and never built for the live forms: option a2 of `docs/DESIGN-COMMITTEE-LIMITS.md` 3a (the fallback close),
with b4 (3b), c3 through a2 (3c) and the review's K6 and K7; `docs/DESIGN-WHOLE.md` 2.5, Part 6 question 5 and
decision 6 of 3 December 2026; `docs/DESIGN-OPTIONS.md` 2.8 item 8 and question 7. Decisions continue the numbering
of `docs/DESIGN-OPTIONS.md` from 146 (section 8).

Reviewed on 19 December 2026 by one reviewer, on paper (S1 to S9, the last section): the body carries the amendments
marked with their finding's id; where the review and the body differ, the review holds.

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
   the position back with the stater's side cooldown written, half the bond to whoever answers, half to the other side,
   where the price cited is of a time from t0 to t0 + 1,800 DAA (`P_PRICE`); a later price, or D's day note, ends it
   with the bond back to the stater less 0.1 KAS to whoever answers **[S1]**.
3. **Q** is the terms' tenth number (`quiet_daa`, `--fallback-daa`, the earlier families' fallback period), held to a
   day at the least by the state scripts. The tool's default for a new market becomes 864,000; a market written with
   the tool's default until now holds 20 (`cmarket.rs` 143), so Q is a day there.
4. **The fallback close is `KpfStmtApply`, unchanged**: after Q anyone applies the outputs the statement bound. The
   state script computes them when it is stated, as the family's close at every leg's entry with no liquidation fee:
   each side its margin as it stands; a side behind a reserve, the note of its side asking nothing, so the leg leaves
   the reserve at its entries and its floor is freed; tokens back to their side by the vault note; **every option leg
   unwound**, its premium back to its holder less what the holder's marks already took of the option (settled at its
   last strike where that pays the holder more) **[S3]**; a holding fee paid from its clock to t0 + Q (it needs no
   price).
   `KpfStmtDisputePoint` refuses kind 6 as built (line 133). The answers and the mark applies open kinds 2 to 4 alone.
5. **Changed: `KpfStmtVoid` only**, so that a statement of no price landing past its max delay is void as a side's own
   late statement (most of its bond back), not a stranger's.
6. **It is no way to hold a liquidation under a speaking committee**: answered in about 40 s (a price note and a
   citation, `LIVE-26.md`), the stater loses its bond and waits out its side cooldown (2,601 DAA at the reference terms)
   before it states again. Under a silence of a third of the weight, whoever lost since the last strike gains the move
   since it, at most a day's move after the statement: the limit K6 said, said again in section 6.
7. **The members post for statements of no price as for disputes** (K7), always (no flag), t0's signature only within
   1,800 DAA of it **[S1, S5]**; the loops answer them at once, their own too **[S7]**, apply the fallback close after
   Q, and state one only for an exit their side waits on.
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
- **The mask [S8].** A bit a leg says the family's longer leg: 129 bytes under the flag of a holding fee, 138 under
  mark 38; the token leg is the last and 144 under mark 35, never in the mask; any other length is refused.
- **The token leg may be named [S4]**: its bytes 0..66 are its own market's push (`blake2b(push8(18) + ...)`) and the
  committee's, as any leg's, and its row is priced by a citation of that market (`KpfBiAnswerPriceToken` 251).
- **Another ended option is refused [S2].** Where an option leg other than leg k has its D at or before t0, its D must
  be the day asked: an ended leg whose day note stands is dropped first (`KpfBiMergeOption.drop`, anyone's, no other
  price read), one without it is named ("no day note of D", which answers for every ended leg of that day). Ended legs
  of two days, neither with its note, take no statement until one note comes.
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
| a token leg (144 bytes) **[S4]** | a citation of the token's market (its own, `blake2b(push8(18) + ...)`) at or after t0 | as a futures leg's |

- **The citation** is a copy of `KpfPriceCite` spent by `cite` at place 1 of `who`, held to `CITE_SPK` and the
  library's id, its head's committee and market the leg's, its time at or after t0. The band, the spread and the price
  are not read: no price is judged, and that the quorum signed is all the answer asks (decision 152).
- **The day note** is an output under the leg's committee's id whose script holds `blake2b(push8(39) + push(committee)
  + push(market) + push8(day) + push8(p) + push8(spread) + push8(lo) + push8(hi))`, spent by `read` and written again.
- **What it pays.** The position again as the statement bound it (the stater's side cooldown written), holding the
  bond less; half the bond (rounded down) to the key the answer names, the rest to the other side's key. Whoever
  answers may be the other side, an Executor, or the stater itself, which then keeps half (section 6.2).
- **Which answer takes the bond [S1].** The halves above are paid only where the time cited, a citation's t or a day
  note's day, is from t0 to t0 + 1,800 DAA (`P_PRICE`, the wait a disputed price point is given): the committee spoke
  at S, and the statement was false. A later time, or D's day note answering "no day note of D", proves only that the
  silence ended: the position comes back as above, the answer's key is paid 0.1 KAS (`ENDER_PAY`) and the stater the
  rest of its bond.
- **When.** At any time until the fallback close lands. Before Q nothing else spends it; from Q the answer and the
  fallback close race and the first to land holds (decision 157).

### 3.3 The fallback close, family by family

The rule (decisions 153 to 155): **what the family's close would pay at every leg's entry with no liquidation fee**,
with every option leg unwound (its premium `x n` back to its holder, `n` its units now, no more than the writer has
where it pays; less `I`, what the holder's marks took of the option, not below nothing **[S3]**: `I` is the leg's worth
exercised at its entry e, `max(e - K, 0) n` of a call and `max(K - e, 0) n` of a put, at the leg's scale, rounded
down, nothing where it was never marked) and every holding fee leg's fee from its clock to t0 + Q, signed as the
leg's direction says, no more than its payer has where it pays. The end's own rules hold: a due below 0.1 KAS goes to
the other side, a note holds its leasts, the vault note holds its 1 KAS. Call `G` A's gain so computed (the premiums
and the fees; nothing else moves).

| Family (form) | The outputs bound (`outs`) | What a reserve does when its note is applied |
|---|---|---|
| Futures, both in the position, 1 to 6 legs, with fee legs or not (183) | A paid its margin and G, B its margin less G | none |
| Token, both in the position (183, mark 35) | A's due and B's due as above, then the vault note (flag 2) paying every unit to the token side's key | none |
| Options, both in the position, one leg (O1) or several (O2) (183, mark 38) | as futures, G the premiums: a leg A holds (code 3, 5) adds `max(x n - I, 0)` to A **[S3]**, a leg A wrote (4, 6) takes it; ended legs too, all of the day asked **[S2]** | none |
| Futures, one side behind, one leg (249) | the note of the side behind (kind 33) asking the side in the position's gain where the side behind owes it, else holding its least (`BEHIND_LEAST`) **[S8]** and what the side in the position owes; the side in the position paid the rest at its key | `KpfResApplyLeftBilateral`: the leg leaves the row at its entry, its floor freed, the ask paid as any note's |
| Futures, both behind (249) | the note of the side that owes G (B's where G is nothing or more), asking it into the other reserve, holding both leasts | the payers as a close's note: both rows lose the leg at its entry |
| Futures, several legs behind (249, mark 34), fee legs | the note as `KpfBiAnswerCloseLegsBehind` writes it at those numbers | `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral` (the fee's thirty days held leave the basis) |
| Token, one side behind (249, mark 35) | the note of the side behind asking G or nothing, the side in the position's due, the vault note to the token side's key | the reserve's payers, as a close's note of that form |
| O3a: holder behind, writer in the position | the holder's note of no legs bringing `x n` (no more than the writer's margin; the leg's entry stays K, so `I` is nothing) into the holder's reserve; the writer paid the rest at its key | `KpfResApplyLeftBilateral`: coins in, asking nothing |
| O3b: writer behind, holder in the position | the note of the writer's reserve asking `max(x n - I, 0)` **[S3]** for the holder's key; the holder paid its margin (its least and every gain it marked) at its key | `KpfResApplyLeftOptionBilateral`: the option leaves its row at e, its floor paid at once, the rest whole where free, else a claim and the reserve called |

- **At the entries.** A mark or a withdrawal that stood moved each leg's entry to its price and the gain into a margin
  or a reserve; that is the last strike. Nothing between the last strike and the fallback close is priced.
- **An option unwound.** "A silence pays neither side the payoff" (`DESIGN-OPTIONS.md` 2.8, 8): the holder has its
  premium back and the writer is free; what the holder marked out of the option before the silence (O3b's mark, a
  withdrawal of no amount on 183 bytes) stays in its margin as the last strike left it, and the premium paid back is
  that much less, not below nothing **[S3]**: the holder's net is then the greater of nothing (unwound) and the
  option's payoff at its last strike less its premium (settled there), never both the struck payoff and the premium.
  The rule reads `x`, `n`, K, the code and e from the leg (`x n` at the leg's scale, rounded down, as the match counted
  the premium; `n` after any step), so no number comes from outside the position. An option already past its day with
  no day note is unwound the same way.
- **The reserve.** A reserve of the 249 form takes no statement and is not held by a silence: its owner still deposits
  and withdraws what it does not owe at its market's limit (no price is read). A statement of no price holds the leg's
  row and floor in it until the fallback close's note is applied; the note frees them. Futures ask it nothing; O3b asks
  it the premium, which its option floor (5 % of `(K + x) n`, 2.125 KAS a unit at K 42 and x 0.5) covers wherever `x`
  is below a nineteenth of K. A called reserve pays it as any note: its floor at once, a claim for the rest. **[S6]**
  That floor is a call's: a put's is the rate of `ê n` (ê at K at the most, lower once the holder marked it down), and
  the rate is the greater of the maintenance and 5 % (`KpfResApplyLeftOptionBilateral` 187-193). With S3 the ask is
  `max(x n - I, 0)`, which the floor covers wherever x is at most a twentieth of K (a put) or a nineteenth (a call),
  marked or not; without it a put marked deep would ask the whole premium of a floor of `0.05 ê n`.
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

**b4.** A statement of no price has no point to dispute, so it never lapses. Answered by a price of S's time (t0 to
t0 + 1,800 DAA), it is a statement found WRONG: the stater loses its bond, half to whoever answered and half to the
other side (`DESIGN-WHOLE.md` 2.1, row 4). Answered by a later price, or by D's day note, it was true when stated and
the silence ended: its bond comes back less 0.1 KAS to whoever answered **[S1]** (b4's reason, step 2's U2: no bond
lost by an honest stater for a silent committee). Unanswered for Q, its bond comes back. A void costs it what a side's
late statement costs.

**No hold of a liquidation under a speaking committee.** Side B, below its line, states one at t0 before A's
liquidation lands. A's loop asks the members' posts of a time at or after t0, writes the price note and cites it: about
40 s after the statement (m, `LIVE-26.md`: 4.7 s of signatures, 20 s for the note with its block, 11.5 s for the
answer). The position comes back with B's side cooldown at t0 + 2,601 (c); A states its liquidation at once, and B can
state nothing, a statement of no price included, until its cooldown. B has bought about 40 s in every 260 s at the most,
for its bond each time, half of it paid to A; for half its bond where B answers its own first, which ends its own hold
**[S7]**. Today's statements give the same hold for fees (`DESIGN-COMMITTEE-LIMITS.md` 1.3: one life in two); this one
costs the bond. A's answer must cite a time from t0 to t0 + 1,800 to take it **[S1]**: the members' post of t0 or of
the newest grid time, at once, is.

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
| Answer its own **[S7]** | `watch` (always) | the same, at once, by the first price that answers it: of S's time it keeps half where the other side has not answered first; of a later time its bond less 0.1 KAS. Where its own was answered by a price of S's time whose note landed more than 1,800 DAA after t0 (signatures withheld: an aimed silence, K2), it states no more by itself on that market for a day, and says so **[S1]** |
| Apply the fallback close | `apply` (always) | from the statement's landing + Q, either side's loop, the stater's first; write the notes' files |
| Apply the notes to a reserve | the reserve owner's loop, as decision 112 | as a close's notes |
| State one of its own side | `no-price` (on by default) | only for an exit its side waits on: a close its participant asked, an option's close at the day, or a statement of its own whose price point lapsed unanswered; and only after `--no-price-after` (36,000 DAA by default) with no price of that market seen (no note, no member's post, no day note of a time in that span). Never to hold off a liquidation of its own side |
| Say it | every round | the position's statement of no price, what the fallback close pays, the first DAA it can be applied, what answers it |
| Pay and refund | as built | a statement of no price writes the stater's side cooldown, so its tickets end as after any statement of its key; the loop refunds them |

### 5.2 The members (`member run --answer`)

1. **Post for a statement of no price as for a dispute** (K7): read it by the copies of the two state scripts listed
   under the library's id (decision 134), take its committee and market from `said`, and post the kept signature of t0
   where t0 is no more than 1,800 DAA back, else of a later time it signed, the same for every member (any time at or
   after t0 answers it; decision 443) **[S1]**: a member back from an outage posts the silence's end, not its beginning, so its post costs no honest
   stater its bond. This is part of `member run --answer` itself, with no flag to leave it out **[S5]**. While it stands
   alone, once, and out of a share of `--post-max` of its own (decisions 441 and 442, review A24D-4).
2. **For "no day note of D"**, post the kept signature of D where it still holds one (decision 138), as each round does.
3. Nothing more is paid them than now: each answer's copy gains the oracle fee (0.002 KAS) as every operation's.

### 5.3 The tool's words

At `order place`, `buy`, `sell`, a match and `position show`, beside the committee's stake and quorum
(`DESIGN-WHOLE.md` Part 4): "If a third of this committee's weight stops signing this market, either side may state
that no price came since a time. Unanswered for Q (a day here), the position is paid as its last strike left it:
futures at their entries, an option settled at its last strike or its premium back to its holder, whichever pays the
holder more **[S3]**. Whoever lost since the last strike gains by it, so mark often." Where the market's committee has
posted for no statement of no price on chain yet, it adds: "This committee has not yet answered one; until it does, a
false one may stand after Q" **[S5]**. `position no-price` prints the fallback close, the bond, Q and what answers it
before it is sent.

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
  half a bond and its cooldown; this is the race every built answer has (their `ends` pay whoever answers), which
  `DESIGN-WHOLE.md` 2.1, row 4 resolved the other way (the disputer paid) and which no statement of no price can
  follow, having no disputer **[S7]**. So a false statement's hold costs half a bond at the least.
- **A true statement whose silence ends within Q [S1]**: answered by a price of a later time than t0 + 1,800, or by
  D's day note, its stater has its bond back less 0.1 KAS. Without it an outage of a few hours (17 December's) cost
  every honest stater its whole bond to the other side.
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

Section 3.5. A day note written within Q answers "no day note of D" and costs its stater 0.1 KAS of its bond **[S1]**
(the paper said the whole bond: with decision 138 a member back within the day table's thirty days reposts D's kept
signature, so a late day note is what ends most outages, not the rare case); the loop waits an hour after D before
stating it, and then the position closes at the day as built. After the fallback close nothing is undone.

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
4. ~~An ended option with its day note beside a leg of a silent market (an O2 position across markets): the fallback
   close unwinds the option too, where its day note would have paid its payoff.~~ Closed by S2: such a statement is
   refused until the ended leg is dropped at its day note; left, ended legs of two days with no note of either.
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
| `member run --answer` | posts for statements of no price (5.2), always; t0's signature only within 1,800 DAA of it **[S1, S5]**; from its place kept in `--dir`, saying where it is behind (decision 444) |
| `executor run` | 5.1's duties; `--jobs no-price`, `--no-price-after DAA` |
| `registry sync`, the Indexer | read the two state scripts, the answer and `KpfStmtApply` of kind 6: a statement of no price, its end, its fallback close; the Indexer shows "fallback close at the last strike" |

### 7.4 Tests to write

At the engine (`crates/kpf-protocol/tests/auditS1_no_price.rs`):

| What | Shown by |
|---|---|
| Each family's statement taken with its outputs to the sompi (183 futures of one and six legs, a fee leg; 183 token; O1, O2; 249 A behind, B behind, both; several legs behind; a fee leg behind; token behind; O3a; O3b), the bond to the sompi, the stater's cooldown written, Q written, Q's floor read where the terms say 20 | `state_*` |
| Refused: a stranger's key, a ticket, before the stater's cooldown, t0 off the grid, a lock time before t0, a leg not folded to the root, k past the count, `said` not leg k, the day asked not D where D is at or before t0 or not nothing where it is after, an output a sompi off, a bond a sompi less, a period other than Q; the honest forgery taken, so each refusal is of one thing | `state_refused` |
| The answer: a citation of t0 and of a later time taken; one before t0, of another market, another committee or another library refused; a day note of a later day taken; for "no day note of D" D's day note alone; the halves paid and the position back with the cooldown; a change of another kind refused. **[S1]** The halves at t0 + 1,800 and the bond back less 0.1 KAS at t0 + 1,900, and by D's note; each payout a sompi short refused | `answer_*` |
| **[S2, S3, S4]** An O2 position with an ended leg of another day refused, of the day asked taken; a marked call and a marked put (I above and below `x n`) paid `max(x n - I, 0)` on O1, O2 and O3b; the token leg named and answered by its market's citation | `state_*`, `answer_*` |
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
| 4 | the same, the three members signing D (`--post-days`) but their day posts held back past the statement of no price and sent within Q (how, chosen at the run: a past time is never signed anew, so the signer must run at D) | D's note written; the statements answered by it; each stater's bond back less 0.1 KAS **[S1]**; the positions closed at the day as built |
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
     The token leg may be named, its market its own **[S4]**; an ended option leg of another day than the one asked
     refuses the statement (drop it at its note first) **[S2]**. **Recommended: as said.**
150. **Q.** The terms' tenth number, the earlier families' fallback period, raised to a day by the state scripts; the
     tool's default for a new market a day; a market of more than thirty days refused by the tool unless forced.
     **Recommended: as said.**
151. **The bond.** The family's statement bond for the stater; O3b's premium asked counted whole, no reserve shown;
     back at the fallback close; answered by a price of S's time (from t0 to t0 + 1,800 DAA), half to whoever answers
     and half to the other side's key (the stater may be the one that answers, and keeps half); answered by a later
     price or by D's day note, back to the stater less 0.1 KAS to whoever answers **[S1]**. Weighed: the first form's
     pot at the bond rate (the family's number is what every statement of the stater posts); all of it to the other
     side (nobody else would answer); the whole bond lost to any later price, as C 3a wrote it (an honest stater pays
     for the committee's outage, which b4 and step 2's U2 refused). **Recommended: as said.**
152. **What answers it.** A citation of the leg's committee and market at a time at or after t0, its band and spread not
     read; a day note of a day at or after t0; for "no day note of D", D's day note alone. Any of them ends it; only a
     time from t0 to t0 + 1,800 takes the bond (151) **[S1]**. **Recommended: as said.**
153. **The fallback close is `KpfStmtApply`**, the outputs bound when stated: the family's close at every leg's entry,
     no liquidation fee, the end's rules of leasts, small dues and notes. **Recommended: as said.**
154. **Options unwound**, ended or not: `max(x n - I, 0)` from the writer to the holder, `I` what the holder's marks
     took of the option (its worth exercised at its entry), no more than the writer has where it pays; what a holder
     marked stays its own **[S3]**. So an unmarked option is unwound and a marked one settled at its last strike where
     that pays the holder more. Weighed: the payoff at the last strike with the premium kept by the writer, which ends
     an unmarked option worthless and was refused (`DESIGN-OPTIONS.md` 2.8, 8); `x n` whatever was marked, which pays
     the holder the struck payoff and the premium both. **Recommended: unwound, less I.**
155. **The holding fee** from its clock to t0 + Q, signed, no more than its payer has. The papers said "as last struck";
     a fee is one number both sides agreed and needs no price, and leaving it out pays its payer the silence and Q (500
     bp a day of the notional at the most). **Recommended: paid to t0 + Q.**
156. **`KpfStmtVoid`**: kind 6 read as kinds 2 to 4 (a side's own late statement, most of the bond back), its window
     from the position's dispute period shown, not Q. Weighed: unchanged, a late statement of no price losing its whole
     bond as a stranger's; it lands in 3 to 5 s against a max delay of 10 s, but a queue at the node is no fault of its
     stater's. **Recommended: the line changed.**
157. **Where two sources meet**: before Q only an answer or a void; from Q the first to land; nothing applied is undone;
     a later note changes nothing. **Recommended: as C 3c and D9.**
158. **The members post for it as for a dispute** (K7): t0's signature where t0 is within 1,800 DAA, else the newest
     **[S1]**; D's where kept; always, no flag; the tool says where a market's committee has answered none yet **[S5]**.
     **Recommended: yes, built and run before the scripts go into a library.**
159. **The loops**: answer at once and apply from Q always, their own statements too **[S7]**; state one of its own side
     only for an exit it waits on, after an hour with no price of the market (`--no-price-after`), never to hold off a
     liquidation of its own side, and not again by itself on a market for a day after its own there was answered by a
     withheld note of S's time **[S1]**.
     Weighed: off by default (a participant then waits a day longer, by hand, under every silence); after six hours (the
     exit later by five hours under a true silence, against one bond lost where the committee comes back between one and
     six hours). **Recommended: on, an hour.**
160. **The tool's words**: 5.3's sentence at every order and position, with the market's Q (the option's half as S3
     says it; the committee's line of S5). **Recommended: yes.**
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
   risks its bond on. With S1 it risks 0.1 KAS on it, not the bond.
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

## The review of this paper, and what it changes (19 December 2026; one reviewer, on paper; S1 to S9)

**Where this section and the sections above differ, this section holds.** The ids are this review's (not the sort's
"S1" of `docs/DESIGN-SORT-LIVE.md`); the body's amendments carry them in brackets. Nothing was compiled or run.

**Verdict.** What the paper says of the built scripts holds where it matters (the table below, read in the sources).
It is wrong or short of the token leg (S4), of O3b's floor (S6), of the race it cites (S7), of the mask (S8) and of one
size (S9). Of the rule: one high finding, an honest stater losing its whole bond whenever a silence ends within Q,
which decision 138 makes the usual end of a missed day (S1); three medium findings that move value beyond the limit K6
says, or leave a market with no fallback (S2 to S4); and a condition of rollout (S5). No way was found for a false
statement to settle under a speaking committee whose members post, for a bond, an output or a note to be redirected,
or for a replay across positions, legs, markets or libraries: the answer and the apply open the change by its hash,
the citation is held to the library's id and to the leg's committee and market, the day note to the committee's id.

| The paper's claim | Read (m) |
|---|---|
| Kind 6 reaches `KpfStmtApply` (any kind, applied once the period the change binds has passed: 101-115) and `KpfStmtVoid` (any kind: 153-159; the position shown only of kinds 2 to 4: 178-180, 203), and `KpfStmtDisputePoint` refuses it (131-133) | yes |
| No other live script does anything with kind 6 | yes: the answers open a point (tag 11), which only a dispute writes, of kinds 2 to 4, 3 and 4, or 2 and 3; the mark applies take kinds 2 and 3 (`KpfBiApplyWithdrawBehind` 102, `KpfBiApplyWithdrawLegsBehind` 100, `KpfBiApplyWithdrawOptionBehind` hashes `KIND_MARK`); `KpfResSettleBilateral` hashes `i9(2)` (109). `KpfStmtAnswerPrice` admits kind 6 at a point (203) but is of `LEFT_SHARED`, in no live library, and no point of kind 6 can exist |
| The change and the stater's cooldown, `t0 + 2 (max delay + 2 dispute periods) + 1` (`KpfBiState` 343-352, `KpfBiStateBehind` 303-307): t0 + 2,601 | yes |
| No live script reads the terms' 82..90 | yes: `QUIET` (20) of the takes is a constant; `f.slice(82, 90)` of the matches is an order's fee; `cmarket.rs` 143 writes 20 |
| The day note read by the committee's id and its state (`KpfBiAnswerPriceOption` 199-202); the citation's head, its time at 99..108 | yes |
| A close's note on the 249 form (`KpfBiStateBehind` 426, `KpfBiAnswerCloseBehind` 348-427); with both behind, the payer writes the payee's note with the leg whatever it asks, so both rows lose it (`KpfResApplyLeftBilateral` 382-389) | yes |
| A form of 122 bytes refuses an option position (`KpfBiCloseBothBehind` 101-102, `KpfBiHandOverBehind` 141, `KpfOfferTakeBehind` 145) | yes |
| Sizes: `KpfBiState` 2,743, `KpfBiStateBehind` 3,137, `KpfBiAnswerPriceOption` 1,938, `KpfStmtVoid` 1,180, `KpfStmtApply` 1,206 | yes (the manifests) |

| | | What is wrong: the scenario | The smallest fix (amended where) |
|---|---|---|---|
| **S1** | **high** | **An honest stater lost its whole bond whenever the silence ended within Q.** Any price at or after t0 answered it as WRONG (3.2, 151, 152). The members' nodes fail for three hours (17 December's frame limit). A's loop waits on a close and states after an hour (159's default; a bond of 1.2 KAS on margins of 6, 3.15 on P249-W). At hour three the members post the newest grid time and B's loop cites it at once (5.1): A's bond goes to B, half as answerer and half as the other side. For "no day note of D" that is the usual end, not the rare one (6.3): decision 138 keeps D's signature until its post is seen, within thirty days, so a member back within Q reposts it and D's note answers; this page's run (7.5, step 4) would show each holder paying its bond for the members' outage. Aimed (K2): a third withholds, lets the loop state, posts later, and takes one bond an hour for the counterparty while the exit is held. Step 2 refused "the stater paying on a lapse" because "it would punish an honest stater for a silent committee" (C 1.4, U2), and b4 keeps a position's bond where no citation comes: a price of a time after the silence ended proves nothing false of S | Only a time from t0 to t0 + 1,800 DAA (`P_PRICE`; a citation's t, a day note's day) takes the bond, half and half; a later time, or D's note, ends it with the bond back less `ENDER_PAY` (0.1 KAS) to whoever answers. Members post t0's signature only where t0 is within 1,800, else the newest's. The loop answers its own too, and states no more by itself on a market for a day after an answer there by a withheld note of S's time. What it costs: a false statement timed inside a silence shorter than 1,800 DAA, or a false "no day note of D" while D's note stands, holds for 0.1 KAS and fees once a side cooldown (a liquidation is held so for fees today: C 1.3); the bond's deterrence asks an answer within three minutes, where a dispute asks one within one. Amended: 0, 3.2, 3.4, 5.1, 5.2, 6.2, 6.3, 7.3 to 7.5, decisions 151, 152, 158, 159, Not known 3 |
| **S2** | medium | **An ended option whose day note stands was unwound by a statement naming another leg.** An O2 position (183) of a futures leg and a call K 42, x 0.5, 10 units, ended in the money with D's note at 50: the holder is owed 80. The futures market falls silent after D (or the position's other market). The writer states "no price since t0" naming the futures leg; only that market's price answers it; after Q the fallback unwinds the ended call too ("ended legs too", 3.3), and the holder has 5 where the standing note pays 80. 75 move for a silence of another price, beyond "the move since the last strike" (6.6, 4 left it) | The state script refuses a statement where an option leg other than leg k has D at or before t0 and another day than the one asked: one with its note is dropped first (`KpfBiMergeOption.drop`, anyone's, no other price read; the loop drops them), one without is named ("no day note of D", covering every ended leg of that day). Left: ended legs of two days with no note of either. Amended: 3.1, 3.3, 6.6, 149, 7.4 |
| **S3** | medium | **A marked option paid its holder the struck payoff and the premium.** O1, a call K 42, x 0.5, 10 units: at 50 the holder's withdrawal of no amount enters the leg again at 50 and moves 80 into its margin ("its second chain is the leg at the price as its entry", `docs/spec/forms.md`, O1). The committee falls silent; the fallback pays the premium back, 5: the holder nets +80, where a day note at 50 nets +75 and a fall back to 42 nets -5. The same on O2 and on O3b (the holder's mark). The writer pays back a premium on an option it already paid out on, where 2.8, 8 asked that "a silence pays neither side the payoff" | Pay the holder `max(x n - I, 0)`, I the leg's worth exercised at its entry e (`max(e - K, 0) n` of a call, `max(K - e, 0) n` of a put, at its scale, rounded down; nothing where never marked): unwound where unmarked, settled at the last strike where that pays the holder more, all read from the leg. The four of folder c (never marked) are unchanged. Amended: 0, 3.3, 5.3, 154, 160, 7.4 |
| **S4** | medium | **The token leg's market is its own, and it could not be named.** 3.2 said "not named: its market is the futures legs'". The token leg's market is `blake2b(push8(18) + push(token id) + ...)` (`docs/spec/forms.md`, T1) and its row is priced by a citation of that market (`KpfBiAnswerPriceToken` 251). The committee signs the futures market and stops signing the token's (its feed gone): every exit asks the token row's price, and the only statement the paper allows names the futures leg, answered at once for the stater's bond. The position has no fallback while the token's market is silent | Leg k may be the token leg (its 0..66 as any leg's, its 144 bytes in the fold), answered by its market's citation. Amended: 3.1, 3.2, 149, 7.4 |
| **S5** | medium | **A committee whose members do not post for these lets a false one stand after Q.** K7 made the posts a duty and 158 a condition of a library, but a library's positions name any committee and members run their own build. Under a committee that posts for disputes alone (an older `member run`), a statement of no price on its markets is answered by nobody unless a note of that market of a later time happens to stand (a dispute's elsewhere); after Q it pays the stater the move since the last strike while the committee speaks | The posts are part of `member run --answer`, no flag; the tool says at an order, a match and `position show` where the market's committee has posted for no statement of no price on chain. Left: a committee that never takes it, said there. Amended: 0, 5.2, 5.3, 7.3, 158 |
| S6 | low | O3b's floor, "5 % of (K + x) n ... covers wherever x is below a nineteenth of K", is a call's. A put's is the rate of `ê n` (ê at K at the most, lower once the holder marks it down) and the rate is the greater of the maintenance and 5 % (`KpfResApplyLeftOptionBilateral` 187-193). Without S3, a put marked to ê 5 at K 42 asks 0.5 a unit of a floor of 0.25: the rest whole where free, else a claim and the writer's reserve called by an unwind | With S3 the ask is covered wherever x is at most a twentieth of K (a put) or a nineteenth (a call). Amended: 3.3 |
| S7 | low | The stater answering its own keeps half. 6.2 called that "the same race every built answer has (`DESIGN-WHOLE.md` 2.1, row 4)", but row 4 resolved it the other way (the disputer paid: "a liar else has half back by answering its own lie"); the built `ends` pay whoever answers, and a statement of no price has no disputer. So 3.4's hold costs half a bond at the least; and the paper's loop answered the other side's alone, so an honest stater lost all where it could keep half | Said; the loop answers its own too. Amended: 3.4, 5.1, 6.2, 159 |
| S8 | low | "By a mask" picks one of two lengths a leg, and four were said (111, 129, 138, 144); "holding the leasts" with one side behind holds one | The family decides the longer leg (129 under the fee flag, 138 under mark 38); the token leg is the last, 144, under mark 35; any other length refused. Amended: 3.1, 3.3 |
| S9 | low | `KpfBiStateNoPriceBehind` at 2,700 bytes "mine" is below its parts: `KpfBiStateBehind`'s head (of 3,137) and the fold and note of `KpfBiAnswerCloseLegsBehind` (3,311), with the vault note and O3a's and O3b's premiums beside; 3,500 to 4,500 is nearer | Split it by cell where it passes `KpfBiStateLegsBehind`'s 3,323 (futures and tokens; O3a and O3b), as Not known 1 says. The numbers stay marked (e) |

**The places of section 10, answered.**
1. No (the first table).
2. The leasts, the small dues, the vault note (`u` 0: every unit back to its owner), the fee legs' signs, O3a's cap and
   both behind are as the payers and ends take them; what was missing is S2, S3, S4 and S8's wording.
3. A dead market's leg exists only where both sides entered it (a merge by nobody joins positions of the same two keys
   never stated on), and a silent market's leg is what the rule is for. The hole was the ended option beside it (S2).
4. Only `KpfStmtApply` reads the change's period, as meant, and `KpfStmtVoid`'s late window, which decision 156 points
   at the position's own; `KpfStmtDisputePoint` refuses kind 6 before reading it, and no answer reads it. The tool's
   readers (`bwatch`, `bsync`, the Indexer), which print a statement's last time to dispute from its period, print for
   kind 6 the first time to apply and no dispute.
5. Yes: S3.
6. No: the answer is anyone's and a price before Q always ends it. The race's loser was the honest stater (S1).
7. For each statement of no price in its markets, one post (0.002 to 0.004 KAS) and a read of the two state scripts'
   copies by their landings (decision 134), as for a dispute; S5 for a committee that does not.

**Who must be online, and how long** (with the amendments).

| Who | For | How long |
|---|---|---|
| The other side's loop, or an Executor | taking a false statement's bond | an answer citing a time within 1,800 DAA of t0 |
| The same | stopping a false fallback close | within Q (a day and the loop's hour) |
| Members holding the quorum | the posts it is answered from | within 1,800 DAA of t0 (S1, S5) |
| Anyone, the stater's loop first | the fallback close | from Q, no bound |
| The payee's loop or the reserve owner's (decision 112: either) | a note into or out of a reserve | after the fallback close, no bound |

**The decisions.** Changed: 149 (S2, S4), 151 and 152 (S1), 154 (S3), 158 (S1, S5), 159 (S1, S7), 160 (S3, S5), as
amended in section 8. Standing: 146, 147, 148, 150, 153, 155, 156, 157, 161, 162 and 163.

**Ready to build?** Yes, in 7.6's order, once the founder takes 151, 152 and 154 as amended: they change C 3a's bond
for a late price and the literal unwind of `DESIGN-OPTIONS.md` 2.8, 8, both toward what those papers meant. The tests of
7.4 carry the amendments; S5's line goes in with the tool; S9 decides the split when the scripts are compiled.

## As built (19 December 2026)

Built from this page as its review amended it (S1 to S9, every amendment taken), in the order of 7.6's steps 2 and 3;
step 4, the live run, waits (the founder's node is stopped). Decisions 164 to 180 below close what the amended text
left open, each by the smallest safe choice.

### The scripts (the library of 90)

| Script | Bytes (m) | What it does |
|---|---|---|
| `KpfBiStateNoPrice` | 4,446 | the statement of no price on 183 bytes: futures of one to six legs (fee legs of 129), a token leg (mark 35), options of one leg or several (mark 38) |
| `KpfBiStateNoPriceBehind` | 3,509 | the same on 249 bytes: futures of one leg or several (mark 34), fee legs, A behind, B behind, both behind, a token leg behind |
| `KpfBiStateNoPriceOptionBehind` | 1,430 | the same of one option leg on 249 bytes: O3a (the holder behind, a note of no legs) and O3b (the writer behind, its note asking `max(x n - I, 0)`) |
| `KpfBiAnswerNoPrice` | 994 | the answer by a price: a citation of the leg's committee and market at a time at or after t0, or a day note (D's alone where it asks D); halves within `P_PRICE` of t0, else 0.1 KAS and the bond back (S1) |
| `KpfStmtVoid` | 1,204 (+24) | kind 6 read as kinds 2 to 4, its late window the position's own dispute period read in `shown` (decision 156) |

Pinned in `contracts/artifacts/silence/` (`kpf_protocol::silence_artifacts::SILENCE`); a library of the live forms
writes the four after the three of O3b: 90 names, 100 outputs at its genesis (8,879 bytes, 359,969 grams at 11 KAS),
still 9 KAS a copy. A library of 86 or fewer is read and takes no statement of no price (`lib_has_silence`); one with
some of the four, or the four without the eighteen of O1 to O3b, is refused. The deepest stack any of them asked at the
engine: 42 of 244.

### The transactions (m, at the engine, `crates/kpf-protocol/tests/auditS1_no_price.rs`)

| Transaction | Bytes | Compute mass |
|---|---|---|
| A statement of no price, 183, one futures leg | 5,845 | 9,145 |
| The same, six legs, a fee leg among them | 6,419 | 9,819 |
| The same, an option position (O1) | 5,876 | 9,176 |
| The same, a token position | 5,989 | 9,289 |
| A statement of no price, 249, futures, one leg (each cell) | 4,973 | 8,273 |
| The same, two legs, a fee leg | 5,102 | 8,402 |
| The same, O3a or O3b | 2,924 | 6,224 |
| Its answer by a citation | 6,043 | 9,333 |
| Its answer by a day note | 2,523 | 5,813 |
| The fallback close applied (`KpfStmtApply`) | 2,199 to 2,421 | 4,659 to 5,711 |
| A late statement voided | 2,491 | 5,411 |
| O3b's note applied to the writer's reserve (as built) | 4,478 | 7,598 |

The paper's estimates (7.2) were low by the scripts' own bytes: the statement of 183 carries its 4,446.

### What is built

- **The model and builders** (`kpf_protocol::no_price`): a position as the scripts are shown it (`Silent`: the family,
  the base, the terms, every leg's bytes, the moving part), built from each family's model; the day asked and S2's
  refusal; A's gain at the entries (fees to t0 + Q, options unwound less `I`); the fallback close's outputs and the
  bond as the scripts count them; `no_price_state`, `no_price_answer` and their forgers; the file object
  (`NoPriceObj`, `BilateralObj::NoPrice`, tag 40). `KpfStmtApply` and `thin_build::stated_apply` apply kind 6 as
  built; `Statement::void_rule_shown` reads the late window of kind 6 from the position shown.
- **Tests at the engine** (`auditS1_no_price.rs`, 12): every family's statement taken with its outputs equal to the
  family's own close at the entries (a fee's close at t0 + Q; an option's close at K + x), the bond, Q and the stater's
  time; S3 on a call and a put, marked above and below `x n`; S2 refused and taken; the token leg named and answered by
  its own market alone (S4); refusals each of one thing (a stranger, a side's key for the other side, before the
  cooldown, off the grid, a lock time before t0, leg k past the count, `said` not leg k's market or not the other side's
  key, a day asked of a futures leg, a leg not folded to the root, another family or a base on futures, an output, a
  bond or a period a sompi or a DAA off, the position bound without the stater's time); the answer by a citation at t0,
  t0 + 1,800 (halves) and t0 + 1,900 (the bond back less 0.1 KAS), a citation before t0 or of another market refused,
  the other split and a pay a sompi short refused; by D's day note alone for "no day note of D"; a day note of a day
  before t0 refused; `KpfStmtDisputePoint` refusing kind 6; the apply refused a DAA before Q and taken at Q; the void
  late; the race at Q (both stand, one object); a replay on another position's object refused; O3b's note paid by
  `KpfResApplyLeftOptionBilateral` out of the call's floor; the members' reading and post time.
- **The command line** (`nprice_cmds`): `position no-price` of a position of any live family (its file's `bilateral`,
  `option` or `token` field) prints the fallback close, the bond, Q, the first DAA to apply and what answers it, and
  sends with `--force` (decision 166); `statement answer --day-note FILE | --price-note FILE [--rkey KEY]`,
  `statement apply`, `statement void` and `show` of a statement of no price; `statement dispute`, `lapse` and
  `dismiss` refused; the position's file written again by an answer or a void in its family's form; the notes' files
  of the fallback close (a note of this form, O3a's of no legs, O3b's written note, the vault note). `market create
  --fallback-daa` 864,000 by default, above thirty days refused unless `--force`. The words of 5.3 at `order place`
  (both books), `order match` (both), `buy` and `sell`, and `show` of a position. Tests: `no_price_cli.rs`.
- **The loop** (`bwatch_noprice.rs`): each round, every statement of no price of the folder, the other side's or its
  own (S7), is answered at once by a price the folder holds (D's day note where it asks D, a day note of a day from t0,
  a price note of the leg's market from t0, cited at a node), else said with the DAA it applies from, and applied
  from Q; with the job `no-price` (on by default), the holder's own "no day note of D" stated `--no-price-after` DAA
  (36,000) after an option's day with no day note of it in the folder. Tests: `no_price_loop_cli.rs`.
- **The members** (`member run --answer`, no flag): every statement of no price of its committee and market, read from
  the copies of the three state scripts and back along their spends (as a dispute is read, decision 134), asks the
  member's kept signature of t0 where t0 is within 1,800 DAA, else of the newest grid time it keeps, or of D where it
  asks D (`no_price::post_time`).
- **The registry's folder** (`registry sync`): a statement of no price rebuilt from the position it spent and its
  state transaction's arguments (`no_price::stated_in`), its answer's position, its void's, and the note of a side
  behind its fallback close writes.

### Decisions 164 to 180

164. **`said` is 122 bytes**: the paper's 90 and the other side's key, which the state script holds to the position, so
     that the answer pays the other side's half without being shown the position.
165. **On the 249 form the bond counts what the note asks of a reserve not the stater's own, whole**, no reserve shown:
     O3b's rule of 3.1 for every cell (both behind, a fee leg behind). The stater posts more where a fee is large; no
     statement is held by a reserve it does not show.
166. **By hand, `position no-price` sends with `--force` alone.** The tool sees no exit waiting at the command line;
     the loop states one only for its own exits. Without `--force` it prints the fallback close and refuses.
167. **S9's split**: the 249 statement is two scripts, futures and tokens (3,509 bytes, 186 above
     `KpfBiStateLegsBehind`'s 3,323) and an option of one leg (1,430): the library of 90, not 89.
168. **Q's bounds**: the scripts take the terms' 82..90 raised to a day and below the lock-time threshold; the protocol
     holds a market's fallback period to a year (`cmarket::QUIET_MAX`), the tool to thirty days unless forced.
     `CMarket::testnet` (the tests' fixture) keeps 20, whose Q is a day by the scripts' floor; the tool writes 864,000.
169. **`I` and the premium are counted as the rows count an option**: `I` the worth exercised at e, the difference of
     `quoteAt(n, sc, e)` and `quoteAt(n, sc, K)`, a put's the other way, nothing below nothing; the premium
     `quoteAt(n, sc, x)`. Each rounded down as `quoteAt` is.
170. **The answer reads no band or spread**: a citation's time is its head's (99..108), held to the leg's committee and
     market and the library's id; a day note is any input whose script is not the citing copy's, held to the
     committee's id and the note's hash. A citation answers no statement that asks a day.
171. **Where the answer's key funds it, its pay is its change** (no output of 0.1 KAS, 100,000 grams of storage mass),
     as a late void's ender's pay is (`VOID_FOLD_ROOM`).
172. **A dust position takes no statement of no price**: on 183 bytes the pot is a payment at the least, so the fallback
     close writes one; on 249 the position holds its margins, a least a side behind and a vault note's coins.
173. **Both behind is a futures position's alone** in the scripts: a token or an option position of both sides behind
     does not exist, and the state scripts refuse one.
174. **The mask (S8)**: a set bit reads the family's longer leg (129 on futures, 138 on options), the token leg the last
     at 144; bits past the count's legs are refused. The count's flag is not read: the root binds every leg.
175. **The loop writes the note that answers a statement of no price**: decisions 181 and 182 ("As built, the
     leftovers").
176. **The loop states its own for "no day note of D" of an option its key holds** (never for a writer, whose
     liquidation it could hold), **and for a futures exit that waits**: decisions 183 and 184.
177. **The members read back Q and an hour** (900,000 DAA) of the state scripts' copies, so a member back within a
     statement's Q posts for it.
178. **The tool's line of S5 is said at every order, with the count it reads**: decision 185.
179. **The registry rebuilds the objects of a statement of no price** of every family: of the bilateral and option
     fields as built on 19 December; of a token position, decision 187.
180. **`KpfStmtVoid`'s change is three lines, not one**: the shown check and the window read the kind and the shown
     period; nothing else of the script moves. Its 24 bytes more move every older library's pins: a library written
     before it is read only by the tool of its own bytes, as at every change of a shared script.

### Not built, deferred

- The live run of 7.5 (the node stopped); the sizes here are the engine's.
- The four positions of folder `run/w3/o1/c` (decision 162: the founder's choice).
- What "As built, the leftovers" lists as not built.

## As built, the leftovers (20 December 2026)

Built from the list above as it stood on 19 December, with **no script changed**: the library of 90, its bytes and
every pin stand as they were. Decisions 181 to 187 close what the paper and decisions 175 to 179 left open, each by
the smallest safe choice.

| What | Where | Tests |
|---|---|---|
| The loop writes the note that answers a statement of no price asking no day, from the members' prices of the earliest time from t0 at which they reach the quorum, and cites it a round later (181) | `bwatch.rs` (`posts_pass`, `posted_from`, `quorum_from`, `note_sent` shared with `cited_for`, `notes_from`), `bwatch_noprice.rs` (`posts_wanted`, `one`) | `no_price_exits_cli.rs` (`the_loop_writes_the_note_that_answers_a_statement_of_no_price`) |
| D's day note of a statement of "no day note of D": looked for on chain, written from the members' day posts (182) | `bwatch_option.rs` (`notes_wanted`, `notes_found`), `bwatch_noprice.rs` (`days_asked`) | `no_price_loop_cli.rs` (`the_loop_answers_applies_and_states`) |
| The participant's own statement for a futures exit that waits, never while its side is below its line (183) | `bwatch_noprice.rs` (`exits_seen`, `state_exits`, `below_line`), `bwatch.rs` (`price_seen`, the state's `noPriceWaits`) | `no_price_exits_cli.rs` (`the_loop_states_for_an_exit_that_waits`) |
| A day's rest on a market after an aimed silence (184, review S1) | `bwatch_noprice.rs` (`answered`, `resting`), `ncmds.rs` (`note_landed`), the state's `noPriceRest` | the same test (the rest kept in the state) |
| The committee's answers counted at an order, a match and `show` (185, review S5) | `no_price::answered_in`, `posts::no_price_answers_of`, `nprice_cmds::answers_read`, `order_words` | `auditS1_no_price.rs` (`answer_by_citation`, `answer_by_day_note`), `options_indexer_cli.rs`, `no_price_exits_cli.rs` |
| The Indexer's lines and the page's table (186) | `bsync.rs`, `nprice_cmds::stated_line`, `ended_line`, `follow::SILENCE`, `market candles` (`silence.json`), `web/chart/index.html` | `options_indexer_cli.rs` (`the_indexer_keeps_the_committees_silence`) |
| A token position's statement of no price, its position again, its vault note and its note of a side behind, rebuilt by the registry (187) | `no_price::shown_in`, `token_of`, `nprice_cmds::stated_token`, `sync_candidates`, `bsync.rs` | `nprice_cmds::tests` (2), `auditS1_no_price.rs` (`stated`: every family's position read back from its transaction) |

Tests: the engine's 12 of `auditS1_no_price.rs` read every statement's position back from its transaction and every
answer from its own; `kpf-cli`'s unit tests 121, `no_price_exits_cli.rs` 2 (new), `no_price_loop_cli.rs`,
`no_price_cli.rs`, `options_indexer_cli.rs` 3 and `help_cli.rs` pass, and `cargo test --workspace` passes whole.

### Decisions 181 to 187

181. **The note of a statement of no price.** The loop answers one that asks no day by any price note of its folder of
     the leg's committee and market, under the statement's library, of a time at or after t0, the earliest first (no
     longer of t0's first hour alone: members back from an outage post the newest grid time, 5.2). Where none stands, it
     writes one (`KpfPriceWrite`, the funder paying the note's fee and output, as on a dispute's path) from the
     members' prices of the earliest grid time from t0 at which those of the epoch table of that time reach the quorum:
     their posts read at the node from t0 (the keys of every table of the committee the loop holds or follows, read once
     a round while such a statement stands and no note answers it), or the signed prices of `--signed-prices` on
     `--epoch-table`. No band is read (152): the widest window. In the round it writes one it does nothing else of that
     statement, its fallback close neither; a round later the note is cited once it is in a block. Where the folder
     holds a note and the loop has no node, it says so and applies the fallback close from Q as before. Weighed: the
     note of t0 alone (an outage longer than `P_PRICE` then left an honest answer to a hand).
182. **D's day note.** The day a statement of no price asks of an option leg ("no day note of D") is one more day the
     loop looks for on chain (`notes_found`), whoever's position it is. Where one side of the position is a watched key,
     the loop writes that note from the members' day posts where they reach the quorum, `NOTE_LATE` after D, once, with
     job `days` or without, paying the 1 KAS a day note keeps under the committee's id for good, as job `days` does.
     Offline, the loop says it would look for it. Weighed: only with job `days` (an honest answer then waits for a hand
     or for the members' own `--day-notes`).
183. **A futures exit that waits.** With the job `no-price`, the loop keeps an exit as waiting (its state's
     `noPriceWaits`: the position's id, the leg, the side and the statement's t0) where the participant's own key stated
     a close (kind 4) or a liquidation (kind 3) on a futures position of 183 or 249 bytes and its price point is
     disputed: nobody can answer it under a silence, and it lapses (5.1's "a statement of its own whose price point
     lapsed unanswered"; a close disputed is one its participant asked). Once the position stands again, from the
     close's t0 and `--no-price-after`, with no price of that market seen at or after the close's t0 (a price note or a
     day note of the folder, a member's post read this round, a signed price of `--signed-prices`), it states that no
     price came since the grid time just passed, naming that leg. Never where the side stands below its line at the
     newest grid reading of its markets' feeds, each moved against it as the other side would state its liquidation (a
     side behind its reserve is liquidated by no loop of the other's), nor where that reading is missing or older than
     the max delay: unjudged is refused. The wait ends at the statement, at a price seen (the committee speaks: the exit
     is the participant's to state again), or when the position is gone from the folder. A withdrawal or a mark is no
     exit, and none is kept of it.
184. **A day's rest (review S1).** Where the loop answers the participant's own statement of no price as false by a
     citation whose note's accepting chain block (read at the node, `note_landed`) is more than `P_PRICE` after t0, it
     states nothing more by itself on that market for 864,000 DAA (`noPriceRest`), the option holder's statement and an
     exit's alike, and says so each round. Another key's answer of its statement is not read for it: the loop then sees
     only the position again.
185. **The count of S5.** An answer is counted from its own transaction's arguments (`answered_in`: t0, what it says,
     the day note's day). With `--node` (an order of either book, `buy`, `sell`, a match of either book, `show` of a
     position), every copy of `KpfBiAnswerNoPrice` under the library's id is walked back, at most 480 transactions
     a command (`reading::READS_MAX`; older ones left are said), the answers counted of the leg's committee and of its market: a library older than the node
     keeps may be counted short. With no node, an order or a match given `--dir` of a registry's folder counts its
     Indexer's lines; else the line says the tool read no chain. A count above nothing says the members post for these;
     none, that a false statement may stand after Q.
186. **The Indexer's lines.** `DIR/silence.jsonl` of a registry's folder: a line a statement of no price stated (its
     market, committee, t0, the day asked, its side, bond, Q and the DAA its fallback close applies from), answered
     ("false" where the other side is paid the rest of the half, else "ended"), applied ("fallback close at the last
     strike") or voided, each kept under the act of its transaction (a reorganization takes it out, as a trade's).
     `market candles` writes the market's newest two hundred to `silence.json`, and the page shows them in a table.
187. **A token position's silence in the registry.** The registry's folder keeps no token position's file, so a statement
     of no price of a token position is rebuilt from its state transaction alone: the position the copy is shown, read
     back from its arguments (`Stated::on`, `token_of`), its holding the statement's output less its bond. Its answer and
     its void write the token position again as `token_cmds` writes its file; its fallback close writes the vault note
     and, on the 249 form, the note of the side behind. Each is held to its output's script.

### Not built, still

- The live run of 7.5; every size here is the engine's.
- A close the participant wishes for and has not stated: nothing tells the loop of it (183 waits on a statement).
- The loop's reading of another key's answer of its own statement for the day's rest (184).
- A loop that listens is woken for a statement's Q or an exit's wait only by its slow round (`--resync-daa`).
- The registry beyond the silence for token positions: a token position's other statements, its hand-over and its
  merges stay unread there, as before.
- The four positions of folder `run/w3/o1/c` (decision 162).

## As built, after review A24D (24 December 2026)

Review A24D (`docs/audit/REVIEW-A24D-committee.md`) found the scripts right and the loops around them blind. No script and
no pinned artifact changed. What was done under each finding is in that document; the costs below are computed there.

### Decisions 440 to 447

440. **A side's own loop follows a statement of no price** on its position of any family (A24D-1). The three state scripts
     and the answer are among those every loop walks (`WALKED`, fifty-five), the state scripts among the first read; a
     statement of no price on a watched key's position is a watched object (`is_watched`), learnt from the registry's
     folder too; and what a state, an answer, an apply or a void wrote is rebuilt by one reading (`silence_made`),
     whatever the position's family. A position the loop held whose spender it cannot find is still put in `gone/`, and
     the alarm now says that it was spent since the last reading, not before the first.
441. **A member posts for a statement of no price while it stands, and once** (A24D-4). Its output is asked at the node
     each round; one answered, applied or voided is let go. Where the members' posts of one time at or after t0 stand in
     the chain with the quorum's weight, under an epoch table that still stands, nobody posts more for it: whoever answers
     writes the note from those. Where the table was retired before anybody did, the members post again.
442. **Two purses.** Of `--post-max` a day a market, a quarter is for the statements of no price and three quarters for the
     disputes and the days. Neither pays for the other. The journal's lines say which (`for`).
443. **The members' common time.** Past 1,800 DAA after t0 a member posts its signature of the newest multiple of 1,800
     DAA it keeps (of 9,000 past the statement's first hour), not of the newest grid time: members whose rounds differ by
     seconds else post different times, which make no quorum, and each grid time asked another post. A statement nobody
     can answer so asks 113 posts in Q and not 8,640. Once half the purse is spent, a statement in its first 1,800 DAA is
     posted for at the next multiple of 1,800 too: one post answers every statement before it.
444. **A member's place in what it reads** (A24D-5; `reading.rs`). The disputes and the statements of no price are walked
     back from the copies the node lists, 480 transactions a round at the most; what is left is kept in
     `DIR/reading-disputes-MARKET8.json` and `DIR/reading-silence-MARKET8.json` and read first in the next round, of this
     process or the next, the oldest landing first. While anything is left the member says `ALARM: ... BEHIND`, how many
     and how old. The posts and the notes of a committee are walked as before, but a round counts only what it asks the
     node for, so the next goes on past it.
445. **What a user's coins go into is read first** (A24D-6). `order place`, `buy`, `sell` (futures, options, behind a
     reserve) and `reserve open` take the library's genesis (`--lib`, `lib_of`), the registry's (`--registry`) and the
     committee's, which the market's file carries (`checked_market`), or refuse. A user who checked one alone says so:
     `--lib-unchecked` (with an anchor's or a reserve's file), `--registry-unchecked`, `--market-unchecked`; each is
     warned of. A command on a position one already holds (`offer place`, `position exit`) reads no library again: its
     coins stand in it.
446. **Every operation of a transaction is read, each with its own object** (A24D-2, A24D-3). A copy's `who` names its
     object; an output's covenant binding names the input it goes on from. No reader takes the first of anything.
447. **A post is the member's by its signature.** A price of the member's key in a payload anybody else sent is not taken
     for its own (found while closing A24D-4: a coin with a forged post held a member's price back).
