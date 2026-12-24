# The forms the scripts open

A position is always between two participants, side A and side B, and each side keeps its margin in the position
or behind it in a reserve of its own. A reserve is where one side keeps its margin: it is nobody's counterparty by
kind, and no party clears for others (`docs/PRINCIPLES.md`). Three kinds of position stand, and no more (the founder's
decision of 7 December 2026), in two forms: both margins in the position (183 bytes, "A bilateral position" below); and
a switch a side, one side in the position and one behind its own reserve, or both behind their own reserves (249
bytes, `docs/DESIGN-RESERVE-EITHER-SIDE.md` 9.2). The 171-byte family's, in which side A is always the side in the
position and side B always the side behind a reserve ("A reserve-backed position" below), moved to `contracts/legacy/`
on 7 December 2026: its layouts are kept here because the live forms read some of them (a reserve of a bilateral
registry begins with a reserve's 171 bytes, and the shared statement scripts read every form), and no command makes
one of its positions.

What the scripts of `contracts/` read out of an object. The design of the 171-byte family is
`docs/ARCHITECTURE.md` (4b, 6a); this page is the layouts alone.

## An object

An object's script is `KpfObject`. Its redeem script carries the library's id and the hash of
its state. A script of the library opens the state it is shown and holds it to that hash.

`state = blake2b(push(fixed) + moving)`, where `push(x)` is `0x20` and the 32 bytes of `x`.

**Indices the engine refuses** (docs/SIZE-V23.md, decisions 141 and 142). An input's index a script is told is held by
the engine wherever the script reads that input: `OpInputCovenantId`, `OpTxInputScriptSigLen`,
`OpTxInputScriptSigSubstr`, `OpTxInputDaaScore` and `tx.inputs[i]` fail on an index below zero or at or past the
inputs, and that failure fails the transaction as a `require` would. So `KpfObject` holds no range of `l` (it reads
`OpInputCovenantId(l)` at once), and `slotOf` no range of `j` (it reads `OpTxInputScriptSigLen(j)` at once); `l` is
held to another input than the object's own, and `j` to another than the operation's, as before. An index found by
`OpCovInputIdx(id, k)` (the input `k` of the id `id`, in the transaction's order) is an input of that id by the
engine's own reading, or the engine refuses `k`: `KpfOrderMatchBehind` and `KpfOrderMatchBehindOption` find each take
as an input of the library's id (`ta`, `tb`: 1 and 2 after the match's own copy), and `KpfResTakeLeg` and
`KpfResTakeOption` find the side's order as an input of the reserve's id (`jo`: 0 the long's, 1 the short's), with no
range or id of their own to hold. A place of `who` is still eight bytes, and the place `k` of `KpfObject` is still held
to 0, 1 or 2: a place past the 24 bytes would read the age that follows them.

**One script a call** (docs/DESIGN-SPLIT.md). A name of this page is a file of `contracts/`. Where that file has
several entries, or branches that no one transaction runs together, the library holds a script of each (a part), and
the file's own name is no script's. A part takes the arguments written here in the same order, does all the checks of
its source, and refuses what another part takes:

| Source | Its scripts, and the call each takes |
|---|---|
| `KpfOfferPlaceBilateral` | `KpfOfferPlaceOne` (`place`), `KpfOfferPlaceMany` (`placeMany`), `KpfOfferReplaceNotes` (`replace`), `KpfOfferCancelNote` (`cancel`), `KpfOfferRefundNote` (`refund`) |
| `KpfOrderCancel` | `KpfOrderCancelOwner` (`cancel`), `KpfOrderCancelRefund` (`refund`) |
| `KpfStmtDisputePoint` | `KpfStmtDisputeOpen` (`dispute`), `KpfStmtDisputeLapse` (`lapse`), `KpfStmtDisputeDismiss` (`dismiss`) |
| `KpfStmtApply` | `KpfStmtApplyPaid` (every entry after the first a payment), `KpfStmtApplyVault` (the note of a vault among them) |
| `KpfBiState` | `KpfBiStateWithdraw` (kind 2, nothing cut), `KpfBiStateClose` (a close, or a liquidation of the whole), `KpfBiStateCut` (a part, a step, a leg out); through a ticket `KpfBiStateTicketClose` (kind 4), `KpfBiStateTicketCut` (kind 2) |
| `KpfBiStateBehind` | `KpfBiStateMarkBehind` (a mark, a part, a step), `KpfBiStateCloseBehind`; through a ticket `KpfBiStateTicketMarkBehind`, `KpfBiStateTicketCloseBehind` |
| `KpfBiStateLegsBehind` | `KpfBiStateMarkLegsBehind`, `KpfBiStateCloseLegsBehind`; through a ticket `KpfBiStateTicketLegsBehind` |
| `KpfBiStateOption` | `KpfBiStateWithdrawOption` (kind 2, or a step), `KpfBiStateCloseOption`; through a ticket `KpfBiStateTicketOption` (a part, a leg out, a close of one leg) |
| `KpfBiStateOptionBehind` | the holder behind: `KpfBiStateChangeHeldOption` (the writer's withdrawal, a step), `KpfBiStateCloseHeldOption`; the writer behind: `KpfBiStateMarkWrittenOption`, `KpfBiStateCloseWrittenOption` |
| `KpfBiStateNoPrice`, `KpfBiStateNoPriceBehind` | of one leg `KpfBiStateNoPriceOne`, `KpfBiStateNoPriceOneBehind`; of several `KpfBiStateNoPriceLegs`, `KpfBiStateNoPriceLegsBehind` |
| `KpfResApplyLeftBilateral` | `KpfResApplyLeftOneLeg`, `KpfResApplyLeftNoLeg` (a note of no leg: a claim, coins brought) |
| `KpfResApplyLeftManyBilateral` | `KpfResApplyLeftTwoLegs`, `KpfResApplyLeftMoreLegs` |
| `KpfResApplyLeftFeeBilateral` | `KpfResApplyLeftFeeOneLeg`, `KpfResApplyLeftFeeLegs` |
| `KpfBiApplyWithdrawLegsBehind` | `KpfBiApplyWithdrawTwoLegsBehind`, `KpfBiApplyWithdrawMoreLegsBehind` |
| `KpfResWithdrawBilateral` | `KpfResWithdrawOwner` (`withdraw`), `KpfResWithdrawUncall` (`back`) |
| `KpfBiMergeOption` | `KpfBiMergeOptionTwo` (`merge`), `KpfBiMergeOptionDrop` (`drop`) |
| `KpfOrderMatchBehindOption` | `KpfOrderMatchHeldOption` (`match`), `KpfOrderMatchWrittenOption` (`write`) |
| `KpfOrderEndBehind` | `KpfOrderEndFirmBehind` (terms of 201 bytes), `KpfOrderEndFirmOption` (a series' 228) |
| `KpfBiRiskOption`, `KpfBiRiskOptionLegs` | `...Plain` (a withdrawal of nothing cut, a close), `...Cut` (a part, a step), `...Search` (a whole liquidation, what its search finds shown by `proof`), `...All` (the same with every cut tried, `proof` empty) |

## The moving part

171 bytes for a reserve-backed position (legacy: side A is paid as far as its reserve holds) and for a reserve (of
both: a reserve of a bilateral registry begins with these 171 bytes): the 138 of a position, then `push(sid)`.
A number is 8 bytes after `0x08`.

| Bytes | A reserve-backed position | A reserve |
|---|---|---|
| 0..33 | `push(A key)`: side A | `push(A key)`: the owner |
| 33..66 | `push(B key)`: side B, the reserve's owner | 32 zero bytes |
| 66..75 | A's margin: the coins | what the reserve holds |
| 75..84 | B's margin: what the position owes (negative: is owed) | |
| 84..93 | the position cooldown: the time an action at will is next allowed | of a reserve of a bilateral registry: what claims owe it (its time otherwise, which nothing of that form reads) |
| 93..102 | the max delay | the max delay |
| 102..111 | the dispute period | the dispute period |
| 111..120 | the bond rate | |
| 120..129 | A's ask: the count | |
| 129..138 | B's ask: side A's cooldown | |
| 138..171 | `push(sid)`: the reserve that backs it | `push(sid)`: its own id |

### Who states, and the least dispute period (step 1)

`KpfStmtState` reads both from the moving part it is shown (`docs/DESIGN-STEP1-HARDENING.md`):

- **The dispute period** (102..111) of the object stated on is 600 DAA or more (`DISPUTE_MIN`), of every form,
  or no statement is taken. `KpfResOpen` opens no reserve of less. `KpfBackedOpen` holds a position's periods to
  its reserve's id alone, so a position of a shorter period names no reserve that can be opened: it takes no leg and
  no statement, and side A ends it (`KpfBackedCloseEmpty`). A period of nothing is refused at the opening (review
  IR8-3): a reserve of a bilateral registry has one, and `KpfBackedOpenLeg` and `KpfBackedOpenLegOption` refuse such
  a reserve too.
- **The stater** is held to the object's keys. On a reserve, A (1..33) is the owner: a withdrawal (kind 5) is its
  alone; a call (11) is anyone's. On a reserve-backed position, A is the side in the position: its own kinds (7, 8, 12, 13, 14) are A's
  alone; a liquidation (9) and a sale (15) are A's or B's (34..66). `KpfStmtState` is not shown the reserve: B is the
  owner as `KpfBackedOpenLeg` holds it at every entry of a leg (`mv[33..66]` equals the reserve's `[0..33]`), which is
  the owner's key at that time. The kinds below 5 are held to no key here.
- **A call's bond** is no less than a hundredth of A's margin (66..75, what the reserve holds), after the cap of a
  hundred keeper fees: the floor wins.
- **The time** `t0` of every statement `KpfStmtState` takes is a multiple of 100 DAA (`GRID`; review T31, the stop
  settled): the price grid, every time of which the members sign, so that a disputed price is answered by a citation of
  the statement's own time. An entry (`KpfBackedOpenLeg`, kind 10) is not held to it: its time is any up to its coin's
  landing, and the tool states it at the last grid time no later than that.
- **What a statement out of its time and a late dispute lose** (review T31-5; the void's late bilateral rule since 3
  December 2026): `KpfStmtVoid` pays half of a statement's bond (less what its ledger note would have held, back two
  before the last) to whoever ends it at the last output and the other half to the burn script (P2SH of `OP_RETURN`) at
  the output before. A statement of kinds 2 to 4 is ended with the position it binds shown (its last argument, bytes
  that hash to it); shown in 216 bytes, a bilateral position's, one that landed late and no more than twice its max
  delay and two dispute periods after its time burns nothing: whoever ends it has 0.1 KAS at the last output (the
  stake where it is less), the side that did not state (its key read from the bytes shown, A's at 34, B's at 67) a
  quarter of the rest in its margin (A's at 100, B's at 109 of the bytes shown, held to `MARGIN_MAX`), the position
  written again with that margin raised and holding that much more, and the stater the rest of the bond before the
  last. Shown in 282 bytes, a position of 249 bytes (branch par/script), the same, but a side's own stake is the bond
  the position asks of the stating side (twice the greater of the lesser margin and the counter margin asked of that
  side at the bond rate, a note's least at the least: what a statement staked beyond it on what its note asks comes
  back), the stater may be neither side's key (anyone's close, whose whole stake counts), and where the other side is
  behind a reserve or the stater is neither side the quarter is burned (0.1 KAS at the least), the stater paid two
  before the last; `KpfStmtDisputePoint.dismiss`
  pays the stater at the last output, whoever dismissed it two before where a quarter is 0.1 KAS or more, and the
  rest of the disputer's bond to the burn script at the output before the last. No copy keeps anything but its
  fee.

## A bilateral position

Of the build with the feature `bilateral` alone (`docs/DESIGN-BILATERAL-STEP1.md`, `-STEP2.md` and
`docs/DESIGN-STEP2-LEGS.md`): `KpfOrderMatch` writes it, `KpfBiDeposit`, `KpfBiCloseBoth`, `KpfBiState`, `KpfBiAnswerWithdraw`,
`KpfBiAnswerClose`, `KpfBiAnswerPrice`, `KpfBiHandOver`, `KpfBiMerge` (two of them), `KpfBiNet` and `KpfBiOut` (two of them,
of one leg each) open it (each by its type, `byte[183]`). `KpfBiDeposit` writes it again with a margin raised, `KpfBiHandOver` with a key handed over and that side's cooldown
written, a withdrawal applied (`KpfStmtApply`, as `KpfBiAnswerWithdraw` holds it, and `KpfBiState` since review T29-6) with
margins and entries moved, `KpfBiMerge` two of them as one, `KpfBiNet` with two legs offset or combined, and `KpfBiOut`
two of them re-paired (below, "The sort's out"). No
script of the default build's library takes it.

Its moving part is 183 bytes: the 138 of a position (84..93 the position cooldown, as a reserve-backed position
has it), then each side's birth, the count of legs and each side's cooldown. The form is the length:
138, 171, 180 (171 marked for an entry) and 183 are told apart by it and by nothing else.

| Bytes | At | What | The match writes |
|---|---|---|---|
| 0..33 | | `push(A key)`: the long order's owner | |
| 33..66 | | `push(B key)`: the short order's owner | |
| 66..75 | 67 | A's margin | A's share of its order's margin |
| 75..84 | 76 | B's margin | B's share |
| 84..93 | 85 | the position cooldown: the time before which nothing is added to it (`KpfBiDeposit`) | 0 |
| 93..102 | 94 | the max delay (the terms') | from the terms |
| 102..111 | 103 | the dispute period | from the terms |
| 111..120 | 112 | the bond rate | from the terms |
| 120..129 | 121 | A's ask: the counter margin B keeps in a withdrawal | A's counter margin |
| 129..138 | 130 | B's ask: the counter margin A keeps in a withdrawal | B's counter margin |
| 138..147 | 139 | A's birth: 8 bytes after their push (below) | the first 8 bytes of `blake2b(push8(seed) + push8(landing))` of the long order |
| 147..156 | 148 | B's birth, the same | the same of the short order |
| 156..165 | 157 | the count of legs, 1 to 6, and 1,000 more with the mark (below) | 1, or 1,001 where both orders carry the mark |
| 165..174 | 166 | A's side cooldown: before it A states nothing and A's side is handed over to nobody | 0 |
| 174..183 | 175 | B's side cooldown | 0 |

A side's cooldown is written when it states (`KpfBiState`): the statement binds the position with the stater's
side cooldown set to `t0 + 2 (max delay + 2 dispute periods) + 1`, and every end that gives the position back (wrong,
lapsed, void) gives that one. The stater is the side said for a withdrawal (kind 2) and a close (kind 4), the other side
for a liquidation (kind 3). A hand-over of the side (`KpfBiHandOver`) waits for it and writes it again: the later of it and
the position's landing and the max delay (review T29-2), one DAA more where that would change its parity. Only the
side moves its cooldown; an addition moves the position cooldown alone (84..93), which holds no hand-over.

**The parity** (`docs/DESIGN-STEP2-LEGS.md`, the review's L1). `t0` is a multiple of 100, so a stater's side cooldown is odd;
a match writes 0, and a hand-over keeps the parity it finds, so a side's cooldown is even (or nothing) exactly where it
has never stated on the position. `KpfBiMerge` and `KpfBiNet` by nobody's signature take only positions whose sides'
cooldowns are both nothing or even; by one side's key alone (review T32-2), positions where that side's own cooldown is
nothing or even (in both of a merge), the other side's any; both keys' signatures take any. Unless both sign, each
shows an input that landed two max delays after each position it takes that carries a position cooldown (T32-3, T32-9). A merge writes each side's later
cooldown, made odd where either was. The odd cooldown is a bound one DAA later than the rule's: the next statement, of the
grid and no earlier than it, is the same grid time where the rule's time is off the grid and 100 DAA later where it
is on it; a hand-over waits one DAA more.

**The count and the mark.** The count at 157 is `n + 1000 m`: `n` the legs (1 to 6), `m` 1 where every order
behind the position carried the mark (its direction 11 or 12) and 0 otherwise. `KpfOrderMatch` writes `1 + 1000 m`, marked
only where both orders are; `KpfBiMerge` writes the sum of the two counts and the mark (the two marks equal, 0 or
1); `KpfBiNet` the legs left and the mark as it was; a leg out (`KpfBiState`, docs/DESIGN-LEG-OUT.md) the legs less one
and the mark as it was; any other withdrawal, an addition and a hand-over carry it. The readers
(`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiMerge`, `KpfBiNet`) take `count % 1000` and `count / 1000`. No script writes
a mark where none was. Without the mark a position's legs are of one market (each merge by nobody holds the
second's legs to the first's last leg's market).

**The births** (`docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH"; 9 December 2026). The prices promised, which no
script read, are retired; their 18 bytes hold each side's birth, A's at 138..147 and B's at 147..156, the same on both
forms:

- **A match** (`KpfOrderMatch`, `KpfOrderMatchBehind`) writes each side's birth of that side's order: the first 8
  bytes of `blake2b(push8(seed) + push8(landing))`, `seed` the order's twelfth number and `landing` its input's
  `OpTxInputDaaScore`, the landing of the order's own output (a side behind a reserve is born of its own order alike).
  What rests of the order carries that birth as its seed, so no two fills of one order are born alike, at one landing
  or not, and nobody but the owner chooses what goes into the hash.
- **A merge** (`KpfBiMerge`, `KpfBiMergeBehind`, `KpfBiMergeHoldingFee`, `KpfBiMergeHoldingFeeBehind`) hashes nothing:
  each side takes its birth from the position whose time for that side is later, the first's on a tie (the second read
  at its place, 9 bytes on or back where it is turned). Its time is the later of the two, odd where either was, and 2
  more where that side signs (both, for the two holding-fee merges).
- **Every other script copies the 18 bytes**: the nets (`KpfBiNet` and its twins), an addition, a hand-over, an offered
  side taken, a statement (its bound position, its `outs`, a void, an apply, a give-back) and `KpfResTakeLeg`, which is
  shown the moving part the match writes.
- **The sort's out** (`KpfBiOut`) copies too, a side's 9 bytes at a time: R takes X's 9 bytes from P and Y's from Q
  (Y's at the middle's letter in P), and Q' takes Q's 18. R and Q' are twins by descent for Y.
- The two births are written `0x08` and 8 bytes each, as every number of the moving part, but no script reads them as
  numbers: any 8 bytes are a birth.
- **What binds them.** A ticket's `h` binds its side's 9 bytes (build L, `docs/DESIGN-LAYOUT-W3.md` 4.2), and an
  offered side's note binds the moving part with only the margins, the position cooldown and the other side's time
  zeroed, both births with it. So two positions of one stamp (review IR14-2) take no ticket or offer of the other, and a
  ticket that died at a merge taking the other position's birth does not fit a net back to its leg (IR12-9).

**The sort's out** (`KpfBiOut`, `docs/DESIGN-SORT-LIVE.md`, 12.2 and "As built, S1"). It is shown two positions of one
leg each (111 bytes; a fee leg of 129 is no state it is shown), of one terms, one leg head (84 bytes) and bytes 93..120,
each count 1 or 1,001, that share one key K: long in one, short in the other, against two keys X and Y apart. P, the
position re-paired whole, has `u` units and Q, the other, `nq` of them or more. What it writes:

| | R (P's slot) | Q' (Q's slot, where `u < nq`) |
|---|---|---|
| the fixed part | P's: its terms and its leg | Q's, its leg's size `nq - u` |
| at K's letter in P | Y's key, birth and time from Q; Y's margin what R holds beyond X's, at least its piece of Q less `diff` and K's margin in P; Y's ask its piece of its ask of K, rounded up | (K's own letter in Q) K's margin and ask less their pieces |
| at X's letter | X's key, margin, ask, birth and time as in P | (Y's letter in Q) Y's margin and ask less their pieces |
| the position cooldown | the later of both and of each landing and two max delays (as a merge) | the same |
| 93..120 | P's (equal to Q's) | Q's |
| the count | `1 + 1000 m`, `m` 1 where both were marked | Q's |
| both births and times | as above | Q's 18 bytes and both times |

A piece of Q is counted of `u` and `nq` each divided by `nq / 2^31 + 1`: margins rounded down, asks up, and the rest of
each the whole less the piece. `diff` is the middle's locked gain on the `u` units, `quoteAt(u, e_Q) - quoteAt(u, e_P)`
where it is long in P, turned where short. Its rules are `docs/spec/scripts/KpfBiOut.md`.

"At" is where a number's 8 bytes begin. Its fixed part is a reserve-backed position's (below); the match
writes one futures leg, A long. In that leg bytes 33..66 are `push(committee)`, whose prices answer
the leg's.

## An order of a market's one book

One form for every order of a market (`docs/DESIGN-ONE-BOOK.md`), a side in the position or behind a reserve, with a
holding fee or without. `KpfOrderPlace` writes it; `KpfOrderMatch` (two sides in the position), `KpfOrderMatchBehind`
(a side behind), `KpfOrderEndBehind` (the firm end of an order that names a reserve), `KpfResTakeLeg` and
`KpfOrderCancel` open it. Its state is

`blake2b(push8(32) + push(tpl) + push(owner) + push(sid) + push8(direction) + push8(left) + push8(price) + push8(margin) + push8(tip) + push8(counterMargin) + push8(marginCap) + push8(minFill) + push8(expiry) + push8(fee) + push8(first) + push8(seed))`,

where `push8(x)` is `0x08` and the 8 bytes of `x`. The twelve numbers after `sid` are what the matches and the take
are shown of it (108 bytes; the fee at 82, the first landing at 91, the seed at 100). The bilateral order of tag 26
(nine numbers, no `sid`, no fee) of a library written before 8 December 2026 is retired, and so are the order of ten
numbers (no first landing) of a library written before 9 December 2026 and the order of eleven numbers (no seed),
before build BIRTH: no script of this build writes or opens them.

| Field | What |
|---|---|
| `tpl` | the hash of the terms, below |
| `owner` | the key that placed it and signed |
| `sid` | the reserve behind its side, or 32 zero bytes for a side in the position |
| `direction` | 1 long, 2 short, facing a side in the position alone; 21, 22 where the other side may be behind; 10 more with the mark: its position may be merged across markets (the leg's direction stays 1 or 2: 3 and 4 are a leg's option codes) |
| `left` | the units left, 1 to 2,000,000,000 |
| `price` | a long fills at it or below, a short at it or above |
| `margin` | what it brings for the units left, in all |
| `tip` | for whoever moves it (a match, a refund), for the units left |
| `counterMargin` | the counter margin asked of the other side, in basis points of the notional at the match's price; 0 asks the maintenance |
| `marginCap` | the most counter margin its owner is held to, in basis points; below the maintenance, the maintenance |
| `minFill` | the least a match takes of it, unless all that is left |
| `expiry` | the DAA from which anyone refunds it; 0: none, and it can be refunded once it stood 90 days unchanged |
| `fee` | what its side pays the other a day, hundredths of a basis point of the match's price a unit, signed (below zero what it is paid), at most 50,000 in size (500 bp a day; a match writes a unit's fee of the market's limit over 200 at the most, and a fee only on a market whose limit is 10^14 sompi or below): resting (it landed first by its first landing, the long at one DAA score), the fee the match writes, and its `price` the price; crossing, the most it pays. The two orders' numbers sum to nothing or more. 0 resting writes a position of no fee |
| `first` | its first landing: 0 where `KpfOrderPlace` wrote it (the order's own output lands first, and the matches read its landing); what rests of an order after a match carries the landing of the order it is a part of (its own `first` where above zero, else its output's landing), so a part never changes which order rests (review IR20-1). Not below zero |
| `seed` | 8 bytes, any: the owner's where `KpfOrderPlace` wrote it (the tool draws them at random), under the owner's signature; what rests of an order after a match carries, as its seed, its side's birth in that match (`docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH"). No script reads it as a number |

**The firm end of an order that names a reserve** (`KpfOrderEndBehind.end(who, ageb, slotLen, tpl, owner, sid, f,
rshown(203), s, m)`; of a market's book, its terms 201 bytes, and of a series', 228): the order at `who[0]`, its reserve
at `who[1]` (its state shown, of the owner and the id, a dispute period of nothing, written again as it was, the id's one
output), a copy of the take at `who[2]` (written again) and a copy of the match at input `m`, both of the library's id.
No sooner than the order's landing and 1,200 DAA and twice `QUIET` after the reserve, the two copies and this one landed:
the owner's signature at any time from then, anyone from the order's expiry, keeping one min fill's share of the tip.
The match's copy runs its entry `stand(nothing)`: one number, no object named, the copy written again with the fee.

The terms, 201 bytes: the terms (0..90); `push(market)` (90..123), `push(committee)` (123..156),
the scale (at 157) and the price limit (at 166); the max delay (at 175, the terms' at 73), the
dispute period (at 184, 600 DAA at the least since several legs) and the bond rate (at 193). Two orders match only
where both hashed the same 201 bytes, whatever their fees (one book a market: the 210 bytes of a fee book are retired);
a marked and an unmarked order of the same terms match, and the position is unmarked. The leg a match writes is the
terms' 90..174, then the units, 1 (long) and the price; with a fee, its fee a unit a day and its clock (129 bytes).

## A bilateral anchor

An object whose state is `blake2b(push8(28))`. `KpfOrderPlace` spends it and writes it again with an order beside
it; no other script spends one (`KpfBackedOpen`, `KpfResOpen` and `KpfBidPlace` ask `blake2b(push8(7))`). A
bilateral registry is a genesis that writes bilateral anchors and nothing else under its id (`bilateral_registry_check`).

## The note of an offered side

Of the build with the feature `bilateral` alone (`docs/DESIGN-STEP3-OFFERED.md` 2). `KpfOfferPlaceBilateral.place`
writes it through a bilateral anchor, at the first output under the anchor's id, holding its gift and 0.2 KAS
together at the least; its `cancel` and `refund` and `KpfOfferTakeBilateral.take` open it. Its state is

`blake2b(push8(31) + push(h) + push(key) + push8(side) + push8(base) + push8(price) + push8(gift) + push(to) + push8(expiry))`.

No other object's state begins with `push8(31)`.

| Field | What |
|---|---|
| `h` | `blake2b(push(fixed) + m)`: `m` the position's 183 bytes with A's margin (67), B's margin (76), the position cooldown (85) and the other side's cooldown (175 where the side is A, 166 where B) written as zeros, the push bytes kept |
| `key` | the leaver's key; the taking reads the side's key at the side's place of the position and holds the note to it |
| `side` | 1 (A) or 2 (B) |
| `base` | the side's margin when offered: the taking is refused below it |
| `price`, `gift` | what the taker pays the leaver; what the taker keeps of the note's coins |
| `to` | the one key that takes it, or 32 zero bytes for anyone |
| `expiry` | the DAA from which anyone refunds it (soft: the taking does not read it); 0: none, and it can be refunded once it stood 90 days unchanged |

A taking pays the side's key, at the output `outputs.length - 1 - 4 j` (`j` the position's input), the price, the
side's margin above `base` (read before what the taker adds) and the note's coins less the gift. The position goes on
with the newcomer's key at the side's place, the side's margin raised by what the newcomer adds, and the side's
cooldown written as a hand-over writes it.

## A statement on a bilateral position

Of the build with the feature `bilateral` alone (`docs/DESIGN-BILATERAL-STEP2.md` 2). `KpfBiState` writes it. Its
state is a statement's, as `KpfStmtState` writes one:

`blake2b(push8(10) + push(position) + push8(kind) + push8(t0) + push(blake2b(said)) + push(blake2b(outs)) + push8(bond) + push(claimer) + push8(window) + push8(late) + push8(held))`,

where `t0` is a multiple of 100 DAA (the price grid, as `KpfStmtState`'s; review T31), `position` is the position's
state with the stater's side cooldown written, `window` and `late` the position's
dispute period and max delay, and `held` what the position's output held. `bond` is twice the lesser of the two
margins, and no less than twice the counter margin the other side asked of the stater (130 where A states, 121 where B
does), at the position's bond rate, rounded down, and 0.2 KAS at the least (review T29-1: not the pot's, which
either side raises by adding to its own margin; T29-7 and T29-12: not below what the stater agreed to bring); a
dispute posts the same. An offset scales the counter margins down by the share of notional that cancels. A point of it disputed is
`blake2b(push8(11) + push(c0) + push(dkey) + push8(point))` (`KpfStmtDisputePoint`). The kinds are those of a position no
reserve backs, told apart from them by the length of the moving part `position` hashes:

| Kind | What | Stated by | Its first entry | Answered at its end by |
|---|---|---|---|---|
| 2 | a withdrawal of the whole, naming no leg; or a part, the same cutting leg k by u units (below); or a leg out, the same naming leg k of a position of two legs or more and taking it out whole (below) | the side said; a part or a leg out also anyone through the side's exit note | the position as it goes on (flag 0), held when stated to what its end holds it to (review T29-6), the amount to the stater after it (none in a part that takes nothing out) | `KpfBiAnswerWithdraw` |
| 3 | a liquidation: every leg closes, the position ends; or a step, the same naming no leg and cutting leg k by u units (below) | the other side | a payment (flag 1); of a step the position as it goes on (flag 0), held when stated as a part's, then one payment to the stater | `KpfBiAnswerClose`; a step `KpfBiAnswerWithdraw` |
| 4 | a close: the same, no fee | the side said | a payment (flag 1) | `KpfBiAnswerClose` |

`said` is 116 bytes and rows of 112: the side, the amount (the fee of a liquidation) and the leg that closes (0 for a
withdrawal but a leg out, which names its leg k; for an end 1 where the position has one leg, 0, every leg, where it
has several), 8 bytes each; the market of
the leg that closes as a leg has it (84 bytes) and side B's units in it (8), all zero for a withdrawal and an end of
several, but that a part's (a withdrawal's) or a step's (a liquidation's that names no leg) bytes 91..99 are the scale
of the leg it cuts, 100..108 that leg's place k (1 to 6) and 108..116 the cut u; then the rows, one a leg, six at the
most: every state script (`KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`, `KpfBiStateToken`) holds `said` to
`SAID_MAX`, 788 bytes (review IR26-5), so that an end's answer, which carries it, stays under the standard masses.
A row is the price stated (8), A's gain over the legs up to it (8), the notional each side is asked the maintenance
of (8 and 8), what each keeps whole beside it (8 and 8), the
chain of the legs up to it (32) and the same chain with every entry at its price (32). Its rows are answered by
`KpfStmtAnswerRow` (2i - 1) and `KpfBiAnswerPrice` (2i, with a citation). Every end (point 0, both forms) reads the
last row only where its chain is the position's root, and 112 zero bytes otherwise, and a piece, the legs' deepest step,
a mark's amount and a whole's units only of a trace found right so far (review IR25-1, IR25-3): a trace whose last row
carries another chain (one made of a leg of the stater's own, which the stater alone opens) is WRONG at point 0
whatever it says; one whose last row is the position's and whose numbers fail an end is answered at a row the
position's chain opens. `KpfBiAnswerCloseToken` reads its last row so too (review IR26-2), and
`KpfBiAnswerCloseLegsBehind` holds the count to the rows before it reads the legs (review IR26-4). A row is answered
opened by the position's chain that hashes to it, whatever its place (the row after the last row of another chain stands
at another place than its leg's in a trace of more rows than legs: review IR26-4; a token position's token row by the
chain of the other legs and the token leg: review IR26-3).

`outs` is one to four entries of 41 bytes: a flag (0 the position as it goes on, 1 a payment), 32 bytes (a state's
hash, or a key) and the value. An end pays, in this order, A's due, B's due and the liquidator's fee, each where it is
0.1 KAS or more; a side's due below that is added to the other side's first.

**A part** (docs/DESIGN-LAYOUT-W3.md, 3.1, after docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 183 form (P1)"): a
withdrawal whose `said` has units u at 108..116, not nothing, of a position of one to six legs. The cut is written in
row k's second chain: the row's answer (`KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`) holds `0 < u < size` and the
scale at 91..99 to leg k's, and chains leg k as `leg[0..85] + (size - u) + leg[93..103] + price` (a fee leg's tail
after); every other row chains as a statement's. The state scripts hold the scale said to 1 to `SCALE_MAX` and the
cut to above nothing wherever a piece is read (review IR24-1: so that the end's piece at `u - 1` and row k's
`size - u` stay within 64 bits; a scale not the leg's, or a cut past its size, stays row k's to answer). No statement
shows a leg: `KpfBiState` is shown the terms and the root (`form`, 122 bytes), and the position after takes its root
from the last row's second chain. The part is held to
the notional: N the last row's notional (the legs' worth at their prices) and w the piece's (u at row k's price, rounded
down), `w x 10,000 >= N g` (g the tolerance) and w at least 0.2 KAS (review IR19-3). A's ask (121) and B's (130) are
each scaled to `(N - w) / N` rounded up (exact below 2^31; above, both first divided by `N / 2^31 + 1`, N down and
N - w up, held to no more than N's); the other side's margin, after the row's gain, scaled the same, the rest `f` paid
to that side's key, the last entry, where it is 0.1 KAS or more and the position keeps 0.2 KAS (else nothing: review
IR19-2); the rest as a withdrawal writes it, the position holding the amount and `f` less, the stater's time written
(none by a stranger through a note) and the other side's as it is. The amount is nothing or a payment: the entries are
the position, the amount to the stater where it is something, `f` to the other side where it is something.
`KpfBiAnswerWithdraw` is shown the root (32 bytes) and reads the cut from `said`; the side's floor is of the notional
that stays at the rows' prices, its ask scaled; the other side's line is on the whole at those prices, as a
withdrawal's; the outputs with `f` as `KpfBiState` writes them. A stater that is not the side's key is a ticket's part
(below) and must cut.

**A leg out** (docs/DESIGN-LEG-OUT.md): a withdrawal whose `said` names leg k at 16..24 (1 to n) of a position of two to
six legs (`KpfBiState` refuses it of one leg, which leaves by the close, and a leg beyond the count's: review IR23-1),
its head at 24..108 and side B's units in it at 108..116 (below nothing where A is long), as a liquidation of one leg
says them; row k's answer holds them to the leg, counts the leg at its price in the sums and passes it by in the second
chain, so no row answer changes. It is a part whose piece is the whole leg: u the size of the units said, w the leg's
notional at row k's price (its scale at 91..99), both counter margins and the other side's margin scaled to
`(N - w) / N` rounded up, the rest `f` paid as a part's, the stater's floor of the notional that stays, both lines held
(a leg out is WRONG where either side stands below its line on the whole), the amount nothing or a payment; but no piece
least, and the count of the position after one less (`aft.slice(138, 157) + i9(count - 1) + aft.slice(165, 183)`), its
mark and fee flag kept. `KpfBiAnswerWithdraw` answers it as a part, WRONG where it names a leg of a trace of one row, a
leg beyond the rows or below nothing (it then reads no piece), or says no units. A ticket's leg out: the note's k at
16..24, its amount the fee, where a level that keeps nothing fires or the note's time has come; a close through a ticket
is taken only of a position of one leg (the count's legs 1).

**A step** (docs/DESIGN-LAYOUT-W3.md, 2): a liquidation (kind 3) whose `said` names no leg (16..24 nothing) and has
the cut u at 108..116, not nothing, of leg k (100..108) whose scale is at 91..99, stated by the other side's key, of a
position of one to six legs. Its rows and the cut are a part's. `KpfBiState` holds its outputs as a part's but for
three things: no piece least (review IR19-3) holds it; the amount, the fee, and `f`, the stater's margin on the cut, are
one entry to the stater (its key, the other side's) where together 0.1 KAS or more, else no entry is written, the fee
goes into the stater's margin and `f` stays (`f` is the fee's negative in the arithmetic); and the position after has
the stater's time `t0 + max delay + dispute period + 1`, made odd (t0 + 701). Where it does not stand, the bound
position comes back with the stater's time t0 + 2,601, as for every statement. `KpfBiAnswerWithdraw` answers it, told
`kind` 3 (its argument after `moving`; it takes kind 3 only of a cut): the stater the other side's key; the side below
its line on the whole (its due below the maintenance less the tolerance of its notional, with what it keeps whole, each
as `KpfBiAnswerClose` counts them); the fee, the amount, is `fee(w) = min(max(floor(liq w / 10,000), FEE_MIN),
floor(liq N / 10,000))`, w the piece at row k's price, N the greater of the two notionals in the last row, FEE_MIN
1,960,000 sompi (0.0196 KAS); u the least: at u the side's due less `fee(w_u)` is at least the maintenance and the
tolerance of its notional less `w_u`, rounded up, with what it keeps whole, and at u - 1 (with `fee(w_(u-1))`) it is
not; the outputs as `KpfBiState` writes them. The other side's line is not asked. `KpfBiAnswerClose` and
`KpfBiAnswerCloseBehind` `require` that a statement cuts nothing (16..24 names a leg, or 108..116 is nothing), so they
answer no step either way.

**The whole's refusal** (docs/DESIGN-LAYOUT-W3.md, 2.1 and "STEP-LEGS", SL.2). A whole liquidation is WRONG where a step
of any leg restores the side. `KpfBiAnswerClose` of a liquidation is shown `lk` and `mk`, its last two arguments: the
position's legs one after the other, leg i of 129 bytes where bit i of `mk` is set, else 111, folded from 32 zero bytes
to the root (`require`d); a close shows nothing there and 0. `wd` is the most a leg's deepest step is worth, n - 1 of
its n units at its row's price, rounded down, over the legs that have a row, of a trace found right so far (its last
row's chain the root among what that holds). The whole is WRONG where
`floor(liq N / 10,000)` is above FEE_MIN, `wd` is above nothing, and the side's due less `fee(wd)` is at least the
maintenance and the tolerance of its notional less `wd`, rounded up, with what it keeps whole. The test of `wd` alone is
enough: a step of the leg that has it then restores, and a step of any leg that restores by two sompi or more makes it
restore. Its fee is `floor(liq N / 10,000)`, the side's due at the most (R6's fee of the largest leg,
docs/DESIGN-STEP2-LEGS.md 3.5 b, is retired).

**A price point and its note** (build BAND, review IR13-11, `docs/DESIGN-PRICE-BAND.md`). A price (point 2i) is answered
by the citation of a price note of the leg's committee and market at the statement's time (`KpfPriceCite`, its head
below). The note's state is

```
blake2b(push8(29) + push(committee) + push(market) + push8(t0) + push8(p) + push8(spread) + push8(lo) + push8(hi))
```

`p` is the price the note's attest claims, `spread` the committee's, and `[lo, hi]` the band: every price the attest
includes lies in it, `lo` not below zero (`KpfPriceWrite` holds both; the tool writes the least and the most). The
citation's head, 177 bytes of the citing input's signature script: the chain block (0..33), the committee (33..66), the
market (66..99), `t0` (99..108), `p` (108..117), the spread (117..126), the note's owner (126..159), `lo` (159..168),
`hi` (168..177), each a push. `KpfBiAnswerPrice` and its four twins read the spread and the band, not `p`: RIGHT where
the price is within the bounds of every included price (the upper bound built from `lo`, the lower from `hi`), WRONG
where it is beyond them of every one (from `hi` and `lo`), a price between proved neither way by that note
(`docs/spec/scripts/KpfBiAnswerPrice.md`). Two notes of one time may stand; no price is RIGHT by one and WRONG by
another.

## The exit note's `xn` and its `h`

The note of an offered side whose `to` is the exit's mark is a ticket (docs/DESIGN-EXIT-ONE.md 2.1;
docs/DESIGN-LAYOUT-W3.md 4.2). A statement through it (`KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`) shows
it at the third place of `who` and its `xn`:

| Bytes | What |
|---|---|
| 0..8, 8..16 | the low and the high level (nothing: none) |
| 16..24, 24..32 | the time from which anyone closes the whole (`after`, nothing: none), the expiry |
| 32..40 | the fee, the note's gift |
| 40..48 | k, the place of the leg it names on the position stated (1 to 6; not in `h`) |
| 48..56, 56..64 | keepLo and keepHi: the units of leg k each level leaves; nothing, the whole |
| 64..96 | the chain before leg k (32 zero bytes for leg 1), opened against row k's first chain |
| 96.. | leg k (111 bytes, or 129 with a holding fee) |

The note's `h` is

`blake2b(terms(90) + i9(T) [+ push(sid)] + birth(9) + legK[0..84] + legK[93..102] + keepLo + keepHi)`,

T the side's time with its push, sid the reserve behind the side (the 249 form only), `birth` the side's own birth
with its push (A's `moving[138..147]`, B's `moving[147..156]`; the prices promised until build BIRTH), `legK[0..84]`
the leg's market, committee, scale and limit and `legK[93..102]` its direction, with their pushes; the keeps 8 bytes
each (217 bytes hashed on the 183 form, 250 on the 249). The leg is bound by what it is, not by its place, so the
ticket follows it through a merge or a net that moves it. It binds no units, entries, root, margins, counter
margins, the counterparty's key, time, reserve or birth, the position cooldown or a fee leg's clock: a part, a mark or anything the
counterparty does leaves the ticket live; every statement of the side's own key writes T and ends it. The trigger reads
row k's price a (x 10,000): kp nothing of a close (kind 4) and of a leg out (kind 2 whose 16..24 is the note's k:
docs/DESIGN-LEG-OUT.md), of a part (kind 2) leg k's units less `said`'s u, above nothing, `said`'s 100..108 the note's k;
the low level fires where `lo > 0`, `a <= lo (10,000 - g/2)` and keepLo is kp, the high where `hi > 0`, `a >= hi
(10,000 + g/2)` and keepHi is kp, the time where kp is nothing, `after > 0` and `t0 >= after`. A part's and a leg out's
amount is the fee. A level that keeps nothing, and the time, take leg k out of a position of several legs where a leg
out is built (the 183 form; behind a reserve, `KpfBiStateLegsBehind` with one side behind and two to four legs), and a
close through the note is refused there; elsewhere (one leg; both sides behind; five or six legs) they close the whole.
The statement writes the note again (review IR14-1): the fee is paid only at the
apply of what it stated. The note keeps its coins but where the side is behind a reserve on the 249 form: the fee is then
taken of them into the statement, less what the position holds beyond its margins and leasts (decision A24C-F1). A token
position is closed through a ticket only where it has one futures leg (decision A24C-F6).

