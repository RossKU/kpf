# The two switches: with a reserve or without, with a holding fee or without (on paper)

Status: read by one reviewer (the section "Read against the code"); Part A built as its review left it (the last
section, "As built, Part A"); Parts B to E on paper. Read against the committed state `4bb1ccd`; the working tree was
not read. It answers the founder's word of 3 December 2026, "first make the skeleton selectable: one chooses reserve
or isolated, and position fee yes or no", and the sentence at the head of `GLOSSARY.md`. WHOLE is `DESIGN-WHOLE.md`,
STEP1 `DESIGN-BILATERAL-STEP1.md`, LEGS `DESIGN-STEP2-LEGS.md`, STEP3 `DESIGN-STEP3-OFFERED.md`, REST
`DESIGN-BILATERAL-REST.md`, BEHIND `DESIGN-BOND-BEHIND.md`, 15.19 is `ARCHITECTURE-CLEARING.md` 15.19. Numbers are
marked (m) measured or read at `4bb1ccd`, with where; (c) computed, with how; (e) estimated. **CHOSEN HERE** marks a
choice with its reason. New script names follow `NAMING-AUDIT.md` 10 (`Kpf<Scope><Verb>[Qualifier]`) with one new
qualifier, `HoldingFee`; they are proposed, not fixed.

## 0. What this settles, and what stays unsafe

**Settled here.**
1. **One entrance** (Part A). `buy`, `sell`, `book`, `show` and `executor run` serve both forms. No `--reserve FILE`
   means a bilateral position; no `--fee-bps` means no fee. With no flag a user gets a bilateral position with no fee,
   the founder's nine tenths. All of it is tool, and the gate of the feature `bilateral` goes.
2. **The fourth cell** (Part B). A bilateral leg with a holding fee is 129 bytes: the 111 of today's leg and two
   numbers, the fee a unit a day and the time it is counted from. The fee comes from the orders' template, which both
   owners sign; above zero the long pays the short. It is counted in every statement's rows and paid at a withdrawal,
   a close, a liquidation and a net. Five new scripts, no built script changed. A position with no fee leg is byte for
   byte today's: the switch costs nothing where it is off, but five copies in a library.
3. **One flag** (Part C). `--fee-bps N` means in both forms "this side pays its counterparty N basis points of the
   entry's notional a day". The forms differ in who may be paid, when it is paid and for how long it is counted.
4. **What stays asymmetric** (Part D), each row with what would reopen it.
5. **The order of building** (Part E), and one library of 94 scripts for step 3's testnet run and this.

**Not given, said first.**
1. A reserve-backed position is backed by a reserve that a lie nobody disputes can still empty. Step 1 narrows X15 (a
   dispute period of 600 DAA at the least, a withdrawal by the holder alone) and does not close it: an attacker's own
   position still writes a ledger note another's reserve pays (T31-1, step 4). Decided: nothing of worth in a reserve
   before the payout limit (step 5). Cells 3 and 4 below carry this.
2. A bilateral position: a lie nobody disputes within 600 DAA takes the other side's margin in it (T29-9). Step 3's
   watch and delegate are built and have run on no node.
3. A holding fee protects nobody. It is a payment between two sides that agreed to it.

## 1. What this rests on

| Fact | Where (at `4bb1ccd`) |
|---|---|
| A bilateral position's moving part is 183 bytes; the form is the length; a byte more is a new form | STEP1 1.1, 1.2 |
| A leg is 111 bytes. A bilateral leg's 33..66 is its committee; a reserve-backed leg's 33..66 is its time, how long before that time its fee is counted from, its fee a unit a day, and nothing | `docs/spec/forms.md`, "The fixed part"; `KpfOrderMatch.sil` 277; `KpfBackedOpenLeg.sil` 207-246 |
| Four scripts show a bilateral leg whole, each typed 111 bytes: `KpfStmtAnswerRow` (`byte[111] leg`, line 151), `KpfBiAnswerPrice` (`byte[111] leg`), `KpfBiMerge` (`last1` and `legs2`), `KpfBiNet` (`legs`). `KpfOrderMatch` writes one | the scripts |
| No other bilateral script reads a leg: `KpfBiState` takes the terms and the root (`form`, 122 bytes, line 139); `KpfBiAnswerWithdraw` and `KpfBiAnswerClose` read the rows' sums and chains as given; the hand-over, the addition, the close by both, the offered side, apply, void and dispute see the root as a hash | `KpfBiState.sil` 139; `KpfBiAnswerWithdraw.sil` 217, 295 |
| A withdrawal writes the position again with the last row's second chain as its root and A's gain moved into A's margin | `KpfBiState.sil` 242-256 |
| `KpfStmtAnswerRow` is one of the default build's 75 | `thin_artifacts.rs`, `SCRIPTS` |
| Orders hold the hash of a 201-byte template; `KpfOrderPlace` and `KpfOrderCancel` see only the hash; `KpfOrderMatch` types it `byte[201]` | STEP1 1.4; `KpfOrderMatch.sil` 135 |
| `KpfOrderMatch`: 3,061 bytes (m, the pinned manifest), 25 arguments, 119 of 244 stack places at its deepest run (m, LEGS "As built"); its first writing asked 245 and was written again in blocks (LEGS 128) | as said |
| The reserve-backed fee: a unit a day, 0 to a two-hundredth of the entry, ticks of 864 DAA, 10^6 ticks at most, rounded up, off the user's gain, paid where the leg closes; a leg with a fee an eighth of the largest at most | 15.19; `KpfBackedOpenLeg.sil` 234-246; `KpfBackedAnswerRow.sil` 372-393 |
| A fee of nothing is taken wherever the reserve-backed form reads one, and runs no fee code | `KpfBackedOpenLeg` 241 (`hfu >= 0`); `KpfBackedAnswerRow` 381 and `KpfResCallClose` 219 (`if (hfu > 0)`); `KpfBackedNet` (`cs == 0` asks `fp == 0`); `KpfBidPlace` 118 (`fmax >= 0`) |
| `leg open --fee-bps N` turns N into a unit's fee at the entry, rounded down, and writes a negative N as nothing | `reserve_cmds.rs` 3693 |
| The default market: maintenance 500 basis points, tolerance 50, liquidation fee 50, max delay 100 DAA | `cmarket.rs` 134-142 |
| A library takes no script after its genesis: `KpfLibCopy` copies a script already under the id | `KpfLibCopy.sil`, its header |
| The library of both families: 89 scripts, 90 copies, 9 KAS a copy by the tool's rule (810 KAS); 8 KAS fits a block | STEP3 "As built, part A" |
| The default build passes 979 tests; the build with `bilateral` 1,182 | the message of commit `aae565d` (not run here) |
| 16 test targets ask for the feature (9 in `kpf-protocol`, 7 in `kpf-cli`); 39 lines under `crates/` say `cfg(feature = "bilateral")` | the two `Cargo.toml`; a search |

## Part A. The skeleton as the user meets it: one entrance, two switches

### A.1 The four cells as built

| | No holding fee | A holding fee |
|---|---|---|
| **Without a reserve** (both sides isolated: a bilateral position) | built, behind the feature: `order place`, `order match`, positions of 183 bytes | **not built**: Part B |
| **With a reserve** (the user's side isolated, the other side cross: a reserve-backed position) | built: a leg whose fee is nothing, at no cost (section 1) | built: `leg open --fee-bps N`, N from 1 to 50 |

### A.2 One entrance

The rules:
1. `--reserve FILE` given: the reserve-backed form, under that reserve. Not given: the bilateral form. A command that
   names an object's file reads the form from the file, as every verb of both forms does today (`lib.rs`, `form_of`).
2. `--fee-bps N` given: rows and entries with a holding fee, N being the most this side pays a day (negative: the
   least it is paid). Not given: no fee.
3. No flag: a bilateral position with no fee.

| What the user asks | Without `--reserve` (bilateral) | With `--reserve FILE` (reserve-backed) |
|---|---|---|
| `buy` / `sell` at a limit | first the offered sides of the market whose effective entry crosses the limit (`offer take`, a transaction each); then each resting order of the other direction that crosses, by an order of the user's own at the limit and a match sent at once (`order place`, `order match`); what is left rests as the user's order | as today: the best offered positions taken; what is left is said, or with `--rest` placed as a bid (`bid place`) |
| `buy` / `sell --position FILE` (to leave) | the side offered at the limit (`offer place`), taken by whoever pays; `--close` closes alone at the feed's price instead (a statement: about two minutes) | as today: the position handed to the best bids |
| `order place`, `order match`, `order cancel`, `order refund` | as today | refused, naming `bid place` and `offer place` |
| `offer`, `bid`, `position`, `leg`, `statement` | the form from the file, as today | the same |

**CHOSEN HERE: a bilateral `buy` is an order and a match until `KpfTFill2` exists.** The founder's tenth ("taken by
whoever chooses to take it") then needs no new script: a taker's loop takes a resting order by placing a crossing
order and matching it, two transactions of about 12 s together (m: 6.2 s and 5.9 s, LIVE-35 line 14; a second placement took 4.4 s). `KpfTFill2` makes it one
transaction; STEP3's open question 7 calls it convenience, not safety. Either way the resting order is matched at
any price within both limits: only `order cancel` protects a stale limit (the help of `order place`).

**CHOSEN HERE: no `--fee-bps` means no fee in both forms.** A reserve-backed `buy` today takes rows with a fee and
counts the fee owed into the price (`reserve_cmds.rs`, `trade_cmd`). Under one meaning it takes them only when told
the most it pays. This changes what a reserve-backed `buy` takes: it is in E.3 for the founder.

### A.3 One book

`book --dir DIR --market M.json [--reserve FILE ...] [--committee FILE] [--price KAS] [--form any|bilateral|reserve-backed]`:
every bilateral order, offered side, reserve-backed offer and bid of the folder in the market, on one price axis, best
first. Each line says its two switches and what it is:

```
XAG/KAS                                                 index 17.40 (feed)
ASKS (whoever takes it holds a long)
  17.46   2.0   isolated     no fee          order; expiry soft 13:05; counter margin asked 5 %
  17.47   1.0   isolated     pays 1.00 bp    order (the long pays the short 1 bp a day)
  17.48   1.0   isolated     no fee          offered side, effective entry, one leg
  17.50   3.0   reserve R1   no fee          offered long; R1 holds 2.1 times its requirement
BIDS (whoever takes it holds a short)
  ...
NOT RANKED: an offered side of a committee below the line; a max delay below 50 DAA
```

- A bilateral order stands at its limit; an offered side of one leg at its effective entry (STEP3 6.3), less the fee
  owed to the present where its leg carries one; one of several legs beside the book, as today.
- A reserve-backed line names its reserve by the file's name (never a hash) and says what it holds against its
  requirement (WHOLE 4.7).
- A fee is said as the taker of the line would pay it: of an ask, the long's; of a bid, the short's.
- `--form` narrows; `any` is the default. Today `book` without `--form` is the reserve-backed book and `--form any`
  is refused (`lib.rs`, the dispatcher).

### A.4 `show`, `executor run`, the watch's loop

- `show --object FILE` reads the form from the file. Today it sends every file to `reserve_cmds::show_cmd`. Of a
  bilateral position it says the legs, both margins and counter margins, both side cooldowns and their parity, the
  prices promised, and of each fee leg its fee a day and what is owed to the present; of an order, an offered side
  and a statement what it says; of a statement with `--prices`, its first wrong point, as for the reserve-backed form.
- `executor run --dir DIR` reads every object of the folder by its form. Over bilateral positions of `--keys` or
  `--watch-for` it is STEP3's loop (`bwatch.rs`); for each `--reserve FILE` given it does the reserve-backed duties
  in the same round. Today the presence of `--reserve` picks one loop or the other.
- A job's name means one thing: `keep` is every keeper's duty the form has (bilateral: apply, void, lapse, dismiss;
  reserve-backed: those, `notes` and `expire`); `watch` disputes and answers; `liquidate` uses the participant's own
  key; `take` is the taker's own (KOB's sense) with `--take-max`: offered sides and resting orders of the bilateral
  form, offers of the reserve-backed. `take` is never an Executor's act for another (GLOSSARY, "Chosen while
  renaming").

