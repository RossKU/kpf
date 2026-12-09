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
`KpfBiAnswerClose`, `KpfBiAnswerPrice`, `KpfBiHandOver`, `KpfBiMerge` (two of them) and `KpfBiNet` open it (each by its type,
`byte[183]`). `KpfBiDeposit` writes it again with a margin raised, `KpfBiHandOver` with a key handed over and that side's cooldown
written, a withdrawal applied (`KpfStmtApply`, as `KpfBiAnswerWithdraw` holds it, and `KpfBiState` since review T29-6) with
margins and entries moved, `KpfBiMerge` two of them as one and `KpfBiNet` with two legs offset or combined. No
script of the default build's library takes it.

Its moving part is 183 bytes: the 138 of a position (84..93 the position cooldown, as a reserve-backed position
has it), then the position's birth, the count of legs and each side's cooldown. The form is the length:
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
| 138..147 | 139 | the birth's first 8 bytes (below) | the first 8 bytes of `blake2b` of the two orders' outpoints |
| 147..156 | 148 | the birth's last 8 bytes | the next 8 of that hash |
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
1); `KpfBiNet` the legs left and the mark as it was; a withdrawal, an addition and a hand-over carry it. The readers
(`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiMerge`, `KpfBiNet`) take `count % 1000` and `count / 1000`. No script writes
a mark where none was. Without the mark a position's legs are of one market (each merge by nobody holds the
second's legs to the first's last leg's market).

**The birth** (`docs/DESIGN-LAYOUT-W3.md`, 5: where the prices promised stood, which no script read). Two numbers of 8
bytes with their pushes, 16 bytes: a match (`KpfOrderMatch`, `KpfOrderMatchBehind`) writes the first 16 bytes of
`blake2b(txid(long) + index(long) + txid(short) + index(short))` of its two orders' inputs, each index as 8 bytes
little-endian; a merge (the four) the first 16 bytes of `blake2b` of the first position's 18 bytes at 138..156 and then
the second's. Every other script carries the bytes as they are (a net, a hand-over, an offer taken, an addition, a
statement and its ends, a void, an apply, a part). An outpoint is spent once, so no two positions are born alike: an
offered side's note binds them with the moving part, and an exit note's `h` binds them (`docs/DESIGN-LAYOUT-W3.md`, 4.2).
No script reads them as numbers.

"At" is where a number's 8 bytes begin. Its fixed part is a reserve-backed position's (below); the match
writes one futures leg, A long. In that leg bytes 33..66 are `push(committee)`, whose prices answer
the leg's.

## An order of a market's one book

One form for every order of a market (`docs/DESIGN-ONE-BOOK.md`), a side in the position or behind a reserve, with a
holding fee or without. `KpfOrderPlace` writes it; `KpfOrderMatch` (two sides in the position), `KpfOrderMatchBehind`
(a side behind, and the firm end of an order that names a reserve), `KpfResTakeLeg` and `KpfOrderCancel` open it. Its
state is

`blake2b(push8(32) + push(tpl) + push(owner) + push(sid) + push8(direction) + push8(left) + push8(price) + push8(margin) + push8(tip) + push8(counterMargin) + push8(marginCap) + push8(minFill) + push8(expiry) + push8(fee) + push8(first))`,

where `push8(x)` is `0x08` and the 8 bytes of `x`. The eleven numbers after `sid` are what the matches and the take
are shown of it (99 bytes; the fee at 82, the first landing at 91). The bilateral order of tag 26 (nine numbers, no
`sid`, no fee) of a library written before 8 December 2026 is retired, and so is the order of ten numbers (no first
landing) of a library written before 9 December 2026: no script of this build writes or opens them.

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
| 2 | a withdrawal of the whole, naming no leg (refused when stated otherwise); or a part, the same cutting leg k by u units (below), stated by the side's key or, through the side's ticket, by any key | the side said, or any key through its ticket | the position as it goes on (flag 0), held when stated to what its end holds it to (review T29-6), the amount to the stater after it (none in a part that takes nothing out) | `KpfBiAnswerWithdraw` |
| 3 | a liquidation of the whole: every leg closes, the position ends; it names its largest leg, and is wrong where a step of that leg restores the side | the other side | a payment (flag 1) | `KpfBiAnswerClose` |
| 3 | a step (docs/DESIGN-LAYOUT-W3.md, 2): a liquidation that names no leg and cuts leg k by the least u that brings the side to its floor; the position goes on | the other side | the position as it goes on (flag 0), held when stated to what its end holds it to, the fee and the stater's margin on the cut to it after it in one entry where they make a payment | `KpfBiAnswerWithdraw` |
| 4 | a close: the same, no fee | the side said | a payment (flag 1) | `KpfBiAnswerClose` |

