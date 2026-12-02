# The bilateral position, step 1: its layout, an order, the match, margin added, closed by both (on paper)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: the first step of `DESIGN-BILATERAL.md` 13's order of building, and only that, on paper; read by no
reviewer, nothing built. It follows 13's decisions as written: an order asks the maintenance of the other side
unless it says more; a side carries two numbers, a counter margin and a price; no cover; nothing of the reserve-backed form
changes. A choice the documents leave open is made here, marked **CHOSEN HERE** with its reason.

## 0. What step 1 is

13, step 1: "The layout of an account of two (the two cushions, the two prices promised, a count of legs, a time a
side: 12.1) and what every script that takes 138 bytes reads of it; an order (...); two orders matched into an
account of one futures leg by nobody's signature; margin added; closed by both. On paper, reviewed; then at the
engine." Five new scripts; no script of the library changes:

| Script | Its one operation | Carries over |
|---|---|---|
| `KpfOrderPlace` | an order enters the registry | `KpfTPlace` (legacy) |
| `KpfOrderMatch` | two crossing orders become a bilateral position of one futures leg | `KpfTMatch` (legacy) |
| `KpfOrderCancel` | an order leaves: taken off by its owner, or ended after its time by anyone | `KpfTCancel` (legacy) |
| `KpfBiDeposit` | coins added to either side's margin | `KpfBackedDeposit` (its time), `KpfTAdd` (either side) |
| `KpfBiCloseBoth` | the position ended as both sign | `KpfTBoth` (legacy) |

**CHOSEN HERE: names with a `2`**, as `C` marks a reserve-backed position's (`KpfBackedOpen`, `KpfBackedDeposit`, `KpfResApplyLeftCalled`). The
frozen names are still files in `contracts/legacy/positions/` and in `contracts/artifacts/`, and in the list
`POSITIONS` of `thin_artifacts.rs`. Everything is written under the registry's id, as all of the position family
is (`KpfBackedOpen.enters`, `KpfBidPlace.place`; `DESIGN-COMMITTEE.md` 8a, "The book").

## 1. The layout (a)

### 1.1 The moving part: 183 bytes

A number is 8 bytes after `0x08`; "at" is where the number begins, as the scripts' constants say it.

| Bytes | At | What | The match writes |
|---|---|---|---|
| 0..33 | | `push(A's key)` | the long order's owner |
| 33..66 | | `push(B's key)` | the short order's owner |
| 66..75 | 67 | A's margin | `am` (3.2) |
| 75..84 | 76 | B's margin | `bm` |
| 84..93 | 85 | the position cooldown: the time before which nothing is done on the position at will | 0 |
| 93..102 | 94 | the max delay (the terms' own) | from the template |
| 102..111 | 103 | the dispute period | from the template |
| 111..120 | 112 | the bond rate | from the template |
| 120..129 | 121 | A's ask: the counter margin B keeps in a withdrawal (what A asked of B's margin) | `cA` |
| 129..138 | 130 | B's ask: the counter margin A keeps in a withdrawal | `cB` |
| 138..147 | 139 | A's price: up to it, A was promised, B is not bust | `PA` |
| 147..156 | 148 | B's price: down to it, B was promised, A is not bust | `PB` |
| 156..165 | 157 | the count of legs | 1 |
| 165..174 | 166 | A's side cooldown: before it A states nothing again (12.1) | 0 |
| 174..183 | 175 | B's side cooldown | 0 |