The note's state does not say k or the keeps. The tool's placement, renewal and replace of a ticket that names a leg
other than 1 or keeps units carry them in the transaction's payload: `kpf ticket 1`, then for each such ticket its note
state (32 bytes) and k, keepLo and keepHi (8 bytes each, little-endian). No script reads it. A reader rebuilds `h` from
them and the position, so a payload that lies makes the ticket fit no position.

## The fixed part

| Object | `fixed` |
|---|---|
| A reserve-backed position | `blake2b(terms(90) + push(root))`. `root` is the chain of its legs, 32 zero bytes with no leg |
| A bilateral position | the same |
| A reserve | `blake2b(terms(90) + push(blake2b(rows)))`. `rows` is four rows of 105 bytes |

A leg is 111 bytes. The chain folds `blake2b(prev + leg)` from 32 zero bytes.

| Bytes of a leg | |
|---|---|
| 0..33 | `push(market)` |
| 33..66 | a 32-byte field; its first 8 bytes are the leg's time. A futures leg of a reserve-backed position then says, 8 bytes each: how long before that time its holding fee is counted from (signed); its holding fee a unit a day, written as a price and signed by the direction (above nothing the long pays the short, below nothing the short pays the long); the fee's end, the DAA score after which it counts no more (nothing where no fee). docs/DESIGN-SWITCHES.md, B.5. An option leg: its expiry, its strike, its premium a unit |
| 66..75 | the scale |
| 75..84 | the price limit |
| 84..93 | the size |
| 93..102 | the direction: 1 long, 2 short, 3 to 6 an option, 7 a token |
| 102..111 | the entry price |