`said` is 116 bytes and rows of 112: the side, the amount (the fee of a liquidation) and the leg that closes (0 for a
withdrawal and a step; for a close 1 where the position has one leg, 0, every leg, where it has several; for a
liquidation of the whole its largest leg, the first row whose leg adds the most notional, so that its row answer holds
its scale at 91..99 and its units at 108..116), 8 bytes each; the market of
the leg that closes as a leg has it (84 bytes) and side B's units in it (8), all zero for a withdrawal and an end of
several, but that where no leg closes 91..116 is the cut (docs/DESIGN-LAYOUT-W3.md, 3.1): the cut leg's scale at 91..99
(after `0x08` at 90), its place k (1 to the legs) at 100..108 (after `0x08` at 99) and the units u it is cut by at
108..116, all nothing where it cuts nothing; then the rows, one a leg. A row is the price stated (8), A's gain over the legs up to it
(8), the notional each side is asked the maintenance of (8 and 8), what each keeps whole beside it (8 and 8), the
chain of the legs up to it (32) and the same chain with every entry at its price (32). Its rows are answered by
`KpfStmtAnswerRow` (2i - 1) and `KpfBiAnswerPrice` (2i, with a citation).

`outs` is one to four entries of 41 bytes: a flag (0 the position as it goes on, 1 a payment), 32 bytes (a state's
hash, or a key) and the value. An end pays, in this order, A's due, B's due and the liquidator's fee, each where it is
0.1 KAS or more; a side's due below that is added to the other side's first.