- **0..120 are the 138-byte form's places** (`thin.rs` `ThinPosition::moving`; `docs/spec/forms.md`), but for 84..93:
  there the 138 form has the exit time (`ThinPosition::exit_daa`; the exit claim is the frozen `KpfTExit`'s), and a
  reserve-backed position the position cooldown (15.10; `KpfBackedDeposit` lines 95-123). A bilateral position has no exit claim, and its
  addition (section 4) needs the position cooldown: it has the reserve-backed position's meaning.
- **120..138 are the 138 form's two asks, read as the counter margins.** `KpfStmtAnswerWithdraw` reads the ask at 130 as A's floor
  and the one at 121 as B's (lines 236-254; `thin.rs` `Position::floor`). Kept there, a withdrawal's floor reads them
  unchanged when a later step lets `KpfStmtAnswerWithdraw` take 183 bytes.
- **138..156 are the prices promised** (11.1's `Rule::Rebased`; decision 1's second number): written at the match,
  read by no script of step 1, carried unchanged by an addition.
- **156..183**: the count (14.2 counts a reserve-backed position's legs) and a side cooldown for each side (12.1), as a reserve-backed position has
  its count and its user's side cooldown at 121 and 130. Zero times at the match, as `KpfBackedOpen` writes zeros there (lines
  139-144; 14.2: "the opening holds the bytes of both places").

**CHOSEN HERE: a length of its own, 183, the 138 form's 138 bytes and 45 more**, in this order: the two prices,
the count, the two side cooldowns. Reason: the counter margins and every number a withdrawal or a liquidation reads stay where `KpfStmtAnswerWithdraw` and
`KpfStmtAnswerClose` read them; what is new is after byte 138, where only a reserve-backed position has anything (a reserve's id),
and that is told apart by the length (1.2). The other way, the reserve-backed position's places (count at 121, side cooldown at
130) with the counter margins moved, would make each of the 138 form's readers read new places.

### 1.2 The rule that keeps the forms apart

| Length | Form | 120..138 | 138.. |
|---|---|---|---|
| 138 | a position no reserve covers (the form before; no script opens one: `ARCHITECTURE-CLEARING.md` 6b) | two asks | none |
| 171 | a reserve-backed position; a reserve where 33..66 is 32 zero bytes (`KpfStmtState` lines 228-232) | a count and the user's side cooldown | `push(sid)` |
| 180 | a reserve-backed position marked for an entry (`KpfStmtAnswerPrice` lines 140-145) | a count and a side cooldown | `push(sid)`, a push |
| 183 | a bilateral position | two counter margins | two prices, a count, two side cooldowns |

1. **The form is the length, and nothing else.** A state is `blake2b(push(fixed) + moving)` (forms.md): its
   preimage is 33 bytes and the moving part, so a state of one form is no state of a form of another length.
   No script tells a form by a zero key, a flag or a push byte, except the one rule that exists (a reserve is a 171 of
   no second key).
2. A script that takes one form types it (`byte[183] moving`). A script that takes `byte[] moving` holds its length
   to a list and reads each place by the length it was shown (`KpfStmtState` line 136, `KpfStmtAnswerPrice` 145).
3. Bytes 120..138 are read as counter margins only of 138 and 183, as a count and a side cooldown only of 171 and 180. Bytes from
   138 on are read as a reserve's id only of 171 and 180.
4. The five scripts of step 1 take 183 alone, by type.

### 1.3 What each script that takes a moving part does with 183

| Script | Takes (line) | Shown 183 in step 1 | What it is to read of 183 when a later step lets it |
|---|---|---|---|
| `KpfStmtState` | `byte[]`, 138 or 171 (136); kinds 2-4 of 138 alone (293-295) | refused | as of 138: the margins at 67 and 76, max delay 94, dispute period 103, bond rate 112; and the stater's own side cooldown at 166 or 175 (12.1; step 2) |
| `KpfStmtAnswerWithdraw` | 138 (144) | refused | keys at 1 and 34, margins, the counter margins at 121 and 130 (240-246); its output carries the tail `mv.slice(84, mv.length)` (269), so the prices, the count and the side cooldowns go on unchanged, and the stater's side cooldown is to be written (step 2) |
| `KpfStmtAnswerClose` | 138 (146) | refused | the same places (250, 314-315, 336): steps 2 and 5 |
| `KpfStmtAnswerPrice` | 138, 171, 180 (145) | refused | for kinds 2 to 4 nothing of the moving part but its hash, and the committee of the leg (260) |
| `KpfStmtVoidWrongKind` | `byte[138]` (87) | refused by its type | the max delay at 94 and the dispute period at 103 (103) |
| `KpfStmtAnswerWithdrawTwoLegs` | `byte[138]` (113) | refused | nothing: it answers kind 1, a position's withdrawal |
| `KpfBackedDeposit`, `KpfBackedHandOver`, `KpfOfferPlace`, `KpfBidMatch`, `KpfBidHitOffered`, `KpfBidHit`, `KpfBidHitPart`, `KpfBackedOpen`, `KpfBackedCloseEmpty`, `KpfBackedMerge`, `KpfBackedNet`, `KpfBackedOpenLeg`, `KpfBackedOpenLegOption`, `KpfResPayIou`, `KpfResPutRowOption`, `KpfResRemoveRowOption`, `KpfBackedPayOwed`, `KpfResApplyMark`, `KpfResApplyMarkCalled`, `KpfBackedDepositToken`, `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerMark`, `KpfBackedAnswerSplit` | `byte[171]` | refused by type | never: they read 120..138 as a count and a side cooldown and 138..171 as a reserve's id |
| `KpfStmtAnswerRow`, `KpfStmtDisputePoint`, `KpfStmtApply`, `KpfStmtDispute`, `KpfStmtVoid` | the position as a hash | never meet one: no statement on 183 can be made | serve it as they are once `KpfStmtState` takes 183 |

**CHOSEN HERE: no statement on a bilateral position in step 1.** Kinds 2 to 4 on 183 come with M1 in step 2. Reason:
a statement on 183 without the side cooldown would be M1 again ("a statement that stands keeps every other change
off the account": `DESIGN-BILATERAL.md` 2), and the side cooldown is what step 2 writes. So in step 1 a bilateral position
is ended by both signatures and by nothing else (section 8).

### 1.4 The fixed part, and what an order binds

`fixed = blake2b(terms(90) + push(root))`, `root = blake2b(32 zero bytes + leg(111))` for one leg (`thin.rs`
`Position::fixed_hash`, `legs_root`, `leg_bytes`; forms.md). The terms are `XTerms`' ten numbers (`cross.rs`), each
9 bytes; at: term 1, **maintenance rate 10** (`MMR_AT` of `KpfStmtAnswerWithdraw`), **tolerance g 19** (`G_AT`),
**liquidation fee 28**, **a keeper's least fee 37** (`KEEPER_AT` of `KpfBidMatch`), carrier 46, idle 55, grace 64,
**max delay 73**, quiet 82. **The committee is the leg's second push**, whose prices answer a row's price
(`KpfStmtAnswerPrice` line 260: "An account has the committee and the market of the leg"). A holding fee is a reserve-backed
leg's (15.19): a bilateral position has none. The dispute period and the bond rate are in the moving part (93..120:
`Position::periods`), not in `fixed`.

**The template, 201 bytes**: the terms (0..90); the leg's head (90..174: `push(market)`, `push(committee)`, the
scale at 157, the price limit at 166); the periods (174..201: max delay at 175, dispute period at 184, bond rate at
193). It is `KpfTMatch`'s 321 bytes without the empty second leg and the exit time. An order carries
`blake2b(template)`; the match is shown the 201 bytes, holds both orders to that hash, and writes `fixed` and the
moving part's 93..120 from them. So two orders match only where both owners signed the same terms, market,
committee, scale, price limit, max delay, dispute period and bond rate.

## 2. An order (b)

### 2.1 Fields and state

| Field | What | The placement holds it to | From |
|---|---|---|---|
| `tpl` | the hash of the template | (seen whole by the match only) | `KpfTMatch` |
| `owner` | the user's key | its signature | `KpfTPlace` |
| `way` | 1 long, 2 short | 1 or 2 | `KpfTPlace` |
| `left` | units left | 1 to 2,000,000,000 (`ORDER_SIZE_MAX`) | `KpfTPlace` |
| `limit` | a long fills at it or below, a short at it or above | above 0 | `KpfTPlace` |
| `margin` | what it brings for what is left, in all | above 0 | `KpfTPlace` |
| `tip` | for whoever moves it, for what is left | 0 or more | `KpfTMatch`; KOB's `refundTip` |
| `ask` | the counter margin asked of the other side, in basis points of the worth at the match's price; 0 asks the maintenance | 0 to 10,000 | decision 1 |
| `least` | the least a match takes of it, unless it takes all that is left | 0 to 2,000,000,000 | `KpfTPlace`; KOB's `minFill`; F8 |
| `end` | the DAA from which anyone ends it; 0: none (good till cancelled) | 0 to below 500,000,000,000 | `KpfTPlace`'s expiry; KOB; 15.24a |

State: `blake2b(i9(26) + push(tpl) + push(owner) + i9(way) + i9(left) + i9(limit) + i9(margin) + i9(tip) + i9(ask)
+ i9(least) + i9(end))`.

- **CHOSEN HERE: a first tag of its own, 26.** No object's state begins with it (anchors `blake2b(i9(7))`, a
  price note 9, changes 10, points 11, ledger notes 12 with a kind, days 22 and 23); a ledger note's form (12, a reserve's id, a
  kind) has a reserve where a bilateral order has none; the frozen order's 3 would mean another field list.
- **CHOSEN HERE: the margin in all**, shared by the units matched and rounded down (`KpfTMatch.share`), the
  reviewed pattern. A margin a unit loses its precision where a unit is small: at a scale of 10^8 and a price of
  100 KAS a unit is worth 100 sompi.
- **CHOSEN HERE: the ask as a rate, and the match asks `max(ask, the terms' maintenance rate)`.** The placement
  cannot see the terms (the template is a hash there); the match sees them, so "the maintenance by default and no
  less" is held at the match, and 0 means the maintenance. A rate is computed again at each match's price and
  carries no remainder from part to part, where an ask in coins was shared and its rest carried (F6, closed across
  parts in round 5) and was the maintenance at the limit's price only (11.1). At most 100 %: a long that asked more
  could be met by few shorts, and the price promised stays within 64 bits (3.3).