### A.5 The bilateral form in the default build

The gate's reason (STEP1, review S1): no library of the default build holds a bilateral script before step 2. Steps
2 and 3 are built; the tool refuses mainnet (the help's first line), and the bilateral commands every network but
testnet-10 (`bilateral_cmds.rs`, its help). Removing the
gate changes no compiled byte. What it costs, and the two ways to make the default library:

| | One binary, the library of both as the default (recommended) | One binary, the 75 as the default | The gate kept |
|---|---|---|---|
| `library create` writes | the library of both families: 94 scripts with Part B (89 today), 9 KAS a copy, 864 KAS with a fee pool (c: 96 outputs; SW-11), 855 without; of 89, 819 and 810; `--form reserve-backed` the 75 | the 75: 7 KAS a copy at the rule's least, 539 KAS with a fee pool (c: 77 outputs; SW-11), where its own default is 2 copies at 10 KAS (152 outputs, 608,000 of storage mass: SW-11); `--form bilateral` the library of both | the 75 |
| Its genesis's storage mass | 426,667 of 500,000 at 9 KAS with a fee pool (c: 96 x 4 x 10^12 / 9 x 10^8; SW-11) | 440,000 at 7 KAS with a fee pool (c: 77 x 4 x 10^12 / 7 x 10^8; SW-11) | |
| Tests in the default run | at `53bb77c` 988 and, with the feature, 1,204 (m); one run of both after the gate goes ("As built, Part A"): 17 targets lose `required-features` | the same | 988 |
| The help | one list: `BILATERAL_COMMANDS` joins `COMMANDS`; `help_cli.rs` holds it | the same | two |
| `kpf-artifacts check` | pins the 75 and the bilateral list in every build | the same | the bilateral list only with the feature |

**Recommended: one binary, and the library of both as the default.** The one entrance is the default; a library made
by default then serves all four cells, and a folder holds objects of one library. The cost is 325 KAS a library more
than the 75 alone (c: 864 - 539, both with a fee pool; SW-11), paid once by whoever makes it. The 75 stays for a deployment of reserves alone.

### A.6 What a user is told before it signs, cell by cell

| Cell | It faces | What backs its gain | What it pays by the day |
|---|---|---|---|
| **No reserve, no fee** | one participant, by key: the owner of the order matched, or later the taker of a side offered. A `buy` against a resting order is two transactions: until its match lands, anyone may match the user's crossing order first (at no worse a price: it stands at the resting order's limit, its least fill all of it), the resting order's tip going to whoever matches first; and a race can leave it resting at that price (SW-4) | the other side's margin in the position, at least the counter margin this order asked, at most all of that margin; nothing beyond it. "A lie nobody disputes within 600 DAA takes your margin: run your watch or a delegate" | nothing. Each operation pays its network fee and the oracle fee, 0.002 KAS (m: `ORACLE_FEE`), which stays in the copy of the script it used: the bilateral library has no fee pool, so it reaches no committee (SW-3) |
| **No reserve, a fee** | the same | the same; the fee it is paid is part of its gain, so also bounded by the other side's margin | "you pay (or are paid) N bps a day of the entry's notional: X KAS a day at this size; counted from the match; paid at each withdrawal, close or liquidation; at a constant price your margin above the maintenance less the tolerance lasts D days" |
| **A reserve, no fee** | the reserve's holder (one key), and through its reserve every other user of it (its gross shown) | that reserve, as far as it holds; and, once step 5 is built, at 5 % of it at once and 2 % an hour. "Nothing of worth in a reserve before step 5: a lie nobody disputes can still empty it (T31-1)" | nothing |
| **A reserve, a fee** | the same | the same | "you pay the reserve's holder N bps a day: X KAS a day, off what your leg gains, paid where the leg closes; you are never paid a fee" |

Said beside the cells (SW-13): an offered side of a bilateral position is taken whole (`KpfOfferTakePart` is the
reserve-backed form's alone); a bilateral statement sent is waited for until its time and killed where it has not
landed, where a reserve-backed one is sent and the command returns; and only a reserve-backed library made with
`--committee` has a fee pool. A reserve-backed `buy` with no `--fee-bps` shows the offers whose leg charges a fee and
takes none of them unasked, saying the flag that takes them (SW-14).

### A.7 What is tool only

| Item | Tool only |
|---|---|
| The gate removed; the default library chosen | yes (no compiled byte) |
| `buy` / `sell` without `--reserve`; `--rest`; `--close` | yes |
| `--fee-bps` as one flag on the reserve-backed commands; a negative refused there | yes |
| One `book`, `show` by the form, one `executor run` over both forms | yes |
| The four cells' sentences | yes |
| `--fee-bps` on a bilateral order, and a bilateral position with a fee | **no**: Part B, five new scripts and a library |

## Part B. The fourth cell: a holding fee on a bilateral position

STEP3 section 5 judged it out of step 3 and "a decision of its own". This part designs it to the level of bytes.

### B.1 Where the fee and its clock live

**A leg that carries a fee is 129 bytes:**

| Bytes | What |
|---|---|
| 0..111 | today's leg: `push(market)`, `push(committee)`, the scale, the price limit, the size, the direction (1 or 2: A long or short), the entry |
| 111..120 | the fee a unit a day, written as a price is (for `scale` units), signed: above zero the long of this leg pays the short, below zero the short pays the long; never zero |
| 120..129 | the time it is counted from, in DAA |

Why there, and not elsewhere:
- **Not the 183 bytes.** A byte more is a new form, and every script that takes a bilateral position types 183
  (STEP1 1.2, rule 2).
- **Not the terms.** Positions of different terms never merge (REST N8; `KpfBiMerge` hashes both positions with one
  `terms`). A fee in the terms would split one counterparty's pot in two: separate margins ask 11.4 % of the notional
  where one pot asks 6.0 % (WHOLE Part 3, forms 1 and 2).
- **Not the leg's 33..66**, where the reserve-backed leg says its fee: a bilateral leg's committee is there, and
  `KpfBiAnswerPrice` reads it. A reserve-backed leg's committee is its reserve's row's.
- **In the leg**, each leg keeps its fee and clock through a merge (legs side by side), and a leg with a fee and one
  without live in one position.

**The length is the switch.** A leg of 111 bytes has no fee; one of 129 has one. The chain folds `blake2b(prev + leg)`:
preimages of 143 and 161 bytes cannot be taken one for the other (c), so today's scripts, which type 111, refuse a fee
leg and never misread it.

**The fee in the orders.** The template grows from 201 to 210 bytes: `i9(fee)` at 201..210, the fee a day in hundredths
of a basis point of the entry's notional, signed as in the leg (above zero the long pays), 1 to 5,000 in size (50
basis points, 15.19's cap). Both orders hash the template, so the fee is what both owners signed. `KpfOrderPlace` and
`KpfOrderCancel` see a hash and do not change. A template of 201 bytes is a book with no fee, matched by `KpfOrderMatch`
as today; one of 210 is a fee book, matched by its twin alone (each types its template).

**At the match** the twin writes the fee a unit, `sign x max(1, floor(x |fee| / 10^6))` at the match's price `x`,
rounded down as `leg open --fee-bps` rounds (`reserve_cmds.rs` 3693), and the time it is counted from: **the later of
the two orders' landings** (`OpTxInputDaaScore` of each order's input, as `KpfBiHandOver` reads a landing).
**CHOSEN HERE**: no sender chooses it. A time the sender proves by an input of its own choosing would let a payee's
sender count from any coin older than the match back to the later order; this way the error is that order's wait
before the match, which the tool makes one round (B.8, 8).

### B.2 Who pays whom: three candidates