**A part** (docs/DESIGN-LAYOUT-W3.md, "As built, build L"): a withdrawal whose `said` cuts leg k by u units (91..116
above). The row answers (`KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`) apply the cut at row k: the scale said is the
leg's and 0 < u < the leg's size, else the row is wrong; its second chain is the chain before, the leg's first 85 bytes,
`size - u`, the leg's 93..103 and the row's price (a fee leg's tail, its clock moved, after it). Its sums are of the whole
leg. Every statement shows the terms and the root (`form`, 122 bytes): no statement shows a leg. `KpfBiState` reads the
cut's piece at row k's price, `w = floor(u x / scale)` by the scale said, and the position's notional `nt` at the last
row (A's); it holds `u > 0`, `w < nt`, `w` 0.2 KAS or more and `w x 10,000 >= nt g` (the least, review IR19-3, on the
notional); the position after has the legs of the last row's second chain, A's ask (121) and B's (130) each scaled to
`(nt - w) / nt` rounded up (above 2^31 sompi, `nt` and `nt - w` first divided by `k = nt / 2^31 + 1`, `nt` down and
`nt - w` up, held to no more than `nt`'s); the other side's margin, after the row's gain, scaled the same, the rest `f`
paid to that side's key, the last entry, where it is 0.1 KAS or more and the position keeps 0.2 KAS (else nothing: review
IR19-2); the rest as a withdrawal writes it. `KpfBiAnswerWithdraw` is shown the root; the side's floor is the maintenance
and the tolerance of its notional less `w`, its ask scaled; the other side's line on the whole position at the prices.
A part of several legs and of a leg with a holding fee is built on this form.

**A step** (docs/DESIGN-LAYOUT-W3.md, 2; "As built, build STEP"): a liquidation whose `said` names no leg and cuts leg k
by u units (91..116 as a part's, u above nothing), stated by the other side's key. `KpfBiState` holds its outputs as a
part's but for three things: no least of the piece; the stater's own margin scaled with the counter margins, its rest `f`
(no least of its own) and the fee paid to the stater in one entry where they make a payment, else both stay in its
margin; and the side's time raised (D) with the stater's `t0 + max delay + dispute period + 1`, made odd, in the
position after (the bound position keeps its `t0 + 2,601`). `KpfBiAnswerWithdraw` (shown the kind) answers it: the side
below its line, the amount the liquidation rate of the piece's notional rounded down, and u the least: at u the side's
due less the fee stands at `rate_up(w_side - w, mmr + g)` with what it keeps whole, at u - 1 not. `KpfBiAnswerClose`
does not answer it.

**A ticket** (docs/DESIGN-EXIT-ONE.md, 2.1; docs/DESIGN-LAYOUT-W3.md, 4): an offer note of tag 31 to `EXIT_MARK` and a
time whose `h` is `blake2b(push(fixed) + push8(T) [+ push(sid)] + moving[138..156] + push8(k) + push8(uLo) + push8(uHi))`:
the side's own time `T`, on the 249 form the reserve behind the side (32 zero bytes for a side in the position), the
position's two numbers at 138..156 (the birth), the leg k its trigger reads and it cuts, and the units its low and its high
level close (nothing: the whole). The state scripts are shown `xn`, 64 bytes: the low and high levels, the time, the
expiry, the fee, k, uLo and uHi. A statement through it is a close (kind 4) where the level that fires closes nothing or
the time has come, else a part (kind 2) of leg k by that level's units, its amount the fee; row k's price is the trigger.
The transaction that places tickets carries how each closes in its payload (`kpf ticket 1`, then 56 bytes a ticket: its
`h`, k, uLo, uHi), where any closes other than the whole of leg 1.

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
| 138..156 | 139, 148 | the birth, as of 183 bytes: of the match's two orders' outpoints, or of a merge's two births |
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
- **A side behind handed over or taken** (`KpfBiHandOverBehind`, `KpfOfferTakeBehind`; branch par/script): its reserve
  is shown, its terms, rows, ledger and moving part (`res`, 750 bytes), at the second place of the hand-over (the
  third of a taking), the id's third output written again as it was. It is not called, owes nothing (76..84) and holds
  (67..75) what its owner's withdrawal keeps: its basis (121..129) and each row's short units worth at its market's
  limit, the side's own legs still among them. What the newcomer pays the leaver beside the transaction is then the
  reserve's free coins.

**An order of tag 32**: the one form of "An order of a market's one book" above (`... + i9(expiry) + i9(fee) + i9(first)`). `sid`
the reserve behind its side or 32 zero bytes; the direction 1 or 2 (the other side in the position), 21 or 22 (the
other side may be behind), 10 more with the mark; a side behind's margin holds a least for each position it may enter.
Through a bilateral anchor. `tpl` is the hash of the terms (201 bytes); an order whose `sid` names a reserve shows the terms
whole at its placement, which the place hashes (the exposure rule, `docs/RESEARCH-RESERVE-EXPOSURE.md`). A take of such
an order lands no sooner than its landing and 600 DAA (its rest; an output written again rests again) and its reserve's
landing and 20 (the quiet); its expiry is nothing or at least its landing and 1,200; its counter margin at most twice
the floor's rate (`KpfResTakeLeg`).

**A mark (kind 2)** (docs/DESIGN-MARK-LIVE.md, "As built, step 1"): a statement of `KpfBiStateBehind` by the key of the
side said, of a position of one leg, under no flag of a holding fee, with one side behind; `said` as a 183 withdrawal (one
row, no leg named), the amount nothing or 0.1 KAS and up (nothing for a side behind); `ns` the side behind and `asked` the
gain of the side in the position where it won, nothing otherwise. Its one output is flag 3: `0x03`, the hash of the
position as it goes on (the leg at the last row's price, the second chain; the margin of the side in the position moved by
its gain and less the amount where it states; the stater's time written) and what it holds, `held` with that gain and less
the amount. `KpfStmtApply` refuses the flag; `KpfBiApplyWithdrawBehind` applies it with the reserve behind (its held and
basis by its side's gain, its row's entries by the leg's, `F` to the leg's new entry), or gives the position back with the
stater's time `t0 + max delay + dispute period + 1`, made odd; one grid step after it could first be applied, anyone gives
it back for 0.1 KAS of the bond. Its end is answered by `KpfBiAnswerWithdrawBehind`.

**A step (kind 3 that names no leg)** (docs/DESIGN-LAYOUT-W3.md, 2; "As built, build STEP"): of one leg, a mark of the side
in the position stated by the side behind (the other side's key), cutting the leg by the least u that brings the side to
its floor after the fee; the amount (the fee) any amount, out of the side's margin; `ns` the side behind and `asked` the
side's gain where it won. Its flag-3 output has the side's time raised and the stater's `t0 + max delay + dispute period
+ 1`, made odd. `KpfBiApplyWithdrawBehind` applies it as a mark (the side's loss into the reserve behind, the piece out
at the new entry, the fee and the bond to the stater), or gives it back. `KpfBiAnswerWithdrawBehind` (shown the kind)
answers its end; `KpfBiAnswerCloseBehind` answers a liquidation of the whole WRONG where a step of the leg restores.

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

**A part on the 249 form** (docs/DESIGN-LAYOUT-W3.md, "As built, build L"; of several legs below): a mark whose `said` cuts the one leg (k 1)
by u units, as on the 183 form, in every cell, with a holding fee or without; the cut written in the row, every statement
shown the terms and the root. `KpfBiStateBehind` holds `u > 0`, k 1 and the least on the notional, scales both counter
margins to the notional that stays and, where the stater is behind and the other side in the position, that side's
margin the same, the rest `f`, where it is 0.1 KAS or more, a second entry after the flag 3, a payment (flag 1) to its
key, which `KpfBiApplyWithdrawBehind` pays at the output before the stater's when it applies the part (review IR19-2).
A part of a side in the position may be stated through its ticket by any key, its amount the ticket's fee; a side behind
keeps tickets that close the whole. `KpfBiAnswerWithdrawBehind` is shown the root (a position of several legs, its
fixed part with `i9(34)`, too); the stater in the position not below its own line on the whole position (a plain mark
too: review IR16-1), its floor on its notional less the piece's, its ask scaled; no least gain. `KpfBiApplyWithdrawBehind`
(kind 2, or 3 with a cut; its outputs flag 3) reads the cut in the row's second chain, gives the mark back where the cut
is not 1 to the leg's size less one, and takes the piece out of every reserve behind as a payer takes a leg out at the
new entry: the row's units and gross less u, its entries less the piece's notional (rounded down), the ledger's gross
less u, the basis less the piece's notional (a long's rounded down, a short's up) and its fee's bound where that reserve
pays the fee, `F` less the piece's floor (rounded down, with that bound); the paying reserve's test counts `F` so, the
leg's floor at n - u units (`KpfResSettleBilateral` the same of the receiving one). Given back, the position is the one
the statement bound with the time it wrote, at either side, written again as `t0`, the max delay, a dispute period and
one more, made odd; a statement of a key that is no side's wrote none, and none is written. `KpfResWithdrawBilateral`
keeps nothing of a reserve's basis where no row keeps a unit (it owes nothing: the basis is then the sompi a short leg's
notional rounded up left there; review IR19-4).

**A mark of several legs** (docs/DESIGN-LAYOUT-W3.md, 3.3 and "As built, build LEGS"): a mark, a part or a ticket's part
(kind 2) of a position of two to four legs, one side behind its reserve (cells a and b; both behind is not built),
stated by `KpfBiStateLegsBehind` as `KpfBiStateBehind` states one of one leg: `said` a row a leg (its length `116 + 112
n`, `n` the count's legs), no leg leaving, the amount nothing or 0.1 KAS and up (nothing for the side behind), `ns` the
side behind and `asked` the gain of the side in the position at the last row where it won, nothing otherwise; a cut of
any leg k (1 to n, `said`'s 100..108) by u units, its piece `w` at row k's price by the scale said and the position's
notional `nt` at the last row, held to the least on the notional, both counter margins scaled to `(nt - w) / nt`
rounded up, and, where the side behind states, the side in the position paid its margin on the cut notional (the
second entry); its one output flag 3, the hash of `blake2b(terms + push(last row's second chain) + i9(34))` and the
position after (that margin, the stater's time written, the other side's raised), and what it holds. Through the side's
ticket (a side in the position), any key states the part of the ticket's leg k by the units of the level that fires,
its amount the ticket's fee. `KpfBiAnswerWithdrawBehind` answers its end (the root shown, the fixed part with `i9(34)`).
`KpfBiApplyWithdrawLegsBehind` applies it with the reserve behind, shown the position's terms, its legs (a fee mask
saying which are of 129 bytes) and its moving part, the reserve's parts, and each leg's row (`r`, two bits a leg): each
leg in a row of its own market (the row's three numbers of its key nothing), no two legs in one row; every leg entered
again at its row's price in the position and in its row (the row's entries by `wp - we`, not below nothing); `F` less
the floors' part of the old entries (rounded down, the sum, not below nothing) and plus that of the new ones (rounded
up); the cut piece out of leg k's row as a payer takes a leg out (units, gross, entries, the ledger's gross, the basis
and its fee's bound) and its floor out of `F`; held by the side's whole gain over the legs (fees among it), the basis by
its gain by the prices; paid only where the reserve is not called, holds what it owes and its floors after it, and,
where it pays, free the move of the legs' whole loss over their notional at their entries for every row it keeps
without the legs (`mark_move` of the sums: beyond the legs' floors, the whole loss less the lesser of their rate of the
entries and the fees' bounds). Otherwise, and where the last row does not state the legs' gain and second chain, or the
cut names no leg or not 1 to its size less one, the position is given back as of one leg; one grid step after it
could first be applied, anyone gives it back (`back`), paid 0.1 KAS of the bond.

**A step of several legs** (docs/DESIGN-LAYOUT-W3.md, 2 and "As built, build STEP-LEGS"): a liquidation (kind 3) of the
side in the position of such a position, stated by the side behind's key, whose `said` names no leg (16..24 nothing)
and cuts any leg k (91..99 its scale, 100..108 k, 108..116 u above nothing): `KpfBiStateLegsBehind` takes it as the
mark of the side by the side behind, a row a leg, its amount the liquidation fee on the piece at row k's price (any
amount, no least of the piece), its one output flag 3 (the position after with the side's margin moved by its gain at
the last row and less the fee, both counter margins scaled to `(nt - w) / nt`, the side's time raised and the stater's
`t0 + max delay + dispute period + 1`, made odd). `KpfBiAnswerWithdrawBehind` answers its end (the side below its line
on the whole; at u its due less the fee at its floor on what stays, and not at u - 1); `KpfBiApplyWithdrawLegsBehind`
applies it with the reserve behind (the side's loss into it, the piece out of leg k's row, the fee and the bond to the
stater), or gives it back. A liquidation of the whole of such a position names its largest leg at 16..24 (the first row
whose leg added the most to either side's notional; its head at 24..108 and its units at 108..116, which the row answer
holds); `KpfBiAnswerCloseLegsBehind`, shown the legs (`legs` and their fees' mask, folding to the root) where they are
four at the most, finds it WRONG where no two legs are of one market and a cut of all the named leg's units but one,
`w1` at its row's price, leaves the side's due less the liquidation fee on `w1` at `rate_up(w_s - w1, mmr + g) + e_s`.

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
| 130..138 | 130 | the call's mark: 1 while called, nothing otherwise, never a time. Written by the payer whose note asks more than the reserve holds free of its claims, or, of one leg, whose own move asks more of the rest of its row on that side than the reserve then holds free (rebuild C, E4 (4b)); nothing again by the last claim paid or ended, or by `back`. A take, the take of a hand-over, the withdrawal and the hand-over or taking of a side behind it (its reserve shown) refuse a called reserve |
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
(bounded, branch par/script). `KpfResWithdrawBilateral.back` uncalls a called reserve that holds what its claims ask, no share paid.
No price is said for a whole reserve; `KpfResStateShortBilateral` and `KpfResCallCloseBehind`, which said one, are in
`contracts/legacy/`.

## What a script of positions does not open

The scripts of a position are typed for a moving part of 138 bytes. A reserve-backed position is
opened, changed and ended by scripts that write the ledger note of what they did.