### 2.2 Placed, and what it holds

`KpfOrderPlace.place`: through an anchor of the registry, as `KpfTPlace.enters`: the anchor (`blake2b(i9(7))`) is the
one input of its id, and two outputs stand under it, the order first and the anchor again holding no less. The
owner signs the whole transaction. The order's output holds at least `margin + tip` and at least a note's least,
0.2 KAS (`NOTE_MIN`); the tool's floor is 5 KAS (15.21). What it holds beyond `margin + tip` is its owner's (2.4).
**CHOSEN HERE: the scripts' floors are a note's least** (an order, a rest, and `am + bm` for the position: 3.2 rows
10 and 15), as `KpfTMatch`'s `ORDER_MIN`; 15.21's 5 KAS is the tool's, as it is for every output under the id.

**CHOSEN HERE: the owner signs the placement**, as `KpfTPlace` and not as `KpfBidPlace` (no signature): an order
is a promise in its key's name, to stand in a position within its limit against a counter margin it names (`KpfTPlace`'s
header: "an order or a position in somebody's name that its owner did not sign is under another id").

### 2.3 Taken off, or ended after its time

| Entry | Who | When | What |
|---|---|---|---|
| `off` | the owner signs | any time | all the order holds to the owner, at the order's own index; nothing under the id (`KpfTCancel.cancel`, `back`) |
| `end` | anyone | `end > 0`: an input `f` of the transaction landed at or after `end`. `end = 0`: the order's output is 77,760,000 DAA old (`ageb`, which `KpfObject.go` holds the order's input to: lines 42-47) | the ender keeps `k = min(tip, value - NOTE_MIN)`; the owner is paid the rest at the order's own index |

- **Soft**, as KOB's ("refundable by anyone from its expiry; until the refund lands a fill at the order's own limit
  is still possible": `order-types.md`, common semantics): until somebody ends it, an order past its end is matched.
  The tool refuses to send such a match unless `--past-expiry` (F7).
- **CHOSEN HERE: the end shown by an input that landed at or after it** (15.24a: "the proof (an input that landed at
  or after the time) is sound"; `KpfBackedDeposit` line 117), not by the lock time as `KpfTCancel.expire` (line 129); the
  position family proves times by an input's score.