| | How | Its economics | Its abuse | Its cost |
|---|---|---|---|---|
| **(a) Fixed in the order by its placer** | a field of each order: the most its owner pays a day (negative: the least it is paid); the match takes any fee within both bounds, the sender's choice as the price is (STEP1 3.4) | the most freedom: a resting order asks to be paid and a taker accepts by crossing; one book a market whatever the fees | the sender picks the fee within the band, and it is a stream for the position's life where a price in the band moves value once; a side that sends its own match gives itself the other's bound | the order's state 9 bytes more: `KpfOrderPlace`, `KpfOrderCancel` and `KpfOrderMatch` change (or three twins); the match two arguments more (27: it asked 245 places with 24 once, LEGS 128); a book of two prices, ranked at a holding period the user names |
| **(b) The long pays the short at a signed fee the template holds** | one number both orders hash; above zero the long pays, below zero the short pays | the carry of a perpetual, fixed at entry. The feed's index is a perpetual's price, so a leg here is that perpetual without its funding (15.19, "Why"); a fee book lets the side the venue would pay be paid here. A long that wants to be paid places in a book of a negative fee. A book a fee: liquidity is split by fee | none in the direction: both owners signed one number. The clock: B.8 | `KpfOrderPlace` and `KpfOrderCancel` unchanged; the match's twin with no argument more |
| **(c) The side that took pays the side that rested** | decided at the match by which order's input landed later | a daily rebate to whoever rested, either direction. It prices waiting, not carry; and the founder's tenth reverses it: the taker of an order nobody matched (often a reserve's holder) would pay the user it serves, where 15.19 has the user pay the reserve's holder | a user cannot know when it signs whether it will pay or be paid; a rest written again by a partial fill lands at the fill and becomes the later order against an older crossing order; two orders landed at one DAA score tie | two DAA reads in the match; one field (yes or no) and the rate |

**Recommended: (b).** It gives (a)'s freedom of sign (a long that wants to be paid is a long in a book of a negative
fee) at no change to the orders' scripts and with no sender's choice. (c) fails the first thing a user is told: what
it pays a day. The market file names its fee books (E.3, 6).

### B.3 When it is counted, and when it is paid

The fee of a leg at a time `t`, as `KpfBackedAnswerRow` 372-393 counts it:

    day   = worth(size, |fee|)                         (the row's quoteAt: size x |fee| / scale, rounded down)
    ticks = (t - from) / 864, rounded down; nothing where t is not later; 1,000,000 at the most
    F     = day x ticks / 1,000, rounded up            (the split product, as KpfBackedAnswerRow 388)

A's gain over the leg is less by F where A pays (A long and the fee above zero, or A short and the fee below), and
more by F where B pays.

| Event | The fee | Script |
|---|---|---|
| Every statement (a withdrawal, a liquidation, a close): each row | counted to `t0` in A's gain, so the withdrawal floor, the maintenance of a liquidation and R9 all see it | the row's twin |
| A withdrawal applied | **paid**: the row's first sum moves into the margins (`KpfBiState` 256), and the second chain writes each fee leg at the price with `from` moved by `864 x ticks`, whole ticks only | the row's twin; `KpfBiState` and `KpfBiAnswerWithdraw` unchanged (they carry the chain as given) |
| A close alone, a liquidation | paid with the dues | unchanged |
| A close by both | whatever both sign; the tool counts it into the split | unchanged |
| A merge | nothing: each leg keeps its fee and `from` | the merge's twin |
| A net of two legs of one market | same direction: both legs paid to `T`, the merged leg's fee the least that charges no less a day than the two (`KpfBackedNet`'s rule, with the sign), counted from `T`. Opposite: the cancelled units of each paid to `T`; the rest keeps its fee and `from`. `T` is the landing of the input `f` the net already shows, at or after both `from` | the net's twin |
| A hand-over, an offer's taking | nothing: the newcomer inherits what is owed; the tool counts it in the price | unchanged |
| An addition | nothing | unchanged |
| A match | `from` written | the match's twin |

**CHOSEN HERE: paid at a withdrawal**, where 15.19 keeps the fee with the leg until it closes. A bilateral withdrawal
moves the row's whole first sum into the margins (`KpfBiState` 256), and a row has one gain (112 bytes). To leave the
fee owed, every row would need a second sum: rows of 120 bytes, and a new `said` in `KpfBiState` and every reader of
it. Paid at a withdrawal, the total is the same (the fee is linear in time); only when it is paid differs.

### B.4 What a fee unpaid does

- **To the margins:** nothing moves until a statement or a net. Every row counts it, so it is a loss of the payer's
  not yet paid: its withdrawal floor comes sooner, and so does its liquidation. A side at its maintenance is liquidated
  below the maintenance less the tolerance (`KpfBiAnswerClose`); at the default terms the fee alone takes it there in
  50 days at 1 basis point a day, in one day at 50 (c: a tolerance of 50 bps over the fee a day).
- **What the payee can have:** the payer's margin at the most, as any gain (a winner is paid no more than the pot).
- **Collecting it:** a withdrawal of the payee's, its bond back where it stands. Its least is 0.1 KAS (`PAY_MIN`): at 1
  bp a day on a notional of 200 KAS that is 5 days (c: 0.1 / 0.02). An addition, a withdrawal and its application cost
  0.0223 KAS of fees (m: STEP3 "As built, part A", `offer_dies`).
- **The prices promised** (bytes 138..156) are read by no script. Once the fee eats into a counter margin they are no
  longer covered by it; the tool shows them as they stand.
- **The committee's line:** unchanged. The fee needs no price: a row wrong by its fee alone is answered with no
  citation. What stands under a committee is the pots (STEP3 "As built, part A", 4), and a fee moves value within one.

### B.5 Positions with a fee and without, between the same two keys