A row of a reserve is 105 bytes: `push(market)`, `push(committee)`, the scale, the price limit,
the reserve owner's net units (side B's, over the positions it backs), the sum of the legs' sizes, and a last number: what the legs were entered at in an
option row; in a futures row the count of its market's dated rows (docs/ARCHITECTURE.md, 17.8j, 2), but in a
reserve of a bilateral registry what its legs were entered at, gross (below). A
reserve's moving part says at 121..129 what its legs were entered at, signed as its side's, and the bound of each
leg whose holding fee its side pays: that fee from the leg's clock to its end (docs/DESIGN-SWITCHES.md, B.5). A
reserve of a bilateral registry holds there as well what it still owes on claims (what it owes less what a call has
paid them), so that the built answer of a call counts it (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A reserve that cannot
pay in full").

## A ledger note

A ledger note is an object whose state is

`blake2b(push8(12) + push(sid) + push8(kind) + head(84) + push8(net) + push8(gross) + push(key) + push8(amount))`.

`head` is a leg's market, committee, scale and price limit as they stand in the leg. For kind 4
it is `push(side B's key)` and nothing more.

| Kind | The ledger note says |
|---|---|
| 1 | a leg entered |
| 2 | a leg left |
| 3 | a deposit |
| 4 | what side A is owed |

Other kinds are named in the script that writes them.

## A position with a switch a side (249 bytes)

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md` (9.2 and its "As built" sections). The moving part is a bilateral
position's 183 bytes and two pushes; "the form is the length", so every script typed 249 refuses 183 and the reverse.

| Bytes | At | What |
|---|---|---|
| 0..66 | | `push(A key)`, `push(B key)`: the long order's owner and the short's (a side behind: its reserve's owner) |
| 66..84 | 67, 76 | A's and B's margins; nothing for a side behind |
| 84..120 | 85, 94, 103, 112 | the position cooldown, the max delay, the dispute period, the bond rate |
| 120..138 | 121, 130 | A's and B's asks: the counter margin each asked of the other (the bond reads it where a side is behind; a statement's bond also takes what its note asks of a reserve not the stater's own, at the bond rate: rebuild B, E2; no more than that reserve holds where the statement shows it: rebuild C, review IR4-5) |
| 138..156 | 139, 148 | A's and B's births, as on the 183 form: `KpfOrderMatchBehind` writes each of its side's order's seed and landing (a side behind too), the merges each side's from the position where its time is later, every other script copies them |
| 156..165 | 157 | the count: `n + 1000 m + 2000 f + 10000 kA + 20000 kB` (below) |
| 165..183 | 166, 175 | A's and B's side cooldowns |
| 183..216 | | `push(sid A)`: the reserve behind side A, or 32 zero bytes where A is in the position |
| 216..249 | | `push(sid B)`: the same for side B |

- **The count**: `n` the legs (1 to 6); `m` 1 where the position carries the mark (every order behind it let it be
  merged across markets: its legs may then be of up to four markets of one committee); `f` 1 under the flag of a holding
  fee (a leg of 129 bytes); `kA` (`kB`) 1 where side A's (B's) order took a side behind. Only a match writes `m`; the
  flag stays once a fee leg was there.
- **At least one id is not zero, and the two are not the same.** A side behind keeps no margin; the output holds the
  margins and 1 KAS (`BEHIND_LEAST`) for each side behind, the least its end's note holds.
- **The fixed part**: of one leg `blake2b(terms(90) + push(root))`, as a bilateral position; of several legs
  `blake2b(terms + push(root) + i9(34))`, so that no script of one leg rebuilds a position of several, nor the reverse.
- **The merges** (`KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind`; docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.3 and
  SL.4) show each position by all its legs (`legs1` and `legs2`, of 111 bytes; in the fee twin each of 111 or 129 as
  bit i of `mask1` or `mask2` says), each folded to its root. No leg of the second (turned where it is) is of the market
  (its push, 0..33) and the direction (93..102) of a leg of the first: two legs of one market and one direction take no
  mark, part or step behind a reserve and no net joins them, so they are not merged. Where both sides are behind, both
  sign: a position of several legs there takes no mark or part, so a merge is both sides' own act.
- **A side behind handed over or taken** (`KpfBiHandOverBehind`, `KpfOfferTakeBehind`; branch par/script): its reserve
  is shown, its terms, rows, ledger and moving part (`res`, 750 bytes), at the second place of the hand-over (the
  third of a taking), the id's third output written again as it was. It is not called, owes nothing (76..84) and holds
  (67..75) what its owner's withdrawal keeps: its basis (121..129) and each row's short units worth at its market's
  limit, the side's own legs still among them. What the newcomer pays the leaver beside the transaction is then the
  reserve's free coins.

**An order of tag 32**: the one form of "An order of a market's one book" above (`... + i9(expiry) + i9(fee) + i9(first) + push8(seed)`). `sid`
the reserve behind its side or 32 zero bytes; the direction 1 or 2 (the other side in the position), 21 or 22 (the
other side may be behind), 10 more with the mark; a side behind's margin holds a least for each position it may enter.
Through a bilateral anchor. `tpl` is the hash of the terms (201 bytes); an order whose `sid` names a reserve shows the terms
whole at its placement, which the place hashes (the exposure rule, `docs/RESEARCH-RESERVE-EXPOSURE.md`). A take of such
an order lands no sooner than its landing and 600 DAA (its rest; an output written again rests again) and its reserve's
landing and 20 (the quiet); its expiry is nothing or at least its landing and 1,200; its counter margin at most twice
the floor's rate (`KpfResTakeLeg`).

**A mark (kind 2)** (docs/DESIGN-MARK-LIVE.md, "As built, step 1"): a statement of `KpfBiStateBehind` by the key of the
side said, of a position of one leg, under no flag of a holding fee, with one side behind; `said` as a 183 withdrawal (one
row, no leg named), the amount nothing or 0.1 KAS and up (for a side behind, only a ticket's fee, below); `ns` the side behind and `asked` the
gain of the side in the position where it won, nothing otherwise. Its one output is flag 3: `0x03`, the hash of the
position as it goes on (the leg at the last row's price, the second chain; the margin of the side in the position moved by
its gain and less the amount where it states; the stater's time written) and what it holds, `held` with that gain and less
the amount. `KpfStmtApply` refuses the flag; `KpfBiApplyWithdrawBehind` applies it with the reserve behind (its held and
basis by its side's gain, its row's entries by the leg's, `F` to the leg's new entry), or gives the position back with the
stater's time `t0 + max delay + dispute period + 1`, made odd, at the side whose key and time the statement wrote (none
for a stranger's: docs/DESIGN-LAYOUT-W3.md 2.3); one grid step after it could first be applied, anyone gives it back for
0.1 KAS of the bond. Its argument `kind` (after `moving`) is 2 or 3, and the statement's first entry must be flag 3:
a whole liquidation, whose first entry is a note of flag 0, is neither applied nor given back by it. Its end is answered by
`KpfBiAnswerWithdrawBehind`, told `kind` (2 or 3; its argument after `moving`).

**A step on the 249 form** (docs/DESIGN-LAYOUT-W3.md, 2): a liquidation (kind 3) of the side in the position, one side
behind (cells a and b; cell c has none), stated by the key of the side behind, whose `said` names no leg and has the cut
u of leg 1 at 108..116 and its scale at 91..99. `KpfBiStateBehind` writes it as a part of the side in the position (flag
3, `ns` the side behind, `asked` the side's gain where it won), the amount, the fee, out of the side's margin, any
amount (no least payment: it is paid with the bond), no piece least, and the stater's time in the position after t0 +
701 as on the 183 form. `KpfBiApplyWithdrawBehind` applies it as a part (its argument `kind` 3): the piece out of the
stater's reserve, the side's loss into it, the fee and the bond to the stater; given back where the reserve does not
pass the test or is called, the stater's time t0 + 701. `KpfBiAnswerWithdrawBehind` answers it, told `kind` 3: as on
the 183 form, the side's due its margin and its whole gain, what it keeps whole as the row says, FEE_MIN 3,680,000
sompi (0.0368 KAS). `KpfBiAnswerCloseBehind` of a whole liquidation reads the leg's scale at 91..99 and B's units at
108..116 (the row's answer holds both to the leg), of a trace found right so far (16..24 naming the one leg among what
that holds: review IR25-3), and is WRONG where a step of n - 1 of its n units restores, as `KpfBiAnswerClose`'s
refusal, with FEE_MIN 3,680,000.

**A step of several legs behind a reserve** (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.1): a liquidation (kind 3) of the
side in the position, one side behind (cells a and b), stated by the key of the side behind, of a position of two to
four legs (its fixed part with `i9(34)`), whose `said` names no leg and has the cut u of leg k at 108..116, k at
100..108 and leg k's scale at 91..99. `KpfBiStateLegsBehind` writes it as its mark of several legs that cuts leg k
(below), with the three differences of the step of one leg: any amount (the fee, paid with the bond), no piece least, and
the stater's time in the position after t0 + 701. `KpfBiAnswerWithdrawBehind` answers it, told `kind` 3, as the step of
one leg: leg k's price from row k, N and the side's notional and what it keeps whole from the last row.
`KpfBiApplyWithdrawLegsBehind` applies it (its argument `kind` 3, the first entry flag 3) as a part of the side in the
position: the piece out of the stater's row of leg k, the fee and the bond to the stater. `KpfBiAnswerCloseLegsBehind`
`require`s that a liquidation cuts nothing (it answers no step) and answers a close that cuts WRONG (none is stated since review A24A-3). Of a liquidation of
two to four legs it is shown `lk` and `mk`, its last two arguments, as `KpfBiAnswerClose` is; the whole is WRONG as
there, with FEE_MIN 3,680,000, only where no two of the legs share a market (their markets' pushes compared, every
pair): the apply holds one leg a row and takes no step of a position whose legs share one, and five or six legs are
never stepped.

**A mark with both sides behind** (docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides behind"; a leg with a holding
fee or without since step 2): stated by a side behind (its key), the amount nothing; `ns` the stater's other side and
`asked` the stater's gain where it won, nothing otherwise; nothing moves in the position (its margins nothing, `held`
as it was in the flag-3 entry). Applied in one transaction by `KpfBiApplyWithdrawBehind` (inputs: 0 the statement, 1 its
copy, 2 the paying reserve, the one whose side's whole gain is below nothing or nothing) beside
`KpfResSettleBilateral` (3 its copy, 4 the receiving reserve, the only object it names; it reads the statement at input
0 and does not name it): outputs 0 the position, 2 the paying reserve, 4 the receiving reserve, the id's three. The
apply holds the companion's address and asks it at the input its argument `t` says, its `who` (byte 0 a push of 24)
naming the id's third input. The companion decides by the position's output: the state the mark names, applied (the
receiving reserve's held by its whole gain, its basis by its gain by the price, its row's entries and `F` to the new
entry; not called and its floors kept, else the apply is refused); any other, given back (written again as it was).

**A part on the 249 form** (docs/DESIGN-LAYOUT-W3.md 3.1 and 4.1, after docs/DESIGN-PORTS-LIVE.md, "As built, parts on
the 249 form (P2)"): a mark whose `said` has units u at 108..116, not nothing, k (100..108) 1 and the leg's scale at
91..99, in every cell, with a holding fee or without. `KpfBiStateBehind` is shown the terms and the root (`form`, 122
bytes; no statement shows a leg); the cut is written in row 1's second chain, which the row's answer holds, and the
position after takes its root from it. The piece is at least the least on the notional (as on the 183 form); both
counter margins are scaled to (N - w) / N rounded up; the amount nothing or a payment (nothing for a side behind; a side behind that
lost may part). Where the stater is behind and the other side in the position, that side's margin is scaled the same and
the rest `f`, where it is 0.1 KAS or more, is a second entry after the flag 3, a payment (flag 1) to its key, which
`KpfBiApplyWithdrawBehind` pays at the output before the stater's when it applies the part (review IR19-2).
`KpfBiAnswerWithdrawBehind` is shown the root (32 bytes) and the rows (one a leg, of up to six): the stater in the
position not below its own line on the whole (a plain mark too: review IR16-1), its floor on the notional that stays at
the rows' prices, its ask scaled; no least gain. **A ticket's part** (docs/DESIGN-LAYOUT-W3.md 4.1): anyone states the
mark through the side's note (`xn` as above), its amount the fee. For a side in the position the position pays it out
of the side's margin; for a side behind, the position pays none of it, and the apply pays it to the stater out of that
side's reserve (`KpfBiApplyWithdrawBehind` where it is the reserve shown, `KpfResSettleBilateral` where it is the
receiving reserve of cell c): its held, its output and its free less the amount, its floors held after it, else the
part is given back and nobody is paid.
`KpfBiApplyWithdrawBehind` and `KpfResSettleBilateral` take the piece out of every reserve behind as a payer takes a leg
out at the new entry: the row's units and gross less u, its entries less the piece's notional (rounded down), the
ledger's gross less u, the basis less the piece's notional (a long's rounded down, a short's up) and its fee's bound
where that reserve pays the fee, `F` less the piece's floor (rounded down, with that bound); the paying reserve's test
counts `F` so, the leg's floor at n - u units. `KpfResWithdrawBilateral` keeps nothing of a reserve's basis where no
row keeps a unit (it owes nothing: the basis is then the sompi a short leg's notional rounded up left there; review
IR19-4).

**A mark of several legs behind a reserve** (docs/DESIGN-LAYOUT-W3.md 3.3 and "As built, build LEGS"): a statement of
`KpfBiStateLegsBehind` of kind 2 on a position of several legs (its fixed part with `i9(34)`), two to four as its
count says, one side behind (`ns`) and the other in the position (cells a and b; with both sides behind no mark of
several legs is stated: not built, the founder's decision 5); `said` 116 bytes and a row a leg, 16..24 nothing; the
amount, `asked`, the bond and the one output as a mark of one leg, the position's fixed part
`blake2b(terms + push(the last row's second chain) + i9(34))`. A part cuts leg k (said's 100..108, 1 to n), its scale at
91..99, u at 108..116; the piece is u at row k's price, N the last row's notional (as on the 183 form). A leg out
(docs/DESIGN-LEG-OUT.md) names leg k at 16..24 and takes it out whole, as on the 183 form (no piece least, the count
one less); of one leg left, the position after's fixed part is `blake2b(terms + push(root))`, without `i9(34)`, and it
goes on under `KpfBiStateBehind`. By the side in the position (any amount up to what is above its floor on what stays),
by the side behind (nothing; through its ticket the fee, out of the ticket's own coins), or by anyone through a
side's ticket where a level that keeps nothing or the time fires. Its end is
`KpfBiAnswerWithdrawBehind` (up to six rows), its rows the shared row answers, its prices `KpfBiAnswerPriceLegsBehind`
(`KpfBiAnswerPriceHoldingFeeBehind` of a fee leg). A ticket's part of leg k is stated through the side's note, as of one
leg. It is applied by `KpfBiApplyWithdrawLegsBehind`, with the reserve behind:

- `apply(who, ageb, slotLen, terms, legs, mask, moving, kind, t0, said, outs, bond, stater, maxDelay, held, rterms, rows,
  gbook, rmoving, r)`: `legs` the position's legs one after the other, each 111 bytes or 129 where bit i of `mask` is
  set (their chain is the root the statement binds); `r` each leg's row of the reserve, two bits a leg, the first leg's
  lowest; no two legs in one row, each row's market and committee, scale and limit its leg's. Kind 2, or 3 with the first
  entry flag 3; one side behind; the reserve that side's, of a bilateral registry. For each leg, its notional at its
  entry `we` and at its row's price `wp` (rounded down); the reserve's side's gain by the prices moves its held and its
  basis, its whole gain (the fees to t0 among it) its held alone; `F` less each leg's floor at its entry (rounded down)
  and more at its price (rounded up), summed, then not below nothing; each row's entries by its leg's move; of leg k the
  piece out as a payer takes a leg out at the new entry (its row's units and gross, its entries, the ledger's gross, the
  basis, its floor and, where this reserve pays the fee, its bound). Of a leg out, k is said's 16..24 and the piece all
  of the leg's units (the cut read as -1 at the entry's start: the leg's size), the second chain passes the leg by,
  and a row the leg leaves with no unit is written as the empty row, its entries nothing, as a payer leaves it; a row
  that keeps a unit keeps its own head (review IR23-2 and IR23-3). Whole where the last row states A's whole gain and
  the second chain of the legs at their new entries (leg k cut), the reserve is not called and holds what it owes and
  `F` after it: else the position is given back as of one leg. The test, where the
  reserve pays: every row with none of the legs (either side) and the rest of each leg's row on that leg's side, `x`,
  each its net's part of what its legs were entered at rounded up, would ask `x G / (sum we + 1)` of free coins, G the
  reserve's loss by the prices, or beyond the legs' floor its whole loss less the lesser of the fees' bound and the
  floor's part of the entries where larger.
- Given back a grid step after its first time by `KpfBiGiveBackBehind`, below.
- A step of several legs (kind 3, flag 3) is applied as a part of the side in the position, the fee its amount to the
  stater with its bond.
- Outputs: 0 the position, 1 the copy, 2 the reserve; a part of the side behind pays the side in the position its margin
  on the cut units at the output before the stater's; the stater its amount and bond at the last.

**The give-back of a mark that stood** (`KpfBiGiveBackBehind.back(who, ageb, slotLen, fixed(32), moving(249), kind, t0,
arg(32), outs, bond, stater, maxDelay, held, ender)`), of the three forms of a mark behind a reserve (one leg, several,
an option's): one grid step (100 DAA) after it could first be applied, anyone writes the position again as the mark
binds it, its stater's side's time written, `ender` paid 0.1 KAS of the bond and the stater the rest. `fixed` is the
position's fixed part's hash and `arg` the hash of what was said: it reads nothing of the legs, and no reserve is shown.

**A note of kind 33**: `blake2b(i9(12) + push(sid) + i9(33) + push(root) + i9(side) + push(payee) + push(key) +
i9(asked))`. `root` the chain of the legs it takes out (each leg of 111 bytes, or 129 with a fee); with no leg, 32 zero bytes for
coins brought to a reserve, and for a claim (rebuild D) its floor (the floors of the legs whose note wrote it), 1 where
it is counted whole, the reserve's call count at its writing, each 8 bytes, and 8 zero bytes (`KpfResCallPayBilateral`
holds a claim's root, and the counter claim's of a sweep by age, to bytes 9..16 and 24..32 of nothing, which a chain of
legs is once in 2^120: review IR8); `side` 1 or 2, the side the reserve backs (0 with no leg); `payee` 32
zero bytes (`asked` is paid to `key`) or the reserve `asked` is paid into; `key` the key paid, or the key a claim is to,
or 32 zero bytes where what it asks is owed to this reserve by another reserve's payer. A claim's `side` holds what a
call has paid of it. What the note's output holds beyond the applier's 0.2 KAS (and beyond a side's least where a
reserve is paid) goes into the reserve.

**A reserve of a bilateral registry**: a reserve's 171 bytes, 420 bytes of rows and 69 of ledger, opened by
`KpfResOpenBilateral` with a dispute period of nothing (nothing is stated on it: it is called by the note it cannot
pay). Where this form reads it otherwise than the 171 family:

| Bytes | At | What |
|---|---|---|
| 84..93 | 85 | what claims owe this reserve (in the 171 family, its time): counted up by a payer that takes a winner's legs out with something still owed to it, down by a share paid in (below nothing where the coins come first); read by the sweep of a called reserve's claims alone (the owner's withdrawal does not read it, and no signature writes it: rebuild B, review IR1-1) |
| 121..129 | 121 | the basis, of three uses: what its legs were entered at (a long leg above nothing, a short below; a short leg leaves rounded up), thirty days of every holding fee it pays, and what it still owes on claims (what they ask less what was paid them and what they wrote off) |
| 130..138 | 130 | the call: nothing where not called; 1 from the call on, then, once anyone took the first step of `KpfResWithdrawBilateral.back`, when the called reserve's output landed, in DAA (decision 381). The 1 is written, where it was nothing, by the payer whose note asks more than the reserve holds free of its claims, or, of one leg, whose own move asks more of the rest of its row on that side than the reserve then holds free (rebuild C, E4 (4b)); nothing again by the last claim paid or ended, or by `back`. A take, the take of a hand-over, the withdrawal and the hand-over or taking of a side behind it (its reserve shown) refuse a called reserve |
| a row's 96..105 | 97 | what the row's legs were entered at, gross (rebuild C, E4 (4a)): a take adds `floor(n x / scale)` of the leg; a payer takes each leaving leg's off, rounded down, not below nothing, and nothing where the row's gross is nothing. The takes' gate reads it for every row but the leg's |
| the ledger's 9..18, 27..36 | 10, 28 | of its 69 bytes: what the call has paid its claims, and what its claims wrote off; both nothing outside a call |
| the ledger's 18..27 | 19 | `F`, the floors of its open legs (rebuild D, `docs/DESIGN-RESERVE-SOUND.md` 4.1): a take adds the leg's (what it was entered at, at the terms' maintenance and 5 % at the least, rounded up, and thirty days of a fee the reserve pays on it); a payer takes each leaving leg's off, rounded down, and writes nothing where no row keeps a unit. What it holds less what it owes covers it at every take; the withdrawal keeps it; `back` asks it beside what is owed |
| the ledger's 36..69 | 37, 45, 61 | `0x20` and four numbers of 8 bytes (rebuild D, 4.4 and 4.5): `Eu`, the floors of the claims of its call not counted whole; `Cr`, the asks of the claims counted whole; nothing; `N`, the count of its calls brought back. The opening writes 32 zero bytes (the root of option rows the 171 family keeps there; this form has none) |

Its rows are four, one market each (market, scale, limit; their net and gross units, what their legs were entered at).
The owner's withdrawal keeps the basis and each row's short units worth at its market's limit. **The takes' gate reads
every row**: what the reserve holds less what it owes covers the leg's row with the leg at its entry (5.5 % of the net,
3.13 % of the gross) and each other row at what its legs were entered at (its net's part `|net| x E / gross`, rounded
up, at 5.5 %, and `E` at 3.13 %, each sum rounded up once), or the leg asks its row no more.

**A call of such a reserve** is a fact, not a statement (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written
again"). A payer applying a note that asks more than the reserve holds free of its claims (`held - owed`, the note's
own coins in), or a note of one leg whose own move asks more of the rest of its row than the reserve then holds free
(the units the row keeps on the leg's side times what the note asks a unit, rounded down: rebuild C, E4 (4b)), pays
nothing, writes the whole ask a claim and the reserve called. While called, every note that asks it is a claim; anyone
closes a position a side of which is behind it (a close of kind 4 of that side, by any key, the reserve shown and
written again, its price judged for whoever states it: review IR4-2); every claim is paid as due, rows open or not (rebuild D), what it asks where it is counted whole, else the same multiple
of its floor as every claim not counted whole (`(W' - Cr) / (Eu + F)`, `W'` what it holds beyond its floors and has paid
them), never more than it asks; a note that calls it, and every note under the call, is paid its legs' floors at once,
the rest a claim; once no row has a unit a part below a note's least ends its claim where nothing is owed to the reserve
and the claim is counted whole, the last not counted whole, or thirty days old with the reserve (a claim to a reserve also at thirty days, where its payee alone owes the reserve: review
IR4-1), and the last claim ends the call. Three or more called reserves that owe each other in a ring stay called while
no claim's part reaches a note's least: what they keep is under a note's least a claim and each claim's own least
(bounded, branch par/script). `KpfResWithdrawBilateral.back` counts every claim of a called reserve whole where it holds its floors and what they are still owed, and uncalls it where no share was paid (decision A24C-F4).
No price is said for a whole reserve; `KpfResStateShortBilateral` and `KpfResCallCloseBehind`, which said one, are in
`contracts/legacy/`.

## A position of both margins with a token leg (step T1)

Design: `docs/DESIGN-TOKEN-LIVE.md` (2, 3 and "As built, T1"); the five scripts' page is
`docs/spec/scripts/KpfBiDepositToken.md`. `KpfBiDepositToken` writes it from a position of 183 bytes with no token leg
and no holding fee; `KpfBiStateToken` states its end, `KpfBiAnswerCloseToken` and `KpfBiAnswerPriceToken` answer it,
and `KpfBiPayVaultNote` pays its vault note. The moving part is the 183 bytes, its count one leg more.

**The fixed part** is `blake2b(push8(35) + terms(90) + push(root))`, the mark first, `root` the chain of the legs with
the token leg last. No script of a position without a token leg opens it: `KpfBiState`'s `form` of any length puts
byte 90 of what it hashes at a push of 32 bytes, where this has the terms' last push of 8.

**The token leg**, 144 bytes, the last leg:

| Bytes | What |
|---|---|
| 0..33 | `push(market)`: `blake2b(push8(18) + push(token id) + push(template hash) + push(extension))` |
| 33..66 | `push(committee)`: the position's (the tool writes its first leg's) |
| 66..75 | the scale, 1 to 10^9 |
| 75..84 | the cap, in the price limit's place: 1 sompi to 10^14 |
| 84..93 | the amount, in the token's units |
| 93..102 | the direction: 71 side A's margin, 72 side B's |
| 102..111 | the haircut h in basis points, in the entry's place: at least the liquidation rate and twice g, below 10,000 |
| 111..144 | `push(V)`: the vault's id |

**A statement on it** (`KpfBiStateToken`, kinds 3 and 4) is shown the terms, the chain of the other legs and the token
leg (`form`, 266 bytes) and `u`. Its trace has a row a leg, the token row last: its price the token's (0 to the cap),
its sums the row before's, both chains the row before's with the token leg appended as it is. `outs` is the end's
payments (A's due, B's due, the fee's coins), then the vault note's entry of flag 2, then an exit's fee where it closes
through the side's exit note; the bond is `KpfBiState`'s and a fifth of what the token counts at its cap.

**The vault** (an object under an id of its own, born by the deposit, holding 1 KAS; the tokens owned by its id in an
output of 1 KAS): `blake2b(push8(12) + push8(37) + push(the registry's id) + push(token id) + push(template hash) +
push8(prefix length) + push8(suffix length) + push(extension) + push8(amount))`.

**The vault note** (under the registry's id, holding 1 KAS, written by the apply of the end):
`blake2b(push8(12) + push8(36) + push(blake2b(32 zero bytes + the token leg)) + push(to) + push8(u) + push(owner))`,
`to` the other side's key, `owner` the token side's, `u` at most the amount.

## A position of one side behind its reserve with a token leg (step T2)

Design: `docs/DESIGN-TOKEN-LIVE.md` (2, 4 and "As built, T2"); the scripts' page is
`docs/spec/scripts/KpfBiDepositToken.md`. `KpfBiDepositTokenBehind` writes it from a position of 249 bytes of one side
behind its reserve, with no token leg and no holding fee, the token the margin of the side in the position (its
reserve's id 32 zero bytes); `KpfBiStateTokenBehind` states its end, `KpfBiAnswerCloseTokenBehind` answers the end and
`KpfBiAnswerPriceToken` every price and the token row; `KpfBiPayVaultNote` pays its vault note;
`KpfBiHandOver` hands its side in the position to a newcomer in the position and `KpfOfferTakeBilateral` takes it from an
offer, the fixed part by its hash (`docs/DESIGN-H3-H4.md`, 2), the key and that side's time written. The moving part is the 249 bytes, its count one leg more. No reserve
is spent by the deposit.

**The fixed part** is the token's mark as on the 183 form, `blake2b(push8(35) + terms(90) + push(root))`, `root` the
chain of the other legs with the token leg last; the deposit opens the position's fixed part of one leg
(`blake2b(terms + push(root))`) or of several (the same and `push8(34)`). The token leg is the 183 form's.

**A statement on it** (`KpfBiStateTokenBehind`, kinds 3 and 4) is shown the `form` of 266 bytes, `ns` (the side
behind) and `asked`, a reserve (its fixed hash and 171 bytes) where it shows one, and `u`. `outs` is two or three
entries: the note of the side behind first (flag 0, kind 33: its reserve's id, the root of the other legs alone, side
`ns`, payee 32 zero bytes, key the side in the position's, `asked`), the due of the side in the position (flag 1)
where there is one, and the vault note (flag 2, holding 1 KAS) last, `to` the key of the side behind (its reserve's
owner). The bond is `KpfBiStateLegsBehind`'s and a fifth of what the token counts at its cap.

## A withdrawal of a position of both margins with a token leg (step T3.1)

Design: `docs/DESIGN-TOKEN-LIVE.md` ("T3 design", T3.1, and "As built, T3"); the scripts' page is
`docs/spec/scripts/KpfBiDepositToken.md`, "A withdrawal". `KpfBiStateTokenWithdraw` states kind 2 of a token position of
183 bytes and `KpfBiAnswerWithdrawToken` answers its point 0; its other points are an end's.

**What it says** is a withdrawal's `said` (116 bytes, a row a leg, the token row last), shown with the `form` of 266
bytes. The leg left out (16..24) is nothing, or the token row's place n: the token leg leaves, stated by the token
side's key, cutting nothing. A part's leg k (100..108) is below n. Its scale is 1 to `SCALE_MAX` and its cut above nothing
(review A24A-3).

**`outs`**, held exactly by the statement: the position as it goes on (flag 0), then the amount to the stater where it
is something, then `f` to the other side's key where a part pays it, then, where the token leg leaves, the vault note
(flag 2, `u` 0, holding 1 KAS). The position as it goes on is the marked one, its root the token row's second chain;
where the token leg leaves, the plain one, `blake2b(terms + push(row n - 1's h))`, its count one leg less, holding the
amount and the vault note's coins less. The bond is `KpfBiStateToken`'s.

## A step of a position of both margins with a token leg (`docs/DESIGN-H3-H4.md`, 3)

`KpfBiStateTokenCut` (the second part of `KpfBiStateTokenWithdraw`) states it, a part of kind 2 too;
`KpfBiAnswerWithdrawToken` answers its point 0, `KpfBiAnswerPriceToken` its token row, `KpfStmtAnswerRow` its futures rows.

**`said`** of kind 3: 16..24 nothing, 91..99 the leg's scale, 100..108 the leg k (1 to the row before the token row),
108..116 the cut, as a part's; and **25..33 the units of the token that go**, 0 to all but one (the first eight bytes of the
market's place, read of no other statement).

**The token row's second chain** has the token leg with those units fewer at 85..93, all else as it was.

**`outs`**, held whole by the statement: the position as it goes on (flag 0), the other side's time `t0 + max delay + dispute
period + 1` made odd; one payment to the other side's key, `f` and the fee's coins, where together 0.1 KAS or more; and
where units go the note of that part of the vault (flag 2, holding 0.2 KAS).

**The note of a part** (under the registry's id):
`blake2b(push8(12) + push8(40) + push(blake2b(32 zero bytes + the token leg as it was)) + push(to) + push8(v))`, `to` the other
side's key. `KpfBiPayVaultPart` (the second part of `KpfBiPayVaultNote`) pays it out of the vault at the leg's own amount: `v`
units to `to`, the vault and its tokens going on with the rest. So a vault's notes are paid in the order they were written.
In a file (`token`): kind 6, the leg (144), the key, the units.

## A position of both margins with an option leg (step O1)

Design: `docs/DESIGN-OPTIONS.md` (2.2 to 2.8 and "As built, O1"). `KpfOrderMatchOption` writes it from two orders of a
series' book; `KpfBiStateOption` states a change of it, `KpfBiAnswerRowOption` answers its option rows (its futures rows
`KpfStmtAnswerRow`), `KpfBiAnswerPriceOption` its prices, `KpfBiAnswerCloseOption` and `KpfBiAnswerWithdrawOption` its
end beside `KpfBiRiskOption`, the companion; `KpfStmtDisputePoint`, `KpfStmtApply` and `KpfStmtVoid` take its statements by
their hash. Pinned in `contracts/artifacts/option/`; the library of the live forms writes them after the token scripts.
The moving part is the 183 bytes of any position of both margins: A the holder (its margin less the premium), B the
writer, the asks at 121 and 130, the count one leg (1,000 more where both orders carry the mark).

**A series**, the orders' terms (228 bytes, their hash the book's template): the market's 201 bytes of terms, then
`push8(code)` (3 a call, 5 a put), `push8(K)` and `push8(D)`, D a day of the market's hour (`D mod 864,000 = 36,000 h`,
h the market id's first eight bytes read as a number, modulo 24).

**The fixed part** is `blake2b(push8(38) + push8(base) + terms(90) + push(root))`, the mark and the bond's base first.
Every push byte of the terms is `0x08`, which the match holds, so no built script that opens a fixed part of any length
opens it.

**The option leg**, 138 bytes: a futures leg's 111 with the direction `code + 8 K` (3 a call A holds, 5 a put A holds;
4 and 6 written by A) and the entry K, then `push8(D)`, `push8(x)` (the premium a unit) and `push8(line)` (0 worthless,
1 exercised; 2 entered again at its day: on a position of both margins every row of an option at or after D writes 2 in
its second chain, and only a leg of line 2 is dropped, decision 216 of `docs/DESIGN-STAKE-CAP.md`).

**A statement on it** (`KpfBiStateOption`) is `KpfBiState`'s, shown `moving`, `base` and the `form` of 122 bytes (the
fixed part rebuilt with the mark and the base): `said` as a bilateral statement's (16..24 at most 1, but of a ticket's
leg out, which names the ticket's leg there), rows of 112 bytes.
An option row's sums: A's gain by its worth exercised at the row's price less at its entry (A's where A holds it); unended,
its worth to its writer's notional and its worth exercised to what its holder keeps whole; ended (`t0` at or after D),
neither. Its second chain is the leg at the price as its entry, a cut's units fewer, its tail (111..138) as it is but the
line, which the holder's own withdrawal may write 0 or 1. The bond counts the base (2.4, 5). A withdrawal's, a part's and
a step's outputs are a bilateral statement's, but N the greater notional of the last row, the base scaled as the counter
margins, the amount nothing with no cut taken, and the payment to the side that does not state read from the last entry,
no more than the proportional. A cut is worth no more than N, and none is of an option's leg by a part (WRONG at its row).

**A ticket on it** (`KpfBiStateTicketOption`; docs/DESIGN-SPLIT.md, decision 277) is a futures position's: its `h` binds the
same bytes of leg k, of 111 or 138. On a position of two legs or more a level that keeps nothing, and the time, take leg k
out: kind 2, 16..24 the leg k, 24..108 its head and 108..116 side B's units in it, the amount the fee, the count one less.
A close (kind 4) through it is taken only where the count is one. On an option's leg there is no level and the time is at D
or after; that leg counts in no notional, so its leaving scales no margin, ask or base and pays the other side nothing.

**The companion's head** (`KpfBiRiskOption`, at the second place of an end's `who`): `push(h)` and ten pushes of 8 bytes,
123 bytes, `h = blake2b(push(position) + push8(kind) + push8(t0) + push(blake2b(said)))`: s's line at the liquidation's
rate and at the line's, o's the same, W of s, of a cut s's line after u and u - 1 and o's after u, `found` (a cut restores
s, of a whole liquidation of one leg) and `fine` (the row's price above nothing); s the side said. It takes a position of
one leg, or none with no row. A companion runs only where the library has two inputs, the other naming it at its second
place (docs/DESIGN-SPLIT.md, decision 280).

**The proof of `found`** (docs/DESIGN-SPLIT.md, 5), the last argument of the companion that checks one (`...Search`);
empty for the others. Where a cut restores s: 32 bytes, four numbers: of one leg the corner (0 to 2, 3 the cut of one
unit, 4 of all but one), the place beside it (-1 to 2) and two of nothing; of several, the leg (from 0), the corner (0 to
4, 5 and 6 those two cuts), the place and one of nothing. Where none does: four weights of 0 to 2^30 a leg, 32 bytes a leg
in the legs' order (any for a leg that has ended or is of one unit), the first two together no more than 2^30.

## A position of options of several legs (step O2)

Design: `docs/DESIGN-OPTIONS.md` (3.4 and "As built, O2"). `KpfBiMergeOption` writes it from two positions of both margins
of the same two keys and terms, one of them at least of options: a futures position's fixed part is the built one,
`blake2b(terms(90) + push(root))`, its legs of 111 bytes. The one position is the first's object, its fixed part marked
with the bases summed; its legs the first's and then the second's, the second's turned where its keys stand the other
way (a futures leg's direction 3 - d, an option's code 3 and 4, 5 and 6 swapped); its count the legs summed (five at the
most) and the mark; the margins summed, the counter margins summed or each the greater where both sign.

**Its merge** (`merge`) is shown `marks` (bit 0 the first is of options, bit 1 the second), and of each position its base,
its legs one after the other and its `shape` (bit i set where leg i is of 138 bytes), and its 183 bytes.

**Its drop** (`drop`) is shown the position the same way, the leg k leaving, and the day note of that option's day (its
price, spread and band), spent beside it by its own `read`: the option a statement at or after its day entered again (its
line 2) at the note's price leaves, the count one less, all else as it was.

**The companion of several legs** (`KpfBiRiskOptionLegs`): the head of `KpfBiRiskOption`, of a position of two to five
legs (its count less the mark), shown the legs and their `shape`. Legs next to each other of one market and committee
are a group priced at one pair of prices; `fine` is also 0 where two unended rows of one market and committee, or two
ended rows of one market and one day, carry two prices. A statement on a position of two legs or more is answered by
`KpfBiAnswerCloseOptionLegs` or `KpfBiAnswerWithdrawOptionLegs` beside it, one on a position of one leg by O1's ends
beside `KpfBiRiskOption`, whatever rows it says (decision 72 of `docs/DESIGN-OPTIONS.md`).

**What the option ends and companions read** (reviews IR24 to IR26 joined to the options, decisions 70 to 75): an end
reads the last row only where its chain is the root (zeros otherwise), and `KpfBiAnswerWithdrawOption` the cut only of a
trace found right so far (`u` times `ok`); a companion reads a row only where the trace has a row a leg and that row
carries its leg's chain (else its price is nothing and `fine` 0), the last row's gain and notionals only where it
carries the root, and a cut (16..24 nothing, 100..116; or of a withdrawal that names a leg, all that leg's units) only of
a withdrawal or a liquidation, never of a close. So a
trace not the position's, or of another count, is WRONG at point 0. `KpfBiStateOption` holds the scale said of a part
or a step to 1 to `SCALE_MAX` and its cut above nothing.

## A position of 249 bytes with an option leg, the holder behind its reserve (step O3a)

Design: `docs/DESIGN-OPTIONS.md` (4.2 and "As built, O3a"). `KpfOrderMatchBehindOption.match` writes it from a holder's
order of a series' book that names its reserve and a writer's that names none; `KpfBiStateOptionBehind` states a change
of it, `KpfBiAnswerCloseOptionBehind` and `KpfBiAnswerWithdrawOptionBehind` answer its end beside `KpfBiRiskOption`; its
rows and prices are O1's (`KpfBiAnswerRowOption`, `KpfBiAnswerPriceOption`, `KpfStmtAnswerRow`), which, with the
companion, take a moving part of 183 or 249 bytes and read its first 183. Pinned in `contracts/artifacts/option3/`.

**The position**: the fixed part of O1, `blake2b(push8(38) + push8(base) + terms(90) + push(root))`, one leg of 138 bytes;
the moving part the 249 bytes of the form, A the holder behind its reserve (`sid A` at 183..216, A's margin nothing), B
the writer in the position (`sid B` 32 zero bytes, its margin its share and the premium), the count `1 + 1000 m`. Its
output holds B's margin and one least (`BEHIND_LEAST`, 1 KAS) for A. The leg is never entered again: its entry stays K.

**The match** shows the series' 228 bytes, the holder's owner, reserve and twelve numbers, the writer's owner and
twelve numbers: the holder's order brings the premium `x n` at the scale and one least out of its margin (what rests of
it keeps a least or more), the writer its share; the asks and the base as O1's; no take, no rest and no quiet.
`KpfOrderEndHeldOption` (`end(who, ageb, slotLen, tpl(228), owner, sid, f, s)`) ends a holder's order (direction 1) that
names a reserve: its owner's signature at any time; anyone from its expiry, keeping one min fill's share of the tip. The
owner is paid at the order's index; nothing of the id is written.

**A statement** (`state(who, ageb, slotLen, moving(249), kind, t0, said, outs, stater, base, form(122), leg, s)`): the
writer's withdrawal (kind 2, one row, no cut, an amount of 0.1 KAS or more): `outs` the position as it is bound, B's
margin less the amount, holding the amount less, then the amount to the stater. A liquidation of the writer by the
holder's key (kind 3): a step (no leg named, the cut u of the leg at 108..116, its scale at 91..99, `leg` the leg shown):
the position with the leg u units fewer at its entry, the asks and the base scaled to `(N - w) / N` rounded up, the
stater's time `t0 + max delay + dispute period + 1` made odd, B's margin less the payment, holding it less, then the
payment to the stater where there is one; a whole liquidation or a close (kind 4, either side's own key): `outs` the note
of A's reserve first (flag 0, kind 33 with no legs, side, payee or key, asking nothing:
`blake2b(i9(12) + push(sid A) + i9(33) + push(32 zero bytes) + i9(0) + push(32 zero bytes) + push(32 zero bytes) +
i9(0))`), holding the least and what B pays, then B's due at its key where it is a payment. The bond is O1's.

**Its ends**: `KpfBiAnswerWithdrawOptionBehind` (`answer(... verdict, leg)`): A's due its gain at the row's price between
nothing and B's margin, B's the rest; a withdrawal keeps the greatest of B's line at the line's rate, W and A's ask, no
more than B's due, B not below its line at the liquidation's rate (A's line not asked); a step's u the least that
restores B after its fee (FEE_MIN 1,960,000), the payment A's due scaled as the cut, `due - ceil(due (N - w) / N)`, and the
fee, where together 0.1 KAS or more. `KpfBiAnswerCloseOptionBehind` (`answer(... verdict, ob)`): a liquidation of B below
its line at the liquidation's rate, its fee the liquidation rate of the greater notional or B's due, WRONG where a cut
restores B and the whole's fee is above FEE_MIN; a close of B at its line at the line's rate, of A unmeasured; the note
holds `BEHIND_LEAST` and A's due and the fee (and B's due below a payment), B paid the rest at its key.

## A position of 249 bytes with an option leg, the writer behind its reserve (step O3b)

Design: `docs/DESIGN-OPTIONS.md` (4.3 and "As built, O3b"). `KpfOrderMatchBehindOption.write` writes it beside
`KpfResTakeOption.take`; `KpfBiStateOptionBehind` states a change of it, its ends are O3a's two (their cell b), its mark is
applied by `KpfBiApplyWithdrawOptionBehind` with the writer's reserve, and its end's note by
`KpfResApplyLeftOptionBilateral`. Pinned in `contracts/artifacts/option3/`.

**The position**: O1's fixed part, one leg of 138 bytes; the moving part the 249 bytes, A the holder in the position (its
margin its share less the premium), B the writer behind its reserve (`sid B` at 216..249, B's margin nothing), `sid A` 32
zero bytes, the count `1 + 1000 m`. Its output holds A's margin and one least for B. The base is A's cap of N_s, the
maintenance at the least.

**The option's row in the writer's reserve**: `push(market) + i9(D) + i9(of) + i9(K)`, `of` 1 calls and 2 puts, then the
leg's scale and limit; its net units a written call's below nothing and a put's above, its gross, and its entries. The
reserve counts the option at its entry held to the strike's side (ê: a call's at K at the least, a put's at K at the
most): the basis below nothing by ê n of a call and above by ê n of a put, the row's entries ê n, F the floor's rate of
(ê + x) n of a call and ê n of a put. So the owner's withdrawal (`KpfResWithdrawBilateral`) keeps of a call the limit less
ê of each unit and of a put ê of each unit: what the option can still owe.

**The match** (`write(who, ageb, slotLen, tpl(228), lk, lf, sk, ssid, sf, n, x, tb)`): the holder's order names no reserve
and faces a side behind (direction 21 or 31), its share holds the premium `x n` at the scale; the writer's names its
reserve and brings one least; the take at input `tb` pays to `TAKE_SPK` (the match's constructor's), the copies and the
reserve each `QUIET` unspent. Under the id: the reserve after its take (its output holding the premium more), the
position, what rests of the holder's order, of the writer's. **The take** (`take(who, ageb, slotLen, tpl(228), rows,
gbook, smoving, seed, moving(249), base, r, jo, of, n, x)`): the reserve not called, of the series' terms and committee
(its id), the writer's order at `jo` placed by its owner naming it, `REST` unspent, its expiry `REST + OPEN` after its
landing at the least, asking the maintenance at the most; the position output the match writes rebuilt from the leg;
the row the series' (or one of no market); the gate (the row at K + x of a call, K of a put; every other row at its
entries) and F with the option's floor covered by what the reserve holds less what it owes, the premium among it.

**The end of a writer's order naming its reserve** is `KpfOrderEndBehind`'s of a series' 228 bytes ("An order of a
market's one book"), beside a copy of `KpfResTakeOption` and one of `KpfOrderMatchBehindOption.write`'s script.

**A statement** (`state(who, ageb, slotLen, moving(249), kind, t0, said, outs, stater, base, form(122), leg, rfixed,
rmoving(171), s)`), `who[1]` the writer's reserve shown (`who[2]` repeats it; both `who[0]` where none), written again
at the id's second output: the holder's mark (kind 2, A's key, one row, no cut, an amount nothing or 0.1 KAS and up),
`outs` one entry of flag 3: `0x03`, the position as it goes on (the root the row's second chain, A's margin its margin
and gain less the amount, A's time written), holding `held` and the gain, less the amount. A close (kind 4) by either
side's own key, or of B's side by any key with B's reserve shown called, `said`'s 16..24 then 1,001 (the called mark);
`outs` the note of B's reserve first, `blake2b(i9(12) + push(sid B) + i9(33) + push(root) + i9(2) + push(32 zero bytes) +
push(A key) + i9(asked))`, asked A's gain where it won, holding the least and A's loss as far as A's margin goes, then
A's due at its key where it is a payment. The bond: O1's, and, where the stater is not B's key, the note's ask no more
than the reserve holds where shown; above the bond's other parts and the position's coins, the reserve is shown.

**Its ends** (O3a's, their cell b): `KpfBiAnswerWithdrawOptionBehind` of the mark: A's due its margin and gain between
nothing and its margin, keeping the greater of its line at the line's rate and B's ask; `KpfBiAnswerCloseOptionBehind` of
a close, measured by nobody, its `said` 16..24 read less the called mark: the note and A's due as above.

**The mark's apply** (`KpfBiApplyWithdrawOptionBehind.apply(who, ageb, slotLen, base, terms, leg(138), moving(249), t0,
said, outs, bond, stater, maxDelay, held, rows, gbook, rmoving, r)`): inputs 0 the statement, 1 the copy, 2 the reserve;
outputs 0 the position, 1 the copy, 2 the reserve, the stater its amount and bond at the last. Applied where the row
states the holder's gain and the leg entered again at its price with the line worthless, the reserve not called,
holding what it owes and F after it (the option's floor at its old ê out, at its new in) and passing the test of its
other rows; its held and basis less the gain, its row's entries by the move of ê n. Else given back with the stater's
time. `KpfBiGiveBackBehind` gives it back one grid step after its first time.

**The note's payer** (`KpfResApplyLeftOptionBilateral.apply(who, ageb, slotLen, terms, rows, gbook, moving, leg(138), r,
key, asked)`): inputs 0 the reserve, 1 the copy, 2 the note; outputs 0 the reserve, 1 the copy, then the claim; the key
paid at the last. The option out of its row at ê (a call's basis rounded up), its floor out rounded down and paid at once,
called or not, as far as the note asks; the whole ask where the reserve, not called, holds it free of its floors and
claims and passes the note's own move over the rows of the option's side, else the rest a claim (as
`KpfResApplyLeftBilateral` writes one) and the reserve called.

## A statement of no price (kind 6)

Design: `docs/DESIGN-SILENCE.md` (3.1 to 3.4 and "As built"). `KpfBiStateNoPrice` (183 bytes), `KpfBiStateNoPriceBehind`
(249 bytes, futures and a token leg) and `KpfBiStateNoPriceOptionBehind` (249 bytes, one option leg) write it;
`KpfBiAnswerNoPrice` ends it by a price, `KpfStmtApply` applies it (its fallback close) once it is Q old,
`KpfStmtVoid` voids it where it landed past its max delay. `KpfStmtDisputePoint` refuses kind 6, and every answer of a
point and every mark's apply open other kinds: none of them takes it.

Its state is a statement's, `blake2b(push8(10) + push(position) + push8(6) + push8(t0) + push(blake2b(said)) +
push(blake2b(outs)) + push8(bond) + push(stater) + push8(Q) + push8(max delay) + push8(held))`: `position` the position
with the stater's side cooldown written (`t0 + 2 (max delay + 2 dispute periods) + 1`, of the position's own dispute
period), Q in the place of the dispute period, the greater of the terms' 82..90 and 864,000.

**What the state scripts are shown**: the moving part, the family (`fam`: 0 futures, 1 a token leg, 2 options, 3 several
futures legs of the 249 form), an option position's base, the terms (90 bytes), every leg one after the other (111
bytes; 129 with a holding fee or 138 an option where bit i of `mask` is set; the token leg the last, 144), folded from
32 zero bytes to the root; the fixed part rebuilt as the family's (`push8(35)` first of a token leg, `push8(38) +
push8(base)` of options, `push8(34)` last of several legs on the 249 form).

**`said`**, 122 bytes: the side (8), the leg k (8), the day asked (8), leg k's `push(market) + push(committee)` (66), the
other side's key (32). The day asked is leg k's D where leg k is an option whose D is at or before t0, and nothing
otherwise; every other option leg whose D is at or before t0 is of that day, or the statement is refused.

**`outs`**, computed by the state script (the fallback close at every leg's entry, no fee of a liquidation; G is A's
gain: each fee leg's fee from its clock to t0 + Q signed as its direction says, each option `max(x n - I, 0)` to its
holder, `I` its worth exercised at its entry):

| Form | `outs` |
|---|---|
| 183 | A's due `clamp(A's margin + G, 0, pot)` and B's the rest, each where 0.1 KAS or more (a smaller one to the other side); of a token leg then the vault note (flag 2, `u` 0, holding 1 KAS) |
| 249, one side behind | the note of the side behind (flag 0, kind 33: its reserve, the root, its side, payee nothing, the key of the side in the position, asking that side's gain where it won), holding a least and what that side lost as far as its margin goes; that side's due at its key where a payment; of a token leg the note's root the other legs' and the vault note last; of O3a (the holder behind) the note of no legs, asking nothing |
| 249, both behind | the loser's note (B's where G is nothing or more) asking G into the other reserve, holding both leasts |

**The answer** (`KpfBiAnswerNoPrice`, place 1 of `who` the citation or the day note): a citation of a note of the leg's
committee and market (its head's 33..99) at a time (99..108) at or after t0; or a day note under the committee's id of
a day at or after t0, of D alone where it asks D. The position again as bound, holding the bond less; a time within
1,800 DAA of t0, or D's note where its output landed 600 DAA or more before t0 (decision 367 of
`docs/DESIGN-STAKE-CAP.md`): half the bond (rounded down) to `rkey` at the last output, the rest to the other side's key
before it; later, or a younger note of D: 0.1 KAS to `rkey`, the rest to the stater.

**Its file** (`BilateralObj::NoPrice`, kind 40 in a file's `bilateral` field): the position as the scripts are shown it,
the statement, `said`, and the position its family's file keeps (a field number, 0 `bilateral`, 1 `option`, 2 `token`,
and that family's object's bytes).

## The day table and the day note (step O1, the committee)

Design: `docs/DESIGN-OPTIONS.md` (2.8 and "As built, O1"). Objects of the committee that writes day tables
(`KpfCommitteeDay`), under its covenant id; pinned in `contracts/artifacts/committee-day/`.

**A day table** (`KpfDayTable`): the member table (one push of 600), `total`, `day`, `pay` (the roller's key, whom its
retire pays thirty days after the day), `quorumBps`, `spreadBps`. Written by a roll after its epoch tables, one for
each multiple of 36,000 DAA in the days' window; its attest is the epoch table's, its window the day alone.

**A day note** (`KpfDayNote`): one push of its state's hash, `blake2b(push8(39) + push(committee) + push(market) +
push8(D) + push8(p) + push8(spread) + push8(lo) + push8(hi))`, lo and hi the least and the most price the attest
included. Written by the day table's attest at the next output, holding 1 KAS; spent only by `read` (written again as
it was) or `copy` (beside a second at the next index).

## The hold of a statement that stands again, and the committee's record

Design: `docs/DESIGN-STAKE-CAP.md` (5 and "As built"). `KpfStmtHold`, the library's 91st script, pinned in
`contracts/artifacts/hold/` beside the record's script.

**A statement that stands again** is a change (`KpfStmtState`'s hash) whose max delay carries marks of `LATE_AGAIN`
(499,999,999,999) each, bits set by its disputes (decision 364): 2 to 64 for the prices of rows 1 to 6 (points 2 to 12), 1
for any other point, all of them (127) by a dismiss, and 128 more by a thaw. A disputed statement carries its dispute's bit
already, and an answer RIGHT gives it back as it is. An answer RIGHT wrote it holding `v - ANSWER_PAY` (the stater's bond, `held`, and the disputer's bond less
0.1 KAS), a dismiss holding `v - bond`. It is applied a dispute period after it stood again, the object's age; of what
it holds above `held` and the bond, the apply pays a quarter of the bond to the stater in its bond's output and the rest
to its copy. `KpfStmtDisputePoint.dispute`, shown its words, takes one at the price of a row whose bit is not set, and at nothing else, and
`KpfStmtHold.freeze` one that did not thaw, half a dispute period after it stood again (decision 365).

**A hold** (`KpfStmtHold.freeze`): `blake2b(push8(41) + push(change) + push(back) + push8(F))`, holding what the change
held and F more, F at least the statement's bond. Its `void` is shown the position as the change binds it (the push of
its fixed part's hash and its moving part, 216 or 282 bytes, as `KpfStmtVoid` is), the words said, a row `i` of the
trace and its leg with the chain before it, and the record's window; its `thaw` nothing more.

**A record** (`KpfStruck`), under a committee's covenant id: its script `STRUCK_PRE (1 byte) + push(market) +
push8(first) + push8(end) + STRUCK_SUF (173 bytes)`, holding 1 KAS; `read` writes it again at its own index, `copy`
twice. Every slash of a committee of `KpfCommitteeStruck` writes one, a member's as the third output of the committee's
id, its exit's (`KpfExitStruck`) as the second, out of the coin of the charge's seal. `first` is the charged price's
time and `end` the last time a table lists the member, `from + epochDaa - 1` of the committee at the slash or the
exit's `until` (`docs/DESIGN-PQ.md` 3.7, decisions 332, 336 and 337).

**A member's stake** of that committee: 32 bytes in the committee's state, one push of 480 for the fifteen places,
`first (8) + born (8) + base (8) + open (8)`: the first time its signature counts at, the DAA score of the committee's
output its join spent, what it joined with, its charges not settled. Zero for an empty place.

**Its exit** (`KpfExitStruck`): `push(key) + push8(amount) + push8(release) + push8(until) + push(the stake's 32 bytes) +
push(the judge block, 87) + push8(chargeBond) + push8(chargeDaa)`, 200 bytes. It goes on, 1 KAS at the least, until its
release.

**A charge's seal** (`KpfChargeSeal`), under the committee's covenant id: `SEAL_PRE (1 byte) + push(the charge's covenant
id) + push8(born) + SEAL_SUF (167 bytes)`, holding 1 KAS. Written by a `charge` beside the charge (the second output of the
committee's id), spent beside the charge's `settle` alone. A charge (`KpfChargeStruck`) has `KpfCharge`'s state of 284
bytes; its `atStake` is the stake's `base`, of an exit too, whatever is left there.

**A frozen statement's file** (the tool's, `BilateralObj::Frozen`, tag 41): the key F goes back to (32 bytes), F (8),
and the statement object it holds (a statement of either live form, standing again).

## What a script of positions does not open

The scripts of a position are typed for a moving part of 138 bytes. A reserve-backed position is
opened, changed and ended by scripts that write the ledger note of what they did.