- **CHOSEN HERE: an order of no end ends after 90 days that it stood unchanged** (KOB: "GTC = refundable after 90
  days without activity"; 77,760,000 DAA is 90 days at ten blocks a second, `TERM_MAX` of `cmarket.rs`). A part
  filled writes the order anew, so "unchanged" is since its last fill.
- **CHOSEN HERE: one tip for whoever moves the order**: a match is paid the tip's share of the units it takes, an
  end the tip that is left, capped so that a note's least goes back (15.24a, M8: "at most what the order holds less
  the least a payment is"). KOB keeps a refund tip of its own; one field is less state.
- **CHOSEN HERE: an order pays its owner at its own index**, as `KpfTCancel` does: one of the three places
  `ARCHITECTURE-CLEARING.md` (the list of "the place of what is paid a key") finds to collide with none (below the
  inputs' count). Not at `outputs.length - 1 - 4 * j` (every script of positions: 15.13, Y1): a match pays two owners,
  and the order at input 1 would be paid at the last output less four, which asks five outputs more than inputs.

### 2.4 What stays of it after a match

A part (`n < left`): the order is written again under the id with `left - n`, `margin - am`, `tip - lf` and the
other fields as they were (the ask is a rate: nothing of it is carried), holding what it held less `am` and `lf`,
which must be a note's least or more, or the match takes all that is left (`KpfTMatch` lines 166-177). All (`n =
left`): the order is spent. **CHOSEN HERE**: what it held beyond `am` and `lf` is paid to its owner at its own
index where it is 0.1 KAS or more ("a quarter below 0.1 KAS is no payable amount": `KpfStmtAnswerWithdraw.ends`), and is the
sender's below that. `KpfTMatch` gave all of it to the sender (`DESIGN-COMMITTEE.md` 8a, rounds 17 and 18); with
the tool's floor of 5 KAS an order of 1 KAS of margin holds 4 KAS more, which would be a sender's prize (15.21 made
a note's 5 KAS its user's for the same reason).

## 3. The match (c)

### 3.1 The transaction

`KpfOrderMatch.match(who, ageb, slotLen, tpl, lk, ll, lp, lm, lt, la, ln, le, sk, sl, sp, sm, st, sa, sn, se, n, x)`:
the long order's eight fields (key, left, limit, margin, tip, ask, least, end), the short's, the units `n`, the
price `x`. Nobody signs; the sender's coins are its own inputs.

| Inputs | Outputs |
|---|---|
| the long order at `who[0]` (`j1`) | the copy of `KpfOrderMatch` at its own index, 0.002 KAS more (`goesOn`) |
| the short order at `who[1] = who[2]` (`j2`) | under the registry's id, in order: the position; the long's rest if any; the short's rest if any |
| a copy of `KpfOrderMatch` | at `j1`, `j2`: an owner's surplus where 2.4 asks one |
| the sender's coins | the sender's change, which has the tips |

### 3.2 What the script asks

| | The script asks | From |
|---|---|---|
| 1 | `j1 != j2`, `who[2] = who[1]`; each a slot | `KpfTMatch` lines 107-113 |
| 2 | the template is 201 bytes, and both orders' states are of its hash, the long's of way 1 at `j1`, the short's of way 2 at `j2` | `KpfTMatch` 114-117 |
| 3 | `lk != sk` | `thin.rs` `match_orders` ("a position has two parties"); 15.24's M4 |
| 4 | the two are of one id, and it has exactly two inputs | `KpfTMatch` 149-151; the book; F10, F11 |
| 5 | `0 < n <= ll`, `n <= sl`, both lefts at most 2,000,000,000; `n >= least` or `n = left`, of each | `KpfTMatch` 118-126; F8; KOB `minFill` |
| 6 | `0 < x <= lp`, `x >= sp`, `x <=` the price limit (template 166) | `KpfTMatch` 127-130 |
| 7 | the leg within its bound: `0 < scale <= SCALE_MAX`, a limit above 0, `n / scale <= MARGIN_MAX / limit - 1` | `thin.rs` `leg_size_ok`, which `KpfBackedOpenLeg` asks of a reserve-backed leg; F56 |
| 8 | the template's max delay is the terms' (175 against 73), at or above 0 and below 499,999,999,999; the dispute period 1 to 864,000; the bond rate 1 to 10,000 | `ThinPosition::from_parts`, `Position::check`; `KpfStmtState` lines 169-174 |
| 9 | `am = share(lm, n, ll)`, `bm = share(sm, n, sl)`, `lf`, `sf` the same of the tips: rounded down, whole at `n = left` | `KpfTMatch` 98-102, 131-135 |
| 10 | `am > 0`, `bm > 0`, `am + bm >= NOTE_MIN` | `KpfTMatch` 136-137; 15.21 |
| 11 | `w = worth(n, x)`; `cA = rate_up(w, max(la, mmr))`, `cB = rate_up(w, max(sa, mmr))`; `bm >= cA`, `am >= cB` | F6; decision 1; `rate_up` as `KpfStmtAnswerWithdraw` line 234 |
| 12 | `lv = value(j1) - am - lf >= 0`, `sv` the same | `KpfTMatch` 153-156 |
| 13 | `1 + lkeep + skeep` outputs under the id; the position at its first, each rest after it | `KpfTMatch` 157-177 |
| 14 | the position's state as 3.3, holding at least `am + bm` | `KpfTMatch` 163-165 |
| 15 | each rest's state as 2.4, holding at least `lv` (`sv`), and `lv >= NOTE_MIN` | `KpfTMatch` 166-177 (`ORDER_MIN`) |
| 16 | a used-up order with `lv >= 10,000,000`: `outputs[j1]` pays `lk` at least `lv` (the short's the same) | 2.4 |
| 17 | version 1, `ageb >= 0`; the copy goes on with its fee | every script |

`worth(n, x)` is `KpfBidMatch`'s split product (`(n / sc) * x + (n % sc) * (x / sc) + ((n % sc) * (x % sc)) / sc`,
line 170), the floor of `n x / scale`. Row 11 holds each margin to the maintenance at `x` as well: a counter margin is
the maintenance or more.

**CHOSEN HERE: the maintenance at the match is `rate_up(worth, mmr)`, with no tolerance**, decision 1's words. A
withdrawal's floor adds the tolerance (`KpfStmtAnswerWithdraw` line 233) and a liquidation subtracts it (`thin.rs` `stepped`,
`rate_lo`): a position entered at the maintenance has no withdrawal and is not liquidated at its own entry's price.

**CHOSEN HERE: row 8 and row 7 in the script; the terms' ranges (`Cross::check`: maintenance below 50 %, a
tolerance above 0, ...) in the tool.** Both owners signed the template; the script holds what would leave a position
nobody can state on (no bond, no dispute period, a max delay `KpfStmtState` refuses, a leg whose worth overflows).

### 3.3 What is written

- The leg: `tpl[90..174] + i9(n) + i9(1) + i9(x)` (A long `n` at `x`). `fixed = blake2b(tpl[0..90] + 0x20 +
  blake2b(32 zero bytes + leg))`.
- The moving part: `push(lk) + push(sk) + i9(am) + i9(bm) + i9(0) + tpl[174..201] + i9(cA) + i9(cB) + i9(PA) +
  i9(PB) + i9(1) + i9(0) + i9(0)`, 183 bytes.
- **The prices promised.** A, the long, asked `cA` of B: B is not bust while its loss from `x` is at most `cA`.
  `PA = min(x + d(cA), limit)`, `PB = max(x - d(cB), 0)`, with `d(c) = (c / n) * scale + ((c % n) * scale) / n`,
  which is `floor(c scale / n)`. No overflow: `(c % n) scale < 2 x 10^18`, and with an ask of 100 % at the most
  `c <= w + 1`, so `(c / n) scale <= x + scale`. A price of 0 for the short, or the limit for the long, is "covered
  to the end of the market".

**CHOSEN HERE: that rounding.** At `d = floor(c scale / n)` the loss is at most `ceil(n d / scale) <= c`, so the
price promised is one the counter margin covers. A price one step further may be covered too (`worth` floors) and is not
promised: the promise falls short of the counter margin by less than a price unit. Rounded up, the counterparty of the
match itself could be bust a step before the price it was said to cover.

### 3.4 What a sender chooses, and whom it could hurt

| Choice | Bound | What it moves |
|---|---|---|
| which two orders | one template, crossing | no price or time priority (15.24: "Whoever sends takes any pair that crosses"); nobody goes beyond its limit |
| `n` | least fills, lefts, the rests' floor | more positions out of one order, at most `ceil(left / least)` (F8; KOB: "minFill bounds the number of fills"). A margin's share rounded down leaves under a sompi a fill with the rest, not the sender; a tip's rounded down is the sender's loss (KOB, rounding argument 2: "rounding cannot be farmed") |
| `x` | both limits, the market's | the entry, within what each owner agreed; whether row 11 passes; the counter margins, the prices promised and the bond grow with `x`. An owner that sends gives itself the other's limit, as a taker has the maker's |
| its coins, the copy, its change | | nobody's but its own |

No key, amount or place of a payment is an argument (`DESIGN-COMMITTEE.md` 8a, "Sizes": the tips' output went
because "the key they were paid to was an argument nobody signed"). **CHOSEN HERE: the price is the sender's**,
as `KpfTMatch`'s. The other ways, and why not: the limit of the order that landed first (a part writes an order
anew, and an owner makes its own the younger by a small fill with a second key: `DESIGN-COMMITTEE.md` 8a,
"Limits"); the middle of the two limits (gives the maker's surplus to the taker, and still moves value between two
that both agreed to the band). The tool sends at the limit of the order whose output landed first, as `legacy exec-run`.

## 4. Margin added (d)

`KpfBiDeposit.deposit(who, ageb, slotLen, fixed, moving, side, delta, f)`: the one object at `who`, its moving part 183
bytes and its state the slot's; `side` 1 or 2; `delta > 0`; the margin of that side plus `delta` at most
`MARGIN_MAX`; input `f` landed at or after the time at 85, and the time written is the later of that time and the
position's input's landing plus the max delay (`KpfBackedDeposit` lines 113-122; `backed.rs` `Position::at_will`); one input
and one output under the id, the output the state with that margin and that time and nothing else changed (`KpfTAdd`:
"nothing else changes"), holding at least what the input held and `delta`; the copy goes on.

**CHOSEN HERE: anyone adds, to either side, with no signature on the position** (`DESIGN-BILATERAL.md` 2: "Margin
added ... whoever adds"). An addition only adds to a pot ("an operation that only ADDS to a pot needs no
signature": `DESIGN-COMMITTEE.md` 8a, after F18), and an Executor or a friend may keep a side above its
maintenance. What the other side is due cannot fall: due to A is `clamp(am + gain, 0, pot)`, and `delta` to A
raises the pot and A's raw number by the same, so B's due is the same or more; to B, the same the other way. **Why
the position cooldown**: `KpfTAdd` asked the side's signature "so that nobody else can keep the position moving under its
parties"; with anyone adding, the position cooldown is that guard (two additions in a row, then a max delay between two:
15.10). What it costs: a third party's addition takes a slot, and a side's own addition may wait up to a max delay.
Not in step 1: an addition that cures a liquidation that is stated (13, step 4).

## 5. Closed by both (e)

`KpfBiCloseBoth.close(who, ageb, slotLen, fixed, moving, sa, sb)`: the one object, 183 bytes, its state the slot's; A's
and B's signatures, each of the whole transaction; the id has that one input and no output: whatever the outputs
are, the two signed them (`KpfTBoth` lines 68-93; the book: "two parties that sign do not write what they like
there"). A position under a statement holds another state and is refused; none exists in step 1. Any number of legs
(the fixed part is a hash). It is step 1's only end of a position, and its price is the two's (11.1's condition
"every end has a price" holds of it).

## 6. The scripts (f)

Sizes are the frozen pattern's compiled bytes as `contracts/artifacts/*.json` has them, and an estimate of what
step 1 adds; to be measured.

| Script | Entries | Pattern | Estimate |
|---|---|---|---|
| `KpfOrderPlace` | `place(who, ageb, slotLen, tpl, owner, way, left, limit, margin, tip, ask, least, end, s)`, `release(l, k)` | `KpfTPlace` 768 | 800 |
| `KpfOrderMatch` | `match(...)` as 3.1, `release` | `KpfTMatch` 2,134 | 2,900 (counter margins, prices, the leg's bound, the periods, two surpluses) |
| `KpfOrderCancel` | `cancel(who, ageb, slotLen, tpl, owner, way, left, limit, margin, tip, ask, least, end, s)`, `refund(... , f)`, `release` | `KpfTCancel` 1,156 | 1,250 |
| `KpfBiDeposit` | `deposit(who, ageb, slotLen, fixed, moving, side, delta, f)`, `release` | `KpfBackedDeposit` 630 | 650 |
| `KpfBiCloseBoth` | `close(who, ageb, slotLen, fixed, moving, sa, sb)`, `release` | `KpfTBoth` 416 | 420 |

Every one has `release` (15.20: `KpfLibCopy` copies a script through it), begins with the ten bytes `KpfLibCopy` asks,
and is commented by `contracts/COMMENTS.md` (`tools/check-sil-comments.py`: a header of 34 lines at most, 80
columns, no review id in a comment; the findings go to `docs/spec/scripts/KpfOrderMatch.md`). The match's entry has
`KpfTMatch`'s 22 arguments; `KpfTReplace` went past the engine's 244 stack items while its helpers were calls, and
they were written out in its entry (8a): the match's may have to be. A match's transaction was 3.7 kB of
`KpfTMatch` (8a, "Sizes"); `ARCHITECTURE-CLEARING.md` 4a's measure is "a transaction of a kilobyte or two".

**What each refuses.**

- `KpfOrderPlace`: no signature of `owner` over the whole (`KpfTPlace`; the book); `who[0]` no anchor, or the anchor not
  the one input of its id, or not two outputs under it, or the anchor not written again holding no less
  (`KpfTPlace.enters`); places of `who` that differ (`KpfTPlace`: "an object named at a place nobody reads would be
  spent under no rule"); a way not 1 or 2, `left` outside 1 to 2,000,000,000, `limit <= 0`, `margin <= 0`, `tip < 0`,
  `least` outside 0 to 2,000,000,000, `end` outside 0 to below 500,000,000,000 (`KpfTPlace`); `ask` outside 0 to
  10,000 (2.1); an order holding less than `margin + tip` or than `NOTE_MIN` (`KpfTPlace`; 15.21).
- `KpfOrderMatch`: every row of 3.2 not met; an output more or less under the id (the book, round 8: "an output more
  under the id, by any input, is refused everywhere").
- `KpfOrderCancel`: `cancel` with no signature of `owner` (`KpfTCancel`); `refund` with no input landed at or after `end > 0`,
  or `ageb` below 77,760,000 where `end = 0` (2.3); a state not the fields shown (`KpfTCancel`); any output under the
  id, a second input under it (`KpfTCancel.back`); the owner paid less than all (`off`) or than the value less `k`
  (`end`), or at another place (2.3).
- `KpfBiDeposit`: a moving part of another length (1.2); a state not the slot's; `side` not 1 or 2, `delta <= 0`, a
  margin above `MARGIN_MAX` (`KpfTAdd`); an input `f` landed before the time, a time written other than the rule's
  (`KpfBackedDeposit`; F104); any other byte changed (`KpfTAdd`); not one input and one output under the id, or the output
  holding less than the input and `delta` (`KpfBackedDeposit`).
- `KpfBiCloseBoth`: another length; a state not the slot's; either signature missing, not of the whole, or of another key
  (`KpfTBoth`); an output under the id, or a second input under it (`KpfTBoth`; the book).

## 7. The Rust side (g)

### 7.1 The model first: `crates/kpf-protocol/src/bilateral.rs`

**CHOSEN HERE: a module of its own, and nothing in `thin.rs`, `backed.rs` or `posobj.rs`' readers of 138 and 171
changes.** `Position::moving` chooses its form by `shard` (`thin.rs` lines 1390-1395) and every reserve-backed builder uses
`Position`; a third length there reaches all of them. `posobj.rs` `moving_of` refuses any length but 138 and 171
(lines 248-252) and keeps refusing 183.

- Constants: `BILATERAL_MOVING_LEN = 183`, `BILATERAL_TEMPLATE_LEN = 201`, `ORDER_TAG = 26`, `IDLE_DAA = 77_760_000`,
  `PAY_MIN = 10_000_000`; `ORDER_SIZE_MAX` and `NOTE_MIN` as they are.
- `BilateralTerms { t, market, committee, scale, price_max, dispute_daa, bond_bps }` (its max delay is `t.late_daa`):
  `bytes`, `hash`, `from_bytes` (refuses what is not exactly a template, as `Template::from_bytes`), `leg(n, x)`.
- `BilateralOrder { tpl, owner, way, left, limit, margin, tip, ask, least, end }`: `hash`, `value`, `check` (2.2's
  rows), `share`, `filled(value, n) -> (am, tip share, BilateralRest)`, `ended(value, landed, age) -> (owner, ender)`.
- `BilateralRest::{Nothing, Back(i64), Order(BilateralOrder, i64)}`.
- `Bilateral { t, legs, a_key, b_key, a_margin, b_margin, at_will, dispute_daa, bond_bps, a_counter_margin, b_counter_margin, a_price,
  b_price, count, a_time, b_time }`: `moving` (183), `terms`, `legs_root`, `fixed_hash`, `hash`, `pot`, `bond`,
  `check` (`Position::check`'s rows, the count the legs', two keys that differ), `from_parts(terms, legs, moving)`
  refusing any other length, `added(side, delta, landed, f_landed)`.
- `counter_margin(w, ask, mmr)`, `promised(long_side, x, c, n, scale, price_max)`, `worth(n, x, scale)`.
- `bilateral_match(tpl, long, long_value, short, short_value, n, x) -> Result<BilateralMatched { position, tips, long, short }>`,
  refusing what 3.2 refuses, row by row.

### 7.2 Builders: `crates/kpf-protocol/src/bilateral_build.rs`

As `thin_build.rs` `order_place`, `order_match`, `order_cancel`, `order_expire`, `both_close`: `bilateral_place(lib,
anchor, script, o, p)`, `bilateral_match(lib, tpl, long, short, script, n, x, p)`, `bilateral_cancel(lib, order, script, p)`,
`bilateral_refund(lib, order, script, p)`, `bilateral_deposit(lib, position, script, side, delta, p)`, `bilateral_close_both(lib, position, script,
to_a, to_b, p)`; each builds one transaction, verifies it in the engine, and returns what it wrote. `posobj.rs` gains
two kinds of object (a bilateral order, a bilateral position), read by their own functions. The five scripts join
`thin_artifacts.rs` `SCRIPTS` (75 to 80): a new library (`KpfObject`: "a new operation ... is a new library").

### 7.3 Commands (`crates/kpf-cli/src/bilateral_cmds.rs`; HELP, after the book's lines)

**CHOSEN HERE: `two-` before each name.** `legacy order-place`, `legacy order-match`, `legacy order-cancel`, `legacy order-expire` are the
frozen family's commands (`lib.rs` lines 760-763); `pair` is the oracle family's flag.

```
Bilateral positions (no reserve: docs/DESIGN-BILATERAL.md 13, and -STEP1)
  Every command below takes --funder KEY, --node URL or --funding FILE, [--submit] [--out-dir DIR] [--script FILE].
  order place        --market M.json --direction long|short --units N --price KAS --margin KAS [--counter-margin-bps N] [--tip KAS]
                   [--min-fill N] [--expiry DAA | --days N] [--dispute-period 600] [--bond-bps 1000]
                   --anchor FILE | --registry R-tx.json   an order for a bilateral position; it says before it is placed
                   the most the position can pay its owner: the other side's margin, at least the counter margin asked
  order match        --long FILE --short FILE [--units N] [--price KAS] [--past-expiry]   anyone: two crossing orders
                   become a bilateral position; the tips are the sender's (default: all both allow, at the limit of
                   the order that landed first)
  order cancel | order refund   --order FILE   its owner cancels it; anyone refunds it after its expiry, for the tip left
  position deposit          --position FILE --side a|b --amount KAS   anyone adds to a side's margin
  position close --both        --position FILE --to-a KAS --to-b KAS --key A --key B [--partial FILE]   both sign
```

`show` and `registry read` read the two new kinds. The tool's defaults: an ask of 0 (the maintenance); a min fill
of the units whose share of the order's margin is 5 KAS, at least 1 and at most the units (**CHOSEN HERE**, so that
every position and every rest the tool writes holds 15.21's 5 KAS; KOB's default is 10 KAS worth at the limit, F8's a
tenth); no part or rest below 5 KAS unless `--small`; a match whose tips do not pay its fees is not sent (F21).
Not in step 1: the loop (`executor run --jobs`), `book`, `buy` and `sell` over bilateral orders (step 3).

### 7.4 Tests at the engine (`crates/kpf-protocol/tests/bilateral_step1.rs`; the command line in `kpf-cli/tests/bilateral_cli.rs`)

| Test | Shows | Refuses |
|---|---|---|
| `bilateral_layout` | a `Bilateral`'s 183 bytes hold each number at 1.1's place and read back whole | 138, 171, 180, 182, 184 bytes; a max delay not the terms' |
| `two_forms_apart` | `posobj` and `Position` refuse 183; every script of 1.3 that takes a moving part, shown a bilateral position by a signature script built by hand, fails | each of the five new scripts shown a 138 or a 171 |
| `bilateral_place` | an order placed through an anchor by its owner, holding `margin + tip` | each field out of range, unsigned, another key, a sompi short, below `NOTE_MIN`, the anchor not written again, a third output |
| `bilateral_cancel` | the owner takes it off and has all at its index | another key, a sompi less, another place, an output under the id |
| `bilateral_refund` | after `end` anyone ends it, the owner paid all but the tip, the ender the tip; a no-end order after 90 days | an input landed a block before `end`; `ageb` a DAA short; `k` a sompi above its cap |
| `bilateral_refund_soft` | an order past its end and not ended is matched | the tool's match without `--past-expiry` |
| `bilateral_match_whole` | two orders matched whole: A long, the margins, the counter margins at `max(ask, mmr)`, the prices, a count of 1, zero side cooldowns; the tips the sender's; model and script agree to the sompi | the position a sompi short, any byte of its state off |
| `bilateral_match_parts` | parts down to the last: each order's margin and tip, summed over its positions and what the sender had, are what it held, to the sompi | a rest a sompi short, below `NOTE_MIN`, a field off |
| `bilateral_match_price` | `x` at each limit and the market's | `x` a unit outside each, `x = 0` |
| `bilateral_match_margin` | a side at exactly the other's counter margin; an ask of 0 at the maintenance | a sompi less of either |
| `bilateral_match_units` | `n` at a min fill, at all that is left | below a least and not all, above a left, a left above 2,000,000,000 |
| `bilateral_match_template` | | two templates, a byte off, a max delay not the terms', dispute 0, bond 0, a leg beyond its bound |
| `bilateral_match_self` | | two orders of one key (script and model) |
| `bilateral_match_shape` | | two longs, the short first, `who[2] != who[1]`, one order twice, a third input under the id, an output more or fewer |
| `bilateral_match_back` | a used-up order's surplus of 0.1 KAS or more paid to its owner at its index; below, the sender's | paid to the sender's key, a sompi less |
| `bilateral_match_beside` | | a match beside an addition, an `off`, a second match or a `meet` of the same id |
| `bilateral_match_random` | 500 random pairs at scales 1, 100 and 10^8: the script takes what the model takes, and each accepted one a sompi off is refused; the loss from `x` to each price promised is at most its counter margin, and one price unit further `n (d + 1) / scale` passes it | |
| `bilateral_match_edges` | sizes at 2,000,000,000, scale 10^9, `x` at the limit, an ask of 100 %: no overflow where the model takes it | what the model refuses |
| `bilateral_deposit` | anyone adds to A or to B; the time written; a second at once, a third after a max delay | `delta` 0, above `MARGIN_MAX`, side 3, `f` a block early, the time a block off, a counter margin or a price touched |
| `bilateral_deposit_harmless` | at 2,000 random prices each side's due after a third party's addition is no less than before | |
| `bilateral_close_both` | both signatures end it as they signed | one signature, a third key's, not of the whole, an output under the id |
| `bilateral_story` | placed, a part matched, added to by a third key, closed by both, the rest ended: coins in are coins out less the fees and 0.002 KAS a copy | |
| `bilateral_library` | the library of 80 passes `lib_check`; `KpfLibCopy` copies each new script | |

## 8. What step 1 does not do, and where a reviewer should look first (h)

**Not done, by 13**: no hand-over of a side and no liquidation over a statement (step 2); no statement of any kind on a
bilateral position (1.3); the book over both forms and a reserve's holder taking an order (step 3); no going out of the
middle (step 4); no liquidation that hands a side on (step 5); no node (step 6); no cover (decision 5); one futures leg,
no option; no reserve's side to a user (decision 6). So in step 1 **a bilateral position ends by both signatures alone**:
a side that will not sign holds the other's margin. That is a fact of the engine, not of a node, until step 2.

**Hazards, the first to look at.**

1. **Two layouts in one library.** 138 and 183 mean the same at 0..138 but at 84..93; 171 means other things at
   120..138. The rule is 1.2; 1.3 is the list to check line by line. The 138 form's readers (`KpfStmtAnswerWithdraw`,
   `KpfStmtAnswerClose`, `KpfStmtVoidWrongKind`, `KpfStmtAnswerWithdrawTwoLegs`) stay in the library with nothing to read (`docs/spec/scripts/README.md`,
   "for the last phase").
2. **A 183 state that no match wrote.** `KpfStmtApply` writes under the id any state a statement says, flag 0
   and ledger notes (lines 129-181), once nobody disputed it in its period. A false statement on a reserve-backed position nobody
   disputed can leave an "account of two" under the id that no owner signed (`DESIGN-BILATERAL.md` 10.3: "a false
   statement nobody disputes: the gain is taken"). In step 1 nothing reads two bilateral positions together, so such an
   object holds only what was put in it; step 4 must not rest on "whatever is under the id was matched" (F11).
3. **Unsigned division of a pot.** None in step 1: a match puts each order's coins in its own side only, an addition
   adds, the end is signed by both. The line stands for what follows: what splits a pot needs a price or both
   signatures (F15, F16), and what moves between two margins is added to an ask (F18).
4. **An order's coins.** At placement `margin + tip` and anything more; at a match the shares go to the position and
   the sender, the rest with the order; at a full fill the surplus to its owner from 0.1 KAS, the sender's below;
   at an end the tip left to the ender, at most the value less a note's least. Every sompi has an owner (2.3, 2.4).
5. **A self-match. CHOSEN HERE: refused by key in the script** (3.2, row 3), as `match_orders` refuses it and
   `KpfTMatch` did not; `KpfBidMatch` matches one key with itself for no fee instead (15.24, M4): a position of one owner
   is no bilateral position. Two keys of one user are not seen (15.24, K5): such a position is its owner's own margins.
6. **Rounding of parts.** Margins and tips by share rounded down, whole at the last part (no drift); a counter margin
   rounded up and a price promised rounded down, a part at a time, nothing carried. `bilateral_match_parts` asserts it.
7. **Storage mass.** The scripts' floor is 0.2 KAS (200,000 of a block's 500,000 for an output under an id: 15.21);
   a match writes up to three such outputs and two plain ones. At the scripts' least a match does not fit a block;
   at the tool's 5 KAS each it does.
8. **Anyone adds.** A third party can use the position cooldown so that a side's own addition waits a max delay (4).

## 9. Open for the reviewer

1. Is a length of its own with no statement on it the right cut for step 1, or should kinds 2 to 4 on 183, with the
   two side cooldowns, move here from step 2?
2. Is the ask as a rate (with `max(ask, mmr)` at the match) right against F6, which was closed with an ask in coins
   shared across parts?
3. Should the price promised round toward the one promised (the counterparty of the match then not quite covering
   it) rather than toward the counter margin?
4. Is the position cooldown enough when anyone adds, or should an addition be signed by a side, as `KpfTAdd` and
   `KpfBackedDeposit` asked?
5. Is the price the sender's to choose within both limits still right where the position is two users' and no
   intermediary's?
6. Payments at an order's own index: can any script that runs beside a match, under another id, ask the same
   output?
7. Should the scripts' floors (orders, rests, the position) rise to 15.21's 5 KAS, so that what a script allows is
   what a block takes?
8. What must step 4 hold so that a 183 state written by an undisputed statement (hazard 2) takes nothing from
   positions that were matched?
9. One tip for a match and an end: is a whole tip at the end, larger than a part's share, what a user means?
10. Are the template's checks in the match (the periods, the leg's bound) enough, with the terms' ranges left to the
    tool?

## 10. The review of this paper, and what it changes (2 December 2026; one reviewer, on paper; S1 to S9)

Verdict: step 1 may be built **at the engine only** once S1, S2, S4 and S5 are on the paper. They are here.
**Where this section and the sections above differ, this section holds.** The reviewer's count of the choices
is 22 (the self-match is the last); its numbering C1 to C22 is by the order they appear.

**Found sound** (so not to be done again): no script of the library takes an account of 183 bytes as one of
another length or the reverse (the compiler writes a size check for every parameter of a fixed size:
`vendor/kob/vendor/silverscript/silverscript-lang/src/compiler/compile/statement.rs`; the four scripts that
take `byte[]` list their lengths, 183 not among them; `fixed` is 32 bytes); the same-id rule; the cushions'
places against `KpfTStepEnd` and `Account::floor`; the rounding and the bound of 3.3 for an ask and a
maintenance rate of 10,000 at the most; `share` summing over parts; an order not ended early; `KpfTBoth2`.

| | Changed |
|---|---|
| **S1** (high) | **The five scripts are in no library of the default build.** They are a list of their own behind a cargo feature `two`, as the position family is behind `legacy`: the default build, its library of 75 and its tests do not change (section 13: "what is not touched"). The `two-*` commands are of that feature and, in step 1, **take no `--submit` and no `--node`**: an account of two is ended in step 1 by both signatures only, and one on a node would hold a side's margin for good where the other never signs. 7.2's "join `SCRIPTS` (75 to 80)" is struck. A library with these scripts holds nothing of value on any node before step 2 |
| **S2** (medium) | Hazard 2 is true and wider: `KpfTChangeSettle` writes under an object's id any state a statement nobody disputed says (its flag 0, and every note of flag 2), so an ORDER (tag 26) and an account of 183 can stand under a registry with no `KpfTPlace2` behind them. **No script relies on "born by `KpfTPlace2` or `KpfTMatch2`".** `KpfTMatch2` asks again every range a placement asks, of both orders: tip 0 to `MARGIN_MAX`, margin above nothing and no more than `MARGIN_MAX`, ask 0 to 10,000, keep (S4), least, end; and reads values from the inputs (as `KpfTMeet` does). `KpfTOff2`'s end asks a tip of nothing or more and an output of a note's least or more. Hazard 2 is to be read so |
| **S3** (medium; to be decided before step 2) | C8's reason is wrong (S2): an order in somebody's name that its owner did not sign CAN stand under the registry. The signature stays. Planned for step 2's paper: objects of two under **a registry of their own**, whose anchors only `KpfTPlace2` spends, so that no statement on a covered account or a shard writes there. Until then step 1 is of the engine |
| **S4** (medium) | The cushion a side keeps is set by the OTHER order's ask, up to all of the worth, and a take's floor reads it: an owner that brought 50 % and asked the maintenance is held to 50 % by a counterparty that asked 50 %. **An order says `keep`**: the most cushion, in basis points of the worth, its owner accepts to be held to (the maintenance where nothing is said). The match asks, of each order, `max(the other's ask, the maintenance rate) <= its own keep`. This is decision 1's "what a side brings above the maintenance is its own choice" |
| **S5** (medium) | Margin added by anyone moved an account's time at will for a sompi, and every respend kills a close both signed. **An addition is a note's least (0.2 KAS) or more**, as `KpfTAddC` asks of a shard: whoever holds an account busy pays its two users. The paper of step 2 says which operations are not held to the time at will (a cure, a step) |
| S6 (low) | 1.3's table leaves out 25 scripts with typed parameters (all refuse 183 at entry). The test `two_forms_apart` goes over EVERY script of the library, not the table's |
| S7 (low) | At an end, whoever ends the order is paid one least fill's share of the tip (`share(tip, max(least, 1), left)`), not all that is left of it; a note's least still returns to the owner |
| S8 (low) | The match asks a maintenance rate above nothing and no more than 10,000; the placement asks margin and tip no more than `MARGIN_MAX` |
| S9 (low) | The help of `two-order` says that only `two-off` protects an order whose limit is stale or whose end is past (it is matched at whatever price within both limits its sender picks); the tool refuses an end in the past |

**The ten questions, as the reviewer answered them**: 1 yes at the engine with S1; 2 yes, with S4; 3 no:
rounding stays toward the cushion; 4 a floor on additions (S5), not a signature; 5 yes for step 1 (the frozen
`KpfTMatch`'s; a third party that sends can sell the band between two limits: recorded); 6 no clash of the
places (one test with an order paid at its own index beside a payer at `-4*j`); 7 no; 8 a registry of its own
(S3), and in step 4 each account held to its own input's value and fields; 9 no: S7; 10 nearly: S8.

Not checked by the reviewer, and so the builder's to find: sizes, the 244 places of the stack for the match's
arguments, the storage mass of each transaction's outputs.

## 11. Built at the engine (2 December 2026; read by no reviewer at the engine yet)

Behind the cargo feature `bilateral`: five scripts, pinned under `contracts/artifacts/bilateral/`; `bilateral.rs`, `bilateral_build.rs`,
`bilateral_artifacts.rs`; the bilateral commands; 26 tests at the engine (`bilateral_step1.rs`) and one at the command line
(`bilateral_cli.rs`). The default build is as it was: 859 tests passed and none failed, and with `--features bilateral`
886 (run by the author after the builder).

| | compiled | its transaction |
|---|---|---|
| `KpfOrderPlace` | 841 bytes | a placement 1,891 |
| `KpfOrderMatch` | 2,996 | a match 4,483 (one order's rest written) |
| `KpfOrderCancel` | 1,370 | |
| `KpfBiDeposit` | 549 | an addition 1,580 |
| `KpfBiCloseBoth` | 420 | a close 1,593 |

Found while building: the match first asked 245 of the 244 places of a script's stack and was written again
with no check dropped (there is no place to spare for a check more); a match at the scripts' least (0.2 KAS)
is refused for storage mass, a position needing 0.41 KAS at the least; a library of the 80 needs 8 KAS a copy.
A match is 4.5 kB, above what the paper expected.

Not built as the paper said: `posobj.rs` does not know the two kinds (an existing file; the bilateral objects are
read by `bilateral.rs`); the builders do not verify at the engine themselves (the tests and the commands do).

**S1, as the founder amended it the same day** ("it may be used on the testnet"): once this is read at the
engine, the bilateral commands take `--node` and `--submit` on testnet-10, with a library of the 80 that a build
with the feature writes. The default library stays the 75. Not the mainnet.

## 12. Read at the engine (review T28; 2 December 2026; one reviewer; its ten tests in `auditT28_two.rs`)

**Nothing critical, high or medium in the five scripts.** Every way it tried to take or to lock coins against
this paper was refused, and the model took and refused what the engine did: 2,000 random matches (1,883 run:
292 taken, 1,591 refused by both; forged orders with every range off by one, units above what is left, prices
outside each limit, templates past their bounds, self-matches), 300 additions, 300 ends, 1,000 parts of one
unit (margin, tip and surplus kept to the sompi; a sender's choice of units moves nothing from an owner). No
script of the 75 reads tag 26 or 183 bytes; the feature's gate is real. Its verdict: step 1 may go to
testnet-10 with no script changed.

| | | What was found | To do |
|---|---|---|---|
| T28-1 | medium | the test `two_forms_apart` proves nothing: every other argument is zero, so each script fails at its first line before it reads the account (it "refuses" `KpfTAdd2` shown the right account too). The protection holds by reading the compiler; a later script that took 183 bytes would not be caught | the test given real arguments and one script that is to pass; **before step 2** |
| T28-2 | low | "not of the whole" is tested with bytes no signature check takes: the checks are sound (the reviewer's test with real signatures of the other kinds) | valid signatures of other kinds in the tests |
| T28-3 | low | units above what an order has left are refused in the tests by another line; the line itself works (the reviewer's test) | the short given a surplus in that test |
| T28-4 | low | only the long's `keep` is varied | the mirror |
| T28-5 | low | the match reads a template's numbers by place and not its push bytes: a template with a wrong push is matched where the tool refuses it. Only owners that hashed such bytes meet so | said here: a template's form is the tool's; a script of step 2 does not trust a fixed part's push bytes |
| T28-6 | low | `two-close` pays what the two say and gives what is left of the account to whoever funds | refused unless the two parts are all the account holds: **with the change that opens `--submit`** |
| T28-7 | low | `docs/spec/forms.md` has no order of tag 26 and no layout of 183; no `docs/spec/scripts/KpfTMatch2.md` | to be written |

Not checked by it: storage mass beyond what the tests print; an Executor or an index on a registry that holds
objects of tag 26; a node.

## 13. On a node (live run 33, testnet-10; `docs/LIVE-33.md`)

After T28's findings were applied (the tests sharpened, a close that pays exactly what the account holds, the
commands opened to testnet-10 alone; 897 tests with the feature, 859 without): a library of the 80 and a
registry, two orders, a match by a third key (5.1 s), an addition (4.0 s) and a close by both (2.8 s). Each as
the engine had it. A second round the same day: a part of an order (3.5 s), what rests taken off by its
owner (2.8 s), an order ended by a third key after its end (12.0 s with the coin it sends itself). An end
tried before its time and step 2 are not run.