The fee is in the legs, so the terms of both are the same and they merge: legs side by side, margins summed (the
merge's twin takes legs of either length). Within one market a fee leg and a no-fee leg net: a 111-byte leg is a fee
of nothing, and the netted leg is 129 bytes where a fee is left and 111 where none is. **No pot is split, and no
margin is asked twice.** What a user gives up: a fee position merges with its other positions with that key, so the fee
is paid from the merged margin. `--apart` (an order from a key of its own, LEGS 4) keeps it out.

### B.6 The scripts

Five new scripts, each a twin of a built one; **no built script changes**, and the default build's 75 do not change.

| Script (proposed name) | Twin of | Bytes | Arguments; stack of 244 | What it asks beyond its twin |
|---|---|---|---|---|
| `KpfOrderMatchHoldingFee` | `KpfOrderMatch` (3,061 (m)) | about 3,200 (e: about 150 more) | 25, the template typed 210; today's 119 (m), about 125 (e) | the fee 1 to 5,000 in size; the fee a unit at least 1; a fee leg an eighth of a leg's bound (`n / sc <= (MARGIN_MAX / pm - 1) / 8`, as `KpfBackedOpenLeg` 245); `from` the later landing; the leg's two numbers |
| `KpfBiAnswerRowHoldingFee` | `KpfStmtAnswerRow` (2,694 (m)) | about 2,700 to 2,950 (e: the fee as `KpfBackedAnswerRow` counts it, whose fee and mark path cost 283 bytes (m: 7,778 to 8,061, 15.19); less where the options' code is left out: no bilateral leg is an option) | 20, the leg typed 129; not measured | A's gain less or more by F; the second chain's leg `lg[0..103] + i9(price) + lg[111..120] + i9(from + 864 ticks)` |
| `KpfBiAnswerPriceHoldingFee` | `KpfBiAnswerPrice` (1,599 (m)) | about 1,600 (e: the leg's type) | 22; 111 (m) today | the leg typed 129 |
| `KpfBiMergeHoldingFee` | `KpfBiMerge` (2,445 (m)) | about 2,550 (e: each of the second's legs 111 or 129 by a bit of a new argument, the first's last leg of either length) | 13; 172 (m: at 2,403 bytes, LEGS) today, about 180 (e) | the lengths. The turn flips the direction alone: the fee is the long's, so a turned leg means the same (c) |
| `KpfBiNetHoldingFee` | `KpfBiNet` (3,843 (m)) | about 4,250 (e: the lengths about 60; `KpfBackedNet`'s merged fee with a sign, about 150; the payment of the cancelled units to `T`, about 150) | 13; 148 (m: at 3,837) today, about 165 (e) | B.3's net; no margin below nothing after the fees, as today after the move |

New script bytes: about 14,300 (e). The library of both grows from 89 to 94 scripts (B.7, E.2).

Unchanged: `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiDeposit`, `KpfBiCloseBoth`, `KpfBiHandOver`,
`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`, `KpfOrderPlace`, `KpfOrderCancel`, the four built scripts the
twins stand beside, and all of the 75. A row of a 111-byte leg is
answered by `KpfStmtAnswerRow` and a row of a 129-byte leg by the twin: each row by the script of its leg's length, so
a position of mixed legs is answered row by row. STEP3 section 5 asked about 40 bytes each in `KpfBiState` and
`KpfBiAnswerWithdraw`: not needed, because the clock moves inside the row's second chain, which both carry unread.

Transactions (e): a fee match about 4,650 bytes (4,470 (m: LIVE-35) with 9 bytes of template and about 170 of
script); a row of a fee leg answered, 18 bytes of leg and about 250 of script more; a merge or a net, 18 bytes a fee
leg shown and the twin's extra script. A statement on a fee position is the size of today's: its rows are 112 bytes.

### B.7 Is it free where it is off?

| | A position with no fee leg, after Part B | Against today |
|---|---|---|
| Its state (183 bytes, the terms, legs of 111) | the same bytes | nothing |
| Every transaction on it | today's scripts | 0 bytes, 0 mass |
| An order with no fee | a 201-byte template, `KpfOrderMatch` | nothing |
| The library | five copies more: 45 KAS at 9 KAS a copy; 22,222 more of the genesis's storage mass (c: 5 x 4 x 10^12 / 9 x 10^8) | once a library |
| The tool | its model reads 129-byte legs | nothing on chain |

**Yes, on chain**, but for the library's five copies. The other way, branches in the three built scripts that show a
leg: two new scripts and three changed (91 scripts, 828 KAS (c: 92 copies at 9 KAS)), and every price answer, merge
and net with no fee about 10, 100 and 400 bytes heavier (e): 0.1 % of 7,989 (m: `docs/spec/scripts/KpfBiAnswerPrice.md`),
2.3 % of 4,263 and 7.6 % of 5,280 (m: LEGS). **CHOSEN HERE: twins.** Off is then free, and no reviewed script is
opened again (`KpfBiMerge` and `KpfBiNet` were read at the engine in T32). The cost: 27 KAS a library more than
branches (c: 855 - 828).

### B.8 Ways to cheat

STEP3 section 5's list, each answered:

| | Section 5 says | Here | Bound |
|---|---|---|---|
| 1 | A stater picks `t0` within its max delay | `t0` is a grid time from its landing less the max delay (100 DAA) to its landing: under one tick of 864 | one tick a statement at most, a thousandth of a day's fee: 0.00002 KAS at 1 bp a day on a notional of 200 KAS, 0.001 at 50 bps (c); once per side cooldown, 2,601 DAA (c: 2 x (100 + 2 x 600) + 1) |
| 2 | A merge by nobody rounds the merged clock | a merge writes no clock: each leg keeps its own. A net does: same direction, the merged fee rounded against the payer and `from` = `T`, so under a tick of each leg is forgiven; opposite, nothing rounds but each fee's ceiling | under two ticks a net (c); a net by nobody waits two max delays after the position landed (T32-9) and takes a leg away each time |
| 3 | A payer that never states lets the fee stand unpaid | every row counts it; the payee withdraws it, its bond back; the payer is liquidated once it eats the margin | 0.0223 KAS of fees to collect (m, B.4); unpaid beyond the payer's margin, as any loss |
| 4 | An undisputed lie writes the clock wrong: a new T32-7 | a wrong `from` in a withdrawal's second chain is a wrong row, answered by the twin as a wrong entry is. Undisputed, it stands as any lie (T29-9). It is not a T32-7: the chain opens, only a number in it is wrong | the pot, as T29-9 |
| 5 | Fee and no-fee positions never merge (N8): one margin split in two | the fee is in the leg; the terms are equal; they merge and net (B.5) | no split |
| 6 | A taker inherits fees accrued unpaid | the taking reads no leg (`h` covers `fixed`); the tool counts the fee owed to the present into the effective entry; the note's expiry of one hour bounds what accrues after it was priced | one hour at 50 bps a day: 2.1 bps of the notional (c: 50 / 24) |

Found here:

| | Way | Bound or answer |
|---|---|---|
| 7 | A withdrawal that set the clock to `t0` would forgive the part of a tick: a payer that states at three ticks and 800 DAA | the clock moves by whole ticks (B.3). Without that rule, up to 24 % of its fee (c: 800 / 3,392, a statement each 3,392 DAA, above its cooldown of 2,601) |
| 8 | The match's clock | the later order's landing: the error is that order's wait before the match. Matched in the loop's next round (2 s, 20 DAA) it loses no tick (c); an order that waited an hour crossing, 41 ticks, 4.1 % of a day's fee (c: 36,000 / 864) |
| 9 | The sender of a net picks `T` | `T` at or after both `from`. Same direction: the payer pays to `T` now or later, the same total. Opposite: `T` moves value only by the difference of the two legs' fees a unit, which for fills of one book is the difference of their prices: fills 1 % apart move 1 % of the cancelled units' fee over the window (c) |
| 10 | A stayer ends a note by its withdrawal | on a fee position every withdrawal past a tick moves `from`, so the root changes and the note dies even at prices equal to every entry (STEP3 2.5's exception does not hold). T29-8's bound is the same: once per 2,700 DAA for about 0.02 KAS (STEP3 2.5) |
| 11 | Overflow | a day's fee is at most a two-hundredth of the entry a unit; 10^6 ticks make 5 times the leg's worth (c: 10^6 / 1,000 / 200); a fee leg is an eighth of a leg's bound (as `KpfBackedOpenLeg`), so a leg's fee stays within 5/8 of `MARGIN_MAX` (c) |
| 12 | A watch whose model has no fee | it would dispute every right row of a fee leg and lose its bonds. The loop refuses a position with a fee leg until its model counts it (E.1, piece 3) |
| 13 | A fee that charges nothing a day | the tool refuses it (15.19, held 8); the script does not: a 129-byte leg of no effect harms nobody |
| 14 | Both keys of one owner | it pays itself |

### B.9 What the tool shows

- Before `order place --fee-bps N` and `buy --fee-bps N`: B.4's sentence and A.6's: what is paid a day in KAS and in
  basis points, by whom, from when, when it is paid, the days the payer's margin lasts at a constant price, and that a
  fee received is paid no further than the other side's margin.
- Before `offer take`: what is owed now and by whom, and the effective entry with it.
- `book`: the fee on each line, as its taker pays it (A.3). `show`: each fee leg's fee a day, `from`, owed now.
- `executor run`: rows judged with the fee; a position with a fee leg refused on a library without the twins.
- Refused: `--fee-bps` above 50 or below -50 (two decimals); on a library without the twins; a fee that charges the
  leg nothing a day.

## Part C. Is the reserve-backed fee the same switch?

| Field | Reserve-backed (built: 15.19) | Bilateral (Part B) | One meaning? |
|---|---|---|---|
| The rate | a unit a day, written as a price; 0 to a two-hundredth of the entry | the same, signed; at most a two-hundredth of the match's price in size | the unit and the cap: yes. The sign: no |
| Who sets it | both signatures of the entry (`leg open`); the command turns `--fee-bps` into a unit at the entry, rounded down | both orders' template, in hundredths of a bp; the match's twin turns it into a unit at the match's price, rounded down | yes, if the command and the script round alike |
| Where it is written | the leg's 33..66: its time, how long before it the fee is counted from, the fee, nothing | after byte 111: the fee, the time it is counted from | no: a bilateral leg's 33..66 is its committee |
| The clock | the leg's time less "how long before" | `from` | the same instant at entry |
| Counted | ticks of 864, a day's fee x ticks / 1,000 rounded up, 10^6 ticks at most | the same | yes |
| In a row | "what the leg gained is less by it" for a long and a short alike | A's gain less or more by it | the same rule, off the payer's gain |
| Who is paid | the reserve's holder, always; never a user | the side the sign names | **no** |
| When paid | where the leg closes (a close, a liquidation, a call); a mark leaves it with the leg | at each withdrawal, close, liquidation and net | **no**; the same sum |
| How long | the first 1,000 days from the leg's time, then nothing | 1,000 days between two payments | **no** |
| A merge | legs side by side, unchanged | the same | yes |
| A net | one direction made one: the least fee that charges no less, a clock rule | the same, with a sign; and a set-off of opposite legs pays the cancelled units | the same rule where both net |
| A fee leg's size | an eighth of the largest leg | the same | yes |
| A bid | a bid says its most fee a unit (`--fee-max-a-unit`) and the time it counts to | no bid of a side (Part D, 9); a fee book | n/a |

**What must change so that one word and one flag mean one thing** (all tool, and the glossary):
1. `--fee-bps N` (two decimals) on every command that sets or bounds a fee: `leg open` (today), `order place` (new),
   `buy` and `sell` (the most paid), `bid place` (in place of `--fee-max-a-unit`, turned at the bid's price).
   `--fee-a-unit KAS` stays as the exact form.
2. One rounding: a unit's fee at the entry, rounded down, in the command and in the match's twin.
3. A negative N on a reserve-backed command is refused: "a user is never paid a holding fee on a reserve-backed
   position". Today it is written as nothing without a word (`reserve_cmds.rs` 3693, `.max(0)`).
4. The word. `GLOSSARY.md` says a holding fee is "a reserve-backed leg's daily fee". It becomes: "a leg's fee a day,
   agreed at its entry, a unit a day; on a reserve-backed position the user pays the reserve's holder; on a bilateral
   one the side its sign names pays the other".
5. One showing in both: "you pay N bps a day: X KAS".

**Where they cannot be one, plainly.**
- **Who may be paid.** A reserve-backed user is never paid: a fee below nothing would be a claim on the reserve that its
  ledger does not hold (15.19, held 1). A bilateral position has no ledger; either side may pay.
- **When it is paid.** A reserve-backed mark's ledger note asks the gain without the fee (`KpfBackedAnswerRow` 659-662),
  because the ledger holds no fee; so the fee waits for the close. A bilateral withdrawal moves the whole first sum
  (B.3). The sums paid are the same.
- **How long.** A reserve-backed leg cannot be ended by its owner, so it is charged a thousand days and then nothing
  (15.19, held 6). Either side of a bilateral position closes it alone; its thousand days are an overflow bound
  between two payments.
- **The layout.** The committee holds the bilateral leg's 33..66.

## Part D. What stays asymmetric after this, and why

| | Asymmetry | Bilateral | Reserve-backed | Why it stays | What would reopen it |
|---|---|---|---|---|---|
| 1 | Both sides cross | none | one side cross | a reserve against a reserve is not designed: every payment is a claim on the loser's reserve, no script reads two reserves, and one default can call the next with no bound on chain (BEHIND 4b; its review B9, B10) | a paper of its own, after BEHIND's claim, with a rule of exposure to one counterparty |
| 2 | A late statement's refund | 0.1 KAS to whoever ends it, a quarter of the rest into the other side's margin, the rest back (`KpfStmtVoid` at `4bb1ccd`) | half burned, half to whoever ends it | only the bilateral form writes the stater's side cooldown, which bounds how soon a late stater states again; the refund holds only up to that time | the reserve-backed twin writing the user's side cooldown (X11, step 4) |
| 3 | Who signs an entry | the order's owner at its placement; the match by nobody | the reserve's holder and the user, each leg opening (`KpfBackedOpenLeg`) | the reserve's gate is checked at each entry; a reserve that takes entries by rule is research (W1 to W7, N5) | a reserve by rule, after step 4 |
| 4 | The order nobody matched | taken by a taker as a participant: an order and a match by its loop (A.2), one transaction with `KpfTFill2` (designed, not built); the taker's side is isolated, outside any ledger (`DESIGN-SHARD-SERVICES.md` N8) | a reserve's holder's side is cross | an order cannot name a reserve: no place in `KpfOrderMatch`'s stack, and a fill into a reserve-backed position is a transaction of two ids (WHOLE 4.5) | a decision to let a resting order name a reserve |
| 5 | The fee's direction | either side, by the sign | the user, always | Part C | a ledger that holds a fee owed to a user |
| 6 | When the fee is paid | at a withdrawal | where the leg closes | Part C | a row with a second sum |
| 7 | A liquidation | by the other side's key; the whole position ends (`KpfBiState`, kind 3) | by the user or the reserve's holder; a leg at a time (`position liquidate --leg N`) | a bilateral leg liquidated alone is in WHOLE 4.1 (R 1.6, U3) and not built | that change to `KpfBiState` and `KpfBiAnswerClose` |
| 8 | Options and token legs | none | built | WHOLE 4.5 | a paper of its own |
| 9 | Coins that wait to buy a side | none: an order opens a new position; a side is taken only by whoever pays its note | a bid (`KpfBidPlace`, `KpfBidMatch`) | not designed for the bilateral form | a bilateral bid: a note of coins that takes an offered side |
| 10 | What backs a gain | the other side's margin | the reserve, as far as it holds | this is the switch itself, not a gap | none |
| 11 | A fee pool for the committee (SW-13) | none: `library create --form bilateral` writes none and takes no `--committee`; each oracle fee stays in its copy | where the library was made with `--committee` | the library of both is made by the bilateral builder alone | `library create` of both taking `--committee` (SW-3's 1b) |
| 12 | A part of an offered side (SW-13) | taken whole | `KpfOfferTakePart` | not designed for the bilateral form (STEP3 open question 8) | a bilateral part-taking script |
| 13 | A statement sent (SW-13) | waited for until its time and killed where it has not landed | sent, and the command returns | the bilateral late rule pays the other side, so a statement that lands late costs its stater (STEP3, "Left") | the same wait on the reserve-backed form |

## Part E. The order of building

### E.1 The pieces, each leaving the tests green

| | Piece | Scripts | Library | Green by |
|---|---|---|---|---|
| 1 | The gate removed: one binary; `BILATERAL_COMMANDS` in `COMMANDS`; `library create` writes the library of both by default, `--form reserve-backed` the 75 | none | the default choice | the 16 targets in the default run (1,182 (m)); `help_cli.rs` holds one list; `kpf-artifacts check` pins both lists |
| 2 | One entrance (A.2 to A.6): `buy` and `sell` without `--reserve`; one `--fee-bps` on the reserve-backed commands, no flag no fee, a negative refused; one `book`; `show` and `executor run` by the file's form; the four cells' sentences; a bilateral `--fee-bps` refused as not built | none | none | new stories at the command line; the reserve-backed `buy` tests that take fee rows say `--fee-bps` |
| 3 | The model: the 129-byte leg, the fee at a time, a row, the match's leg, a merge of mixed lengths, a net, the refusals; the loop judging with it | none | none | model tests alone: rows of fee legs against the model over random legs and times; nets over random pairs (from `T` on, the netted leg owes no less than the two, within a tick a leg) |
| 4 | `KpfBiAnswerRowHoldingFee` | one | 90 | in one commit, every pin of the count (STEP3 11, row 4's list, and `bilateral_offer.rs`'s `offer_library`) and the strings of `bilateral_cmds.rs`; `two_forms_apart` over it; the twin refuses a 111 leg, `KpfStmtAnswerRow` a 129 one |
| 5 | `KpfOrderMatchHoldingFee` | one | 91 | the same pins; its stack measured; a 201-byte template refused by it, a 210 by `KpfOrderMatch` |
| 6 | `KpfBiAnswerPriceHoldingFee` | one | 92 | the same pins; a price of a fee leg answered by a citation |
| 7 | `KpfBiMergeHoldingFee` | one | 93 | the twin and `KpfBiMerge` give the same output for positions with no fee leg, over random pairs; a turned fee leg keeps its payer |
| 8 | `KpfBiNetHoldingFee` | one | 94 | the net over random pairs, against the model |
| 9 | The fee's commands: `order place --fee-bps`, the fee books in `book`, B.9 | none | | a story at the command line |
| 10 | A review at the engine of pieces 3 to 9 | | | its tests |
| 11 | One library of 94 on testnet-10: step 3's list (STEP3, "What only a node can show") and the fee's | | 855 KAS (c) | |

Pieces 1 and 2 are tool alone and need no library: they make the skeleton selectable first, as asked. Pieces 3 to 8
can be built beside them.

### E.2 One library for step 3's testnet run and this

- A library takes no script after its genesis (`KpfLibCopy` copies only a script already under its id), so the five
  need a library made after they are pinned.
- No script of the 89 changes in Part B. A library of 94 runs step 3's fourteen items exactly as one of 89 would: the
  same scripts at the same addresses, and five more.
- **So:** pin the five (pieces 4 to 8), have them read at the engine (piece 10), make one library of 94 at 9 KAS a copy
  (855 KAS (c)), and run step 3's list and then the fee's on it. A library of 89 (810 KAS) is not made.
- **Its cost:** step 3's run on a node waits for pieces 3 to 10.
- **Where it cannot wait:** run step 3 on a library of 89 now, and put the five in the next library a change of
  scripts forces anyway: step 4's twin of `KpfStmtState` changes the 75 (WHOLE, "Decided", the order of building). The
  fee is then on no node until step 4, and no library is made for it alone.
- **A twin found wrong after the genesis** costs its copies (9 KAS each): no other script reads it, so nothing else in
  the library is touched, and its correction waits for the next library.
- **Room:** at 9 KAS a copy the tool's rule takes up to 99 scripts (c: (n + 2) x 4 x 10^12 / 450,000 <= 9 x 10^8 gives n
  <= 99), so five more (`KpfTFill2`, step 7's) fit before 10 KAS. At 8 KAS the 94 fit a block: 475,000 of 500,000
  (c: 95 x 5,000), 760 KAS, with 5 % to spare where the tool's rule keeps 10 %.

### E.3 For the founder to decide

| | The question | Recommended | Its cost | The other way's cost |
|---|---|---|---|---|
| 1 | Who pays a bilateral fee | **(b)**: the long pays the short at a signed fee the orders' book holds | a book a fee: liquidity split by fee | (a): three order scripts changed, a book of two prices, the match's stack at risk; (c): a user does not know what it pays when it signs |
| 2 | Off free by twins, or branches | **twins** | five new scripts, a library of 94, 855 KAS | branches: two new and three changed (91, 828 KAS), three reviewed scripts opened again, every no-fee merge about 2 % and net about 8 % heavier |
| 3 | The default library | **of both families** (94); not as built: the review's SW-3 keeps the 75 the default | 864 KAS a library with a fee pool, 325 more than the 75 (SW-11) | the 75 by default: two libraries beside each other in one entrance. Two registries to read either way: a bilateral anchor has its own tag (SW-3) |
| 4 | One library for step 3's run and the fee | **one**: step 3's run waits for pieces 3 to 10 | step 3 on a node later | step 3 now on a library of 89 (810 KAS); the fee on no node until step 4's library |
| 5 | No `--fee-bps` on a reserve-backed `buy` | **no fee rows** (one meaning in both forms) | a user who takes fee rows today must say `--fee-bps`; where every holder charges, a default `buy` finds nothing (SW-14): it shows those rows and the flag that takes them | absence means "off" in one form and "any" in the other |
| 6 | Which fee books a market has | **named by the market file** (no fee, and a fee each way), the tool placing in no other unless forced | a market file's field; kept out of the market's id (its id is a hash of its body: `cmarket.rs` 90), or every market is new | any fee a placer writes: books too thin to match |
| 7 | The cap | **50 bps a day, as 15.19** | a payer at its maintenance is liquidatable in a day at the cap (B.4) | a lower cap for the bilateral form: two caps, two meanings |
| 8 | When the gate goes | **now** (piece 1): the bilateral commands refuse every network but testnet-10, so no value is at risk | the bilateral form in every user's help before step 3 ran on a node | after step 3's node run: the skeleton is not selectable until then |

## Not known

1. Every size and stack of the five twins is an estimate. The compiler's own analysis of the match's twin is the gate:
   `KpfOrderMatch` asked 245 places at its first writing (LEGS 128).
2. `KpfStmtAnswerRow`'s stack: no measure was found in the documents.
3. That no script writes a direction other than 1 or 2 into a bilateral leg was read in `KpfOrderMatch` (277),
   `KpfBiNet` (`wa == 1 || wa == 2`) and `KpfBiMerge` (`3 - dir`), not in every script; the row's twin leaves the
   options' code out on that reading.
4. The test counts are the message of commit `aae565d`; nothing was run.
5. Whether a market file can carry its fee books outside the body its id hashes, without a change elsewhere.
6. What fee a market wants: the funding of the venues behind the feed was not read, and no use is measured.
7. How a reserve-backed `buy` takes a row with a fee today was read in `trade_cmd` (the fee owed counted into the price),
   not run; how `show` meets a bilateral file was read in the dispatcher alone.
8. The working tree's uncommitted changes (another builder's: `listen.rs`, `fees.rs`, the commands) were not read.
   Anything they change in Part A's commands is not here.
9. How often a net's payment of fees would take a margin below nothing where today's net passes: the net is then
   refused and the legs stay apart.
10. Whether "a fee" in the founder's word means carry between two users (B.2's (b)) or the pay of whoever takes the
    other side (the reserve-backed meaning, by role). This paper takes the first for the bilateral form and keeps the
    second for the reserve-backed one; E.3's first row is where the founder says otherwise.

## Read against the code (3 December 2026; one reviewer; by reading at `4bb1ccd`, nothing compiled or run)

**What follows from it (the writer's choices after the review; the founder's to change):**

- **Part A is built, with four changes.** The gate of the feature goes now; the default library stays the 75 and the
  bilateral library stays its own (`--form`), each with its registry, until the reserve-backed commands, a fee pool
  and the default run's tests take a library of both (SW-3). A bilateral `buy` places one crossing order for each
  resting level, at that level's price, its least fill its whole size (SW-4). The numbers of SW-11 replace the
  paper's. SW-13 and SW-14 are written into A.6, Part D and E.3: a reserve-backed `buy` with no `--fee-bps` shows the
  offers that charge and takes none of them unasked.
- **Part B is not built.** Who pays is the founder's to decide, with a fourth candidate beside (a), (b) and (c):
  **(d) no fee on a bilateral position; the fee is a switch of the reserve-backed form alone**, which costs no script
  and leaves the fourth cell empty by choice (SW-5). Before any build of (a), (b) or (c): each twin refuses a position
  with no fee leg (SW-1); a net of legs of unequal signed fee needs both signatures (SW-2); SW-7, SW-9 and SW-10.
- **Step 3's run on a node does not wait for the fee** (SW-6): it runs on the library of 89.

Read against `4bb1ccd` (scripts, builders, CLI, docs by `git show`). Nothing built, run or compiled; no node touched.
Line numbers are at `4bb1ccd`.

### Findings

#### SW-1 (high): the merge and net twins accept positions with no fee leg, so "off is free" and "no reviewed script is opened again" do not hold

B.6 says the merge twin takes "each of the second's legs 111 or 129" and "the first's last leg of either length",
and B.5 says a 111-byte leg is "a fee of nothing" for the net twin. E.1 piece 7 tests "the twin and `KpfBiMerge` give
the same output for positions with no fee leg". So both twins accept today's no-fee positions.

- That makes two implementations with authority over every no-fee bilateral position. Both a merge and a net can be
  sent by anyone where both sides' times are even (`KpfBiMerge.sil` 16, `KpfBiNet.sil` header). A bug in an
  unreviewed twin (about 6,800 new bytes, E) can then be used on positions that never chose a fee.
- B.7's table ("Every transaction on it: today's scripts, 0 bytes") and E.3 row 2 ("no reviewed script is opened
  again") are the deciding argument for twins over branches, and they fail for risk. The piece-10 engine review must
  read the twins' whole merge and net logic anyway, so the review burden is about the same as for branches.
- A twin duplicates reviewed logic. Every later fix to `KpfBiMerge` or `KpfBiNet` must be made twice, plus a new
  library each time. The paper does not count this drift.
- "Off costs nothing" was not the project's rule before: the reserve-backed switch put 283 bytes (3.6 %) into every
  `KpfBackedAnswerRow` answer (7,778 to 8,061, 15.19).

**Smallest change:** each twin refuses any input with no 129-byte leg. For the merge twin, that means at least one of
`last1` or `legs2` is 129; for the net twin, at least one shown leg is 129. Today's scripts then remain the only path
for no-fee positions. Add drift to the twins-vs-branches row of E.3. Change the test of piece 7 to "the twin refuses
every all-111 pair".

#### SW-2 (medium): an opposite-direction net picks `T` freely and forgives fee across books; B.8 #9's bound assumes one book

In the net twin, `T` is the landing of input `f`. `KpfBiNet` holds `f` only to `>= will` and, where `will != 0`, to
`>= landing(j) + 2 x max delay` (`KpfBiNet.sil` 258-261). Whoever sends the net (anyone, if both times are even) can
pick any older coin. In the opposite case, the cancelled units are "paid to `T`" and then disappear, so the fee
between `T` and the net's landing is never paid.

- B.8 #9 bounds this by "the difference of the two legs' fees a unit, which for fills of one book is the difference
  of their prices: 1 %".
- But B.5 promotes netting a fee leg with a no-fee leg, and E.3 row 6 names books "no fee, and a fee each way". In
  those cases the difference is the whole fee. A long in +f against a short in -f is twice the fee, and the payer
  is the same side on both legs.
- The window is `now - (last landing of the position + 200 DAA)`, which can be days for a position nobody touched.
- Worked case (c): 30 days at 1 bp a day on a notional of 1,000 KAS is 3 KAS forgiven; at 50 bps it is 150 KAS.
- It is not a statement, so nothing can be disputed. The payee's only defences are to touch the position often or
  to net first itself.

The same-direction case is safe: the merged leg counts from `T`, and the fee is linear in time.

**Smallest change:** the net twin refuses an opposite-direction net of two legs whose signed fee a unit differs
(a 111-byte leg counts as 0) unless both sides sign. Rewrite B.8 #9's bound to say so.

#### SW-3 (medium): "one binary, the library of both as the default" is not tool-only as listed, and piece 1's "Green by" leaves most of it out

What I read at `4bb1ccd`:

- `tcmds::lib_of` checks every library with `tb::lib_check` (`tcmds.rs` 428). It refuses any output under the id that
  is not one of the 75 (`thin_build.rs` 156-178, "REFUSED: output i ... is not one of the family's scripts"). So every
  reserve-backed command given `--lib` (registry create, reserve open, ...) refuses a library of 89 or 94.
- `library status`, `fees sweep` (`tcmds.rs` 515, 611) and `registry sync` (`xcmds.rs` 309, 331, 381) walk
  `pinned::SCRIPTS`, the 75 only.
- `library create --form bilateral` writes no fee pool and takes no `--committee`:
  `bilateral_lib_genesis(1, value, None, ...)` (`bilateral_cmds.rs` 381, 389).
  - The library of both, made that way, sends no oracle fee to the committee; its 0.002 KAS stays in the copies "for
    good".
  - A.6's "0.002 KAS to the committee's pool" is false for it.
  - Part D misses this asymmetry.
- Bilateral anchors have their own tag (`bilateral.rs` 873-876, `ANCHOR_BILATERAL_TAG`; `KpfOrderPlace` reads "an
  anchor of a bilateral registry"). So the recommended default still needs two registries. E.3 row 3 counts "two
  registries to read" against the other option only.
- The default run creates libraries with `library create --copies 1` and then `registry create`: `clearing_cli` 20
  sites, `committee_cli` 10, `auditT20_cli`, `auditT26_orders`, `auditT27_cli`, `review_t22_exec`, `review_t22b`.
  - These break once the default changes, unless `lib_check` takes both families.
  - Their funding also changes: 810 to 864 KAS where it was about 532.
- The feature is in four `Cargo.toml` files, not two: kpf-protocol, kpf-cli, `kpf-artifacts` (its own `bilateral`,
  `lib.rs` 282-296) and `kpf-tests`.

**Smallest change:** split piece 1.

- **1a**: the gate goes (four `Cargo.toml` files, 39 `cfg` lines), and the default library stays the 75.
- **1b**: the library of both becomes the default only after these are done and listed under "Green by":
  - `lib_of`, `lib_check`, `library status`, `fees sweep` and `registry sync` accept it;
  - `library create` of both takes `--committee` and writes a fee pool;
  - the tests above are changed.

Say in E.3 row 3 that two registries are needed either way.

#### SW-4 (medium): a bilateral `buy` as "an order at the limit, then a match" sells the user's band to whoever sends the match

A.2 places "an order of the user's own **at the limit**" and then sends `order match`, about 6 s later. Once that
order has landed, anyone can match it first. They can use the intended resting order, or a short they place
themselves at the user's limit, at any price up to the user's limit (`KpfOrderMatch` 135-205: the price is the
sender's). They also take the order's tip.

REST 3.4 closed exactly this with `KpfTFill2`: "(i) a taker fills by `KpfTFill2`, at the resting order's limit, and
is itself the sender". The paper keeps STEP3's "convenience, not safety". That was true while no `buy` sent
marketable bilateral orders. Making `buy` do it by default makes it a price exposure of every bilateral `buy`. REST
3.4 (ii) also has `order place` refuse a marketable limit unless `--marketable`, which `buy` would have to force.

**Smallest change:** for each resting level, place the crossing order at that level's limit with min fill equal to
its size, so the band is zero. Say in A.6 that the tip goes to whoever matches first and that a race can leave the
order resting at that price. Or keep a bilateral `buy` to offered sides until `KpfTFill2`.

#### SW-5 (medium): who pays — (b) is direction-based, the built fee and the glossary are role-based, and a candidate is missing

15.19's "Why" is "the price of being carried", charged because "the owner cannot end it". The glossary's clearing
party works "for a spread and a holding fee" (GLOSSARY 26). So the fee the founder has seen is paid to whoever
carries the other side.

(b) instead pays by direction:

- The tenth (a reserve's holder taking orders nobody matched, WHOLE 3.2.3) is paid only where it takes longs in a +f
  book and shorts in a -f book.
- So every fee level needs three books (0, +f, -f).
- This works only if `--fee-bps N` ("this side pays") is mapped to sign times direction. The paper implies that
  mapping (C) but never says it is what makes (b) serve the tenth.
- At nine parts in ten bilateral, splitting into three books per fee level is not quantified.

The candidate the paper misses:

- **(d) no fee on a bilateral position; the fee switch exists only with a reserve**, and the fourth cell is honestly
  empty.
- It costs no script and no library.
- "Make the skeleton selectable first" is met by three built cells and Part A.
- It keeps one meaning of "holding fee": the carrier is paid.

**Smallest change:** add (d) to B.2 and E.3 row 1 as the first option, with its cost (0 scripts, 0 KAS). State that
(b) serves the tenth only with books of both signs and the sign-times-direction mapping. Give the number of books
per market under (b).

#### SW-6 (medium): E.2 and E.3 row 4 tie step 3's first node run to an unreviewed feature

Step 3's watch and delegate are the only defence of a bilateral position ("Not given" 2). The recommendation makes
their first node run wait for pieces 3 to 10, which include a new engine review. The cost of the alternative is given
as 810 KAS, but that is testnet coin the project funds itself.

The cost of waiting also grows under SW-1. A library of 94 with twins that accept no-fee positions does not run step
3 "exactly as one of 89 would": the twins are reachable on every position in that run.

**Smallest change:** recommend running step 3 on a library of 89 now, and putting the five into the next library a
script change forces.

#### SW-7 (low): the second chain's fee leg is 130 bytes as written

B.6 gives the leg as `lg[0..103] + i9(price) + lg[111..120] + i9(from + 864 ticks)`. But `lg[0..103]` already ends
with the entry's push byte `0x08` at 102. `KpfStmtAnswerRow` 344 writes `lg.slice(0, 103) + row.slice(0, 8)`.

**Smallest change:** `lg[0..103] + price (8 bytes) + lg[111..120] + i9(from')`.

#### SW-8 (low): "today's scripts refuse a fee leg" is not true of `KpfBiMerge`

`KpfBiMerge` opens only `last1` and `legs2` (`legs2.length == 111 * n2`, line 157). The first position's earlier
legs come in `prev1`, an opaque chain (line 166). So a position whose fee leg is not its last merges with a no-fee
position under today's script, the fee leg carried untouched. This is harmless, since a merge moves no value.

Every other script was checked (list below): `KpfStmtAnswerRow` and `KpfBiAnswerPrice` (`byte[111] leg`) and
`KpfBiNet` (`legs.length == 111 * n`, line 132) refuse a fee leg. All the others carry the root as a hash. None of
them misreads a fee leg. I found no carrier that is a hole:

- the close by both (both sign);
- the hand-over (both sign, margins unchanged);
- the offer taking (margin unchanged, the leaver paid from the newcomer's coins);
- the deposit;
- the void's credit (raises a margin, reads no leg);
- the apply (writes what the row twin checked).

**Smallest change:** in section 1 and B.1, say that `KpfBiMerge` carries fee legs hidden in `prev1`, and that the
merge twin is needed only where `last1` or a leg of `legs2` is 129.

#### SW-9 (low): the net twin lacks a fee leg's eighth

`KpfBackedNet` holds a merged fee leg to an eighth of a leg's bound (15.19, held 7). The B.6 row for the net twin
says nothing of it. A same-direction net of two fee legs, each at most 1/8 of the bound, can reach 2/8. B.8 #11's
"within 5/8 of `MARGIN_MAX`" then fails: six legs of 1 + 5 times `MARGIN_MAX` could overflow a row's sums.

**Smallest change:** add "a netted fee leg is an eighth of a leg's bound, or the net is refused" to B.6.

#### SW-10 (low): the match twin's fee unit

- `x * |fee| / 10^6` overflows 64 bits for `x` above about 1.8 x 10^15 (c: 9.22 x 10^18 / 5,000). `KpfOrderMatch`
  bounds `x <= pm` with `pm` only below `MARGIN_MAX / (n/sc + 1)`. It needs the split product, as `quoteAt`.
- `max(1, ...)` contradicts "rounded down as `leg open --fee-bps` rounds": `reserve_cmds.rs` 3693 writes 0 and the
  command refuses. For a price below 200 sompi a unit, `max(1, ...)` passes the cap of a two-hundredth.

**Smallest change:** split the product; refuse a fee unit of 0 rather than raise it to 1.

#### SW-11 (low): numbers to correct

- **The genesis outputs.** The genesis writes `n + 1` copies, plus a fee pool where `--committee` is given
  (`thin_build.rs` 92-93 counts `n + 2`). With a fee pool:
  - 94 scripts: 96 x 9 = 864 KAS and a storage mass of 426,667 (c); at 8 KAS, 96 x 5,000 = 480,000, 4 % to spare;
  - the 75: 77 x 7 = 539 KAS and 440,000 (c);
  - 89 scripts: 819 KAS.

  The paper's 855, 532, 422,222, 434,286 and 475,000 hold only without a fee pool. A library of both, as built,
  never writes one (SW-3).
- **The 75's default.** A.5's "the 75: 7 KAS a copy" is the rule's least (`lib_copy_least`), not what `library
  create` writes. Its default is 2 copies at 10 KAS (`tcmds.rs` 573-574): 152 outputs, which by the same rule weigh
  608,000 (c), more than a block's 500,000. This is a default of the tool, not the paper's.
- **Arguments and stack.** `KpfBiMerge` and `KpfBiNet` take 12 arguments, not 13 (their entries;
  `KpfBiMerge.md` 50). Their twins take 13 with the length argument. The merge's 172 of 244 is measured at 2,445
  bytes (`KpfBiMerge.md` 52), not "at 2,403".
- **Timings.** "6.2 s and 5.9 s" are measured in LIVE-35 line 14 (m), not computed. The second placement took 4.4 s.
- **Test counts.** 979 and 1,182 are `aae565d`'s. `4bb1ccd` changed `auditT35_cli.rs`, `auditT35_void.rs`,
  `bilateral_step2.rs` and `stmt_void_refund.rs`, so E.1 piece 1's "1,182 (m)" is neither of `4bb1ccd` nor
  measured.

Every other number I recomputed holds:

- B.8 #1: 0.00002 and 0.001 KAS; 2,601 DAA.
- B.8 #7: 800 / 3,392 is 23.6 %.
- B.8 #8: 41 ticks, 4.1 %.
- B.8 #11: 5/8.
- B.4: 50 days and 1 day; 5 days.
- B.6: 4,650 bytes; about 14,300.
- B.7: 22,222; 0.13 %, 2.35 %, 7.58 %; 828 and 27 KAS.
- E.2: n <= 99.
- Script sizes against the pinned manifests: 3,061; 2,694; 1,599; 2,445; 3,843; 8,061.
- The 16 targets and the 39 `cfg` lines.

#### SW-12 (low): an offer note's "one hour" is the tool's default, not a bound

B.8 #6 bounds the fee a taker inherits by "the note's expiry of one hour". But `KpfOfferPlaceBilateral` takes any
expiry or none (148-149). `KpfOfferTakeBilateral` only hashes `expiry` (line 130) and takes a note after it, until
someone refunds it (STEP3 open question 9: "soft").

**Smallest change:** say that the bound is the leaver's cancel or a refund, and that the taker's tool counts the fee
to the present.

#### SW-13 (low): Part D misses three asymmetries

1. A committee fee pool exists for reserve-backed libraries only (SW-3).
2. A part of an offered side (`KpfOfferTakePart`) exists only for the reserve-backed form (STEP3 open question 8).
3. The bilateral statement commands wait and kill; the reserve-backed ones send and return (STEP3, "Left").
   `buy` and `sell` through one entrance meet this.

#### SW-14 (low): E.3 row 5 trades usability for one meaning

Under "no `--fee-bps`, no fee rows", a default reserve-backed `buy` refuses every offered position whose holder
charges. 15.19 and the glossary make that charge the holder's income, so the default `buy` may find nothing.
Usability is the founder's first measure.

**Smallest change:** state this cost in E.3 row 5's "Its cost".

#### SW-15 (low): piece 3's model cannot know `from` without rebuilding a match

STEP3 ("Left") says the reader rebuilds no match, hand-over, taking or close by both. A fee leg's `from` is the later
landing of the two orders. Without it, B.8 #12's loop cannot judge a fee row.

**Smallest change:** piece 3 includes rebuilding a match, with both orders' landing DAA.

#### SW-16 (low): the fee drags merged no-fee legs into liquidation

A bilateral liquidation ends the whole position (D 7) and is stated by the payee alone (`KpfBiAnswerClose`, kind 3,
the other side's key). The fee needs no price, so the payee knows to the tick when a payer crosses its maintenance
less the tolerance at a constant price. A no-fee position that anyone merged into a fee position (by nobody's
signature) is then liquidated with it.

**Smallest change:** add a sentence to B.5 and A.6 cell 2.

### Verdicts

- **Part A: build after these changes.**
  - SW-3: split piece 1. The gate goes now; the default library of both follows only when every reserve-backed
    command, the fee pool and the default-run tests take it.
  - SW-4: the crossing order at the resting level's limit.
  - SW-11: the library numbers with a fee pool, and the test counts as of `aae565d`.
  - SW-13 and SW-14: written into A.6, D and E.3.
- **Part B: not yet.**
  - Who pays is still open: SW-5's (d) is missing, and "Not known" 10 is the founder's.
  - Two design holes need to be closed on paper first: SW-1 (the twins' scope) and SW-2 (the opposite-direction net's `T`).
  - Smaller items: SW-7's bytes, SW-9's eighth, SW-10's overflow, and SW-6's decoupling of step 3's node run.

### Verified only by reading (nothing compiled, run or measured)

- **Scripts read whole or at the lines named:**
  - statements: `KpfStmtAnswerRow`, `KpfBiAnswerPrice`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiState`,
    `KpfStmtVoid`;
  - position changes: `KpfBiMerge`, `KpfBiNet`, `KpfBiCloseBoth`, `KpfBiHandOver`;
  - offers and orders: `KpfOfferTakeBilateral`, `KpfOfferPlaceBilateral` (expiry), `KpfOrderMatch`, `KpfOrderPlace`,
    `KpfOrderCancel` (hash only);
  - reserve-backed fee code: `KpfBackedOpenLeg` 200-246, `KpfBackedAnswerRow` 355-400 and 650-665,
    `KpfResCallClose` 210-225, `KpfBackedNet` 190-234, `KpfBidPlace` 112-122;
  - the generic answers' moving-length pins: `KpfStmtAnswerPrice` 145, `KpfStmtAnswerWithdraw` 145,
    `KpfStmtAnswerClose` 147 (a 183-byte position refused);
  - `KpfStmtApply`, `KpfStmtDispute`, `KpfStmtDisputePoint`, `KpfBiDeposit`: no leg read.
- **Rust read:**
  - kpf-cli: `lib.rs` (dispatcher 270-340, 494-505, 640-681), `tcmds.rs` (`lib_of` 417-431, `lib_create_cmd`
    568-590), `bilateral_cmds.rs` (`lib_cmd` 378-410, `opts` 190-205), `reserve_cmds.rs` 3675-3710 and `trade_cmd`
    2094-2220;
  - kpf-protocol: `bilateral_build.rs` 20-110, `thin_build.rs` 80-180, `bilateral.rs` 873-876;
  - the four `Cargo.toml` files.
- **Manifests:** script lengths read with a script that printed no hashes.
- **Docs:** ARCHITECTURE-CLEARING 15.19; REST 3.3-3.4; STEP3 (open questions, "Left", T35 rows); WHOLE 3.2;
  SHARD-SERVICES 1.4(e); LIVE-35 table; LEGS sizes; spec `KpfBiMerge.md`, `KpfBiNet.md`, `KpfBiAnswerPrice.md`;
  GLOSSARY head.
- **Reasoned, not run:**
  - the preimage argument that a 111-typed script cannot open a 129-byte leg (143- against 161-byte preimages);
  - SW-2's window from `KpfBiNet` 258-261;
  - SW-3's breakage from `lib_check` 178.

## As built, Part A (3 December 2026, on `53bb77c`; tool alone: no script, artifact or rule changed; read by no reviewer)

Pieces 1 and 2 of E.1, as the review's "What follows from it" left them: piece 1 as SW-3's 1a (the gate goes, the
default library stays the 75), and piece 2 with SW-4, SW-13 and SW-14. Nothing of Part B is built.

### What was built, and where

**1. The gate is gone: one binary serves both forms.**
- Removed under `crates/`: 39 lines `#[cfg(feature = "bilateral")]` (the review's count holds), 15
  `#[cfg(not(feature = "bilateral"))]` with the arms they chose, 9 `cfg_attr(not(feature = "bilateral"), ...)` in
  `ocmds.rs` and one `cfg!` in `args.rs`; `required-features = ["bilateral"]` of 17 test targets (9 in `kpf-protocol`,
  8 in `kpf-cli`: `listen_cli` came after the review counted 16); the feature itself from `kpf-protocol`, `kpf-cli` and
  `kpf-tests`.
- `kpf-artifacts` keeps `bilateral = []`, which gates nothing: the pinned `contracts/artifacts/bilateral/manifest.json`
  names it in its line "regenerate", and no artifact changes. Its `write` and `check` pin the 75 and the fourteen in
  every build.
- `BILATERAL_COMMANDS` joined `COMMANDS` (`lib.rs`); the bilateral form's switches are switches in every build
  (`args.rs`). The help is one text in two parts, both printed by `kpf help`, held to one list by `help_cli.rs`, each
  part's entries run as its form; a new test there holds every build to the bilateral commands.
- The default library stays the 75 (SW-3): `library create` writes it, and `library create --form bilateral` the 89 and
  its bilateral registry, as before.

**2. One entrance.**
- `crates/kpf-cli/src/entrance.rs` (new): `--fee-bps N` read in hundredths of a basis point (two decimals at the most);
  on a reserve-backed command below 0 refused with Part C item 3's words ("a user is never paid a holding fee on a
  reserve-backed position"), above 50 refused where the command bounds a fee; the one rounding, `fee_unit_at` (a unit's
  fee at a price, rounded down); the four cells' sentences (`told`); the one `book`.
- `buy` and `sell` without `--reserve` (`bilateral_cmds::trade_cmd`): the folder's offered sides of one leg whose
  effective entry crosses, taken whole (`offer take`, a transaction each); then each resting order of the other
  direction whose limit crosses, met by an order of the funder's at THAT order's limit, its least fill its whole size,
  no tip, and at once their match at that price (`order place`, `order match`; SW-4). Best first, at one price an
  offered side first. `--margin KAS` is for all the units, each order its share. Each match is checked by the model
  (`bilateral_match`) before its order is placed, so an order the match would refuse is never placed. With a node the
  order is waited for in a block before its match, and each step for the funder's coins of the one before. What is
  left is said, or with `--rest` placed as the funder's order at the limit; `--at-market [--slippage]` as on the other
  form. `--fee-bps` is refused with Part B's words, as on `order place`.
- What remains exposed between the two transactions is said once in the output before the first crossing order
  (`BETWEEN_THE_TWO`), and in the help and `RUNBOOK.md` 3: once the crossing order has landed anyone may match it before
  the user's match does, with that resting order or another of these terms, at a price no worse for the user than the
  level's (its limit is the level's price and its least fill all of it); whoever matches first has the resting order's
  tip; and where the resting order is gone first (matched, cancelled or refunded), the user's order rests at that price
  until `order cancel`. Where a match is not sent the command says the order rests, names its file and stops.
- `buy` and `sell` with `--reserve FILE` (`reserve_cmds::trade_cmd`): as before, and `--fee-bps N`, the most a leg taken
  pays a day, N basis points of the price a unit it is taken at. With no `--fee-bps` a row whose leg charges a fee is
  shown ("NOT TAKEN: ...") with the line that says how to take it, and none is taken (SW-14); with it, a row whose fee a
  unit is above N at its price is shown the same way. What a leg taken pays a day is said where it is taken. An order
  that closes (`--position`) refuses `--fee-bps`.
- `leg open --fee-bps N`: two decimals, turned to a unit's fee at the entry and rounded down; below 0 refused before
  anything is read (it was written as nothing, `.max(0)`); a fee that rounds to no sompi a unit refused; `--fee-a-unit
  KAS` the exact form, below 0 refused.
- `bid place --fee-bps N | --fee-a-unit KAS` in place of `--fee-max-a-unit` (Part C item 1): N turned to a unit's at the
  bid's price, rounded down; below 0 and above 50 refused.
- One `book` (`entrance::book_cmd`): the folder's bilateral orders and offered sides (`bilateral_cmds::book_rows`) and,
  for each `--reserve FILE` (given once or more), that reserve's offers and bids (`reserve_cmds::book_rows`), on one
  price axis, each line saying its two switches: "isolated" or "reserve NAME: holds X KAS" (and how many times its
  requirement, where the index prices every market of its ledger), and "no fee" or "pays N bp a day". `--form any`
  (the default) `| bilateral | reserve-backed`; a reserve-backed book asks `--reserve`.
- `show --object FILE` reads the form from the file: a bilateral position (legs, both margins and counter margins, both
  side cooldowns and their parity, the prices promised, the terms; no fee leg), order, offered side, anchor and statement
  (with `--prices`, its first wrong point) by `bilateral_cmds::show_cmd`.
- `executor run`: `--reserve FILE` the reserve-backed loop; `--keys`, `--watch-for`, or a file (`--position`,
  `--statement`) the bilateral one, the file's form read (a reserve-backed file is refused, pointing to the reserve's
  loop). Both given are refused (below).
- What a user is told before it signs (A.6): `buy` and `sell` of both forms, `order place` (the first cell) and `leg
  open` (the third and fourth) print the cell, what it faces, what backs its gain and what it pays by the day, with
  SW-13's three asymmetries and, for the bilateral cell, that its library has no fee pool (SW-3); the reserve-backed
  cell says its oracle fee reaches a fee pool only where the library was made with `--committee`.
- `GLOSSARY.md`: the holding fee's row as Part C item 4 words it, the bilateral half "not built"; "cross trader" and
  "clearing party" gone from the roles, "the reserve's holder" and "a taker" said; "What is not yet so in the code" as it
  stands now; a bullet of the one entrance's flags. `RUNBOOK.md` and the help follow.
- In this paper: SW-11's numbers in place in A.2 and A.5; SW-13 and SW-14 written into A.6, Part D (rows 11 to 13) and
  E.3 (rows 3 and 5), as "What follows from it" says.

### Departures from the paper and the review, and why

1. **The default library stays the 75** (A.5 recommended the library of both): SW-3, as "What follows from it" decides.
2. **A level is one resting order.** Two orders at one price are two levels: a match pairs two orders, and a crossing
   order whose least fill is all of it cannot be split between two.
3. **Which resting orders a bilateral `buy` meets**: those of the terms the user's own order would have (the market's,
   `--dispute-period` 600 and `--bond-bps` 1,000 unless said), of the same library and registry, not the funder's own
   and not past their expiry. Others that cross are said as passed over. A.2 said every resting order that crosses: a
   user would otherwise enter positions of terms it never chose.
4. **An offered side is taken only with `--committee FILE`** (`offer take` refuses one without the committee's line),
   whole (SW-13), with no delta, its maintenance judged at `--feed-log` or, with none, at the user's limit.
5. **`--fee-bps` on a reserve-backed `buy` is of the price a unit the leg is taken at**, the taker's entry; a leg's fee
   is fixed a unit a day at its holder's entry, so a leg of 25 basis points of 10 is 19.23 of 13 (the test's case). The
   book and the "NOT TAKEN" lines say a fee as bps of the line's price and in KAS a unit.
6. **`--fee-max-a-unit` is gone, with no alias** (Part C item 1, "in place of"); `--fee-a-unit KAS` is the exact form on
   `bid place` as on `leg open`.
7. **`--rest` on the bilateral form alone.** A reserve-backed order says what is left and the bid command, as before.
8. **Not built of A.2 and A.4**: `buy`/`sell --position` without `--reserve` (leaving by a side offered at the limit)
   and `--close` (refused, naming `offer place` and `position close`); and one `executor run` round over both forms.
   The two loops keep their folders by different readers (the reserve-backed one by `registry sync` of a reserve
   registry, the bilateral one by its own walk and `--sync-dir` of a bilateral registry), and their job names are each
   form's; whether one folder kept by both stays sound only a node can show. One process a form; both flags given are
   refused with the words "one round over both forms is not built".
9. **A bid's line in the book says "no fee"**: whoever hits it pays nothing a day; its text says the most fee a leg it
   takes may charge.
10. **The cells' sentences are printed** by the entering commands named above, not by `offer take` (which has its own
    lines) nor by `bid place`.

### The test counts

At `53bb77c`: the default build 988 passed, the build with `bilateral` 1,204 (the 216 more are the tests of the 17
gated targets). After the gate went (piece 1): one build, 1,205 passed (the 1,204 and one test in `help_cli.rs`,
`every_build_has_both_forms`). After piece 2: 1,210 passed, none failed: those and five tests in the new
`crates/kpf-cli/tests/switches_cli.rs` (each of the three built cells entered through `buy`, the fourth refused, two
resting levels met by two crossing orders at their prices, an offered side taken first where better, a negative
`--fee-bps` refused on `buy`, `leg open` and `bid place`, a reserve-backed `buy` with no `--fee-bps` showing and not
taking the row that charges, the one book of both forms). Changed tests: `help_cli.rs` (one list), `bilateral4_cli.rs`
(`book --form reserve-backed` with no reserve asks for one), `clearing_cli.rs` (`--fee-a-unit` in place of
`--fee-max-a-unit`). `kpf-artifacts check` passes, with and without `--features bilateral` (now empty);
`tools/check-sil-comments.py` is clean.

### What is left of Part A

- One `executor run` round over both forms, with `--listen` (A.4), and a job's name meaning one thing across them.
- `buy`/`sell --position` without `--reserve` and `--close` (A.2's second row).
- A reserve-backed `--rest` (a bid of what is left).
- The library of both as the default: SW-3's piece 1b (`lib_of`, `lib_check`, `library status`, `fees sweep` and
  `registry sync` taking it; `library create` of both with `--committee` and a fee pool; the tests that make the 75).
- `KpfTFill2`, which would make a taker's fill one transaction and end the exposure above (REST 3.4 (i)); and `order
  place` refusing a marketable limit unless `--marketable` (REST 3.4 (ii)), which a `buy` would then force.

### What only a node can show

- How often another sender matches a crossing order first, and how often a race leaves one resting; the two waits on a
  busy node (6.2 s and 5.9 s on LIVE-35's).
- Whether a `buy` of several levels finds an anchor for each order without waiting (each order spends one, found at
  the node), and the funder's coins back between steps.
- An offered side taken inside a `buy` with a node: its committee's line and its maintenance at `--feed-log`.
- A reserve-backed `buy`'s fee rows at the node's time (in the tests `--now` stands for it).

### What argues against it

- SW-4's exposure is narrowed, not closed: two transactions remain, a race can leave an order resting, and the user
  must cancel it; the command stops at the first match not sent.
- `--force` on a `buy` is passed to each order it places and each side it takes.
- One price axis ranks lines backed by different things; only the switches' columns tell a reserve's line from a
  margin's.
- A reserve-backed `buy` with no flag now takes fewer rows than before: a user who took fee rows unasked finds nothing
  until it says `--fee-bps` (SW-14's cost).
- Two readings of one fee in basis points: of the holder's entry where it is set, of the taker's price where it is
  bounded; both are shown with the KAS a unit.
- An empty feature named `bilateral` stays in `kpf-artifacts`.
